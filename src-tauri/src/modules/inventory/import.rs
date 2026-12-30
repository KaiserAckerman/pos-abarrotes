//! Carga del catálogo desde un archivo de Excel o CSV (etapa 1.6, D29).
//!
//! Reglas:
//! - Se lee la primera hoja que tenga encabezados reconocibles. Las columnas
//!   se buscan por su nombre ("Nombre", "Precio", "Código"…), sin importar el
//!   orden, las mayúsculas ni los acentos. Nombre y Precio son obligatorios.
//! - Primero se revisa (`commit = false`): todo se hace dentro de una
//!   transacción que se deshace al final, así la vista previa dice
//!   exactamente lo que va a pasar. Al confirmar se repite y se guarda.
//! - Cada renglón va en su propio savepoint: uno con problemas no se carga y
//!   no detiene a los demás. Los buenos se guardan juntos en una transacción.
//! - Si el código (o, sin código, el nombre) ya existe, se actualiza ese
//!   producto: nombre, precio y lo que traiga el archivo. Su existencia no se
//!   toca; para eso está "Corregir existencia" (1.4).
//! - En productos nuevos la existencia entra como movimiento `initial`.
//! - Las categorías que no existen se crean.

use std::collections::HashMap;
use std::io::Cursor;

use calamine::{open_workbook_auto_from_rs, Data, Reader};
use rusqlite::{params, Connection};
use serde::Serialize;

use super::catalog::{self, ProductInput};
use super::normalize;
use crate::error::{AppError, AppResult};

/// Tamaño máximo del archivo: 5 MB (un catálogo de miles de productos pesa
/// mucho menos).
const MAX_FILE_BYTES: usize = 5 * 1024 * 1024;
const MAX_ROWS: usize = 20_000;
/// Renglones que se muestran en la vista previa para revisar que se leyó bien.
const SAMPLE_ROWS: usize = 8;
/// Problemas que se mandan a la interfaz (se cuentan todos).
const MAX_PROBLEMS: usize = 100;
/// En cuántos renglones del principio se buscan los encabezados.
const HEADER_SEARCH_ROWS: usize = 10;
/// Nota del movimiento `initial` de los productos cargados.
const STOCK_NOTE: &str = "Carga desde archivo";
/// Colores para las categorías nuevas (tonos de Fluent que no chocan con las
/// sembradas en 0002).
const CATEGORY_COLORS: [&str; 6] = ["#4F6BED", "#8764B8", "#C239B3", "#CA5010", "#498205", "#038387"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Col {
    Barcode,
    Name,
    Category,
    Price,
    Cost,
    Stock,
    Unit,
    MinStock,
}

impl Col {
    fn label(self) -> &'static str {
        match self {
            Col::Barcode => "Código",
            Col::Name => "Nombre",
            Col::Category => "Categoría",
            Col::Price => "Precio",
            Col::Cost => "Costo",
            Col::Stock => "Existencia",
            Col::Unit => "Unidad",
            Col::MinStock => "Mínimo",
        }
    }

    const ALL: [Col; 8] =
        [Col::Barcode, Col::Name, Col::Category, Col::Price, Col::Cost, Col::Stock, Col::Unit, Col::MinStock];
}

/// Qué columna es un encabezado ("Precio de venta" → Precio).
fn column_for(header: &str) -> Option<Col> {
    let clean: String =
        normalize(header).chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>();
    let h = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let col = match h.as_str() {
        "codigo" | "codigo de barras" | "codigo barras" | "cod" | "cod barras" | "clave" | "sku" | "upc" | "ean"
        | "barcode" => Col::Barcode,
        "nombre" | "producto" | "nombre del producto" | "descripcion" | "articulo" | "nombre producto" => Col::Name,
        "categoria" | "departamento" | "familia" | "linea" => Col::Category,
        "precio" | "precio de venta" | "precio venta" | "venta" | "precio al publico" | "precio publico"
        | "precio unitario" => Col::Price,
        "costo" | "precio de compra" | "precio compra" | "compra" | "costo unitario" => Col::Cost,
        "existencia" | "existencias" | "cantidad" | "stock" | "inventario" | "piezas" => Col::Stock,
        "unidad" | "se vende por" | "unidad de venta" => Col::Unit,
        "minimo" | "existencia minima" | "stock minimo" | "cantidad minima" => Col::MinStock,
        _ => return None,
    };
    Some(col)
}

