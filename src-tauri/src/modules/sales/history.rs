//! Ventas ya cobradas de la caja del día y su cancelación (etapa 1.4).
//!
//! Reglas (D27):
//! - Cancelar una venta cobrada no borra nada: la venta pasa a `cancelled`
//!   con fecha y motivo, sus partidas y su pago se quedan como estaban, y
//!   el inventario regresa con movimientos `sale_cancel` que deshacen
//!   exactamente los movimientos `sale` de esa venta.
//! - Todo en una sola transacción.
//! - Solo se cancelan ventas de la caja abierta (antes del corte), para que
//!   un corte ya hecho nunca cambie.
//! - El resumen de la caja solo cuenta las ventas `completed`, así que una
//!   venta cancelada deja de sumar en el total y en el efectivo.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::checkout;
use crate::error::{AppError, AppResult};
use crate::modules::inventory::stock;

const MAX_REASON_CHARS: usize = 120;

/// Un renglón de la lista "Ventas de hoy".
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaleSummary {
    pub id: i64,
    pub folio: String,
    /// `completed` | `cancelled`
    pub status: String,
    pub total_cents: i64,
    /// Suma de cantidades en milésimas (piezas y kilos juntos).
    pub item_count_milli: i64,
    /// ISO 8601 UTC.
    pub completed_at: Option<String>,
    /// `cash` | `card_mp` | `card_manual` (el primer pago de la venta).
    pub method: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaleItemView {
    pub name: String,
    pub unit: String,
    pub unit_price_cents: i64,
    pub qty_milli: i64,
    pub line_total_cents: i64,
}

/// Una venta cobrada con sus partidas y su pago.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaleDetail {
    pub id: i64,
    pub folio: String,
    pub status: String,
    pub total_cents: i64,
    pub completed_at: Option<String>,
    pub cancelled_at: Option<String>,
    pub cancel_reason: Option<String>,
    pub cash_received_cents: Option<i64>,
    pub change_cents: Option<i64>,
    /// `cash` | `card_mp` | `card_manual` (el primer pago de la venta).
    pub method: Option<String>,
    /// Tarjeta con la que se pagó en la terminal (marca, tipo y terminación)
    /// y número de operación de Mercado Pago, si se pagó así (D50).
    pub card: Option<CardInfo>,
    /// Si es de la caja abierta: solo esas se pueden cancelar.
    pub in_open_session: bool,
    pub items: Vec<SaleItemView>,
}

/// Datos del pago con la terminal.
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CardInfo {
    /// `visa`, `master`, `amex`… como lo manda Mercado Pago.
    pub brand: Option<String>,
    /// `credit_card` | `debit_card` | …
    pub kind: Option<String>,
    pub last_digits: Option<String>,
    /// Número de la operación en Mercado Pago (para buscarla en su app).
    pub payment_id: Option<String>,
    pub order_id: Option<String>,
}

fn user(msg: impl Into<String>) -> AppError {
    AppError::User(msg.into())
}

