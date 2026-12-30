//! Catálogo de productos para la pantalla Productos (etapa 1.3): listar,
//! dar de alta, editar y quitar, y los botones rápidos de la pantalla Vender.
//!
//! Reglas (D26):
//! - Los productos no se borran: "Quitar" los desactiva y libera su código de
//!   barras, para que el nombre siga apareciendo en las ventas pasadas.
//! - La existencia solo se captura al dar de alta (movimiento `initial`).
//!   Después cambia con las ventas y con los movimientos de `stock` (1.4).
//! - El cambio de precio se confirma en la interfaz; las ventas pasadas no
//!   cambian porque cada partida guarda su propio precio.

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use super::tags::{self, Tag};
use super::{matches_words, normalize};
use crate::error::{AppError, AppResult};

/// Precio o costo máximo: $99,999.99.
const MAX_CENTS: i64 = 9_999_999;
/// Existencia máxima al dar de alta: 99,999 piezas o kilos.
const MAX_STOCK_MILLI: i64 = 99_999_000;
const MAX_NAME_CHARS: usize = 80;
const MAX_BARCODE_CHARS: usize = 32;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub color: String,
}

/// Un producto con todos sus datos, para la lista y el formulario.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProductDetail {
    pub id: i64,
    pub barcode: Option<String>,
    pub name: String,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub category_color: Option<String>,
    pub price_cents: i64,
    pub cost_cents: Option<i64>,
    pub unit: String,
    pub stock_milli: i64,
    pub min_stock_milli: Option<i64>,
    pub track_stock: bool,
    pub quick_button: bool,
    /// Se vendió más de lo que había registrado: "Revisar inventario" (D54).
    pub check_stock: bool,
    /// Etiquetas que lleva, por nombre (D56).
    pub tags: Vec<Tag>,
}

/// Qué productos muestra la lista.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ListFilter {
    All,
    /// "Se están acabando" (1.4).
    Low,
    /// "Revisar inventario" (D54).
    CheckStock,
}

/// Lo que captura el formulario de alta o edición.
#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProductInput {
    pub barcode: Option<String>,
    pub name: String,
    pub category_id: Option<i64>,
    pub price_cents: i64,
    pub cost_cents: Option<i64>,
    /// `piece` | `kg` | `service`. Los servicios no llevan existencia.
    pub unit: String,
    pub min_stock_milli: Option<i64>,
    pub quick_button: bool,
    /// Solo al dar de alta; en la edición se ignora.
    pub initial_stock_milli: Option<i64>,
    /// Etiquetas con las que se queda (D56). Vacío: no se tocan las que tenga.
    pub tag_ids: Option<Vec<i64>>,
}

/// Resultado de la lista: los productos que caben y cuántos coinciden en total.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductList {
    pub products: Vec<ProductDetail>,
    pub total: usize,
    /// Cuántos productos de todo el catálogo están en su mínimo o abajo.
    pub low_count: usize,
    /// Cuántos de todo el catálogo quedaron abajo de cero (D54).
    pub check_stock_count: usize,
}

impl ProductDetail {
    /// Ya llegó a su mínimo (o está abajo): "se está acabando".
    pub fn is_low(&self) -> bool {
        self.track_stock && self.min_stock_milli.is_some_and(|min| self.stock_milli <= min)
    }
}

fn detail_select() -> String {
    format!(
        "SELECT p.id, p.barcode, p.name, p.category_id, c.name, c.color, p.price_cents,
        p.cost_cents, p.unit, p.stock_milli, p.min_stock_milli, p.track_stock, p.quick_button,
        p.track_stock = 1 AND p.stock_milli < 0 AND {},
        (SELECT json_group_array(json_object('id', t.id, 'name', t.name) ORDER BY t.match_key)
         FROM product_tags pt JOIN tags t ON t.id = pt.tag_id WHERE pt.product_id = p.id)
     FROM products p LEFT JOIN categories c ON c.id = p.category_id",
        super::stock::COUNTED_SQL
    )
}

