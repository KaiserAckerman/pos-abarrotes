//! Caja del día y cobro en efectivo.
//!
//! **Caja del día (D25).** El corte se hace una vez al día, antes de cerrar
//! la tienda. Cada venta pertenece a la caja abierta (`cash_sessions` con
//! `closed_at` vacío). Si no hay ninguna abierta, la primera venta la abre
//! sola. Solo puede haber una abierta a la vez. El corte (etapa 1.5) la
//! cerrará y la siguiente venta abrirá la del día siguiente. Si un día no se
//! hace el corte, las ventas siguen en la misma caja hasta que se haga.
//!
//! **Cobro.** Terminar una venta es una sola transacción: venta, partidas,
//! movimientos de inventario, pago y vaciar la copia del ticket en curso.
//! Si algo falla, no se guarda nada y el ticket sigue como estaba.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::{draft, CurrentSale};
use crate::error::{AppError, AppResult};

/// Tope del efectivo recibido ($100,000.00), para que un dedazo no se guarde.
pub const MAX_CASH_RECEIVED_CENTS: i64 = 10_000_000;

/// Lo que se muestra al terminar la venta.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub sale_id: i64,
    pub folio: String,
    pub total_cents: i64,
    /// `cash` | `card_mp` | `card_manual`
    pub method: String,
    /// En tarjeta, lo mismo que el total.
    pub cash_received_cents: i64,
    /// En tarjeta, 0.
    pub change_cents: i64,
}

/// Cómo se pagó la venta.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Payment {
    Cash { received_cents: i64 },
    /// Con la terminal conectada al programa (D50): el renglón de `mp_orders`
    /// aprobado. Se liga a la venta en la misma transacción.
    CardMp { mp_order_row: i64 },
    /// Cobrada directo en la terminal, sin el programa (sin internet, D50).
    CardManual,
}

/// Resumen de la caja abierta (Configuración; el corte usa `closing`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DaySummary {
    /// Cuándo se abrió la caja (ISO 8601 UTC); `None` si aún no hay ventas.
    pub opened_at: Option<String>,
    pub sale_count: i64,
    pub total_cents: i64,
    /// Efectivo cobrado (ya descontado el cambio).
    pub cash_cents: i64,
    /// Cobrado con tarjeta (terminal y "Tarjeta (manual)", D50).
    pub card_cents: i64,
    /// Ventas cobradas que luego se cancelaron (no suman en el total).
    pub cancelled_count: i64,
}