/// Un renglón con problemas: no se carga.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// Número de renglón como se ve en Excel (1 = el primero).
    pub line: usize,
    pub message: String,
}

/// Un renglón bueno, para revisar en la vista previa que se leyó bien.
#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SampleRow {
    pub line: usize,
    pub name: String,
    pub barcode: Option<String>,
    pub category: Option<String>,
    pub price_cents: i64,
    pub unit: String,
    pub stock_milli: Option<i64>,
    /// `true` si el producto ya existía y se actualiza.
    pub updates: bool,
}

/// Resultado de revisar (o cargar) un archivo.
#[derive(Debug, Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub file_name: String,
    /// Hoja de donde se leyó (solo Excel).
    pub sheet_name: Option<String>,
    /// Columnas que se reconocieron, en español.
    pub columns: Vec<String>,
    /// Renglones con datos (sin contar los vacíos ni el encabezado).
    pub row_count: usize,
    pub new_count: usize,
    pub updated_count: usize,
    pub problem_count: usize,
    pub problems: Vec<Problem>,
    /// Categorías que no existían y se crean.
    pub new_categories: Vec<String>,
    /// Productos que ya existían y traían existencia: no se cambió.
    pub stock_ignored_count: usize,
    pub sample: Vec<SampleRow>,
}

fn user(msg: impl Into<String>) -> AppError {
    AppError::User(msg.into())
}

/// Tabla leída del archivo: columnas reconocidas y renglones como texto.
struct Table {
    sheet_name: Option<String>,
    columns: HashMap<Col, usize>,
    /// (número de renglón como en Excel, celdas).
    rows: Vec<(usize, Vec<String>)>,
}

/// Texto de una celda de Excel. Los números enteros salen sin ".0" (así un
/// código de barras guardado como número se lee completo).
fn cell_text(d: &Data) -> String {
    match d {
        Data::Empty | Data::Error(_) => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.fract() == 0.0 && f.abs() < 1e15 {
                format!("{f:.0}")
            } else {
                // El formato más corto que regresa el mismo número (12.5, 0.1).
                format!("{f}")
            }
        }
        Data::Bool(b) => if *b { "sí" } else { "no" }.to_string(),
        other => other.to_string(),
    }
}

/// Busca el renglón de encabezados en los primeros renglones. Devuelve su
/// posición y las columnas, o el mensaje de por qué no sirve.
fn find_header(grid: &[Vec<String>]) -> Result<(usize, HashMap<Col, usize>), String> {
    let mut best: Option<HashMap<Col, usize>> = None;
    for (i, row) in grid.iter().take(HEADER_SEARCH_ROWS).enumerate() {
        let mut cols = HashMap::new();
        for (j, cell) in row.iter().enumerate() {
            if let Some(col) = column_for(cell) {
                cols.entry(col).or_insert(j);
            }
        }
        if cols.contains_key(&Col::Name) && cols.contains_key(&Col::Price) {
            return Ok((i, cols));
        }
        if cols.len() > best.as_ref().map_or(0, HashMap::len) {
            best = Some(cols);
        }
    }
    let msg = match best {
        Some(cols) if cols.contains_key(&Col::Name) => "Falta la columna \"Precio\".",
        Some(cols) if cols.contains_key(&Col::Price) => "Falta la columna \"Nombre\".",
        _ => "No se encontraron las columnas \"Nombre\" y \"Precio\" en el primer renglón.",
    };
    Err(msg.to_string())
}

/// Plantilla para llenar el catálogo (1.9): un CSV con los encabezados en el
/// orden de `Col::ALL` y ningún producto (los datos los pone el dueño).
/// Lleva BOM para que Excel lea bien los acentos.
pub fn template_csv() -> String {
    let header: Vec<&str> = Col::ALL.iter().map(|c| c.label()).collect();
    format!("\u{feff}{}\r\n", header.join(","))
}

