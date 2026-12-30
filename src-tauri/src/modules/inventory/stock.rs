//! Movimientos de inventario (etapa 1.4): entradas de mercancía, correcciones
//! de existencia con motivo e historial de un producto.
//!
//! Reglas (D27):
//! - `products.stock_milli` siempre es la suma de `stock_movements`. Cada
//!   cambio de existencia escribe su movimiento y actualiza la existencia en
//!   la misma transacción.
//! - Los movimientos nunca se borran ni se editan. Un error se corrige con
//!   otro movimiento.
//! - "Llegó mercancía" suma piezas (movimiento `purchase`).
//! - "Corregir existencia" captura cuántos hay de verdad; Rust calcula la
//!   diferencia y la guarda como `adjustment` con el motivo en `note`.

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use super::catalog::{self, ProductDetail};
use crate::error::{AppError, AppResult};

/// Lo más que puede llegar o haber de un producto: 99,999 piezas o kilos.
pub const MAX_STOCK_MILLI: i64 = 99_999_000;
const MAX_NOTE_CHARS: usize = 120;
/// Cuántos movimientos muestra el historial de un producto.
pub const HISTORY_LIMIT: usize = 30;

/// Un renglón del historial de movimientos de un producto.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Movement {
    pub id: i64,
    /// ISO 8601 UTC.
    pub created_at: String,
    pub qty_milli: i64,
    /// `sale` | `sale_cancel` | `purchase` | `adjustment` | `initial`
    pub reason: String,
    pub note: Option<String>,
    /// Folio de la venta, para `sale` y `sale_cancel`.
    pub folio: Option<String>,
}

fn user(msg: impl Into<String>) -> AppError {
    AppError::User(msg.into())
}

/// Producto activo que lleva inventario, con su unidad y existencia.
fn tracked_product(tx: &Transaction, id: i64) -> AppResult<(String, i64)> {
    let row: Option<(bool, bool, String, i64)> = tx
        .query_row(
            "SELECT active, track_stock, unit, stock_milli FROM products WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    match row {
        Some((true, true, unit, stock)) => Ok((unit, stock)),
        Some((true, false, _, _)) => Err(user("Los servicios no llevan existencia.")),
        _ => Err(user("Ese producto ya no está en el catálogo.")),
    }
}

/// Las piezas van enteras; los kilos pueden llevar gramos.
fn check_qty(unit: &str, qty_milli: i64) -> AppResult<()> {
    if unit != "kg" && qty_milli % 1000 != 0 {
        return Err(user("Las piezas van enteras, sin decimales."));
    }
    Ok(())
}

fn clean_note(note: &str) -> Option<String> {
    let note = note.split_whitespace().collect::<Vec<_>>().join(" ");
    (!note.is_empty()).then_some(note)
}

/// Escribe el movimiento y actualiza la existencia (dentro de la transacción del llamador).
pub(crate) fn record(
    tx: &Transaction,
    product_id: i64,
    qty_milli: i64,
    reason: &str,
    ref_sale_id: Option<i64>,
    note: Option<&str>,
) -> AppResult<()> {
    tx.execute(
        "INSERT INTO stock_movements (product_id, qty_milli, reason, ref_sale_id, note) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![product_id, qty_milli, reason, ref_sale_id, note],
    )?;
    tx.execute(
        "UPDATE products SET stock_milli = stock_milli + ?2,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?1",
        params![product_id, qty_milli],
    )?;
    Ok(())
}

/// Condición SQL (sobre `products p`): a este producto ya le pusieron
/// existencia alguna vez. Las ventas solas no cuentan: en un catálogo recién
/// cargado todo está en 0 y el aviso "Revisar inventario" saldría en todo (D54).
pub(super) const COUNTED_SQL: &str = "EXISTS (SELECT 1 FROM stock_movements m
     WHERE m.product_id = p.id AND m.reason IN ('initial', 'purchase', 'adjustment'))";

/// ¿Vender `qty_milli` deja la existencia abajo de cero? Es solo para el aviso
/// "Revisar inventario" de Vender: la venta nunca se detiene (D54).
pub fn runs_short(conn: &Connection, product_id: i64, qty_milli: i64) -> AppResult<bool> {
    let sql = format!(
        "SELECT p.active = 1 AND p.track_stock = 1 AND p.stock_milli < ?2 AND {COUNTED_SQL}
         FROM products p WHERE p.id = ?1"
    );
    Ok(conn.query_row(&sql, params![product_id, qty_milli], |r| r.get(0)).optional()?.unwrap_or(false))
}