/// Ventas cobradas (y canceladas) de la caja abierta, de la más nueva a la más vieja.
pub fn today(conn: &Connection) -> AppResult<Vec<SaleSummary>> {
    let Some((session_id, _)) = checkout::open_session(conn)? else {
        return Ok(Vec::new());
    };
    let mut stmt = conn.prepare(
        "SELECT s.id, s.folio, s.status, s.total_cents,
                (SELECT COALESCE(SUM(qty_milli), 0) FROM sale_items WHERE sale_id = s.id),
                s.completed_at,
                (SELECT method FROM payments WHERE sale_id = s.id ORDER BY id LIMIT 1)
         FROM sales s
         WHERE s.cash_session_id = ?1 AND s.status IN ('completed', 'cancelled')
         ORDER BY s.id DESC",
    )?;
    let rows = stmt.query_map([session_id], |r| {
        Ok(SaleSummary {
            id: r.get(0)?,
            folio: r.get(1)?,
            status: r.get(2)?,
            total_cents: r.get(3)?,
            item_count_milli: r.get(4)?,
            completed_at: r.get(5)?,
            method: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Una venta con sus partidas.
pub fn detail(conn: &Connection, sale_id: i64) -> AppResult<SaleDetail> {
    let open_id = checkout::open_session(conn)?.map(|(id, _)| id);
    let head = conn
        .query_row(
            "SELECT s.id, s.folio, s.status, s.total_cents, s.completed_at, s.cancelled_at, s.cancel_reason,
                    s.cash_session_id,
                    (SELECT cash_received_cents FROM payments WHERE sale_id = s.id AND method = 'cash' LIMIT 1),
                    (SELECT change_cents FROM payments WHERE sale_id = s.id AND method = 'cash' LIMIT 1),
                    (SELECT method FROM payments WHERE sale_id = s.id ORDER BY id LIMIT 1)
             FROM sales s WHERE s.id = ?1 AND s.status IN ('completed', 'cancelled')",
            [sale_id],
            |r| {
                let session: i64 = r.get(7)?;
                Ok(SaleDetail {
                    id: r.get(0)?,
                    folio: r.get(1)?,
                    status: r.get(2)?,
                    total_cents: r.get(3)?,
                    completed_at: r.get(4)?,
                    cancelled_at: r.get(5)?,
                    cancel_reason: r.get(6)?,
                    cash_received_cents: r.get(8)?,
                    change_cents: r.get(9)?,
                    method: r.get(10)?,
                    card: None,
                    in_open_session: Some(session) == open_id,
                    items: Vec::new(),
                })
            },
        )
        .optional()?;
    let mut sale = head.ok_or_else(|| user("No se encontró esa venta."))?;
    sale.card = conn
        .query_row(
            "SELECT card_brand, card_type, card_last_digits, payment_id, mp_order_id
             FROM mp_orders WHERE sale_id = ?1 ORDER BY id DESC LIMIT 1",
            [sale_id],
            |r| {
                Ok(CardInfo {
                    brand: r.get(0)?,
                    kind: r.get(1)?,
                    last_digits: r.get(2)?,
                    payment_id: r.get(3)?,
                    order_id: r.get(4)?,
                })
            },
        )
        .optional()?;
    let mut stmt = conn.prepare(
        "SELECT i.name_snapshot, COALESCE(p.unit, 'piece'), i.unit_price_cents, i.qty_milli, i.line_total_cents
         FROM sale_items i LEFT JOIN products p ON p.id = i.product_id
         WHERE i.sale_id = ?1 ORDER BY i.id",
    )?;
    let items = stmt.query_map([sale_id], |r| {
        Ok(SaleItemView {
            name: r.get(0)?,
            unit: r.get(1)?,
            unit_price_cents: r.get(2)?,
            qty_milli: r.get(3)?,
            line_total_cents: r.get(4)?,
        })
    })?;
    sale.items = items.collect::<Result<_, _>>()?;
    Ok(sale)
}

/// Cancela una venta ya cobrada (confirmado en la interfaz): la marca como
/// cancelada y regresa su inventario, en una sola transacción.
pub fn cancel(conn: &mut Connection, sale_id: i64, reason: &str) -> AppResult<SaleDetail> {
    let reason = reason.split_whitespace().collect::<Vec<_>>().join(" ");
    if reason.is_empty() {
        return Err(user("Elige el motivo de la cancelación."));
    }
    if reason.chars().count() > MAX_REASON_CHARS {
        return Err(user("El motivo es muy largo."));
    }

    let tx = conn.transaction()?;
    let row: Option<(String, i64, String)> = tx
        .query_row("SELECT status, cash_session_id, folio FROM sales WHERE id = ?1", [sale_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    let Some((status, session_id, folio)) = row else {
        return Err(user("No se encontró esa venta."));
    };
    match status.as_str() {
        "completed" => {}
        "cancelled" => return Err(user(format!("La venta {folio} ya estaba cancelada."))),
        _ => return Err(user("Esa venta no se ha cobrado.")),
    }
    let open_id = checkout::open_session(&tx)?.map(|(id, _)| id);
    if Some(session_id) != open_id {
        return Err(user(format!(
            "La venta {folio} es de un corte de caja que ya se hizo. Ya no se puede cancelar."
        )));
    }

    tx.execute(
        "UPDATE sales SET status = 'cancelled', cancelled_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                cancel_reason = ?2
         WHERE id = ?1",
        params![sale_id, reason],
    )?;

    // Regresa exactamente lo que salió con la venta (los servicios no movieron nada).
    let moved: Vec<(i64, i64)> = {
        let mut stmt =
            tx.prepare("SELECT product_id, qty_milli FROM stock_movements WHERE ref_sale_id = ?1 AND reason = 'sale'")?;
        let rows = stmt.query_map([sale_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    for (product_id, qty_milli) in moved {
        stock::record(&tx, product_id, -qty_milli, "sale_cancel", Some(sale_id), Some(&reason))?;
    }
    tx.commit()?;

    tracing::info!(sale_id, %folio, %reason, "venta cobrada cancelada");
    detail(conn, sale_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::modules::inventory::{self, demo};
    use crate::modules::sales::CurrentSale;

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    /// Carga los productos de prueba y cobra una venta con 2 del primero y
    /// una copia (servicio, sin inventario).
    fn sold() -> (Connection, i64, i64) {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        conn.execute("UPDATE products SET price_cents = 200 WHERE name = 'Copia'", []).unwrap();
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let copy_id = count(&conn, "SELECT id FROM products WHERE name = 'Copia'");
        let copy = inventory::find_by_id(&conn, copy_id).unwrap().unwrap();
        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        sale.add_product(&a).unwrap();
        sale.add_product(&copy).unwrap();
        let r = checkout::complete_cash_sale(&mut conn, &sale, 100_000).unwrap();
        (conn, r.sale_id, a.id)
    }

    #[test]
    fn lists_today_sales_with_details() {
        let (conn, sale_id, _) = sold();
        let list = today(&conn).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].folio, "1");
        assert_eq!(list[0].item_count_milli, 3_000);
        let d = detail(&conn, sale_id).unwrap();
        assert_eq!(d.items.len(), 2);
        assert_eq!(d.items[1].name, "Copia");
        assert_eq!(d.cash_received_cents, Some(100_000));
        assert!(d.in_open_session);
        assert!(detail(&conn, 999).is_err());
    }

    #[test]
    fn cancel_returns_stock_and_keeps_every_record() {
        let (mut conn, sale_id, a) = sold();
        let stock_before = count(&conn, &format!("SELECT stock_milli FROM products WHERE id = {a}"));
        let total = count(&conn, "SELECT total_cents FROM sales");

        let d = cancel(&mut conn, sale_id, "  El cliente regresó   los productos ").unwrap();
        assert_eq!(d.status, "cancelled");
        assert_eq!(d.cancel_reason.as_deref(), Some("El cliente regresó los productos"));
        assert!(d.cancelled_at.is_some());

        // Inventario de regreso, con su movimiento.
        assert_eq!(count(&conn, &format!("SELECT stock_milli FROM products WHERE id = {a}")), stock_before + 2_000);
        assert_eq!(count(&conn, "SELECT SUM(qty_milli) FROM stock_movements WHERE reason = 'sale_cancel'"), 2_000);
        assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM stock_movements WHERE ref_sale_id = {sale_id}")), 2);
        // Nada se borró: la venta, sus partidas y su pago siguen ahí.
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sale_items"), 2);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM payments"), 1);
        assert_eq!(count(&conn, "SELECT total_cents FROM sales"), total);

        // La caja ya no la cuenta.
        let day = checkout::day_summary(&conn).unwrap();
        assert_eq!((day.sale_count, day.total_cents, day.cash_cents), (0, 0, 0));
        assert_eq!(day.cancelled_count, 1);
        // Sigue en la lista, marcada como cancelada.
        assert_eq!(today(&conn).unwrap()[0].status, "cancelled");
    }

    #[test]
    fn cannot_cancel_twice_without_reason_or_after_the_cash_count() {
        let (mut conn, sale_id, a) = sold();
        assert!(cancel(&mut conn, sale_id, "   ").unwrap_err().to_string().contains("motivo"));
        cancel(&mut conn, sale_id, "Me equivoqué al cobrar").unwrap();
        let stock = count(&conn, &format!("SELECT stock_milli FROM products WHERE id = {a}"));
        assert!(cancel(&mut conn, sale_id, "Otra vez").unwrap_err().to_string().contains("ya estaba cancelada"));
        assert_eq!(count(&conn, &format!("SELECT stock_milli FROM products WHERE id = {a}")), stock);
        assert!(cancel(&mut conn, 999, "x").is_err());

        // Una venta de un corte ya hecho no se toca.
        let (mut conn, sale_id, _) = sold();
        conn.execute("UPDATE cash_sessions SET closed_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", []).unwrap();
        assert!(cancel(&mut conn, sale_id, "Conteo").unwrap_err().to_string().contains("corte"));
        assert!(!detail(&conn, sale_id).unwrap().in_open_session);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sales WHERE status = 'completed'"), 1);
        assert!(today(&conn).unwrap().is_empty());
    }
}
