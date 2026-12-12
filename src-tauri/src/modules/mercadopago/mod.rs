//! Cobro con tarjeta en la terminal Point de Mercado Pago (fase 3, D6, D50).
//!
//! **Cómo funciona un cobro:**
//! 1. "Tarjeta" en Vender: se guarda un renglón en `mp_orders` (estado
//!    `sending`, con una referencia única) y se manda la orden a la
//!    terminal (`api::create_order`).
//! 2. La interfaz pregunta cada 2 segundos cómo va (`api::get_order`). No
//!    hay webhooks porque no hay servidor público (D6).
//! 3. `processed` (pagado): se cierra la venta en una transacción con un
//!    pago `card_mp` ligado a la orden (`checkout::complete_sale`).
//!    `canceled`, `expired` o `failed`: se avisa y la venta sigue abierta.
//! 4. Mientras se espera, la venta en curso **no se puede cambiar** (ni
//!    cobrar en efectivo ni cancelar): así el monto de la terminal siempre es
//!    el del ticket. Si el programa se cierra a medias, al abrir se retoma.
//!
//! **Sin internet:** se cobra directo en la terminal y se registra como
//! "Tarjeta (manual)" (`card_manual`), sin orden.
//!
//! **Cada PC es independiente:** su propia credencial (`secret`, fuera de la
//! base) y su terminal (`settings` `mercadopago.terminal_id`).

pub mod api;
pub mod secret;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::modules::sales::checkout::Receipt;
use crate::modules::sales::SaleView;
use crate::modules::settings;

/// Terminal elegida en esta PC.
pub const TERMINAL: &str = "mercadopago.terminal_id";
/// Nombre de la cuenta de Mercado Pago de la credencial (solo para mostrarlo).
pub const ACCOUNT: &str = "mercadopago.account";
/// Terminal virtual de Mercado Pago para probar sin aparato, con
/// credenciales de prueba (número de serie `SBX0000001`).
pub const TEST_TERMINAL_ID: &str = "NEWLAND_N950__SBX0000001";

/// ¿Es la terminal virtual de pruebas?
pub fn is_test_terminal(id: &str) -> bool {
    id.contains("__SBX")
}

/// Lo que muestra Configuración, Mercado Pago.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MpConfig {
    /// El botón "Tarjeta" aparece en Vender (`feature.mercadopago`).
    pub enabled: bool,
    /// Hay credencial guardada en esta PC.
    pub has_token: bool,
    pub account: Option<String>,
    pub terminal_id: Option<String>,
    pub test_terminal: bool,
    /// La terminal virtual, para "Probar sin terminal".
    pub test_terminal_id: String,
}

pub fn config(conn: &Connection, has_token: bool) -> AppResult<MpConfig> {
    let terminal_id = settings::text(conn, TERMINAL)?;
    Ok(MpConfig {
        enabled: settings::features(conn)?.get("mercadopago").copied().unwrap_or(false),
        has_token,
        account: settings::text(conn, ACCOUNT)?,
        test_terminal: terminal_id.as_deref().is_some_and(is_test_terminal),
        terminal_id,
        test_terminal_id: TEST_TERMINAL_ID.into(),
    })
}

pub fn set_enabled(conn: &Connection, on: bool) -> AppResult<()> {
    settings::set_text(conn, "feature.mercadopago", if on { "true" } else { "false" })
}

/// Un cobro con tarjeta que todavía no termina.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingOrder {
    pub row_id: i64,
    pub external_reference: String,
    pub mp_order_id: Option<String>,
    pub terminal_id: String,
    pub amount_cents: i64,
    pub status: String,
    pub cancel_requested: bool,
}

/// El cobro con tarjeta en espera, si hay (solo puede haber uno).
pub fn pending(conn: &Connection) -> AppResult<Option<PendingOrder>> {
    Ok(conn
        .query_row(
            "SELECT id, external_reference, mp_order_id, terminal_id, amount_cents, status, cancel_requested
             FROM mp_orders WHERE finished = 0 ORDER BY id DESC LIMIT 1",
            [],
            |r| {
                Ok(PendingOrder {
                    row_id: r.get(0)?,
                    external_reference: r.get(1)?,
                    mp_order_id: r.get(2)?,
                    terminal_id: r.get(3)?,
                    amount_cents: r.get(4)?,
                    status: r.get(5)?,
                    cancel_requested: r.get(6)?,
                })
            },
        )
        .optional()?)
}