/// "Llegó mercancía": suma lo que llegó a la existencia.
pub fn receive(conn: &mut Connection, product_id: i64, qty_milli: i64) -> AppResult<ProductDetail> {
    let tx = conn.transaction()?;
    let (unit, stock) = tracked_product(&tx, product_id)?;
    if qty_milli <= 0 {
        return Err(user("Escribe cuántos llegaron."));
    }
    if qty_milli > MAX_STOCK_MILLI || stock.saturating_add(qty_milli) > MAX_STOCK_MILLI {
        return Err(user("Esa cantidad es demasiado grande. Revísala."));
    }
    check_qty(&unit, qty_milli)?;
    record(&tx, product_id, qty_milli, "purchase", None, None)?;
    tx.commit()?;
    tracing::info!(product_id, qty_milli, "llegó mercancía");
    catalog::get(conn, product_id)?.ok_or_else(|| user("Ese producto ya no está en el catálogo."))
}

/// "Corregir existencia": deja la existencia en lo que se contó y guarda la
/// diferencia con su motivo.
pub fn correct(conn: &mut Connection, product_id: i64, counted_milli: i64, reason: &str) -> AppResult<ProductDetail> {
    let tx = conn.transaction()?;
    let (unit, stock) = tracked_product(&tx, product_id)?;
    if !(0..=MAX_STOCK_MILLI).contains(&counted_milli) {
        return Err(user("Revisa la cantidad: debe ser de 0 a 99,999."));
    }
    check_qty(&unit, counted_milli)?;
    let Some(note) = clean_note(reason) else {
        return Err(user("Elige el motivo de la corrección."));
    };
    if note.chars().count() > MAX_NOTE_CHARS {
        return Err(user("El motivo es muy largo."));
    }
    let delta = counted_milli - stock;
    if delta == 0 {
        return Err(user("La existencia ya es esa. No hay nada que corregir."));
    }
    record(&tx, product_id, delta, "adjustment", None, Some(&note))?;
    tx.commit()?;
    tracing::info!(product_id, delta, %note, "existencia corregida");
    catalog::get(conn, product_id)?.ok_or_else(|| user("Ese producto ya no está en el catálogo."))
}

