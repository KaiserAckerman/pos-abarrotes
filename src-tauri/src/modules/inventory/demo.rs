//! Catálogo de PRUEBA para probar la pantalla de venta sin lector ni datos reales.
//!
//! - Son productos genéricos con precios inventados, solo para probar.
//! - Los códigos usan el prefijo 200 de GS1, reservado para uso interno de
//!   las tiendas: ningún producto real del súper trae esos códigos, así que no
//!   chocan con el catálogo real cuando se cargue (etapa 1.6).
//! - No van en una migración: se cargan y se quitan desde Configuración.

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppResult;

pub struct DemoProduct {
    pub barcode: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub price_cents: i64,
}

#[rustfmt::skip]
pub const DEMO_PRODUCTS: &[DemoProduct] = &[
    DemoProduct { barcode: "2000000000015", name: "Refresco de cola 600 ml", category: "Bebidas", price_cents: 2200 },
    DemoProduct { barcode: "2000000000022", name: "Refresco de cola 2 L", category: "Bebidas", price_cents: 4500 },
    DemoProduct { barcode: "2000000000039", name: "Agua natural 600 ml", category: "Bebidas", price_cents: 1200 },
    DemoProduct { barcode: "2000000000046", name: "Agua natural 1.5 L", category: "Bebidas", price_cents: 1800 },
    DemoProduct { barcode: "2000000000053", name: "Jugo de naranja 1 L", category: "Bebidas", price_cents: 3200 },
    DemoProduct { barcode: "2000000000060", name: "Leche entera 1 L", category: "Bebidas", price_cents: 3000 },
    DemoProduct { barcode: "2000000000077", name: "Bebida de sabor 500 ml", category: "Bebidas", price_cents: 1800 },
    DemoProduct { barcode: "2000000000084", name: "Arroz 1 kg", category: "Abarrotes", price_cents: 3200 },
    DemoProduct { barcode: "2000000000091", name: "Frijol negro 1 kg", category: "Abarrotes", price_cents: 4000 },
    DemoProduct { barcode: "2000000000107", name: "Azúcar 1 kg", category: "Abarrotes", price_cents: 3500 },
    DemoProduct { barcode: "2000000000114", name: "Aceite vegetal 1 L", category: "Abarrotes", price_cents: 4800 },
    DemoProduct { barcode: "2000000000121", name: "Atún en agua 140 g", category: "Abarrotes", price_cents: 2400 },
    DemoProduct { barcode: "2000000000138", name: "Sopa de pasta 200 g", category: "Abarrotes", price_cents: 1000 },
    DemoProduct { barcode: "2000000000145", name: "Huevo 12 piezas", category: "Abarrotes", price_cents: 4500 },
    DemoProduct { barcode: "2000000000152", name: "Pan de caja grande", category: "Abarrotes", price_cents: 5500 },
    DemoProduct { barcode: "2000000000169", name: "Café soluble 100 g", category: "Abarrotes", price_cents: 7500 },
    DemoProduct { barcode: "2000000000176", name: "Sal de mesa 1 kg", category: "Abarrotes", price_cents: 1400 },
    DemoProduct { barcode: "2000000000183", name: "Papel higiénico 4 rollos", category: "Abarrotes", price_cents: 3800 },
    DemoProduct { barcode: "2000000000190", name: "Jabón de barra", category: "Abarrotes", price_cents: 2000 },
    DemoProduct { barcode: "2000000000206", name: "Galletas marías", category: "Abarrotes", price_cents: 1800 },
    DemoProduct { barcode: "2000000000213", name: "Paleta de caramelo", category: "Dulces", price_cents: 300 },
    DemoProduct { barcode: "2000000000220", name: "Chocolate en barra", category: "Dulces", price_cents: 1800 },
    DemoProduct { barcode: "2000000000237", name: "Papas fritas 45 g", category: "Dulces", price_cents: 2000 },
    DemoProduct { barcode: "2000000000244", name: "Cacahuates salados 100 g", category: "Dulces", price_cents: 1500 },
    DemoProduct { barcode: "2000000000251", name: "Gomitas 100 g", category: "Dulces", price_cents: 1600 },
    DemoProduct { barcode: "2000000000268", name: "Cuaderno profesional 100 hojas", category: "Papelería", price_cents: 4500 },
    DemoProduct { barcode: "2000000000275", name: "Lápiz del número 2", category: "Papelería", price_cents: 600 },
    DemoProduct { barcode: "2000000000282", name: "Pluma azul", category: "Papelería", price_cents: 800 },
    DemoProduct { barcode: "2000000000299", name: "Goma de borrar", category: "Papelería", price_cents: 500 },
    DemoProduct { barcode: "2000000000305", name: "Pegamento en barra", category: "Papelería", price_cents: 1800 },
    DemoProduct { barcode: "2000000000312", name: "Folder tamaño carta", category: "Papelería", price_cents: 400 },
    DemoProduct { barcode: "2000000000329", name: "Hojas blancas 100 piezas", category: "Papelería", price_cents: 3500 },
];

