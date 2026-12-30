//! Inventario: productos, búsqueda por código o por nombre y movimientos de stock.

pub mod catalog;
pub mod demo;
pub mod import;
pub mod stock;
pub mod tags;

use rusqlite::{Connection, OptionalExtension, Row};
use serde::Serialize;

use crate::error::AppResult;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: i64,
    pub barcode: Option<String>,
    pub name: String,
    pub price_cents: i64,
    pub unit: String,
    pub stock_milli: i64,
    pub track_stock: bool,
}

const PRODUCT_COLUMNS: &str = "id, barcode, name, price_cents, unit, stock_milli, track_stock";

fn product_from_row(r: &Row) -> rusqlite::Result<Product> {
    Ok(Product {
        id: r.get(0)?,
        barcode: r.get(1)?,
        name: r.get(2)?,
        price_cents: r.get(3)?,
        unit: r.get(4)?,
        stock_milli: r.get(5)?,
        track_stock: r.get(6)?,
    })
}

/// Busca un producto activo por su código de barras.
pub fn find_by_barcode(conn: &Connection, barcode: &str) -> AppResult<Option<Product>> {
    let barcode = barcode.trim();
    if barcode.is_empty() {
        return Ok(None);
    }
    let sql = format!("SELECT {PRODUCT_COLUMNS} FROM products WHERE barcode = ?1 AND active = 1");
    Ok(conn.query_row(&sql, [barcode], product_from_row).optional()?)
}

/// Busca un producto activo por su id (cuando se elige de la lista de búsqueda).
pub fn find_by_id(conn: &Connection, id: i64) -> AppResult<Option<Product>> {
    let sql = format!("SELECT {PRODUCT_COLUMNS} FROM products WHERE id = ?1 AND active = 1");
    Ok(conn.query_row(&sql, [id], product_from_row).optional()?)
}

/// Quita acentos y pasa a minúsculas para comparar ("Azúcar" = "azucar").
fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            other => other,
        })
        .collect()
}

/// ¿El producto coincide con lo que se escribió? Cada palabra (ya normalizada)
/// en el nombre, o una sola que sea parte del código. Sin palabras, sí.
fn matches_words(words: &[&str], name: &str, barcode: Option<&str>) -> bool {
    let name = normalize(name);
    words.iter().all(|w| name.contains(w)) || (words.len() == 1 && barcode.is_some_and(|b| b.contains(words[0])))
}

/// Busca productos activos por nombre o por parte del código.
///
/// Cada palabra escrita debe aparecer en el nombre, sin importar acentos,
/// mayúsculas ni el orden ("cola refresco" encuentra "Refresco de cola").
/// Primero van los que empiezan con lo escrito y luego por nombre.
/// Se filtra en Rust porque SQLite no ignora acentos; para el tamaño del
/// catálogo de una tienda (unos miles de productos) es inmediato.
pub fn search(conn: &Connection, query: &str, limit: usize) -> AppResult<Vec<Product>> {
    let query = normalize(query.trim());
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT {PRODUCT_COLUMNS} FROM products WHERE active = 1 ORDER BY name");
    let mut stmt = conn.prepare(&sql)?;
    let mut matches: Vec<(bool, Product)> = Vec::new();
    for product in stmt.query_map([], product_from_row)? {
        let product = product?;
        let name = normalize(&product.name);
        let by_name = words.iter().all(|w| name.contains(w));
        let by_code = words.len() == 1 && product.barcode.as_deref().is_some_and(|b| b.contains(words[0]));
        if by_name || by_code {
            matches.push((name.starts_with(words[0]), product));
        }
    }
    // Orden estable: los que empiezan con la primera palabra van primero.
    matches.sort_by_key(|(starts, _)| !*starts);
    Ok(matches.into_iter().take(limit).map(|(_, p)| p).collect())
}

/// Cuántos productos activos hay registrados.
pub fn count_active(conn: &Connection) -> AppResult<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM products WHERE active = 1", [], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn finds_product_by_barcode() {
        let conn = open_in_memory();
        conn.execute(
            "INSERT INTO products (barcode, name, price_cents) VALUES ('7500000000001', 'Producto de prueba', 1550)",
            [],
        )
        .unwrap();
        let p = find_by_barcode(&conn, " 7500000000001 ").unwrap().unwrap();
        assert_eq!(p.name, "Producto de prueba");
        assert_eq!(p.price_cents, 1550);
        assert!(find_by_barcode(&conn, "000").unwrap().is_none());
        assert!(find_by_barcode(&conn, "  ").unwrap().is_none());
        assert_eq!(find_by_id(&conn, p.id).unwrap().unwrap().name, "Producto de prueba");
    }

    #[test]
    fn search_ignores_accents_case_and_word_order() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();

        let names = |q: &str| -> Vec<String> { search(&conn, q, 10).unwrap().into_iter().map(|p| p.name).collect() };

        assert_eq!(names("AZUCAR"), vec!["Azúcar 1 kg"]);
        assert_eq!(names("cola refresco"), vec!["Refresco de cola 2 L", "Refresco de cola 600 ml"]);
        // Los que empiezan con lo escrito van primero.
        assert_eq!(names("agua")[0], "Agua natural 1.5 L");
        // Por código de barras.
        assert_eq!(names(demo::DEMO_PRODUCTS[0].barcode), vec![demo::DEMO_PRODUCTS[0].name]);
        assert!(names("   ").is_empty());
        assert!(names("producto que no existe").is_empty());
        assert_eq!(search(&conn, "a", 5).unwrap().len(), 5);
    }

    #[test]
    fn inactive_products_are_not_found() {
        let conn = open_in_memory();
        conn.execute(
            "INSERT INTO products (barcode, name, price_cents, active) VALUES ('123', 'Viejo', 100, 0)",
            [],
        )
        .unwrap();
        assert!(find_by_barcode(&conn, "123").unwrap().is_none());
        assert!(search(&conn, "viejo", 10).unwrap().is_empty());
    }
}
