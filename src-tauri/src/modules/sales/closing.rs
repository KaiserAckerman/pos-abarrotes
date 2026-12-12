//! Corte de caja (etapa 1.5, D28).
//!
//! - Un corte por día, en la noche (D25). El corte cierra la caja abierta y
//!   la siguiente venta abre la del día siguiente.
//! - **Efectivo esperado** = fondo + efectivo de las ventas cobradas (ya sin
//!   el cambio y sin las canceladas) + entradas − salidas de efectivo.
//! - El dueño cuenta el efectivo, se captura lo contado y se guarda junto con
//!   lo esperado. La diferencia es contado − esperado (positiva: sobra;
//!   negativa: falta).
//! - El fondo y las entradas/salidas son opcionales: todavía no se sabe si
//!   el dueño deja fondo ni si saca dinero durante el día. Si no se usan, el
//!   esperado es solo el efectivo de las ventas.
//! - Un corte hecho no cambia: la base no deja editar una caja cerrada y sus
//!   ventas ya no se pueden cancelar (D27). Nada se borra.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::checkout::{self, format_cents, MAX_CASH_RECEIVED_CENTS};
use crate::error::{AppError, AppResult};
use crate::modules::settings;

/// Tope para fondo, entradas, salidas y lo contado ($100,000.00).
pub const MAX_CASH_CENTS: i64 = MAX_CASH_RECEIVED_CENTS;
const MAX_NOTE_CHARS: usize = 120;
/// Cuántos cortes anteriores se muestran en la pantalla Caja.
pub const RECENT_CLOSINGS: usize = 10;

/// Una entrada o salida de efectivo.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CashMovement {
    pub id: i64,
    /// `in` | `out`
    pub kind: String,
    pub amount_cents: i64,
    pub note: Option<String>,
    /// ISO 8601 UTC.
    pub created_at: String,
    /// Se canceló por error: ya no cuenta.
    pub cancelled: bool,
}

/// Cuentas de una caja (abierta o cerrada).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CashTotals {
    pub sale_count: i64,
    pub total_cents: i64,
    pub cancelled_count: i64,
    pub opening_cash_cents: i64,
    /// Efectivo cobrado en ventas (ya descontado el cambio).
    pub cash_sales_cents: i64,
    /// Cobrado con la terminal conectada (D50). No entra al efectivo: llega a
    /// la cuenta de Mercado Pago.
    pub card_mp_cents: i64,
    /// "Tarjeta (manual)": cobrado directo en la terminal, sin el programa.
    pub card_manual_cents: i64,
    pub cash_in_cents: i64,
    pub cash_out_cents: i64,
    /// Lo que debería haber en la caja.
    pub expected_cash_cents: i64,
}

/// La caja abierta, con sus cuentas y sus entradas/salidas.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCash {
    pub id: i64,
    pub opened_at: String,
    pub totals: CashTotals,
    pub movements: Vec<CashMovement>,
}

/// Un corte ya hecho.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Closing {
    pub id: i64,
    pub opened_at: String,
    pub closed_at: String,
    pub totals: CashTotals,
    pub counted_cash_cents: i64,
    /// Contado − esperado: positiva sobra, negativa falta.
    pub difference_cents: i64,
    pub note: Option<String>,
}

/// Todo lo que muestra la pantalla Caja.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CashOverview {
    /// `None` si todavía no hay caja abierta (no ha habido ventas desde el último corte).
    pub open: Option<OpenCash>,
    /// Fondo con el que se abre cada caja nueva.
    pub default_float_cents: i64,
    pub recent_closings: Vec<Closing>,
}

fn user(msg: impl Into<String>) -> AppError {
    AppError::User(msg.into())
}

fn clean_note(note: &str) -> AppResult<Option<String>> {
    let note = note.split_whitespace().collect::<Vec<_>>().join(" ");
    if note.chars().count() > MAX_NOTE_CHARS {
        return Err(user(format!("La nota es muy larga (máximo {MAX_NOTE_CHARS} letras).")));
    }
    Ok(if note.is_empty() { None } else { Some(note) })
}

fn check_amount(cents: i64, allow_zero: bool) -> AppResult<()> {
    if cents < 0 || (!allow_zero && cents == 0) {
        return Err(user("Escribe una cantidad mayor a $0.00."));
    }
    if cents > MAX_CASH_CENTS {
        return Err(user("Esa cantidad es demasiado grande. Revísala."));
    }
    Ok(())
}