/// Carga los productos de prueba que falten. Devuelve cuántos se agregaron.
/// Si ya existe un producto con el mismo código, se respeta y no se toca.
pub fn load(conn: &mut Connection) -> AppResult<usize> {
    let tx = conn.transaction()?;
    let mut added = 0;
    {
        let mut stmt = tx.prepare(
            "INSERT OR IGNORE INTO products (barcode, name, category_id, price_cents, unit)
             VALUES (?1, ?2, (SELECT id FROM categories WHERE name = ?3), ?4, 'piece')",
        )?;
        for p in DEMO_PRODUCTS {
            added += stmt.execute(params![p.barcode, p.name, p.category, p.price_cents])?;
        }
    }
    tx.commit()?;
    Ok(added)
}

/// Quita los productos de prueba (mismo código y mismo nombre que la lista).
/// Si alguno ya se usó en una venta o en un movimiento de inventario, no se
/// borra: se desactiva y se le quita el código para liberar ese código.
pub fn remove(conn: &mut Connection) -> AppResult<usize> {
    let tx = conn.transaction()?;
    let mut removed = 0;
    {
        let mut used = tx.prepare(
            "SELECT EXISTS (SELECT 1 FROM sale_items WHERE product_id = ?1)
                 OR EXISTS (SELECT 1 FROM stock_movements WHERE product_id = ?1)",
        )?;
        for p in DEMO_PRODUCTS {
            let id: Option<i64> = tx
                .query_row(
                    "SELECT id FROM products WHERE barcode = ?1 AND name = ?2",
                    params![p.barcode, p.name],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(id) = id else { continue };
            let is_used: bool = used.query_row([id], |r| r.get(0))?;
            if is_used {
                tx.execute(
                    "UPDATE products SET active = 0, barcode = NULL WHERE id = ?1",
                    [id],
                )?;
            } else {
                tx.execute("DELETE FROM products WHERE id = ?1", [id])?;
            }
            removed += 1;
        }
    }
    tx.commit()?;
    Ok(removed)
}

/// Cuántos productos de prueba hay cargados ahora.
pub fn count(conn: &Connection) -> AppResult<i64> {
    let mut stmt = conn
        .prepare("SELECT COUNT(*) FROM products WHERE barcode = ?1 AND name = ?2 AND active = 1")?;
    let mut total = 0;
    for p in DEMO_PRODUCTS {
        total += stmt.query_row(params![p.barcode, p.name], |r| r.get::<_, i64>(0))?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    /// Dígito verificador EAN-13: así un lector real los acepta si se imprimen.
    fn ean13_ok(code: &str) -> bool {
        let digits: Vec<u32> = code.chars().filter_map(|c| c.to_digit(10)).collect();
        if digits.len() != 13 || code.len() != 13 {
            return false;
        }
        let sum: u32 = digits[..12]
            .iter()
            .enumerate()
            .map(|(i, d)| if i % 2 == 1 { d * 3 } else { *d })
            .sum();
        (10 - sum % 10) % 10 == digits[12]
    }

    #[test]
    fn demo_barcodes_are_valid_internal_ean13() {
        for p in DEMO_PRODUCTS {
            assert!(ean13_ok(p.barcode), "código inválido: {}", p.barcode);
            assert!(
                p.barcode.starts_with("200"),
                "debe usar el prefijo interno 200"
            );
            assert!(p.price_cents > 0);
        }
    }

    #[test]
    fn load_is_idempotent_and_remove_cleans_up() {
        let mut conn = open_in_memory();
        let before: i64 = conn
            .query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
            .unwrap();

        assert_eq!(load(&mut conn).unwrap(), DEMO_PRODUCTS.len());
        assert_eq!(load(&mut conn).unwrap(), 0);
        assert_eq!(count(&conn).unwrap(), DEMO_PRODUCTS.len() as i64);

        // Todos quedan con su categoría.
        let without_category: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM products WHERE category_id IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(without_category, 0);

        assert_eq!(remove(&mut conn).unwrap(), DEMO_PRODUCTS.len());
        assert_eq!(count(&conn).unwrap(), 0);
        let after: i64 = conn
            .query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
            .unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn remove_keeps_products_with_history() {
        let mut conn = open_in_memory();
        load(&mut conn).unwrap();
        let id: i64 = conn
            .query_row(
                "SELECT id FROM products WHERE barcode = ?1",
                [DEMO_PRODUCTS[0].barcode],
                |r| r.get(0),
            )
            .unwrap();
        conn.execute("INSERT INTO stock_movements (product_id, qty_milli, reason) VALUES (?1, 1000, 'initial')", [id])
            .unwrap();
        remove(&mut conn).unwrap();
        let (active, barcode): (bool, Option<String>) = conn
            .query_row(
                "SELECT active, barcode FROM products WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert!(!active);
        assert!(barcode.is_none());
    }

    #[test]
    fn load_does_not_touch_an_existing_product_with_the_same_code() {
        let mut conn = open_in_memory();
        conn.execute(
            "INSERT INTO products (barcode, name, price_cents) VALUES (?1, 'Producto propio', 999)",
            [DEMO_PRODUCTS[0].barcode],
        )
        .unwrap();
        assert_eq!(load(&mut conn).unwrap(), DEMO_PRODUCTS.len() - 1);
        remove(&mut conn).unwrap();
        let name: String = conn
            .query_row(
                "SELECT name FROM products WHERE barcode = ?1",
                [DEMO_PRODUCTS[0].barcode],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(name, "Producto propio");
    }
}
