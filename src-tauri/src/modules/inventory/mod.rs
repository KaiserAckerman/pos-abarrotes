//! Inventario: productos, búsqueda por código y movimientos de stock.

use rusqlite::{Connection, OptionalExtension};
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

/// Busca un producto activo por su código de barras.
pub fn find_by_barcode(conn: &Connection, barcode: &str) -> AppResult<Option<Product>> {
    let barcode = barcode.trim();
    if barcode.is_empty() {
        return Ok(None);
    }
    let product = conn
        .query_row(
            "SELECT id, barcode, name, price_cents, unit, stock_milli, track_stock
             FROM products WHERE barcode = ?1 AND active = 1",
            [barcode],
            |r| {
                Ok(Product {
                    id: r.get(0)?,
                    barcode: r.get(1)?,
                    name: r.get(2)?,
                    price_cents: r.get(3)?,
                    unit: r.get(4)?,
                    stock_milli: r.get(5)?,
                    track_stock: r.get(6)?,
                })
            },
        )
        .optional()?;
    Ok(product)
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
    }
}