/// Cuentas de una caja.
pub fn totals(conn: &Connection, session_id: i64) -> AppResult<CashTotals> {
    let opening_cash_cents: i64 =
        conn.query_row("SELECT opening_cash_cents FROM cash_sessions WHERE id = ?1", [session_id], |r| r.get(0))?;
    let (sale_count, total_cents): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(total_cents), 0) FROM sales
         WHERE cash_session_id = ?1 AND status = 'completed'",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let cancelled_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sales WHERE cash_session_id = ?1 AND status = 'cancelled'",
        [session_id],
        |r| r.get(0),
    )?;
    let (cash_sales_cents, card_mp_cents, card_manual_cents): (i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN p.method = 'cash' THEN p.amount_cents END), 0),
                COALESCE(SUM(CASE WHEN p.method = 'card_mp' THEN p.amount_cents END), 0),
                COALESCE(SUM(CASE WHEN p.method = 'card_manual' THEN p.amount_cents END), 0)
         FROM payments p
         JOIN sales s ON s.id = p.sale_id
         WHERE s.cash_session_id = ?1 AND s.status = 'completed'",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let (cash_in_cents, cash_out_cents): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN kind = 'in' THEN amount_cents END), 0),
                COALESCE(SUM(CASE WHEN kind = 'out' THEN amount_cents END), 0)
         FROM cash_movements WHERE cash_session_id = ?1 AND cancelled_at IS NULL",
        [session_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(CashTotals {
        sale_count,
        total_cents,
        cancelled_count,
        opening_cash_cents,
        cash_sales_cents,
        card_mp_cents,
        card_manual_cents,
        cash_in_cents,
        cash_out_cents,
        expected_cash_cents: opening_cash_cents + cash_sales_cents + cash_in_cents - cash_out_cents,
    })
}