/// Guarda la plantilla en `dir` (Descargas) sin pisar una que ya esté:
/// `plantilla-productos.csv`, `plantilla-productos (2).csv`, …
pub fn save_template(dir: &std::path::Path) -> AppResult<std::path::PathBuf> {
    std::fs::create_dir_all(dir)?;
    let mut path = dir.join("plantilla-productos.csv");
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("plantilla-productos ({n}).csv"));
        n += 1;
    }
    std::fs::write(&path, template_csv())?;
    Ok(path)
}

fn read_table(file_name: &str, bytes: &[u8]) -> AppResult<Table> {
    let ext = file_name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "csv" | "txt" => read_csv(bytes),
        "xlsx" | "xlsm" | "xls" | "xlsb" | "ods" => read_workbook(bytes),
        _ => Err(user("Ese tipo de archivo no se puede leer. Usa un archivo de Excel (.xlsx) o CSV (.csv).")),
    }
}

fn read_workbook(bytes: &[u8]) -> AppResult<Table> {
    let mut book = open_workbook_auto_from_rs(Cursor::new(bytes.to_vec())).map_err(|e| {
        tracing::warn!(error = %e, "no se pudo abrir el libro de Excel");
        user("No se pudo abrir el archivo. Revisa que sea un archivo de Excel y que no esté dañado.")
    })?;
    let mut first_error: Option<String> = None;
    for name in book.sheet_names() {
        let Ok(range) = book.worksheet_range(&name) else { continue };
        let start_row = range.start().map_or(0, |(r, _)| r as usize);
        let start_col = range.start().map_or(0, |(_, c)| c as usize);
        // Las celdas se acomodan en su columna real para que coincidan con el encabezado.
        let grid: Vec<Vec<String>> = range
            .rows()
            .take(MAX_ROWS + HEADER_SEARCH_ROWS)
            .map(|row| {
                let mut cells = vec![String::new(); start_col];
                cells.extend(row.iter().map(cell_text));
                cells
            })
            .collect();
        match find_header(&grid) {
            Ok((header, columns)) => {
                let rows = grid
                    .into_iter()
                    .enumerate()
                    .skip(header + 1)
                    .map(|(i, cells)| (start_row + i + 1, cells))
                    .collect();
                return Ok(Table { sheet_name: Some(name), columns, rows });
            }
            Err(msg) => {
                first_error.get_or_insert(msg);
            }
        }
    }
    Err(user(first_error.unwrap_or_else(|| "El archivo no tiene hojas con datos.".into())))
}

/// Los CSV de Excel en Windows suelen venir en Windows-1252 y separados con
/// punto y coma; se aceptan también UTF-8 y coma o tabulador.
fn read_csv(bytes: &[u8]) -> AppResult<Table> {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t.trim_start_matches('\u{feff}').to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    };
    let first_line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let candidates: [u8; 3] = *b";,\t";
    let delimiter = candidates
        .into_iter()
        .max_by_key(|&d| first_line.bytes().filter(|&b| b == d).count())
        .unwrap_or(b',');
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    let mut grid = Vec::new();
    for record in reader.records().take(MAX_ROWS + HEADER_SEARCH_ROWS) {
        let record = record.map_err(|_| user("No se pudo leer el archivo CSV. Ábrelo en Excel y guárdalo otra vez."))?;
        grid.push(record.iter().map(|c| c.trim().to_string()).collect::<Vec<_>>());
    }
    let (header, columns) = find_header(&grid).map_err(user)?;
    let rows = grid.into_iter().enumerate().skip(header + 1).map(|(i, cells)| (i + 1, cells)).collect();
    Ok(Table { sheet_name: None, columns, rows })
}