/// Error si hay un cobro esperando en la terminal: mientras tanto la venta
/// no se cambia.
pub fn ensure_none_pending(conn: &Connection) -> AppResult<()> {
    if pending(conn)?.is_some() {
        return Err(AppError::User(
            "Hay un cobro con tarjeta esperando en la terminal. Espera a que termine o cancélalo primero.".into(),
        ));
    }
    Ok(())
}

/// Guarda el cobro antes de mandarlo, para no perderlo si algo se cae.
pub fn start(conn: &Connection, terminal_id: &str, amount_cents: i64) -> AppResult<PendingOrder> {
    ensure_none_pending(conn)?;
    let external_reference = format!("pos-{}", uuid::Uuid::new_v4().simple());
    conn.execute(
        "INSERT INTO mp_orders (external_reference, terminal_id, amount_cents, status) VALUES (?1, ?2, ?3, 'sending')",
        params![external_reference, terminal_id, amount_cents],
    )?;
    Ok(PendingOrder {
        row_id: conn.last_insert_rowid(),
        external_reference,
        mp_order_id: None,
        terminal_id: terminal_id.to_string(),
        amount_cents,
        status: "sending".into(),
        cancel_requested: false,
    })
}

/// En qué quedó un cobro según su estado.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    Waiting,
    Approved,
    Ended,
}

pub fn outcome(status: &str) -> Outcome {
    match status {
        "processed" => Outcome::Approved,
        "canceled" | "expired" | "failed" | "refunded" | "not_sent" | "abandoned" | "error" => Outcome::Ended,
        // created, at_terminal, action_required, sending y lo que llegue nuevo.
        _ => Outcome::Waiting,
    }
}

/// Guarda lo que contestó Mercado Pago. Si terminó sin pagarse, el renglón
/// se cierra. Si se pagó, lo cierra `checkout::complete_sale` junto con la
/// venta.
pub fn record(conn: &Connection, row_id: i64, order: &api::Order, raw: &str) -> AppResult<()> {
    let payment = order.payment();
    let method = payment.and_then(|p| p.payment_method.as_ref());
    // El detalle del pago dice más que el de la orden (por ejemplo, por qué
    // se rechazó la tarjeta).
    let detail = payment
        .and_then(|p| p.status_detail.clone())
        .or_else(|| order.status_detail.clone());
    conn.execute(
        "UPDATE mp_orders SET mp_order_id = ?2, status = ?3, status_detail = ?4,
                payment_id = COALESCE(?5, payment_id), card_brand = COALESCE(?6, card_brand),
                card_type = COALESCE(?7, card_type), card_last_digits = COALESCE(?8, card_last_digits),
                raw_response = ?9, finished = ?10,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?1",
        params![
            row_id,
            order.id,
            order.status,
            detail,
            payment.and_then(|p| p.id.clone()),
            method.and_then(|m| m.id.clone()),
            method.and_then(|m| m.kind.clone()),
            payment.and_then(|p| p.card.as_ref()).and_then(|c| c.last_digits.clone()),
            raw,
            outcome(&order.status) == Outcome::Ended,
        ],
    )?;
    Ok(())
}

/// Cierra un cobro sin pagar con un estado del programa: `not_sent` (no
/// salió por falta de internet), `error` (Mercado Pago no lo aceptó) o
/// `abandoned` (se dejó de esperar).
pub fn finish(conn: &Connection, row_id: i64, status: &str, detail: Option<&str>) -> AppResult<()> {
    conn.execute(
        "UPDATE mp_orders SET status = ?2, status_detail = ?3, finished = 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
         WHERE id = ?1 AND finished = 0",
        params![row_id, status, detail],
    )?;
    Ok(())
}

pub fn set_cancel_requested(conn: &Connection, row_id: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE mp_orders SET cancel_requested = 1, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        [row_id],
    )?;
    Ok(())
}

/// Lo que ve la persona que cobra mientras espera la terminal.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CardCharge {
    /// `none` (no hay cobro), `waiting`, `approved` o `ended` (no se pagó).
    pub state: String,
    pub message: String,
    pub amount_cents: i64,
    /// La última pregunta a Mercado Pago no tuvo respuesta (se sigue intentando).
    pub offline: bool,
    pub cancel_requested: bool,
    /// Terminal virtual: se puede simular el pago.
    pub can_simulate: bool,
    /// Al aprobarse: el comprobante y la venta en curso ya vacía.
    pub receipt: Option<Receipt>,
    pub sale: Option<SaleView>,
}