fn movements(conn: &Connection, session_id: i64) -> AppResult<Vec<CashMovement>> {
    let mut stmt = conn.prepare(
        "SELECT id, kind, amount_cents, note, created_at, cancelled_at IS NOT NULL
         FROM cash_movements WHERE cash_session_id = ?1 ORDER BY id DESC",
    )?;
    let rows = stmt.query_map([session_id], |r| {
        Ok(CashMovement {
            id: r.get(0)?,
            kind: r.get(1)?,
            amount_cents: r.get(2)?,
            note: r.get(3)?,
            created_at: r.get(4)?,
            cancelled: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// La caja abierta con sus cuentas, si hay.
pub fn open_cash(conn: &Connection) -> AppResult<Option<OpenCash>> {
    let Some((id, opened_at)) = checkout::open_session(conn)? else {
        return Ok(None);
    };
    Ok(Some(OpenCash { id, opened_at, totals: totals(conn, id)?, movements: movements(conn, id)? }))
}

fn closing(conn: &Connection, session_id: i64) -> AppResult<Closing> {
    let (opened_at, closed_at, expected, counted, note): (String, String, i64, i64, Option<String>) = conn
        .query_row(
            "SELECT opened_at, closed_at, expected_cash_cents, counted_cash_cents, note
             FROM cash_sessions WHERE id = ?1 AND closed_at IS NOT NULL",
            [session_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| user("No se encontró ese corte."))?;
    let mut t = totals(conn, session_id)?;
    // Lo que vale es lo que se guardó al hacer el corte.
    t.expected_cash_cents = expected;
    Ok(Closing {
        id: session_id,
        opened_at,
        closed_at,
        totals: t,
        counted_cash_cents: counted,
        difference_cents: counted - expected,
        note,
    })
}

/// Los últimos cortes, del más nuevo al más viejo.
pub fn recent_closings(conn: &Connection, limit: usize) -> AppResult<Vec<Closing>> {
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM cash_sessions WHERE closed_at IS NOT NULL ORDER BY id DESC LIMIT ?1")?
        .query_map([limit as i64], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    ids.into_iter().map(|id| closing(conn, id)).collect()
}

/// Cortes hechos entre dos fechas de la PC (las dos incluidas, por el día
/// en que se cerró la caja), del más nuevo al más viejo. Para Reportes.
pub fn closed_between(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<Closing>> {
    let ids: Vec<i64> = conn
        .prepare(
            "SELECT id FROM cash_sessions
             WHERE closed_at IS NOT NULL AND date(closed_at, 'localtime') BETWEEN ?1 AND ?2
             ORDER BY id DESC",
        )?
        .query_map([from, to], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    ids.into_iter().map(|id| closing(conn, id)).collect()
}

/// Todo lo de la pantalla Caja.
pub fn overview(conn: &Connection) -> AppResult<CashOverview> {
    Ok(CashOverview {
        open: open_cash(conn)?,
        default_float_cents: settings::default_float_cents(conn)?,
        recent_closings: recent_closings(conn, RECENT_CLOSINGS)?,
    })
}

/// Cambia el fondo de la caja de hoy (la abre si todavía no hay ventas). Con
/// `every_day`, las cajas siguientes también empiezan con ese fondo.
pub fn set_opening(conn: &mut Connection, cents: i64, every_day: bool) -> AppResult<()> {
    check_amount(cents, true)?;
    let tx = conn.transaction()?;
    let id = checkout::ensure_open_session(&tx)?;
    tx.execute("UPDATE cash_sessions SET opening_cash_cents = ?2 WHERE id = ?1", params![id, cents])?;
    if every_day {
        settings::set_default_float_cents(&tx, cents)?;
    }
    tx.commit()?;
    tracing::info!(id, cents, every_day, "fondo de caja");
    Ok(())
}

/// Registra una entrada (`in`) o salida (`out`) de efectivo en la caja de hoy.
pub fn add_movement(conn: &mut Connection, kind: &str, cents: i64, note: &str) -> AppResult<()> {
    if kind != "in" && kind != "out" {
        return Err(user("Elige si el dinero entra o sale de la caja."));
    }
    check_amount(cents, false)?;
    let note = clean_note(note)?;
    let tx = conn.transaction()?;
    let id = checkout::ensure_open_session(&tx)?;
    tx.execute(
        "INSERT INTO cash_movements (cash_session_id, kind, amount_cents, note) VALUES (?1, ?2, ?3, ?4)",
        params![id, kind, cents, note],
    )?;
    tx.commit()?;
    tracing::info!(id, kind, cents, "movimiento de efectivo");
    Ok(())
}

/// Cancela una entrada o salida capturada por error (solo antes del corte).
pub fn cancel_movement(conn: &Connection, movement_id: i64) -> AppResult<()> {
    let open_id = checkout::open_session(conn)?.map(|(id, _)| id);
    let row: Option<(i64, bool)> = conn
        .query_row(
            "SELECT cash_session_id, cancelled_at IS NOT NULL FROM cash_movements WHERE id = ?1",
            [movement_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let (session_id, cancelled) = row.ok_or_else(|| user("No se encontró ese movimiento."))?;
    if cancelled {
        return Err(user("Ese movimiento ya estaba cancelado."));
    }
    if Some(session_id) != open_id {
        return Err(user("Ese movimiento es de un corte ya hecho y no se puede cambiar."));
    }
    conn.execute(
        "UPDATE cash_movements SET cancelled_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        [movement_id],
    )?;
    Ok(())
}

/// Hace el corte (ya confirmado en la interfaz): guarda lo esperado y lo
/// contado y cierra la caja, en una sola transacción. El respaldo se hace
/// después, en el comando, porque `VACUUM INTO` no corre dentro de una
/// transacción.
pub fn close(conn: &mut Connection, counted_cash_cents: i64, note: &str) -> AppResult<Closing> {
    check_amount(counted_cash_cents, true)?;
    let note = clean_note(note)?;
    let tx = conn.transaction()?;
    let (id, _) = checkout::open_session(&tx)?
        .ok_or_else(|| user("No hay caja abierta: no ha habido ventas desde el último corte."))?;
    let t = totals(&tx, id)?;
    tx.execute(
        "UPDATE cash_sessions
         SET closed_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
             expected_cash_cents = ?2, counted_cash_cents = ?3, note = ?4
         WHERE id = ?1 AND closed_at IS NULL",
        params![id, t.expected_cash_cents, counted_cash_cents, note],
    )?;
    let done = closing(&tx, id)?;
    tx.commit()?;
    tracing::info!(
        id,
        expected = t.expected_cash_cents,
        counted = counted_cash_cents,
        difference = %format_cents(done.difference_cents.abs()),
        "corte de caja"
    );
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::modules::inventory::{self, demo};
    use crate::modules::sales::{history, CurrentSale};

    /// Base con productos de prueba y dos ventas en efectivo.
    fn two_sales() -> (Connection, i64, i64) {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        let first = checkout::complete_cash_sale(&mut conn, &sale, a.price_cents + 1000).unwrap();
        checkout::complete_cash_sale(&mut conn, &sale, a.price_cents).unwrap();
        (conn, a.price_cents, first.sale_id)
    }

    #[test]
    fn expected_cash_is_float_plus_cash_sales_plus_ins_minus_outs() {
        let (mut conn, price, _) = two_sales();
        // Sin fondo ni movimientos: solo las ventas (sin el cambio).
        let t = open_cash(&conn).unwrap().unwrap().totals;
        assert_eq!(t.cash_sales_cents, 2 * price);
        assert_eq!(t.expected_cash_cents, 2 * price);

        set_opening(&mut conn, 50_000, false).unwrap();
        add_movement(&mut conn, "in", 20_000, "  Cambio  ").unwrap();
        add_movement(&mut conn, "out", 30_000, "Pago a proveedor").unwrap();
        let open = open_cash(&conn).unwrap().unwrap();
        assert_eq!(open.totals.expected_cash_cents, 50_000 + 2 * price + 20_000 - 30_000);
        assert_eq!(open.movements.len(), 2);
        assert_eq!(open.movements[1].note.as_deref(), Some("Cambio"));

        // Un movimiento cancelado deja de contar, pero no se borra.
        cancel_movement(&conn, open.movements[0].id).unwrap();
        assert!(cancel_movement(&conn, open.movements[0].id).is_err());
        let open = open_cash(&conn).unwrap().unwrap();
        assert_eq!(open.totals.expected_cash_cents, 50_000 + 2 * price + 20_000);
        assert_eq!(open.movements.len(), 2);
        assert!(conn.execute("DELETE FROM cash_movements", []).is_err());
    }

    #[test]
    fn cancelled_sales_do_not_count() {
        let (mut conn, price, first) = two_sales();
        history::cancel(&mut conn, first, "Error al cobrar").unwrap();
        let t = open_cash(&conn).unwrap().unwrap().totals;
        assert_eq!(t.sale_count, 1);
        assert_eq!(t.cancelled_count, 1);
        assert_eq!(t.expected_cash_cents, price);
    }

    #[test]
    fn close_saves_counted_and_expected_and_next_sale_opens_a_new_box() {
        let (mut conn, price, first) = two_sales();
        let done = close(&mut conn, 2 * price - 500, "Faltó un poco").unwrap();
        assert_eq!(done.totals.expected_cash_cents, 2 * price);
        assert_eq!(done.counted_cash_cents, 2 * price - 500);
        assert_eq!(done.difference_cents, -500);
        assert_eq!(done.totals.sale_count, 2);
        assert_eq!(done.note.as_deref(), Some("Faltó un poco"));

        // Ya no hay caja abierta, no se puede cerrar dos veces ni cambiar.
        assert!(open_cash(&conn).unwrap().is_none());
        assert!(close(&mut conn, 0, "").is_err());
        assert!(conn.execute("UPDATE cash_sessions SET counted_cash_cents = 1", []).is_err());
        assert!(conn.execute("DELETE FROM cash_sessions", []).is_err());
        // Sus ventas ya no se cancelan (D27).
        assert!(history::cancel(&mut conn, first, "Error al cobrar").is_err());

        let recent = recent_closings(&conn, 10).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0], done);

        // La siguiente venta abre otra caja, vacía.
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        checkout::complete_cash_sale(&mut conn, &sale, a.price_cents).unwrap();
        let t = open_cash(&conn).unwrap().unwrap().totals;
        assert_eq!(t.sale_count, 1);
        assert_eq!(t.expected_cash_cents, a.price_cents);
    }

    #[test]
    fn closed_box_movements_cannot_be_cancelled() {
        let (mut conn, _, _) = two_sales();
        add_movement(&mut conn, "out", 1000, "").unwrap();
        let id = open_cash(&conn).unwrap().unwrap().movements[0].id;
        close(&mut conn, 0, "").unwrap();
        assert!(cancel_movement(&conn, id).is_err());
    }

    #[test]
    fn default_float_applies_to_new_boxes() {
        let mut conn = open_in_memory();
        assert_eq!(settings::default_float_cents(&conn).unwrap(), 0);
        // Fijar el fondo sin ventas abre la caja de hoy.
        set_opening(&mut conn, 30_000, true).unwrap();
        let t = open_cash(&conn).unwrap().unwrap().totals;
        assert_eq!(t.opening_cash_cents, 30_000);
        assert_eq!(t.expected_cash_cents, 30_000);
        close(&mut conn, 30_000, "").unwrap();

        // La caja siguiente empieza sola con ese fondo.
        add_movement(&mut conn, "in", 100, "").unwrap();
        assert_eq!(open_cash(&conn).unwrap().unwrap().totals.opening_cash_cents, 30_000);

        // Cambiarlo solo para hoy no toca el de cada día.
        set_opening(&mut conn, 0, false).unwrap();
        assert_eq!(settings::default_float_cents(&conn).unwrap(), 30_000);
        assert_eq!(overview(&conn).unwrap().default_float_cents, 30_000);
    }

    #[test]
    fn rejects_bad_amounts_and_kinds() {
        let mut conn = open_in_memory();
        assert!(add_movement(&mut conn, "out", 0, "").is_err());
        assert!(add_movement(&mut conn, "otro", 100, "").is_err());
        assert!(add_movement(&mut conn, "in", MAX_CASH_CENTS + 1, "").is_err());
        assert!(add_movement(&mut conn, "in", 100, &"x".repeat(MAX_NOTE_CHARS + 1)).is_err());
        assert!(set_opening(&mut conn, -1, false).is_err());
        // Nada de lo anterior abrió una caja.
        assert!(open_cash(&conn).unwrap().is_none());
        assert!(close(&mut conn, -5, "").is_err());
    }
}