/// Número decimal no negativo con `scale` decimales, redondeando hacia arriba
/// desde la mitad. "23.5" con 2 → 2350. Acepta "$", espacios y comas de miles
/// ("1,250.50"); una coma con uno o dos dígitos después se toma como punto
/// decimal ("23,50").
fn parse_decimal(text: &str, scale: u32) -> Option<i64> {
    let t: String = text.chars().filter(|c| !c.is_whitespace() && *c != '$').collect();
    let t = t.trim_end_matches("MXN").trim_end_matches("mxn");
    if t.is_empty() {
        return None;
    }
    let t = if t.contains('.') {
        t.replace(',', "")
    } else if let Some((int, frac)) = t.split_once(',') {
        let thousands = t.split(',').skip(1).all(|g| g.len() == 3) && !int.is_empty() && int.len() <= 3;
        if thousands {
            t.replace(',', "")
        } else if !frac.contains(',') && (1..=2).contains(&frac.len()) {
            format!("{int}.{frac}")
        } else {
            return None;
        }
    } else {
        t.to_string()
    };
    let (int, frac) = t.split_once('.').unwrap_or((&t, ""));
    if int.is_empty() && frac.is_empty() {
        return None;
    }
    if !int.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let int = int.trim_start_matches('0');
    if int.len() > 12 {
        return None;
    }
    let base = 10_i64.pow(scale);
    let mut value = if int.is_empty() { 0 } else { int.parse::<i64>().ok()? } * base;
    let digits: Vec<i64> = frac.chars().map(|c| c as i64 - '0' as i64).collect();
    for (i, d) in digits.iter().take(scale as usize).enumerate() {
        value += d * 10_i64.pow(scale - 1 - i as u32);
    }
    if digits.get(scale as usize).is_some_and(|&d| d >= 5) {
        value += 1;
    }
    Some(value)
}

fn parse_unit(text: &str) -> Option<&'static str> {
    let t = normalize(text.trim());
    let t = t.trim_end_matches('.');
    Some(match t {
        "pieza" | "piezas" | "pza" | "pzas" | "pz" | "pzs" | "unidad" | "pieza suelta" => "piece",
        "kg" | "kgs" | "kilo" | "kilos" | "kilogramo" | "kilogramos" | "granel" | "a granel" => "kg",
        "servicio" | "servicios" => "service",
        _ => return None,
    })
}

/// Un renglón ya revisado.
struct Row {
    barcode: Option<String>,
    name: String,
    category: Option<String>,
    price_cents: i64,
    cost_cents: Option<i64>,
    unit: Option<&'static str>,
    stock_milli: Option<i64>,
    min_stock_milli: Option<i64>,
}

fn parse_row(columns: &HashMap<Col, usize>, cells: &[String]) -> Result<Row, String> {
    let get = |col: Col| -> &str { columns.get(&col).and_then(|&i| cells.get(i)).map_or("", |s| s.trim()) };
    let name = get(Col::Name).split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Falta el nombre.".into());
    }
    let price_text = get(Col::Price);
    if price_text.is_empty() {
        return Err(format!("{name}: falta el precio."));
    }
    let price_cents =
        parse_decimal(price_text, 2).ok_or_else(|| format!("{name}: el precio \"{price_text}\" no es un número."))?;
    let cost_text = get(Col::Cost);
    let cost_cents = match cost_text {
        "" => None,
        t => Some(parse_decimal(t, 2).ok_or_else(|| format!("{name}: el costo \"{t}\" no es un número."))?),
    };
    let unit_text = get(Col::Unit);
    let unit = match unit_text {
        "" => None,
        t => Some(
            parse_unit(t)
                .ok_or_else(|| format!("{name}: la unidad \"{t}\" no se reconoce. Usa pieza, kilo o servicio."))?,
        ),
    };
    let qty = |col: Col, what: &str| -> Result<Option<i64>, String> {
        match get(col) {
            "" => Ok(None),
            t => {
                let milli =
                    parse_decimal(t, 3).ok_or_else(|| format!("{name}: {what} \"{t}\" no es un número válido."))?;
                if unit != Some("kg") && milli % 1000 != 0 {
                    return Err(format!("{name}: {what} \"{t}\" debe ser en piezas enteras (o pon unidad \"kilo\")."));
                }
                Ok(Some(milli))
            }
        }
    };
    let stock_milli = qty(Col::Stock, "la existencia")?;
    let min_stock_milli = qty(Col::MinStock, "el mínimo")?;
    let barcode = match get(Col::Barcode) {
        "" => None,
        t => Some(t.to_string()),
    };
    let category = match get(Col::Category) {
        "" => None,
        t => Some(t.split_whitespace().collect::<Vec<_>>().join(" ")),
    };
    Ok(Row { barcode, name, category, price_cents, cost_cents, unit, stock_milli, min_stock_milli })
}

