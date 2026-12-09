//! Copia de la venta en curso en la base (D24).
//!
//! Cada vez que cambia el ticket, se reescribe completo en
//! `draft_sale_lines` dentro de una transacción. Al abrir el programa se lee
//! de ahí: si se fue la luz con tres productos escaneados, aparecen los tres.
//! Un ticket tiene pocos renglones, así que reescribirlo todo es inmediato y
//! evita que la copia quede a medias.

use rusqlite::{params, Connection};

use super::{line_total, CurrentSale, SaleLine};
use crate::error::AppResult;

/// Reemplaza la copia guardada por los renglones de `sale`.
/// Debe llamarse dentro de una transacción (o con la conexión en autocommit
/// si se usa `save`).
pub fn write(conn: &Connection, sale: &CurrentSale) -> AppResult<()> {
    conn.execute("DELETE FROM draft_sale_lines", [])?;
    let mut stmt = conn.prepare(
        "INSERT INTO draft_sale_lines (line_id, position, product_id, name, unit, unit_price_cents, qty_milli)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (position, l) in sale.lines().iter().enumerate() {
        stmt.execute(params![
            l.line_id as i64,
            position as i64,
            l.product_id,
            l.name,
            l.unit,
            l.unit_price_cents,
            l.qty_milli
        ])?;
    }
    Ok(())
}

/// Guarda la venta en curso en su propia transacción.
pub fn save(conn: &mut Connection, sale: &CurrentSale) -> AppResult<()> {
    let tx = conn.transaction()?;
    write(&tx, sale)?;
    tx.commit()?;
    Ok(())
}

/// Lee la venta que quedó a medias (vacía si no había).
pub fn load(conn: &Connection) -> AppResult<CurrentSale> {
    let mut stmt = conn.prepare(
        "SELECT line_id, product_id, name, unit, unit_price_cents, qty_milli
         FROM draft_sale_lines ORDER BY position",
    )?;
    let lines = stmt
        .query_map([], |r| {
            let unit_price_cents: i64 = r.get(4)?;
            let qty_milli: i64 = r.get(5)?;
            Ok(SaleLine {
                line_id: r.get::<_, i64>(0)? as u64,
                product_id: r.get(1)?,
                name: r.get(2)?,
                unit: r.get(3)?,
                unit_price_cents,
                qty_milli,
                line_total_cents: line_total(unit_price_cents, qty_milli),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CurrentSale::restore(lines))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::modules::inventory::{self, demo};

    #[test]
    fn saved_sale_comes_back_after_reopening() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let b = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[1].barcode).unwrap().unwrap();

        let mut sale = CurrentSale::default();
        sale.add_product(&b).unwrap();
        sale.add_product(&a).unwrap();
        let id = sale.add_product(&b).unwrap().lines[0].line_id;
        sale.change_qty(id, 2).unwrap();
        save(&mut conn, &sale).unwrap();

        // "Se fue la luz": se vuelve a leer de la base.
        let restored = load(&conn).unwrap().view();
        assert!(restored.recovered);
        assert_eq!(restored.lines, sale.view().lines);
        assert_eq!(restored.total_cents, sale.view().total_cents);

        // Al vaciar la venta, ya no hay nada que recuperar.
        sale.clear();
        save(&mut conn, &sale).unwrap();
        assert!(load(&conn).unwrap().is_empty());
    }
}