impl CardCharge {
    pub fn none() -> Self {
        Self {
            state: "none".into(),
            message: String::new(),
            amount_cents: 0,
            offline: false,
            cancel_requested: false,
            can_simulate: false,
            receipt: None,
            sale: None,
        }
    }

    pub fn of(order: &PendingOrder, status: &str, detail: Option<&str>, offline: bool) -> Self {
        let state = match outcome(status) {
            Outcome::Waiting => "waiting",
            Outcome::Approved => "approved",
            Outcome::Ended => "ended",
        };
        Self {
            state: state.into(),
            message: message(status, detail, order.cancel_requested),
            amount_cents: order.amount_cents,
            offline,
            cancel_requested: order.cancel_requested,
            can_simulate: is_test_terminal(&order.terminal_id),
            receipt: None,
            sale: None,
        }
    }
}

/// Mensaje sencillo para cada estado.
pub fn message(status: &str, detail: Option<&str>, cancel_requested: bool) -> String {
    match status {
        "processed" => "Pago aprobado.".into(),
        "canceled" => "Se canceló el cobro en la terminal. La venta sigue abierta: puedes cobrar otra vez o en efectivo.".into(),
        "expired" => "El cobro venció sin que el cliente pagara. La venta sigue abierta: puedes intentarlo otra vez.".into(),
        "failed" => format!(
            "No se pudo cobrar{}. Pide otra tarjeta o cobra en efectivo.",
            match detail {
                Some("insufficient_amount") => ": la tarjeta no tiene fondos suficientes",
                Some("bad_filled_card_data") => ": los datos de la tarjeta no son correctos",
                Some("rejected_by_issuer") | Some("rejected_by_bank") => ": el banco rechazó la tarjeta",
                Some("high_risk") => ": Mercado Pago lo rechazó por seguridad",
                _ => "",
            }
        ),
        "refunded" => "Ese cobro se devolvió. La venta sigue abierta.".into(),
        "not_sent" | "error" | "abandoned" => "El cobro no se hizo. La venta sigue abierta.".into(),
        _ if cancel_requested => "Cancelando el cobro en la terminal…".into(),
        "sending" | "created" => "Mandando el cobro a la terminal…".into(),
        _ => "Pide al cliente que pase, inserte o acerque su tarjeta en la terminal.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::modules::inventory::{self, demo};
    use crate::modules::sales::checkout::{complete_sale, Payment};
    use crate::modules::sales::{draft, CurrentSale};

    fn count(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn order(json: &str) -> api::Order {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn starts_disabled_without_terminal() {
        let conn = open_in_memory();
        let c = config(&conn, false).unwrap();
        assert!(!c.enabled);
        assert_eq!(c.terminal_id, None);
        set_enabled(&conn, true).unwrap();
        settings::set_text(&conn, TERMINAL, TEST_TERMINAL_ID).unwrap();
        let c = config(&conn, true).unwrap();
        assert!(c.enabled && c.test_terminal && c.has_token);
    }

    #[test]
    fn only_one_card_charge_at_a_time() {
        let conn = open_in_memory();
        let p = start(&conn, "T", 1000).unwrap();
        assert!(p.external_reference.starts_with("pos-") && p.external_reference.len() <= 64);
        assert!(start(&conn, "T", 1000).is_err());
        assert!(ensure_none_pending(&conn).is_err());
        assert_eq!(pending(&conn).unwrap().unwrap(), p);

        record(&conn, p.row_id, &order(r#"{"id":"ORD1","status":"at_terminal"}"#), "{}").unwrap();
        assert_eq!(pending(&conn).unwrap().unwrap().mp_order_id.as_deref(), Some("ORD1"));

        record(&conn, p.row_id, &order(r#"{"id":"ORD1","status":"canceled"}"#), "{}").unwrap();
        assert_eq!(pending(&conn).unwrap(), None);
        assert!(start(&conn, "T", 1000).is_ok());
    }

    #[test]
    fn failed_card_keeps_the_reason() {
        let conn = open_in_memory();
        let p = start(&conn, "T", 1000).unwrap();
        let o = order(
            r#"{"id":"ORD2","status":"failed","status_detail":"failed",
                "transactions":{"payments":[{"id":"PAY2","status":"failed","status_detail":"insufficient_amount"}]}}"#,
        );
        record(&conn, p.row_id, &o, "{}").unwrap();
        assert_eq!(pending(&conn).unwrap(), None);
        let detail: String = conn
            .query_row("SELECT status_detail FROM mp_orders WHERE id = ?1", [p.row_id], |r| r.get(0))
            .unwrap();
        assert_eq!(detail, "insufficient_amount");
        assert!(message("failed", Some(&detail), false).contains("fondos"));
    }

    #[test]
    fn approved_card_closes_the_sale_with_the_order() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        draft::save(&mut conn, &sale).unwrap();

        let p = start(&conn, "T", sale.total_cents()).unwrap();
        let o = order(
            r#"{"id":"ORD3","status":"processed","status_detail":"accredited",
                "transactions":{"payments":[{"id":"PAY3","status":"processed",
                "payment_method":{"id":"visa","type":"debit_card"},"card":{"last_digits":"4242"}}]}}"#,
        );
        record(&conn, p.row_id, &o, "{}").unwrap();
        // Aprobada pero sin venta todavía: sigue pendiente.
        assert!(pending(&conn).unwrap().is_some());

        let r = complete_sale(&mut conn, &sale, Payment::CardMp { mp_order_row: p.row_id }).unwrap();
        assert_eq!(r.method, "card_mp");
        assert_eq!(r.change_cents, 0);
        assert_eq!(pending(&conn).unwrap(), None);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM payments WHERE method = 'card_mp' AND mp_order_id IS NOT NULL"), 1);
        assert_eq!(count(&conn, &format!("SELECT sale_id FROM mp_orders WHERE id = {}", p.row_id)), r.sale_id);
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM draft_sale_lines"), 0);

        let d = crate::modules::sales::history::detail(&conn, r.sale_id).unwrap();
        assert_eq!(d.method.as_deref(), Some("card_mp"));
        let card = d.card.unwrap();
        assert_eq!(card.last_digits.as_deref(), Some("4242"));
        assert_eq!(card.brand.as_deref(), Some("visa"));
    }

    #[test]
    fn order_for_another_amount_does_not_close_the_sale() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        let p = start(&conn, "T", sale.total_cents() + 100).unwrap();
        record(&conn, p.row_id, &order(r#"{"id":"ORD4","status":"processed"}"#), "{}").unwrap();
        assert!(complete_sale(&mut conn, &sale, Payment::CardMp { mp_order_row: p.row_id }).is_err());
        assert_eq!(count(&conn, "SELECT COUNT(*) FROM sales"), 0);
    }

    #[test]
    fn manual_card_counts_apart_from_cash() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        let r = complete_sale(&mut conn, &sale, Payment::CardManual).unwrap();
        assert_eq!(r.method, "card_manual");
        complete_sale(&mut conn, &sale, Payment::Cash { received_cents: a.price_cents }).unwrap();

        let day = crate::modules::sales::checkout::day_summary(&conn).unwrap();
        assert_eq!(day.cash_cents, a.price_cents);
        assert_eq!(day.card_cents, a.price_cents);
        let session: i64 = count(&conn, "SELECT id FROM cash_sessions");
        let t = crate::modules::sales::closing::totals(&conn, session).unwrap();
        // La tarjeta no entra en el efectivo que debe haber en la caja.
        assert_eq!(t.expected_cash_cents, a.price_cents);
        assert_eq!(t.card_manual_cents, a.price_cents);
        assert_eq!(t.card_mp_cents, 0);
    }

    #[test]
    fn abandoned_charge_frees_the_sale() {
        let conn = open_in_memory();
        let p = start(&conn, "T", 500).unwrap();
        finish(&conn, p.row_id, "abandoned", None).unwrap();
        assert_eq!(pending(&conn).unwrap(), None);
        // Los cobros no se borran.
        assert!(conn.execute("DELETE FROM mp_orders", []).is_err());
    }

    #[test]
    fn outcomes() {
        assert_eq!(outcome("processed"), Outcome::Approved);
        assert_eq!(outcome("at_terminal"), Outcome::Waiting);
        assert_eq!(outcome("expired"), Outcome::Ended);
        assert!(is_test_terminal(TEST_TERMINAL_ID));
        assert!(!is_test_terminal("NEWLAND_N950__N950NCB801293324"));
    }
}