/// Productos activos por nombre normalizado: (id, tiene código).
fn active_by_name(conn: &Connection) -> AppResult<HashMap<String, Vec<(i64, bool)>>> {
    let mut stmt = conn.prepare("SELECT id, name, barcode IS NOT NULL FROM products WHERE active = 1")?;
    let mut map: HashMap<String, Vec<(i64, bool)>> = HashMap::new();
    for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?)))? {
        let (id, name, has_code) = row?;
        map.entry(normalize(&name)).or_default().push((id, has_code));
    }
    Ok(map)
}

/// Revisa el archivo y, con `commit`, carga los renglones buenos.
pub fn run(conn: &mut Connection, file_name: &str, bytes: &[u8], commit: bool) -> AppResult<ImportSummary> {
    if bytes.is_empty() {
        return Err(user("El archivo está vacío."));
    }
    if bytes.len() > MAX_FILE_BYTES {
        return Err(user("El archivo es muy grande (más de 5 MB). Revisa que sea el catálogo."));
    }
    let table = read_table(file_name, bytes)?;
    let mut summary = ImportSummary {
        file_name: file_name.to_string(),
        sheet_name: table.sheet_name.clone(),
        columns: Col::ALL.iter().filter(|c| table.columns.contains_key(c)).map(|c| c.label().to_string()).collect(),
        ..Default::default()
    };

    let mut tx = conn.transaction()?;
    let by_name = active_by_name(&tx)?;
    let mut categories: HashMap<String, i64> = HashMap::new();
    {
        let mut stmt = tx.prepare("SELECT id, name FROM categories")?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, name) = row?;
            categories.insert(normalize(&name), id);
        }
    }
    let mut seen_codes: HashMap<String, usize> = HashMap::new();
    let mut seen_names: HashMap<String, usize> = HashMap::new();

    for (line, cells) in &table.rows {
        if cells.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        summary.row_count += 1;
        let problem = |summary: &mut ImportSummary, message: String| {
            summary.problem_count += 1;
            if summary.problems.len() < MAX_PROBLEMS {
                summary.problems.push(Problem { line: *line, message });
            }
        };

        let row = match parse_row(&table.columns, cells) {
            Ok(r) => r,
            Err(msg) => {
                problem(&mut summary, msg);
                continue;
            }
        };
        let name_key = normalize(&row.name);
        if let Some(code) = &row.barcode {
            if let Some(first) = seen_codes.insert(code.clone(), *line) {
                seen_codes.insert(code.clone(), first);
                problem(&mut summary, format!("{}: el código {code} ya viene en el renglón {first}.", row.name));
                continue;
            }
        } else if let Some(first) = seen_names.insert(name_key.clone(), *line) {
            seen_names.insert(name_key.clone(), first);
            problem(&mut summary, format!("{}: ya viene en el renglón {first}. Si son distintos, ponles código.", row.name));
            continue;
        }

        // ¿Ya existe? Por código; si no, por nombre (sin código en la base o en el archivo).
        let same_name = by_name.get(&name_key).map(Vec::as_slice).unwrap_or(&[]);
        let existing: Option<i64> = match &row.barcode {
            Some(code) => match super::find_by_barcode(&tx, code)? {
                Some(p) => Some(p.id),
                None => match same_name.iter().filter(|(_, has_code)| !has_code).collect::<Vec<_>>().as_slice() {
                    [(id, _)] => Some(*id),
                    _ => None,
                },
            },
            None => match same_name {
                [] => None,
                [(id, _)] => Some(*id),
                _ => {
                    problem(
                        &mut summary,
                        format!("{}: hay varios productos con ese nombre. Ponle su código de barras.", row.name),
                    );
                    continue;
                }
            },
        };

        let sp = tx.savepoint()?;
        let result = (|| -> AppResult<(Option<String>, Option<i64>)> {
            let mut created_category = None;
            let category_id = match &row.category {
                None => None,
                Some(cat) => match categories.get(&normalize(cat)) {
                    Some(&id) => Some(id),
                    None => {
                        let n: i64 = sp.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0))?;
                        let color = CATEGORY_COLORS[n as usize % CATEGORY_COLORS.len()];
                        sp.execute(
                            "INSERT INTO categories (name, color, sort_order)
                             VALUES (?1, ?2, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM categories))",
                            params![cat, color],
                        )?;
                        created_category = Some(cat.clone());
                        Some(sp.last_insert_rowid())
                    }
                },
            };
            match existing {
                None => {
                    let input = ProductInput {
                        barcode: row.barcode.clone(),
                        name: row.name.clone(),
                        category_id,
                        price_cents: row.price_cents,
                        cost_cents: row.cost_cents,
                        unit: row.unit.unwrap_or("piece").to_string(),
                        min_stock_milli: row.min_stock_milli,
                        quick_button: false,
                        initial_stock_milli: row.stock_milli,
                        tag_ids: None,
                    };
                    catalog::create_in(&sp, &input, STOCK_NOTE)?;
                    Ok((created_category, None))
                }
                Some(id) => {
                    let old = catalog::get(&sp, id)?.ok_or_else(|| user("Ese producto ya no está en el catálogo."))?;
                    let input = ProductInput {
                        barcode: row.barcode.clone().or(old.barcode.clone()),
                        name: row.name.clone(),
                        category_id: category_id.or(old.category_id),
                        price_cents: row.price_cents,
                        cost_cents: row.cost_cents.or(old.cost_cents),
                        unit: row.unit.map_or(old.unit.clone(), str::to_string),
                        min_stock_milli: row.min_stock_milli.or(old.min_stock_milli),
                        quick_button: old.quick_button,
                        initial_stock_milli: None,
                        tag_ids: None,
                    };
                    catalog::update_in(&sp, id, &input)?;
                    Ok((created_category, Some(old.stock_milli)))
                }
            }
        })();

        match result {
            Ok((created_category, old_stock)) => {
                sp.commit()?;
                if let Some(cat) = created_category {
                    let id: i64 = tx.query_row("SELECT id FROM categories WHERE name = ?1", [&cat], |r| r.get(0))?;
                    categories.insert(normalize(&cat), id);
                    summary.new_categories.push(cat);
                }
                let updates = old_stock.is_some();
                if updates {
                    summary.updated_count += 1;
                    if row.stock_milli.is_some_and(|s| Some(s) != old_stock) {
                        summary.stock_ignored_count += 1;
                    }
                } else {
                    summary.new_count += 1;
                }
                if summary.sample.len() < SAMPLE_ROWS {
                    let unit = row.unit.unwrap_or("piece");
                    summary.sample.push(SampleRow {
                        line: *line,
                        name: row.name,
                        barcode: row.barcode,
                        category: row.category,
                        price_cents: row.price_cents,
                        unit: unit.to_string(),
                        stock_milli: if unit == "service" || updates { None } else { row.stock_milli },
                        updates,
                    });
                }
            }
            Err(AppError::User(msg)) => {
                drop(sp);
                let msg = if msg.contains(&row.name) { msg } else { format!("{}: {msg}", row.name) };
                problem(&mut summary, msg);
            }
            Err(other) => return Err(other),
        }
    }

    if summary.row_count == 0 {
        return Err(user("El archivo no tiene productos debajo de los encabezados."));
    }
    if commit {
        if summary.new_count + summary.updated_count == 0 {
            return Err(user("No hay productos que se puedan cargar. Corrige los renglones con problemas."));
        }
        tx.commit()?;
    }
    // Sin `commit`, la transacción se deshace al salir: solo era una revisión.
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    fn csv(text: &str) -> Vec<u8> {
        text.as_bytes().to_vec()
    }

    #[test]
    fn template_has_every_column_and_reads_back() {
        let text = template_csv();
        let table = read_csv(text.as_bytes()).unwrap();
        assert_eq!(table.columns.len(), Col::ALL.len());
        assert!(table.rows.is_empty());

        let dir = std::env::temp_dir().join(format!("pos-plantilla-{}", std::process::id()));
        let first = save_template(&dir).unwrap();
        let second = save_template(&dir).unwrap();
        assert_ne!(first, second);
        assert!(second.file_name().unwrap().to_string_lossy().contains("(2)"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn decimals_round_and_accept_common_formats() {
        assert_eq!(parse_decimal("23.5", 2), Some(2350));
        assert_eq!(parse_decimal("$ 1,250.50", 2), Some(125_050));
        assert_eq!(parse_decimal("23,50", 2), Some(2350));
        assert_eq!(parse_decimal("1,250", 2), Some(125_000));
        assert_eq!(parse_decimal("10", 2), Some(1000));
        assert_eq!(parse_decimal("3.333", 2), Some(333));
        assert_eq!(parse_decimal("3.335", 2), Some(334));
        assert_eq!(parse_decimal(".5", 3), Some(500));
        assert_eq!(parse_decimal("1.5", 3), Some(1500));
        assert_eq!(parse_decimal("-5", 2), None);
        assert_eq!(parse_decimal("doce", 2), None);
        assert_eq!(parse_decimal("1,2,3", 2), None);
        assert_eq!(parse_decimal("", 2), None);
    }

    #[test]
    fn headers_are_found_by_name_in_any_order() {
        assert_eq!(column_for("Código de barras"), Some(Col::Barcode));
        assert_eq!(column_for("PRECIO DE VENTA"), Some(Col::Price));
        assert_eq!(column_for("Existencia mínima"), Some(Col::MinStock));
        assert_eq!(column_for("Notas"), None);
    }

    #[test]
    fn preview_does_not_save_and_commit_does() {
        let mut conn = open_in_memory();
        let file = csv(
            "Nombre;Código;Categoría;Precio;Costo;Existencia;Unidad\n\
             Jabón de barra;201001;Limpieza;18.50;12;24;pieza\n\
             Frijol a granel;;Abarrotes;32;;10.5;kilo\n\
             ;;;;;;\n\
             Engargolado;;Impresiones;35;;;servicio\n",
        );
        let before = super::super::count_active(&conn).unwrap();
        let preview = run(&mut conn, "catalogo.csv", &file, false).unwrap();
        assert_eq!((preview.row_count, preview.new_count, preview.problem_count), (3, 3, 0));
        assert_eq!(preview.new_categories, vec!["Limpieza"]);
        assert_eq!(preview.columns.len(), 7);
        assert_eq!(super::super::count_active(&conn).unwrap(), before, "la revisión no guarda nada");
        let cats: i64 = conn.query_row("SELECT COUNT(*) FROM categories", [], |r| r.get(0)).unwrap();
        assert_eq!(cats, 5);

        let done = run(&mut conn, "catalogo.csv", &file, true).unwrap();
        assert_eq!(done.new_count, 3);
        assert_eq!(super::super::count_active(&conn).unwrap(), before + 3);
        let jabon = super::super::find_by_barcode(&conn, "201001").unwrap().unwrap();
        assert_eq!((jabon.price_cents, jabon.stock_milli), (1850, 24_000));
        let frijol = catalog::list(&conn, "frijol", catalog::ListFilter::All, 5).unwrap().products.remove(0);
        assert_eq!((frijol.unit.as_str(), frijol.stock_milli), ("kg", 10_500));
        assert_eq!(frijol.category_name.as_deref(), Some("Abarrotes"));
        let note: String = conn
            .query_row("SELECT note FROM stock_movements WHERE product_id = ?1 AND reason = 'initial'", [jabon.id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(note, STOCK_NOTE);
        let engargolado = catalog::list(&conn, "engargolado", catalog::ListFilter::All, 5).unwrap().products.remove(0);
        assert!(!engargolado.track_stock);
    }

    #[test]
    fn bad_rows_are_reported_and_skipped() {
        let mut conn = open_in_memory();
        let file = csv(
            "Nombre,Precio,Código,Existencia\n\
             Lápiz,6,201010,50\n\
             Borrador,,201011,10\n\
             Sacapuntas,doce,201012,5\n\
             Pluma azul,8,201010,20\n\
             ,5,201013,1\n\
             Regla,15,201014,2.5\n\
             Cuaderno,999999999,201015,1\n",
        );
        let s = run(&mut conn, "lista.csv", &file, true).unwrap();
        assert_eq!((s.row_count, s.new_count, s.problem_count), (7, 1, 6));
        let lines: Vec<usize> = s.problems.iter().map(|p| p.line).collect();
        assert_eq!(lines, vec![3, 4, 5, 6, 7, 8]);
        assert!(s.problems[0].message.contains("falta el precio"));
        assert!(s.problems[2].message.contains("renglón 2"));
        assert!(s.problems[4].message.contains("piezas enteras"));
        assert!(s.problems[5].message.contains("precio"));
        assert_eq!(super::super::find_by_barcode(&conn, "201010").unwrap().unwrap().name, "Lápiz");
    }

    #[test]
    fn existing_products_are_updated_without_touching_stock() {
        let mut conn = open_in_memory();
        super::super::demo::load(&mut conn).unwrap();
        let demo = &super::super::demo::DEMO_PRODUCTS[0];
        let before = super::super::find_by_barcode(&conn, demo.barcode).unwrap().unwrap();
        let file = csv(&format!(
            "Código,Nombre,Precio,Existencia\n{},{} nuevo,99.90,500\n,Copia,1.50,\n",
            demo.barcode, demo.name
        ));
        // "Copia" es un servicio sembrado sin código: se encuentra por nombre.
        let s = run(&mut conn, "precios.csv", &file, true).unwrap();
        assert_eq!(s.updated_count, 2, "{:?}", s.problems);
        assert_eq!(s.stock_ignored_count, 1);
        let after = super::super::find_by_barcode(&conn, demo.barcode).unwrap().unwrap();
        assert_eq!(after.id, before.id);
        assert_eq!(after.price_cents, 9990);
        assert_eq!(after.stock_milli, before.stock_milli);
        assert_eq!(after.name, format!("{} nuevo", demo.name));
        let copia = catalog::list(&conn, "copia", catalog::ListFilter::All, 5).unwrap().products.remove(0);
        assert_eq!((copia.price_cents, copia.unit.as_str(), copia.quick_button), (150, "service", true));
    }

    #[test]
    fn missing_columns_and_unknown_files_have_clear_messages() {
        let mut conn = open_in_memory();
        let err = |r: AppResult<ImportSummary>| match r {
            Err(AppError::User(m)) => m,
            other => panic!("esperaba error de usuario: {other:?}"),
        };
        assert!(err(run(&mut conn, "a.csv", &csv("Nombre,Costo\nX,1\n"), false)).contains("Precio"));
        assert!(err(run(&mut conn, "a.csv", &csv("Hola,Adiós\n1,2\n"), false)).contains("Nombre"));
        assert!(err(run(&mut conn, "a.pdf", &csv("x"), false)).contains("Excel"));
        assert!(err(run(&mut conn, "a.xlsx", &csv("no es excel"), false)).contains("abrir"));
        assert!(err(run(&mut conn, "a.csv", &csv("Nombre,Precio\n"), false)).contains("no tiene productos"));
        assert!(err(run(&mut conn, "a.csv", &csv("Nombre,Precio\nX,\n"), true)).contains("Corrige"));
    }

    #[test]
    fn latin1_csv_from_excel_is_read() {
        let mut conn = open_in_memory();
        // "Azúcar" en Windows-1252: ú = 0xFA.
        let mut file = b"Nombre;Precio\nAz".to_vec();
        file.push(0xFA);
        file.extend_from_slice(b"car morena;30\n");
        let s = run(&mut conn, "c.csv", &file, true).unwrap();
        assert_eq!(s.sample[0].name, "Azúcar morena");
    }

    #[test]
    fn reads_the_sample_excel_files() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/ejemplos");
        let mut conn = open_in_memory();
        let good = std::fs::read(dir.join("catalogo-de-prueba.xlsx")).unwrap();
        let s = run(&mut conn, "catalogo-de-prueba.xlsx", &good, true).unwrap();
        assert_eq!(s.problem_count, 0, "{:?}", s.problems);
        assert!(s.new_count >= 40);
        assert_eq!(s.sheet_name.as_deref(), Some("Productos"));
        // Los códigos guardados como texto conservan sus ceros a la izquierda.
        assert!(super::super::find_by_barcode(&conn, "0201000000018").unwrap().is_some());

        let bad = std::fs::read(dir.join("catalogo-con-errores.xlsx")).unwrap();
        let s = run(&mut conn, "catalogo-con-errores.xlsx", &bad, false).unwrap();
        assert!(s.problem_count >= 5, "{:?}", s.problems);
    }
}
