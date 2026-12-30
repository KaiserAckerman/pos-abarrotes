//! Un mes de ventas INVENTADAS para el modo de prueba (D43).
//!
//! - Solo se usa en la base de prueba (`pos-prueba.db`), nunca en la real.
//! - Usa el catálogo de prueba (D23): productos y precios inventados. El
//!   costo también es inventado, y a unos productos se les deja sin costo
//!   para ver cómo se ve la ganancia cuando falta el dato.
//! - Las horas, la cantidad de ventas por día y lo que se lleva cada cliente
//!   son una suposición para que las gráficas tengan forma; no salen de la
//!   tienda.
//! - Se arma igual que una venta de verdad: caja del día, venta, partidas,
//!   pago en efectivo, salida de inventario y corte en la noche. Así los
//!   reportes leen exactamente lo mismo que leerán con datos reales.

use rusqlite::{params, Connection};

use crate::error::AppResult;
use crate::modules::inventory::{demo, tags};

/// Días completos hacia atrás (además de hoy, que va hasta la hora actual).
pub const DAYS: i64 = 30;

/// Peso de cada hora de 8 a 20 h: más gente a mediodía y en la tarde.
const HOUR_WEIGHTS: [u32; 13] = [3, 5, 6, 6, 7, 9, 9, 6, 6, 8, 9, 7, 4];
const FIRST_HOUR: u32 = 8;

/// Ventas promedio por día de la semana (0 = domingo).
const SALES_BY_WEEKDAY: [u32; 7] = [34, 44, 42, 45, 46, 52, 58];

/// Qué tan seguido sale cada producto del catálogo de prueba (mismo orden
/// que `demo::DEMO_PRODUCTS`). Refrescos, agua y botanas salen más.
const PRODUCT_WEIGHTS: [u32; 32] = [
    14, 5, 12, 4, 3, 8, 6, // bebidas
    3, 3, 3, 3, 3, 4, 5, 4, 2, 1, 3, 2, 4, // abarrotes
    9, 5, 9, 4, 4, // dulces
    2, 3, 4, 2, 2, 2, 2, // papelería
];

/// Productos que se dejan sin costo (para probar "sin costo capturado").
const NO_COST: [usize; 4] = [4, 15, 24, 31];

/// Etiquetas de ejemplo (D56) y los productos que las llevan (posición en
/// `demo::DEMO_PRODUCTS`). El refresco de cola lleva dos, a propósito.
const TAGS: [(&str, &[usize]); 5] = [
    ("Refrescos", &[0, 1]),
    ("Bebidas frías", &[0, 1, 2, 3, 4, 6]),
    ("Botanas", &[22, 23]),
    ("Dulces sueltos", &[20, 21, 24]),
    ("Útiles escolares", &[25, 26, 27, 28, 29, 30, 31]),
];

const CANCEL_REASONS: [&str; 2] = ["Me equivoqué al cobrar", "El cliente regresó los productos"];

/// Generador de números pseudoaleatorios sencillo (xorshift): siempre da
/// los mismos datos, así dos pruebas se ven igual.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u32) -> u32 {
        (self.next() % u64::from(n.max(1))) as u32
    }
    fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }
    fn weighted(&mut self, weights: &[u32]) -> usize {
        let total: u32 = weights.iter().sum();
        let mut pick = self.below(total);
        for (i, w) in weights.iter().enumerate() {
            if pick < *w {
                return i;
            }
            pick -= w;
        }
        weights.len() - 1
    }
}

/// Billete o monedas con que paga el cliente: a veces exacto, a veces con
/// el billete siguiente.
fn cash_received(rng: &mut Rng, total: i64) -> i64 {
    if rng.chance(30) {
        return total;
    }
    for bill in [2000, 5000, 10000, 20000, 50000, 100000] {
        if bill >= total {
            return bill;
        }
    }
    (total + 9999) / 10000 * 10000
}