fn tags_from_json(json: &str) -> rusqlite::Result<Vec<Tag>> {
    serde_json::from_str(json)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(14, rusqlite::types::Type::Text, Box::new(e)))
}

fn detail_from_row(r: &Row) -> rusqlite::Result<ProductDetail> {
    Ok(ProductDetail {
        id: r.get(0)?,
        barcode: r.get(1)?,
        name: r.get(2)?,
        category_id: r.get(3)?,
        category_name: r.get(4)?,
        category_color: r.get(5)?,
        price_cents: r.get(6)?,
        cost_cents: r.get(7)?,
        unit: r.get(8)?,
        stock_milli: r.get(9)?,
        min_stock_milli: r.get(10)?,
        track_stock: r.get(11)?,
        quick_button: r.get(12)?,
        check_stock: r.get(13)?,
        tags: tags_from_json(&r.get::<_, String>(14)?)?,
    })
}

fn user(msg: impl Into<String>) -> AppError {
    AppError::User(msg.into())
}

pub fn categories(conn: &Connection) -> AppResult<Vec<Category>> {
    let mut stmt = conn.prepare("SELECT id, name, color FROM categories ORDER BY sort_order, name")?;
    let rows = stmt.query_map([], |r| Ok(Category { id: r.get(0)?, name: r.get(1)?, color: r.get(2)? }))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Un producto activo por id.
pub fn get(conn: &Connection, id: i64) -> AppResult<Option<ProductDetail>> {
    let sql = format!("{} WHERE p.id = ?1 AND p.active = 1", detail_select());
    Ok(conn.query_row(&sql, [id], detail_from_row).optional()?)
}

/// Lista de productos activos para la pantalla Productos.
///
/// Sin texto, todos por nombre. Con texto, igual que la búsqueda de Vender:
/// cada palabra en el nombre sin importar acentos, o parte del código.
/// `filter` deja solo los que se están acabando (1.4) o los de "Revisar
/// inventario" (D54); los dos conteos son siempre de todo el catálogo.
pub fn list(conn: &Connection, query: &str, filter: ListFilter, limit: usize) -> AppResult<ProductList> {
    let query = normalize(query.trim());
    let words: Vec<&str> = query.split_whitespace().collect();
    let sql = format!("{} WHERE p.active = 1 ORDER BY p.name COLLATE NOCASE", detail_select());
    let mut stmt = conn.prepare(&sql)?;
    let mut matches: Vec<(bool, ProductDetail)> = Vec::new();
    let (mut low_count, mut check_stock_count) = (0, 0);
    for product in stmt.query_map([], detail_from_row)? {
        let product = product?;
        low_count += usize::from(product.is_low());
        check_stock_count += usize::from(product.check_stock);
        let shown = match filter {
            ListFilter::All => true,
            ListFilter::Low => product.is_low(),
            ListFilter::CheckStock => product.check_stock,
        };
        if !shown {
            continue;
        }
        if words.is_empty() {
            matches.push((true, product));
            continue;
        }
        if matches_words(&words, &product.name, product.barcode.as_deref()) {
            matches.push((normalize(&product.name).starts_with(words[0]), product));
        }
    }
    matches.sort_by_key(|(starts, _)| !*starts);
    let total = matches.len();
    Ok(ProductList {
        products: matches.into_iter().take(limit).map(|(_, p)| p).collect(),
        total,
        low_count,
        check_stock_count,
    })
}

/// Productos marcados como botón rápido, por categoría y nombre.
pub fn quick_products(conn: &Connection) -> AppResult<Vec<ProductDetail>> {
    let sql = format!(
        "{} WHERE p.active = 1 AND p.quick_button = 1
         ORDER BY c.sort_order IS NULL, c.sort_order, p.name COLLATE NOCASE",
        detail_select()
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([], detail_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Datos ya revisados y listos para guardar.
struct Clean {
    barcode: Option<String>,
    name: String,
    category_id: Option<i64>,
    price_cents: i64,
    cost_cents: Option<i64>,
    unit: &'static str,
    track_stock: bool,
    min_stock_milli: Option<i64>,
    quick_button: bool,
}

fn validate(tx: &Connection, input: &ProductInput, editing: Option<i64>) -> AppResult<Clean> {
    let name = input.name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(user("Escribe el nombre del producto."));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(user(format!("El nombre es muy largo. Usa máximo {MAX_NAME_CHARS} letras.")));
    }

    let barcode = input.barcode.as_deref().map(str::trim).filter(|b| !b.is_empty()).map(str::to_string);
    if let Some(code) = &barcode {
        if code.chars().count() > MAX_BARCODE_CHARS || code.chars().any(char::is_whitespace) {
            return Err(user("El código de barras no es válido. Escanéalo otra vez."));
        }
        let owner: Option<(i64, String, bool)> = tx
            .query_row(
                "SELECT id, name, active FROM products WHERE barcode = ?1",
                [code],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if let Some((id, owner_name, _)) = owner {
            if Some(id) != editing {
                return Err(user(format!("Ese código ya es de otro producto: {owner_name}.")));
            }
        }
    }

    if !(0..=MAX_CENTS).contains(&input.price_cents) {
        return Err(user("Revisa el precio: debe ser de $0 a $99,999.99."));
    }
    if input.cost_cents.is_some_and(|c| !(0..=MAX_CENTS).contains(&c)) {
        return Err(user("Revisa el costo: debe ser de $0 a $99,999.99."));
    }

    let unit = match input.unit.as_str() {
        "piece" => "piece",
        "kg" => "kg",
        "service" => "service",
        _ => return Err(user("Elige si se vende por pieza, por kilo o si es un servicio.")),
    };
    let track_stock = unit != "service";

    if let Some(id) = input.category_id {
        let exists: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM categories WHERE id = ?1)", [id], |r| r.get(0))?;
        if !exists {
            return Err(user("Esa categoría ya no existe. Elige otra."));
        }
    }

    let min_stock_milli = if track_stock { input.min_stock_milli } else { None };
    if min_stock_milli.is_some_and(|m| !(0..=MAX_STOCK_MILLI).contains(&m)) {
        return Err(user("Revisa el mínimo de existencia."));
    }

    Ok(Clean {
        barcode,
        name,
        category_id: input.category_id,
        price_cents: input.price_cents,
        cost_cents: input.cost_cents,
        unit,
        track_stock,
        min_stock_milli,
        quick_button: input.quick_button,
    })
}

/// Libera el código si lo tiene un producto ya quitado (desactivado), para
/// poder usarlo en uno nuevo.
fn free_barcode_from_inactive(tx: &Connection, barcode: &Option<String>) -> AppResult<()> {
    if let Some(code) = barcode {
        tx.execute("UPDATE products SET barcode = NULL WHERE barcode = ?1 AND active = 0", [code])?;
    }
    Ok(())
}

/// Alta de un producto. La existencia inicial queda como movimiento `initial`.
pub fn create(conn: &mut Connection, input: &ProductInput) -> AppResult<ProductDetail> {
    let tx = conn.transaction()?;
    let id = create_in(&tx, input, "Alta del producto")?;
    tx.commit()?;
    get(conn, id)?.ok_or_else(|| user("No se encontró el producto recién guardado."))
}

/// Alta dentro de una transacción ya abierta (la usa también la carga desde
/// Excel, `import`). `note` queda en el movimiento `initial`. Devuelve el id.
pub(super) fn create_in(tx: &Connection, input: &ProductInput, note: &str) -> AppResult<i64> {
    let c = validate(tx, input, None)?;
    let initial = if c.track_stock { input.initial_stock_milli.unwrap_or(0) } else { 0 };
    if !(0..=MAX_STOCK_MILLI).contains(&initial) {
        return Err(user("Revisa la existencia: debe ser de 0 a 99,999."));
    }
    free_barcode_from_inactive(tx, &c.barcode)?;
    tx.execute(
        "INSERT INTO products (barcode, name, category_id, price_cents, cost_cents, unit, stock_milli,
                               min_stock_milli, track_stock, quick_button)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            c.barcode,
            c.name,
            c.category_id,
            c.price_cents,
            c.cost_cents,
            c.unit,
            initial,
            c.min_stock_milli,
            c.track_stock,
            c.quick_button
        ],
    )?;
    let id = tx.last_insert_rowid();
    if initial != 0 {
        tx.execute(
            "INSERT INTO stock_movements (product_id, qty_milli, reason, note) VALUES (?1, ?2, 'initial', ?3)",
            params![id, initial, note],
        )?;
    }
    if let Some(ids) = &input.tag_ids {
        tags::set_for_product(tx, id, ids)?;
    }
    Ok(id)
}

/// Edición de un producto. No cambia la existencia: eso se hace con
/// "Llegó mercancía" o "Corregir existencia" (`stock`, etapa 1.4).
pub fn update(conn: &mut Connection, id: i64, input: &ProductInput) -> AppResult<ProductDetail> {
    let tx = conn.transaction()?;
    update_in(&tx, id, input)?;
    tx.commit()?;
    get(conn, id)?.ok_or_else(|| user("No se encontró el producto recién guardado."))
}

/// Edición dentro de una transacción ya abierta (la usa también `import`).
pub(super) fn update_in(tx: &Connection, id: i64, input: &ProductInput) -> AppResult<()> {
    let active: Option<bool> =
        tx.query_row("SELECT active FROM products WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    if active != Some(true) {
        return Err(user("Ese producto ya no está en el catálogo."));
    }
    let c = validate(tx, input, Some(id))?;
    free_barcode_from_inactive(tx, &c.barcode)?;
    tx.execute(
        "UPDATE products SET barcode = ?1, name = ?2, category_id = ?3, price_cents = ?4, cost_cents = ?5,
                unit = ?6, min_stock_milli = ?7, track_stock = ?8, quick_button = ?9,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?10",
        params![
            c.barcode,
            c.name,
            c.category_id,
            c.price_cents,
            c.cost_cents,
            c.unit,
            c.min_stock_milli,
            c.track_stock,
            c.quick_button,
            id
        ],
    )?;
    if let Some(ids) = &input.tag_ids {
        tags::set_for_product(tx, id, ids)?;
    }
    Ok(())
}

/// "Quitar producto" (ya confirmado en la interfaz): se desactiva y se libera
/// su código. No se borra, para que las ventas pasadas lo sigan mostrando.
pub fn deactivate(conn: &Connection, id: i64) -> AppResult<()> {
    let changed = conn.execute(
        "UPDATE products SET active = 0, barcode = NULL, quick_button = 0,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?1 AND active = 1",
        [id],
    )?;
    if changed == 0 {
        return Err(user("Ese producto ya no está en el catálogo."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    fn input(barcode: Option<&str>, name: &str, price_cents: i64) -> ProductInput {
        ProductInput {
            barcode: barcode.map(String::from),
            name: name.into(),
            category_id: None,
            price_cents,
            cost_cents: None,
            unit: "piece".into(),
            min_stock_milli: None,
            quick_button: false,
            initial_stock_milli: None,
            tag_ids: None,
        }
    }

    #[test]
    fn create_cleans_input_and_records_initial_stock() {
        let mut conn = open_in_memory();
        let mut i = input(Some(" 750100 "), "  Galletas   de  avena ", 2350);
        i.initial_stock_milli = Some(12_000);
        let p = create(&mut conn, &i).unwrap();
        assert_eq!(p.barcode.as_deref(), Some("750100"));
        assert_eq!(p.name, "Galletas de avena");
        assert_eq!(p.stock_milli, 12_000);
        let (qty, reason): (i64, String) = conn
            .query_row("SELECT qty_milli, reason FROM stock_movements WHERE product_id = ?1", [p.id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((qty, reason.as_str()), (12_000, "initial"));
        // Se encuentra en Vender por código.
        assert_eq!(super::super::find_by_barcode(&conn, "750100").unwrap().unwrap().id, p.id);
    }

    #[test]
    fn services_have_no_stock() {
        let mut conn = open_in_memory();
        let mut i = input(None, "Engargolado", 3000);
        i.unit = "service".into();
        i.initial_stock_milli = Some(5_000);
        i.min_stock_milli = Some(1_000);
        let p = create(&mut conn, &i).unwrap();
        assert!(!p.track_stock);
        assert_eq!(p.stock_milli, 0);
        assert_eq!(p.min_stock_milli, None);
        assert_eq!(p.barcode, None);
    }

    #[test]
    fn rejects_bad_input_with_friendly_messages() {
        let mut conn = open_in_memory();
        create(&mut conn, &input(Some("111"), "Primero", 100)).unwrap();
        let mut err = |i: ProductInput| match create(&mut conn, &i) {
            Err(AppError::User(m)) => m,
            other => panic!("esperaba error de usuario, llegó {other:?}"),
        };
        assert!(err(input(None, "   ", 100)).contains("nombre"));
        assert!(err(input(Some("111"), "Otro", 100)).contains("Primero"));
        assert!(err(input(None, "Caro", MAX_CENTS + 1)).contains("precio"));
        assert!(err(input(None, "Negativo", -1)).contains("precio"));
        let mut bad_unit = input(None, "Raro", 100);
        bad_unit.unit = "litro".into();
        assert!(err(bad_unit).contains("pieza"));
    }

    #[test]
    fn update_changes_price_but_not_past_sales_or_stock() {
        let mut conn = open_in_memory();
        let mut i = input(Some("222"), "Refresco", 2000);
        i.initial_stock_milli = Some(3_000);
        let p = create(&mut conn, &i).unwrap();
        conn.execute("INSERT INTO cash_sessions DEFAULT VALUES", []).unwrap();
        conn.execute("INSERT INTO sales (folio, cash_session_id, status) VALUES ('1', 1, 'completed')", []).unwrap();
        conn.execute(
            "INSERT INTO sale_items (sale_id, product_id, name_snapshot, unit_price_cents, qty_milli, line_total_cents)
             VALUES (1, ?1, 'Refresco', 2000, 1000, 2000)",
            [p.id],
        )
        .unwrap();

        let mut changed = i.clone();
        changed.price_cents = 2200;
        changed.initial_stock_milli = Some(99_000); // se ignora al editar
        changed.quick_button = true;
        let p2 = update(&mut conn, p.id, &changed).unwrap();
        assert_eq!(p2.price_cents, 2200);
        assert_eq!(p2.stock_milli, 3_000);
        assert!(p2.quick_button);
        let old_price: i64 =
            conn.query_row("SELECT unit_price_cents FROM sale_items WHERE sale_id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(old_price, 2000);
        // Puede guardar su propio código sin chocar consigo mismo.
        assert_eq!(p2.barcode.as_deref(), Some("222"));
    }

    #[test]
    fn deactivate_hides_product_and_frees_barcode() {
        let mut conn = open_in_memory();
        let p = create(&mut conn, &input(Some("333"), "Viejo", 500)).unwrap();
        deactivate(&conn, p.id).unwrap();
        assert!(get(&conn, p.id).unwrap().is_none());
        assert!(super::super::find_by_barcode(&conn, "333").unwrap().is_none());
        assert!(deactivate(&conn, p.id).is_err());
        assert!(update(&mut conn, p.id, &input(None, "Viejo", 500)).is_err());
        // El renglón sigue en la base (no se borra) y el código se puede reusar.
        let exists: bool =
            conn.query_row("SELECT EXISTS (SELECT 1 FROM products WHERE id = ?1)", [p.id], |r| r.get(0)).unwrap();
        assert!(exists);
        let nuevo = create(&mut conn, &input(Some("333"), "Nuevo", 600)).unwrap();
        assert_eq!(nuevo.barcode.as_deref(), Some("333"));
    }

    #[test]
    fn check_stock_lists_counted_products_below_zero() {
        let mut conn = open_in_memory();
        let mut counted = input(Some("1"), "Contado", 100);
        counted.initial_stock_milli = Some(1_000);
        let counted = create(&mut conn, &counted).unwrap().id;
        let never = create(&mut conn, &input(Some("2"), "Nunca contado", 100)).unwrap().id;
        assert_eq!(list(&conn, "", ListFilter::All, 100).unwrap().check_stock_count, 0);

        // Se venden dos de cada uno.
        let tx = conn.transaction().unwrap();
        for id in [counted, never] {
            super::super::stock::record(&tx, id, -2_000, "sale", None, None).unwrap();
        }
        tx.commit().unwrap();
        let found = list(&conn, "", ListFilter::CheckStock, 100).unwrap();
        assert_eq!((found.total, found.check_stock_count), (1, 1));
        assert_eq!(found.products[0].id, counted);
        assert!(found.products[0].check_stock);
        assert!(!get(&conn, never).unwrap().unwrap().check_stock);

        // Al corregir la existencia sale de la lista.
        super::super::stock::correct(&mut conn, counted, 5_000, "Conteo").unwrap();
        assert_eq!(list(&conn, "", ListFilter::CheckStock, 100).unwrap().total, 0);
    }

    #[test]
    fn a_product_keeps_the_tags_it_was_saved_with() {
        let mut conn = open_in_memory();
        let mut ids = Vec::new();
        for name in ["Refrescos", "Coca-Cola"] {
            match tags::save(&mut conn, None, name, false).unwrap() {
                tags::SaveTag::Saved { tag } => ids.push(tag.id),
                other => panic!("{other:?}"),
            }
        }
        let names = |p: &ProductDetail| p.tags.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        let mut i = input(Some("1"), "Coca 600", 2000);
        i.tag_ids = Some(vec![ids[0], ids[1], ids[0]]);
        let p = create(&mut conn, &i).unwrap();
        assert_eq!(names(&p), ["Coca-Cola", "Refrescos"]);
        // Sin mandar etiquetas (carga desde Excel) se quedan las que tenía.
        i.tag_ids = None;
        assert_eq!(update(&mut conn, p.id, &i).unwrap().tags.len(), 2);
        i.tag_ids = Some(vec![ids[0]]);
        assert_eq!(names(&update(&mut conn, p.id, &i).unwrap()), ["Refrescos"]);
        // Una etiqueta que ya no existe no guarda nada a medias.
        i.name = "Otro nombre".into();
        i.tag_ids = Some(vec![999]);
        assert!(update(&mut conn, p.id, &i).is_err());
        let same = get(&conn, p.id).unwrap().unwrap();
        assert_eq!((same.name.as_str(), names(&same)), ("Coca 600", vec!["Refrescos".to_string()]));
    }

    #[test]
    fn list_and_quick_products() {
        let mut conn = open_in_memory();
        super::super::demo::load(&mut conn).unwrap();
        let all = list(&conn, "", ListFilter::All, 1000).unwrap();
        // 32 de prueba + 4 servicios sembrados.
        assert_eq!(all.total, 36);
        assert_eq!(list(&conn, "", ListFilter::All, 10).unwrap().products.len(), 10);
        let found = list(&conn, "azucar", ListFilter::All, 10).unwrap();
        assert_eq!(found.total, 1);
        assert_eq!(found.products[0].category_name.as_deref(), Some("Abarrotes"));

        assert_eq!(all.low_count, 0);

        // Se están acabando: en su mínimo o abajo.
        conn.execute("UPDATE products SET min_stock_milli = stock_milli WHERE name = 'Azúcar 1 kg'", []).unwrap();
        conn.execute("UPDATE products SET min_stock_milli = stock_milli - 1000 WHERE name LIKE 'Arroz%'", []).unwrap();
        let low = list(&conn, "", ListFilter::Low, 1000).unwrap();
        assert_eq!(low.total, 1);
        assert_eq!(low.low_count, 1);
        assert_eq!(low.products[0].name, "Azúcar 1 kg");
        assert!(list(&conn, "refresco", ListFilter::Low, 10).unwrap().products.is_empty());

        // Los servicios sembrados ya son botones rápidos.
        let quick = quick_products(&conn).unwrap();
        assert_eq!(quick.len(), 4);
        assert!(quick.iter().all(|p| p.unit == "service"));
        assert_eq!(categories(&conn).unwrap().len(), 5);
    }
}