/// Últimos movimientos de un producto, del más nuevo al más viejo.
pub fn history(conn: &Connection, product_id: i64, limit: usize) -> AppResult<Vec<Movement>> {
    let mut stmt = conn.prepare(
        "SELECT m.id, m.created_at, m.qty_milli, m.reason, m.note, s.folio
         FROM stock_movements m LEFT JOIN sales s ON s.id = m.ref_sale_id
         WHERE m.product_id = ?1
         ORDER BY m.id DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![product_id, limit as i64], |r| {
        Ok(Movement {
            id: r.get(0)?,
            created_at: r.get(1)?,
            qty_milli: r.get(2)?,
            reason: r.get(3)?,
            note: r.get(4)?,
            folio: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::modules::inventory::catalog::{create, ProductInput};

    fn product(conn: &mut Connection, unit: &str, initial: i64) -> i64 {
        create(
            conn,
            &ProductInput {
                barcode: None,
                name: format!("Producto {unit}"),
                category_id: None,
                price_cents: 1000,
                cost_cents: None,
                unit: unit.into(),
                min_stock_milli: None,
                quick_button: false,
                initial_stock_milli: Some(initial),
                tag_ids: None,
            },
        )
        .unwrap()
        .id
    }

    /// La existencia guardada siempre es la suma de los movimientos.
    fn assert_consistent(conn: &Connection, id: i64) {
        let (stock, sum): (i64, i64) = conn
            .query_row(
                "SELECT p.stock_milli, (SELECT COALESCE(SUM(qty_milli), 0) FROM stock_movements WHERE product_id = p.id)
                 FROM products p WHERE p.id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(stock, sum);
    }

    fn user_err<T: std::fmt::Debug>(r: AppResult<T>) -> String {
        match r {
            Err(AppError::User(m)) => m,
            other => panic!("esperaba error de usuario, llegó {other:?}"),
        }
    }

    #[test]
    fn receive_adds_stock_with_a_purchase_movement() {
        let mut conn = open_in_memory();
        let id = product(&mut conn, "piece", 5_000);
        let p = receive(&mut conn, id, 12_000).unwrap();
        assert_eq!(p.stock_milli, 17_000);
        assert_consistent(&conn, id);
        let h = history(&conn, id, 10).unwrap();
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].reason.as_str(), h[0].qty_milli), ("purchase", 12_000));
        assert_eq!(h[1].reason, "initial");
    }

    #[test]
    fn correct_saves_the_difference_and_the_reason() {
        let mut conn = open_in_memory();
        let id = product(&mut conn, "piece", 10_000);
        let p = correct(&mut conn, id, 7_000, "  Se rompió   o se perdió ").unwrap();
        assert_eq!(p.stock_milli, 7_000);
        let h = history(&conn, id, 10).unwrap();
        assert_eq!(h[0].qty_milli, -3_000);
        assert_eq!(h[0].reason, "adjustment");
        assert_eq!(h[0].note.as_deref(), Some("Se rompió o se perdió"));
        // También sube, y arregla existencias negativas.
        conn.execute("UPDATE products SET stock_milli = stock_milli - 9000 WHERE id = ?1", [id]).unwrap();
        conn.execute("INSERT INTO stock_movements (product_id, qty_milli, reason) VALUES (?1, -9000, 'sale')", [id])
            .unwrap();
        assert_eq!(correct(&mut conn, id, 4_000, "Conteo").unwrap().stock_milli, 4_000);
        assert_consistent(&conn, id);
    }

    #[test]
    fn rejects_bad_changes_without_touching_stock() {
        let mut conn = open_in_memory();
        let id = product(&mut conn, "piece", 3_000);
        assert!(user_err(receive(&mut conn, id, 0)).contains("cuántos"));
        assert!(user_err(receive(&mut conn, id, 1_500)).contains("enteras"));
        assert!(user_err(receive(&mut conn, id, MAX_STOCK_MILLI)).contains("grande"));
        assert!(user_err(correct(&mut conn, id, 2_000, "   ")).contains("motivo"));
        assert!(user_err(correct(&mut conn, id, 3_000, "Conteo")).contains("nada"));
        assert!(user_err(correct(&mut conn, id, -1_000, "Conteo")).contains("cantidad"));

        let service: i64 = conn.query_row("SELECT id FROM products WHERE name = 'Copia'", [], |r| r.get(0)).unwrap();
        assert!(user_err(receive(&mut conn, service, 1_000)).contains("servicios"));

        catalog::deactivate(&conn, id).unwrap();
        assert!(user_err(receive(&mut conn, id, 1_000)).contains("catálogo"));

        let h = history(&conn, id, 10).unwrap();
        assert_eq!(h.len(), 1);
        assert_consistent(&conn, id);
    }

    #[test]
    fn runs_short_only_for_products_that_were_counted() {
        let mut conn = open_in_memory();
        // Recién cargado en 0: no avisa aunque se venda.
        let new = product(&mut conn, "piece", 0);
        assert!(!runs_short(&conn, new, 1_000).unwrap());
        let tx = conn.transaction().unwrap();
        record(&tx, new, -2_000, "sale", None, None).unwrap();
        tx.commit().unwrap();
        assert!(!runs_short(&conn, new, 1_000).unwrap());
        // En cuanto se cuenta, ya avisa cuando no alcanza.
        correct(&mut conn, new, 2_000, "Conteo").unwrap();
        assert!(!runs_short(&conn, new, 2_000).unwrap());
        assert!(runs_short(&conn, new, 3_000).unwrap());

        let service: i64 = conn.query_row("SELECT id FROM products WHERE name = 'Copia'", [], |r| r.get(0)).unwrap();
        assert!(!runs_short(&conn, service, 1_000).unwrap());
        catalog::deactivate(&conn, new).unwrap();
        assert!(!runs_short(&conn, new, 3_000).unwrap());
        assert!(!runs_short(&conn, 99_999, 1_000).unwrap());
    }

    #[test]
    fn kilos_accept_grams() {
        let mut conn = open_in_memory();
        let id = product(&mut conn, "kg", 0);
        assert_eq!(receive(&mut conn, id, 2_500).unwrap().stock_milli, 2_500);
        assert_eq!(correct(&mut conn, id, 1_250, "Conteo").unwrap().stock_milli, 1_250);
        assert_consistent(&conn, id);
    }
}