/// Llena la base de prueba. Va en una sola transacción.
pub fn fill(conn: &mut Connection) -> AppResult<()> {
    demo::load(conn)?;
    let tx = conn.transaction()?;
    let mut rng = Rng(0x5EED_2026_1211);

    // Productos de prueba con su id, precio y costo inventado.
    let mut products = Vec::new();
    for (i, p) in demo::DEMO_PRODUCTS.iter().enumerate() {
        let id: i64 = tx.query_row("SELECT id FROM products WHERE barcode = ?1", [p.barcode], |r| r.get(0))?;
        let cost = if NO_COST.contains(&i) {
            None
        } else {
            // Entre 62 % y 80 % del precio, redondeado a 50 centavos.
            let pct = 62 + i64::from(rng.below(19));
            Some((p.price_cents * pct / 100 / 50 * 50).max(50))
        };
        tx.execute("UPDATE products SET cost_cents = ?2 WHERE id = ?1", params![id, cost])?;
        products.push((id, p.name, p.price_cents));
    }

    for (name, items) in TAGS {
        let ids: Vec<i64> = items.iter().map(|i| products[*i].0).collect();
        tags::create_sample(&tx, name, &ids)?;
    }

    let (today, now_minutes): (String, u32) = tx.query_row(
        "SELECT date('now', 'localtime'),
                CAST(strftime('%H', 'now', 'localtime') AS INTEGER) * 60
                  + CAST(strftime('%M', 'now', 'localtime') AS INTEGER)",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    // Existencia inicial, un día antes del primer día de ventas.
    let start: String = tx.query_row("SELECT date(?1, ?2)", params![today, format!("-{} days", DAYS + 1)], |r| r.get(0))?;
    for (id, _, _) in &products {
        tx.execute(
            "INSERT INTO stock_movements (product_id, qty_milli, reason, note, created_at)
             VALUES (?1, 1000000, 'initial', 'Existencia de prueba', strftime('%Y-%m-%dT%H:%M:%SZ', ?2, 'utc'))",
            params![id, format!("{start} 08:00:00")],
        )?;
    }

    let mut folio = 0_i64;
    for back in (0..=DAYS).rev() {
        let (day, weekday): (String, i64) = tx.query_row(
            "SELECT date(?1, ?2), CAST(strftime('%w', date(?1, ?2)) AS INTEGER)",
            params![today, format!("-{back} days")],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let is_today = back == 0;

        // Horas de las ventas del día, en minutos desde medianoche.
        let base = SALES_BY_WEEKDAY[weekday as usize % 7];
        let count = base * (80 + rng.below(41)) / 100;
        let mut times: Vec<u32> = (0..count)
            .map(|_| {
                let hour = FIRST_HOUR + rng.weighted(&HOUR_WEIGHTS) as u32;
                hour * 3600 + rng.below(3600)
            })
            .filter(|s| !is_today || s / 60 + 5 < now_minutes)
            .collect();
        times.sort_unstable();
        if times.is_empty() {
            continue;
        }

        let at = |secs: u32| format!("{day} {:02}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60);
        tx.execute(
            "INSERT INTO cash_sessions (opened_at) VALUES (strftime('%Y-%m-%dT%H:%M:%SZ', ?1, 'utc'))",
            [at(times[0])],
        )?;
        let session_id = tx.last_insert_rowid();
        let mut cash_total = 0_i64;

        for secs in times {
            // Qué se lleva el cliente: de 1 a 5 productos distintos.
            let kinds = match rng.below(100) {
                0..=44 => 1,
                45..=74 => 2,
                75..=89 => 3,
                90..=96 => 4,
                _ => 5,
            };
            let mut lines: Vec<(usize, i64)> = Vec::new();
            while lines.len() < kinds {
                let i = rng.weighted(&PRODUCT_WEIGHTS);
                if lines.iter().any(|(j, _)| *j == i) {
                    continue;
                }
                let price = products[i].2;
                let qty = if price <= 1000 { 1 + i64::from(rng.below(3)) } else if rng.chance(15) { 2 } else { 1 };
                lines.push((i, qty));
            }
            let total: i64 = lines.iter().map(|(i, q)| products[*i].2 * q).sum();
            let cancelled = rng.chance(2);
            folio += 1;
            let stamp = at(secs);
            tx.execute(
                "INSERT INTO sales (folio, cash_session_id, status, subtotal_cents, total_cents, created_at, completed_at)
                 VALUES (?1, ?2, 'completed', ?3, ?3, strftime('%Y-%m-%dT%H:%M:%SZ', ?4, 'utc'),
                         strftime('%Y-%m-%dT%H:%M:%SZ', ?4, 'utc'))",
                params![folio.to_string(), session_id, total, stamp],
            )?;
            let sale_id = tx.last_insert_rowid();
            for (i, qty) in &lines {
                let (product_id, name, price) = products[*i];
                tx.execute(
                    "INSERT INTO sale_items (sale_id, product_id, name_snapshot, unit_price_cents, qty_milli, line_total_cents)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![sale_id, product_id, name, price, qty * 1000, price * qty],
                )?;
                tx.execute(
                    "INSERT INTO stock_movements (product_id, qty_milli, reason, ref_sale_id, created_at)
                     VALUES (?1, ?2, 'sale', ?3, strftime('%Y-%m-%dT%H:%M:%SZ', ?4, 'utc'))",
                    params![product_id, -qty * 1000, sale_id, stamp],
                )?;
            }
            let received = cash_received(&mut rng, total);
            tx.execute(
                "INSERT INTO payments (sale_id, method, amount_cents, cash_received_cents, change_cents, created_at)
                 VALUES (?1, 'cash', ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%SZ', ?5, 'utc'))",
                params![sale_id, total, received, received - total, stamp],
            )?;

            if cancelled {
                let reason = CANCEL_REASONS[rng.below(2) as usize];
                let later = at((secs + 180).min(86_399));
                tx.execute(
                    "UPDATE sales SET status = 'cancelled', cancel_reason = ?2,
                            cancelled_at = strftime('%Y-%m-%dT%H:%M:%SZ', ?3, 'utc')
                     WHERE id = ?1",
                    params![sale_id, reason, later],
                )?;
                for (i, qty) in &lines {
                    tx.execute(
                        "INSERT INTO stock_movements (product_id, qty_milli, reason, ref_sale_id, note, created_at)
                         VALUES (?1, ?2, 'sale_cancel', ?3, ?4, strftime('%Y-%m-%dT%H:%M:%SZ', ?5, 'utc'))",
                        params![products[*i].0, qty * 1000, sale_id, reason, later],
                    )?;
                }
            } else {
                cash_total += total;
            }
        }

        // Corte en la noche. Hoy la caja se queda abierta.
        if !is_today {
            let counted = match rng.below(10) {
                0 => cash_total - 1000,
                1 => cash_total + 500,
                _ => cash_total,
            };
            tx.execute(
                "UPDATE cash_sessions
                 SET closed_at = strftime('%Y-%m-%dT%H:%M:%SZ', ?2, 'utc'),
                     expected_cash_cents = ?3, counted_cash_cents = ?4
                 WHERE id = ?1",
                params![session_id, format!("{day} 21:10:00"), cash_total, counted.max(0)],
            )?;
        }
    }

    tx.execute(
        "UPDATE products SET stock_milli =
            (SELECT COALESCE(SUM(qty_milli), 0) FROM stock_movements m WHERE m.product_id = products.id)
         WHERE barcode LIKE '200%'",
        [],
    )?;
    tx.commit()?;
    tracing::info!(sales = folio, "base de prueba llenada con un mes de ventas inventadas");
    Ok(())
}