/// La caja abierta, si hay.
pub fn open_session(conn: &Connection) -> AppResult<Option<(i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT id, opened_at FROM cash_sessions WHERE closed_at IS NULL ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// La caja abierta; si no hay, la abre con el fondo de cada día (D28, en $0
/// mientras no se configure otro).
pub fn ensure_open_session(conn: &Connection) -> AppResult<i64> {
    if let Some((id, _)) = open_session(conn)? {
        return Ok(id);
    }
    let float = crate::modules::settings::default_float_cents(conn)?;
    conn.execute("INSERT INTO cash_sessions (opening_cash_cents) VALUES (?1)", [float])?;
    let id = conn.last_insert_rowid();
    tracing::info!(id, "caja del día abierta");
    Ok(id)
}

/// Revisa que la venta tenga algo que cobrar.
pub fn validate_chargeable(sale: &CurrentSale) -> AppResult<()> {
    if sale.is_empty() {
        return Err(AppError::User("La venta está vacía. Escanea un producto primero.".into()));
    }
    let total = sale.total_cents();
    if total <= 0 {
        return Err(AppError::User(
            "El total es $0.00. Revisa los precios de los productos antes de cobrar.".into(),
        ));
    }
    Ok(())
}

/// Revisa que se pueda cobrar en efectivo y calcula el cambio.
pub fn validate_cash(sale: &CurrentSale, cash_received_cents: i64) -> AppResult<i64> {
    validate_chargeable(sale)?;
    let total = sale.total_cents();
    if cash_received_cents > MAX_CASH_RECEIVED_CENTS {
        return Err(AppError::User("Esa cantidad es demasiado grande. Revisa lo que te dieron.".into()));
    }
    if cash_received_cents < total {
        return Err(AppError::User(format!(
            "Falta dinero: faltan {}.",
            format_cents(total - cash_received_cents)
        )));
    }
    Ok(cash_received_cents - total)
}

/// Guarda la venta cobrada en efectivo, en una sola transacción.
/// El llamador vacía la venta en memoria solo si esto sale bien.
pub fn complete_cash_sale(conn: &mut Connection, sale: &CurrentSale, cash_received_cents: i64) -> AppResult<Receipt> {
    complete_sale(conn, sale, Payment::Cash { received_cents: cash_received_cents })
}

/// Guarda la venta cobrada (efectivo o tarjeta), en una sola transacción:
/// venta, partidas, inventario, pago, la orden de Mercado Pago ligada (si
/// hay) y vaciar la copia del ticket. El llamador vacía la venta en memoria
/// solo si esto sale bien.
pub fn complete_sale(conn: &mut Connection, sale: &CurrentSale, payment: Payment) -> AppResult<Receipt> {
    let (method, received, change_cents) = match payment {
        Payment::Cash { received_cents } => ("cash", received_cents, validate_cash(sale, received_cents)?),
        Payment::CardMp { .. } => {
            validate_chargeable(sale)?;
            ("card_mp", sale.total_cents(), 0)
        }
        Payment::CardManual => {
            validate_chargeable(sale)?;
            ("card_manual", sale.total_cents(), 0)
        }
    };
    let total_cents = sale.total_cents();

    let tx = conn.transaction()?;
    let session_id = ensure_open_session(&tx)?;
    let folio: i64 = tx.query_row(
        "SELECT COALESCE(MAX(CAST(folio AS INTEGER)), 0) + 1 FROM sales",
        [],
        |r| r.get(0),
    )?;
    let folio = folio.to_string();

    tx.execute(
        "INSERT INTO sales (folio, cash_session_id, status, subtotal_cents, total_cents, completed_at)
         VALUES (?1, ?2, 'completed', ?3, ?3, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
        params![folio, session_id, total_cents],
    )?;
    let sale_id = tx.last_insert_rowid();

    {
        let mut item = tx.prepare(
            "INSERT INTO sale_items (sale_id, product_id, name_snapshot, unit_price_cents, qty_milli, line_total_cents)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        let mut tracks = tx.prepare("SELECT track_stock FROM products WHERE id = ?1")?;
        let mut movement = tx.prepare(
            "INSERT INTO stock_movements (product_id, qty_milli, reason, ref_sale_id) VALUES (?1, ?2, 'sale', ?3)",
        )?;
        let mut stock = tx.prepare(
            "UPDATE products SET stock_milli = stock_milli - ?2,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE id = ?1",
        )?;
        for l in sale.lines() {
            item.execute(params![
                sale_id,
                l.product_id,
                l.name,
                l.unit_price_cents,
                l.qty_milli,
                l.line_total_cents
            ])?;
            // Los servicios (impresiones, copias) no llevan inventario.
            // La existencia puede quedar negativa mientras no se cargue el
            // inventario real (1.4 y 1.6): se registra igual.
            let track_stock: bool = tracks.query_row([l.product_id], |r| r.get(0))?;
            if track_stock {
                movement.execute(params![l.product_id, -l.qty_milli, sale_id])?;
                stock.execute(params![l.product_id, l.qty_milli])?;
            }
        }
    }

    match payment {
        Payment::Cash { .. } => {
            tx.execute(
                "INSERT INTO payments (sale_id, method, amount_cents, cash_received_cents, change_cents)
                 VALUES (?1, 'cash', ?2, ?3, ?4)",
                params![sale_id, total_cents, received, change_cents],
            )?;
        }
        Payment::CardMp { mp_order_row } => {
            // La orden tiene que ser por el mismo monto: mientras se espera
            // el pago la venta no se puede cambiar (ver `mercadopago`).
            let amount: Option<i64> = tx
                .query_row(
                    "SELECT amount_cents FROM mp_orders
                     WHERE id = ?1 AND sale_id IS NULL AND finished = 0 AND status = 'processed'",
                    [mp_order_row],
                    |r| r.get(0),
                )
                .optional()?;
            if amount != Some(total_cents) {
                return Err(AppError::User(
                    "El cobro de la terminal no coincide con el total de la venta. Llama a soporte.".into(),
                ));
            }
            tx.execute(
                "INSERT INTO payments (sale_id, method, amount_cents, mp_order_id) VALUES (?1, 'card_mp', ?2, ?3)",
                params![sale_id, total_cents, mp_order_row],
            )?;
            tx.execute(
                "UPDATE mp_orders SET sale_id = ?1, finished = 1, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?2",
                params![sale_id, mp_order_row],
            )?;
        }
        Payment::CardManual => {
            tx.execute(
                "INSERT INTO payments (sale_id, method, amount_cents) VALUES (?1, 'card_manual', ?2)",
                params![sale_id, total_cents],
            )?;
        }
    }

    // En la misma transacción se vacía la copia del ticket: tras un apagón
    // nunca puede quedar la venta guardada y además el ticket por cobrar.
    draft::write(&tx, &CurrentSale::default())?;
    tx.commit()?;

    tracing::info!(sale_id, %folio, total_cents, method, "venta terminada");
    Ok(Receipt { sale_id, folio, total_cents, method: method.into(), cash_received_cents: received, change_cents })
}

/// Ventas y efectivo de la caja abierta.
pub fn day_summary(conn: &Connection) -> AppResult<DaySummary> {
    let Some((session_id, opened_at)) = open_session(conn)? else {
        return Ok(DaySummary { opened_at: None, sale_count: 0, total_cents: 0, cash_cents: 0, card_cents: 0, cancelled_count: 0 });
    };
    let (sale_count, total_cents): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(total_cents), 0) FROM sales
         WHERE cash_session_id = ?1 AND status = 'completed'",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let (cash_cents, card_cents): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN p.method = 'cash' THEN p.amount_cents END), 0),
                COALESCE(SUM(CASE WHEN p.method IN ('card_mp', 'card_manual') THEN p.amount_cents END), 0)
         FROM payments p
         JOIN sales s ON s.id = p.sale_id
         WHERE s.cash_session_id = ?1 AND s.status = 'completed'",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let cancelled_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sales WHERE cash_session_id = ?1 AND status = 'cancelled'",
        [session_id],
        |r| r.get(0),
    )?;
    Ok(DaySummary { opened_at: Some(opened_at), sale_count, total_cents, cash_cents, card_cents, cancelled_count })
}

/// 1550 → "$15.50" (solo para mensajes de error).
pub fn format_cents(cents: i64) -> String {
    let pesos = cents / 100;
    let mut digits = pesos.to_string();
    let mut grouped = String::new();
    while digits.len() > 3 {
        let tail = digits.split_off(digits.len() - 3);
        grouped = format!(",{tail}{grouped}");
    }
    format!("${digits}{grouped}.{:02}", cents % 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::modules::inventory::{self, demo, Product};

    fn setup() -> (Connection, Product, Product) {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let b = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[1].barcode).unwrap().unwrap();
        (conn, a, b)
    }

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn cash_sale_saves_everything_in_one_go() {
        let (mut conn, a, b) = setup();
        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        sale.add_product(&b).unwrap();
        sale.add_product(&a).unwrap();
        draft::save(&mut conn, &sale).unwrap();
        let total = 2 * a.price_cents + b.price_cents;

        let r = complete_cash_sale(&mut conn, &sale, total + 1500).unwrap();
        assert_eq!(r.folio, "1");
        assert_eq!(r.total_cents, total);
        assert_eq!(r.change_cents, 1500);

        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sales WHERE status = 'completed'"), 1);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sale_items"), 2);
        assert_eq!(count(&conn, "SELECT SUM(line_total_cents) FROM sale_items"), total);
        assert_eq!(
            count(&conn, "SELECT cash_received_cents - change_cents FROM payments WHERE method = 'cash'"),
            total
        );
        // Inventario: 2 de A y 1 de B salieron.
        let stock = |id: i64| count(&conn, &format!("SELECT stock_milli FROM products WHERE id = {id}"));
        assert_eq!(stock(a.id), a.stock_milli - 2000);
        assert_eq!(stock(b.id), b.stock_milli - 1000);
        assert_eq!(count(&conn, "SELECT SUM(qty_milli) FROM stock_movements WHERE reason = 'sale'"), -3000);
        // Ya no queda ticket por recuperar.
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM draft_sale_lines"), 0);
    }

    #[test]
    fn sales_share_the_open_cash_session_and_folios_go_up() {
        let (mut conn, a, _) = setup();
        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        complete_cash_sale(&mut conn, &sale, a.price_cents).unwrap();
        let r = complete_cash_sale(&mut conn, &sale, a.price_cents).unwrap();
        assert_eq!(r.folio, "2");
        assert_eq!(r.change_cents, 0);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM cash_sessions"), 1);
        assert_eq!(count(&conn, "SELECT COUNT(DISTINCT cash_session_id) FROM sales"), 1);

        let s = day_summary(&conn).unwrap();
        assert_eq!(s.sale_count, 2);
        assert_eq!(s.total_cents, 2 * a.price_cents);
        assert_eq!(s.cash_cents, 2 * a.price_cents);
        assert!(s.opened_at.is_some());

        // Cuando el corte (1.5) cierre la caja, la siguiente venta abre otra.
        conn.execute("UPDATE cash_sessions SET closed_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [])
            .unwrap();
        assert_eq!(day_summary(&conn).unwrap().sale_count, 0);
        complete_cash_sale(&mut conn, &sale, a.price_cents).unwrap();
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM cash_sessions"), 2);
        assert_eq!(day_summary(&conn).unwrap().sale_count, 1);
    }

    #[test]
    fn only_one_cash_session_can_be_open() {
        let conn = open_in_memory();
        conn.execute("INSERT INTO cash_sessions DEFAULT VALUES", []).unwrap();
        assert!(conn.execute("INSERT INTO cash_sessions DEFAULT VALUES", []).is_err());
    }

    #[test]
    fn services_do_not_move_inventory() {
        let (mut conn, a, _) = setup();
        conn.execute("UPDATE products SET price_cents = 200 WHERE name = 'Copia'", []).unwrap();
        let copy_id: i64 = count(&conn, "SELECT id FROM products WHERE name = 'Copia'");
        let copy = inventory::find_by_id(&conn, copy_id).unwrap().unwrap();
        let mut sale = CurrentSale::default();
        sale.add_product(&copy).unwrap();
        sale.add_product(&a).unwrap();
        complete_cash_sale(&mut conn, &sale, 100_000).unwrap();
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM stock_movements"), 1);
        assert_eq!(count(&conn, &format!("SELECT stock_milli FROM products WHERE id = {copy_id}")), 0);
    }

    #[test]
    fn rejects_bad_payments_without_saving_anything() {
        let (mut conn, a, _) = setup();
        let mut sale = CurrentSale::default();
        assert!(complete_cash_sale(&mut conn, &sale, 1000).is_err());

        sale.add_product(&a).unwrap();
        draft::save(&mut conn, &sale).unwrap();
        let err = complete_cash_sale(&mut conn, &sale, a.price_cents - 50).unwrap_err();
        assert_eq!(err.to_string(), "Falta dinero: faltan $0.50.");
        assert!(complete_cash_sale(&mut conn, &sale, MAX_CASH_RECEIVED_CENTS + 1).is_err());

        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sales"), 0);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM cash_sessions"), 0);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM draft_sale_lines"), 1);
    }

    #[test]
    fn zero_total_cannot_be_charged() {
        let (mut conn, _, _) = setup();
        // Los servicios sembrados tienen precio 0 hasta que el dueño los defina.
        let id: i64 = count(&conn, "SELECT id FROM products WHERE name = 'Copia'");
        let copy = inventory::find_by_id(&conn, id).unwrap().unwrap();
        let mut sale = CurrentSale::default();
        sale.add_product(&copy).unwrap();
        assert!(complete_cash_sale(&mut conn, &sale, 1000).is_err());
    }

    #[test]
    fn formats_cents_for_messages() {
        assert_eq!(format_cents(50), "$0.50");
        assert_eq!(format_cents(8500), "$85.00");
        assert_eq!(format_cents(12_345_678), "$123,456.78");
    }
}
