//! Reportes (fase 4, D43): solo LEEN las ventas que ya existen.
//!
//! - Un periodo va de una fecha a otra, las dos incluidas, en la fecha de la
//!   PC (hora local). Las ventas se guardan en UTC, así que siempre se
//!   convierte con `'localtime'` antes de agrupar por día u hora.
//! - Una venta cuenta el día en que se cobró (`completed_at`). Las ventas
//!   canceladas no suman en el total: se cuentan aparte.
//! - Los importes van en centavos, como en todo el programa.

pub mod export;
pub mod sample;

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::error::{AppError, AppResult};

/// Periodo más largo que se puede pedir (un año y un día).
const MAX_DAYS: i64 = 366;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub total_cents: i64,
    pub sale_count: i64,
    /// Días en que hubo al menos una venta (para no comparar contra días
    /// en que el programa todavía no se usaba).
    pub days_with_sales: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total_cents: i64,
    pub sale_count: i64,
    /// Promedio por venta, redondeado al centavo. 0 si no hubo ventas.
    pub average_cents: i64,
    pub cancelled_count: i64,
    /// Lo que sumaban las ventas canceladas (no cuenta en el total).
    pub cancelled_cents: i64,
    pub cash_cents: i64,
    /// Con tarjeta (Mercado Pago o terminal aparte). Hoy siempre 0: llega
    /// con la fase 3.
    pub card_cents: i64,
    /// Días del periodo en que hubo al menos una venta.
    pub days_with_sales: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    /// "AAAA-MM-DD"
    pub date: String,
    /// 0 = domingo … 6 = sábado
    pub weekday: i64,
    pub total_cents: i64,
    pub sale_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HourTotal {
    /// 0 a 23
    pub hour: i64,
    pub total_cents: i64,
    pub sale_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodReport {
    pub from: String,
    pub to: String,
    pub summary: Summary,
    /// El periodo del mismo largo justo antes (para comparar).
    pub previous_from: String,
    pub previous_to: String,
    pub previous: Totals,
    /// Todos los días del periodo, también los que no tuvieron ventas.
    pub days: Vec<DayTotal>,
    /// Las 24 horas del día, sumando todos los días del periodo.
    pub hours: Vec<HourTotal>,
}

fn user(msg: &str) -> AppError {
    AppError::User(msg.into())
}

/// Revisa que sean fechas de verdad y que el periodo tenga sentido.
/// Devuelve cuántos días tiene.
pub fn check_period(conn: &Connection, from: &str, to: &str) -> AppResult<i64> {
    let valid = |d: &str| -> AppResult<bool> {
        if d.len() != 10 {
            return Ok(false);
        }
        let same: Option<String> = conn.query_row("SELECT date(?1)", [d], |r| r.get(0))?;
        Ok(same.as_deref() == Some(d))
    };
    if !valid(from)? || !valid(to)? {
        return Err(user("Esa fecha no es válida."));
    }
    let days: i64 = conn.query_row(
        "SELECT CAST(julianday(?2) - julianday(?1) AS INTEGER) + 1",
        [from, to],
        |r| r.get(0),
    )?;
    if days < 1 {
        return Err(user("La fecha de inicio va después de la fecha final."));
    }
    if days > MAX_DAYS {
        return Err(user("El periodo es muy largo. Elige un año o menos."));
    }
    Ok(days)
}

fn totals(conn: &Connection, from: &str, to: &str) -> AppResult<Totals> {
    Ok(conn.query_row(
        "SELECT COALESCE(SUM(total_cents), 0), COUNT(*), COUNT(DISTINCT date(completed_at, 'localtime'))
         FROM sales
         WHERE status = 'completed' AND date(completed_at, 'localtime') BETWEEN ?1 AND ?2",
        [from, to],
        |r| Ok(Totals { total_cents: r.get(0)?, sale_count: r.get(1)?, days_with_sales: r.get(2)? }),
    )?)
}

fn summary(conn: &Connection, from: &str, to: &str) -> AppResult<Summary> {
    let Totals { total_cents, sale_count, days_with_sales } = totals(conn, from, to)?;
    let (cancelled_count, cancelled_cents): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(total_cents), 0) FROM sales
         WHERE status = 'cancelled' AND date(completed_at, 'localtime') BETWEEN ?1 AND ?2",
        [from, to],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let (cash_cents, card_cents): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN p.method = 'cash' THEN p.amount_cents END), 0),
                COALESCE(SUM(CASE WHEN p.method IN ('card_mp', 'card_manual') THEN p.amount_cents END), 0)
         FROM payments p JOIN sales s ON s.id = p.sale_id
         WHERE s.status = 'completed' AND date(s.completed_at, 'localtime') BETWEEN ?1 AND ?2",
        [from, to],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let average_cents = if sale_count > 0 { (total_cents + sale_count / 2) / sale_count } else { 0 };
    Ok(Summary {
        total_cents,
        sale_count,
        average_cents,
        cancelled_count,
        cancelled_cents,
        cash_cents,
        card_cents,
        days_with_sales,
    })
}

fn by_day(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<DayTotal>> {
    let mut stmt = conn.prepare(
        "WITH RECURSIVE days(d) AS (
             SELECT date(?1) UNION ALL SELECT date(d, '+1 day') FROM days WHERE d < date(?2)
         ),
         sold AS (
             SELECT date(completed_at, 'localtime') AS d, SUM(total_cents) AS total, COUNT(*) AS n
             FROM sales
             WHERE status = 'completed' AND date(completed_at, 'localtime') BETWEEN ?1 AND ?2
             GROUP BY 1
         )
         SELECT days.d, CAST(strftime('%w', days.d) AS INTEGER),
                COALESCE(sold.total, 0), COALESCE(sold.n, 0)
         FROM days LEFT JOIN sold ON sold.d = days.d
         ORDER BY days.d",
    )?;
    let rows = stmt.query_map([from, to], |r| {
        Ok(DayTotal { date: r.get(0)?, weekday: r.get(1)?, total_cents: r.get(2)?, sale_count: r.get(3)? })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn by_hour(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<HourTotal>> {
    let mut hours: Vec<HourTotal> =
        (0..24).map(|hour| HourTotal { hour, total_cents: 0, sale_count: 0 }).collect();
    let mut stmt = conn.prepare(
        "SELECT CAST(strftime('%H', completed_at, 'localtime') AS INTEGER), SUM(total_cents), COUNT(*)
         FROM sales
         WHERE status = 'completed' AND date(completed_at, 'localtime') BETWEEN ?1 AND ?2
         GROUP BY 1",
    )?;
    let rows = stmt.query_map([from, to], |r| Ok((r.get::<_, i64>(0)?, r.get(1)?, r.get(2)?)))?;
    for row in rows {
        let (hour, total, count) = row?;
        if let Some(h) = hours.get_mut(hour as usize) {
            h.total_cents = total;
            h.sale_count = count;
        }
    }
    Ok(hours)
}

/// Reporte de un periodo: resumen, comparación con el periodo anterior,
/// ventas por día y por hora.
pub fn period(conn: &Connection, from: &str, to: &str) -> AppResult<PeriodReport> {
    let days = check_period(conn, from, to)?;
    let (previous_from, previous_to): (String, String) = conn.query_row(
        "SELECT date(?1, ?2), date(?1, '-1 day')",
        params![from, format!("-{days} days")],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(PeriodReport {
        from: from.to_string(),
        to: to.to_string(),
        summary: summary(conn, from, to)?,
        previous: totals(conn, &previous_from, &previous_to)?,
        previous_from,
        previous_to,
        days: by_day(conn, from, to)?,
        hours: by_hour(conn, from, to)?,
    })
}

/// Cuántos productos regresa como máximo el reporte de productos.
const MAX_PRODUCTS: i64 = 500;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductRow {
    /// `None` para "artículo varios" (sin producto registrado).
    pub product_id: Option<i64>,
    pub name: String,
    pub category: Option<String>,
    pub color: Option<String>,
    /// piece | kg | service
    pub unit: String,
    /// Cantidad vendida en milésimas (piezas o kilos).
    pub qty_milli: i64,
    pub total_cents: i64,
    /// En cuántas ventas apareció.
    pub sale_count: i64,
    /// Ganancia aproximada con el costo que tiene HOY el producto. `None`
    /// si no tiene costo capturado.
    pub profit_cents: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRow {
    /// `None`: productos sin categoría o artículos varios.
    pub name: Option<String>,
    pub color: Option<String>,
    pub total_cents: i64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Profit {
    /// Lo vendido de productos que sí tienen costo.
    pub with_cost_cents: i64,
    /// Lo que costaron esos productos (con el costo de hoy).
    pub cost_cents: i64,
    /// Ganancia aproximada: lo vendido con costo menos su costo.
    pub profit_cents: i64,
    /// Lo vendido de productos SIN costo (no entra en la ganancia).
    pub without_cost_cents: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductsReport {
    /// De más a menos vendido en dinero.
    pub products: Vec<ProductRow>,
    pub categories: Vec<CategoryRow>,
    pub profit: Profit,
}

/// Qué productos se vendieron más en el periodo, por categoría, y la
/// ganancia aproximada. Solo cuentan las ventas cobradas (no canceladas).
/// La ganancia usa el costo que tiene hoy cada producto: no se guarda el
/// costo de cada venta.
pub fn products(conn: &Connection, from: &str, to: &str) -> AppResult<ProductsReport> {
    check_period(conn, from, to)?;
    let products = product_rows(conn, from, to, None)?;

    let mut stmt = conn.prepare(
        "SELECT c.name, c.color, SUM(i.line_total_cents)
         FROM sale_items i
         JOIN sales s ON s.id = i.sale_id
         LEFT JOIN products p ON p.id = i.product_id
         LEFT JOIN categories c ON c.id = p.category_id
         WHERE s.status = 'completed' AND date(s.completed_at, 'localtime') BETWEEN ?1 AND ?2
         GROUP BY c.id
         ORDER BY 3 DESC",
    )?;
    let rows = stmt.query_map([from, to], |r| {
        Ok(CategoryRow { name: r.get(0)?, color: r.get(1)?, total_cents: r.get(2)? })
    })?;
    let categories = rows.collect::<Result<_, _>>()?;

    // La ganancia se suma de todos los renglones (no solo de los primeros
    // `MAX_PRODUCTS`), producto por producto como en la lista.
    let profit = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN cost IS NOT NULL THEN total END), 0),
                COALESCE(SUM(CASE WHEN cost IS NOT NULL THEN (qty * cost + 500) / 1000 END), 0),
                COALESCE(SUM(CASE WHEN cost IS NULL THEN total END), 0)
         FROM (SELECT p.cost_cents AS cost, SUM(i.qty_milli) AS qty, SUM(i.line_total_cents) AS total
               FROM sale_items i
               JOIN sales s ON s.id = i.sale_id
               LEFT JOIN products p ON p.id = i.product_id
               WHERE s.status = 'completed' AND date(s.completed_at, 'localtime') BETWEEN ?1 AND ?2
               GROUP BY i.product_id, CASE WHEN i.product_id IS NULL THEN i.name_snapshot END)",
        [from, to],
        |r| {
            let (with_cost_cents, cost_cents, without_cost_cents): (i64, i64, i64) = (r.get(0)?, r.get(1)?, r.get(2)?);
            Ok(Profit { with_cost_cents, cost_cents, profit_cents: with_cost_cents - cost_cents, without_cost_cents })
        },
    )?;
    Ok(ProductsReport { products, categories, profit })
}

/// Lo vendido de cada producto en el periodo, de más a menos dinero. Con
/// `tag_id`, solo los productos que llevan hoy esa etiqueta.
fn product_rows(conn: &Connection, from: &str, to: &str, tag_id: Option<i64>) -> AppResult<Vec<ProductRow>> {
    let mut stmt = conn.prepare(
        "SELECT i.product_id, COALESCE(p.name, MAX(i.name_snapshot)), c.name, c.color,
                COALESCE(p.unit, 'piece'), SUM(i.qty_milli), SUM(i.line_total_cents),
                COUNT(DISTINCT i.sale_id),
                CASE WHEN p.cost_cents IS NULL THEN NULL
                     ELSE SUM(i.line_total_cents) - (SUM(i.qty_milli) * p.cost_cents + 500) / 1000 END
         FROM sale_items i
         JOIN sales s ON s.id = i.sale_id
         LEFT JOIN products p ON p.id = i.product_id
         LEFT JOIN categories c ON c.id = p.category_id
         WHERE s.status = 'completed' AND date(s.completed_at, 'localtime') BETWEEN ?1 AND ?2
           AND (?4 IS NULL OR i.product_id IN (SELECT product_id FROM product_tags WHERE tag_id = ?4))
         GROUP BY i.product_id, CASE WHEN i.product_id IS NULL THEN i.name_snapshot END
         ORDER BY 7 DESC, 2
         LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![from, to, MAX_PRODUCTS, tag_id], |r| {
        Ok(ProductRow {
            product_id: r.get(0)?,
            name: r.get(1)?,
            category: r.get(2)?,
            color: r.get(3)?,
            unit: r.get(4)?,
            qty_milli: r.get(5)?,
            total_cents: r.get(6)?,
            sale_count: r.get(7)?,
            profit_cents: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Lo vendido de una etiqueta (D56). Las cantidades van separadas porque no
/// se pueden sumar piezas con kilos.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TagRow {
    pub id: i64,
    pub name: String,
    pub total_cents: i64,
    pub piece_milli: i64,
    pub kg_milli: i64,
    pub service_milli: i64,
    /// En cuántas ventas apareció al menos un producto con la etiqueta.
    pub sale_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TagsReport {
    /// Todas las etiquetas, también las que no vendieron, de más a menos
    /// dinero. Un producto cuenta en cada una de las suyas, así que
    /// sumarlas puede dar más que lo vendido.
    pub tags: Vec<TagRow>,
    /// Todo lo vendido en el periodo, con o sin etiqueta.
    pub total_cents: i64,
    /// Lo vendido de productos sin ninguna etiqueta.
    pub untagged_cents: i64,
}

/// Cuánto se vendió de cada etiqueta en el periodo. Usa las etiquetas que
/// tienen HOY los productos, así que cuentan también las ventas anteriores a
/// ponerlas.
pub fn tags(conn: &Connection, from: &str, to: &str) -> AppResult<TagsReport> {
    check_period(conn, from, to)?;
    let mut stmt = conn.prepare(
        "WITH sold AS (
             SELECT i.product_id, i.sale_id, i.qty_milli, i.line_total_cents, p.unit
             FROM sale_items i
             JOIN sales s ON s.id = i.sale_id
             JOIN products p ON p.id = i.product_id
             WHERE s.status = 'completed' AND date(s.completed_at, 'localtime') BETWEEN ?1 AND ?2
         )
         SELECT t.id, t.name, COALESCE(SUM(sold.line_total_cents), 0),
                COALESCE(SUM(CASE WHEN sold.unit = 'piece' THEN sold.qty_milli END), 0),
                COALESCE(SUM(CASE WHEN sold.unit = 'kg' THEN sold.qty_milli END), 0),
                COALESCE(SUM(CASE WHEN sold.unit = 'service' THEN sold.qty_milli END), 0),
                COUNT(DISTINCT sold.sale_id)
         FROM tags t
         LEFT JOIN product_tags pt ON pt.tag_id = t.id
         LEFT JOIN sold ON sold.product_id = pt.product_id
         GROUP BY t.id
         ORDER BY 3 DESC, t.match_key",
    )?;
    let rows = stmt.query_map([from, to], |r| {
        Ok(TagRow {
            id: r.get(0)?,
            name: r.get(1)?,
            total_cents: r.get(2)?,
            piece_milli: r.get(3)?,
            kg_milli: r.get(4)?,
            service_milli: r.get(5)?,
            sale_count: r.get(6)?,
        })
    })?;
    let tags = rows.collect::<Result<_, _>>()?;
    let (total_cents, untagged_cents) = conn.query_row(
        "SELECT COALESCE(SUM(i.line_total_cents), 0),
                COALESCE(SUM(CASE WHEN NOT EXISTS (SELECT 1 FROM product_tags pt WHERE pt.product_id = i.product_id)
                                  THEN i.line_total_cents END), 0)
         FROM sale_items i JOIN sales s ON s.id = i.sale_id
         WHERE s.status = 'completed' AND date(s.completed_at, 'localtime') BETWEEN ?1 AND ?2",
        [from, to],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(TagsReport { tags, total_cents, untagged_cents })
}

/// Los productos de una etiqueta que se vendieron en el periodo.
pub fn tag_products(conn: &Connection, from: &str, to: &str, tag_id: i64) -> AppResult<Vec<ProductRow>> {
    check_period(conn, from, to)?;
    product_rows(conn, from, to, Some(tag_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::modules::inventory::{self, demo};
    use crate::modules::sales::{checkout, history, CurrentSale};

    fn today(conn: &Connection) -> String {
        conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn el_reporte_suma_solo_las_ventas_cobradas_del_periodo() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        checkout::complete_cash_sale(&mut conn, &sale, a.price_cents).unwrap();
        checkout::complete_cash_sale(&mut conn, &sale, a.price_cents).unwrap();
        let third = checkout::complete_cash_sale(&mut conn, &sale, a.price_cents).unwrap();
        history::cancel(&mut conn, third.sale_id, "Me equivoqué al cobrar").unwrap();

        let day = today(&conn);
        let r = period(&conn, &day, &day).unwrap();
        assert_eq!(r.summary.sale_count, 2);
        assert_eq!(r.summary.total_cents, 2 * a.price_cents);
        assert_eq!(r.summary.average_cents, a.price_cents);
        assert_eq!(r.summary.cash_cents, 2 * a.price_cents);
        assert_eq!(r.summary.card_cents, 0);
        assert_eq!(r.summary.cancelled_count, 1);
        assert_eq!(r.summary.cancelled_cents, a.price_cents);
        assert_eq!(r.summary.days_with_sales, 1);
        assert_eq!(r.days.len(), 1);
        assert_eq!(r.days[0].total_cents, 2 * a.price_cents);
        assert_eq!(r.hours.len(), 24);
        assert_eq!(r.hours.iter().map(|h| h.sale_count).sum::<i64>(), 2);
        assert_eq!(r.previous, Totals { total_cents: 0, sale_count: 0, days_with_sales: 0 });
        assert_eq!(r.previous_to, r.previous_from);
    }

    #[test]
    fn fechas_malas_se_rechazan() {
        let conn = open_in_memory();
        assert!(period(&conn, "2026-02-30", "2026-03-01").is_err());
        assert!(period(&conn, "ayer", "2026-03-01").is_err());
        assert!(period(&conn, "2026-03-02", "2026-03-01").is_err());
        assert!(period(&conn, "2024-01-01", "2026-03-01").is_err());
        let r = period(&conn, "2026-02-27", "2026-03-02").unwrap();
        // Rellena los días sin ventas, también el cambio de mes.
        let days: Vec<_> = r.days.iter().map(|d| d.date.as_str()).collect();
        assert_eq!(days, ["2026-02-27", "2026-02-28", "2026-03-01", "2026-03-02"]);
        assert_eq!(r.days[2].weekday, 0);
        assert_eq!((r.previous_from.as_str(), r.previous_to.as_str()), ("2026-02-23", "2026-02-26"));
    }

    #[test]
    fn el_mes_de_prueba_cuadra_con_los_cortes_y_el_inventario() {
        let mut conn = open_in_memory();
        sample::fill(&mut conn).unwrap();
        assert_eq!(sample::DAYS, 30);

        let to = today(&conn);
        let from: String = conn.query_row("SELECT date(?1, '-30 days')", [&to], |r| r.get(0)).unwrap();
        let r = period(&conn, &from, &to).unwrap();
        assert_eq!(r.days.len(), 31);
        assert!(r.summary.sale_count > 800, "{}", r.summary.sale_count);
        assert!(r.summary.cancelled_count > 0);
        assert_eq!(r.summary.total_cents, r.summary.cash_cents);
        // Solo hay ventas de 8 a 20 h.
        assert!(r.hours.iter().all(|h| (8..=20).contains(&h.hour) || h.sale_count == 0));

        // Los 30 días pasados quedaron con su corte; lo esperado en cada
        // corte es lo cobrado ese día.
        let closed: i64 = conn
            .query_row("SELECT COUNT(*) FROM cash_sessions WHERE closed_at IS NOT NULL", [], |r| r.get(0))
            .unwrap();
        assert_eq!(closed, 30);
        let expected: i64 = conn
            .query_row("SELECT SUM(expected_cash_cents) FROM cash_sessions", [], |r| r.get(0))
            .unwrap();
        let today_cash = r.days.last().unwrap().total_cents;
        assert_eq!(expected, r.summary.total_cents - today_cash);

        // La existencia es la suma de sus movimientos y no quedó negativa.
        let bad: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM products p WHERE barcode LIKE '200%' AND (stock_milli < 0 OR stock_milli !=
                   (SELECT SUM(qty_milli) FROM stock_movements m WHERE m.product_id = p.id))",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(bad, 0);
        // Cada venta cobrada tiene su pago y sus partidas suman el total.
        let mismatched: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sales s WHERE total_cents !=
                   (SELECT SUM(line_total_cents) FROM sale_items i WHERE i.sale_id = s.id)
                 OR total_cents != (SELECT SUM(amount_cents) FROM payments p WHERE p.sale_id = s.id)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(mismatched, 0);
    }

    #[test]
    fn los_pesos_del_mes_de_prueba_cubren_todo_el_catalogo() {
        assert_eq!(demo::DEMO_PRODUCTS.len(), 32);
    }

    #[test]
    fn productos_mas_vendidos_por_categoria_y_ganancia() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let a = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[0].barcode).unwrap().unwrap();
        let b = inventory::find_by_barcode(&conn, demo::DEMO_PRODUCTS[25].barcode).unwrap().unwrap();
        // Solo el primero tiene costo.
        conn.execute("UPDATE products SET cost_cents = ?2 WHERE id = ?1", params![a.id, a.price_cents - 500]).unwrap();

        let mut sale = CurrentSale::default();
        sale.add_product(&a).unwrap();
        sale.add_product(&a).unwrap();
        sale.add_product(&b).unwrap();
        let total = 2 * a.price_cents + b.price_cents;
        checkout::complete_cash_sale(&mut conn, &sale, total).unwrap();
        // Una cancelada no cuenta.
        let gone = checkout::complete_cash_sale(&mut conn, &sale, total).unwrap();
        history::cancel(&mut conn, gone.sale_id, "Me equivoqué al cobrar").unwrap();

        let day = today(&conn);
        let r = products(&conn, &day, &day).unwrap();
        assert_eq!(r.products.len(), 2);
        let first = r.products.iter().find(|p| p.product_id == Some(a.id)).unwrap();
        assert_eq!(first.qty_milli, 2000);
        assert_eq!(first.total_cents, 2 * a.price_cents);
        assert_eq!(first.sale_count, 1);
        assert_eq!(first.profit_cents, Some(1000));
        assert_eq!(first.category.as_deref(), Some("Bebidas"));
        let second = r.products.iter().find(|p| p.product_id == Some(b.id)).unwrap();
        assert_eq!(second.profit_cents, None);
        assert!(r.products[0].total_cents >= r.products[1].total_cents);

        assert_eq!(r.categories.iter().map(|c| c.total_cents).sum::<i64>(), total);
        assert_eq!(
            r.profit,
            Profit {
                with_cost_cents: 2 * a.price_cents,
                cost_cents: 2 * (a.price_cents - 500),
                profit_cents: 1000,
                without_cost_cents: b.price_cents,
            }
        );
    }

    #[test]
    fn ventas_por_etiqueta() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let find = |conn: &Connection, i: usize| {
            inventory::find_by_barcode(conn, demo::DEMO_PRODUCTS[i].barcode).unwrap().unwrap()
        };
        let (cola, water, pen) = (find(&conn, 0), find(&conn, 2), find(&conn, 27));
        let mut sale = CurrentSale::default();
        for p in [&cola, &cola, &water, &pen] {
            sale.add_product(p).unwrap();
        }
        let total = 2 * cola.price_cents + water.price_cents + pen.price_cents;
        checkout::complete_cash_sale(&mut conn, &sale, total).unwrap();
        // Una cancelada no cuenta.
        let gone = checkout::complete_cash_sale(&mut conn, &sale, total).unwrap();
        history::cancel(&mut conn, gone.sale_id, "Me equivoqué al cobrar").unwrap();

        // Se etiqueta DESPUÉS de vender: esas ventas también cuentan.
        let mut tag = |name: &str, ids: &[i64]| match inventory::tags::save(&mut conn, None, name, false).unwrap() {
            inventory::tags::SaveTag::Saved { tag } => {
                inventory::tags::set_products(&mut conn, tag.id, ids, &[]).unwrap();
                tag.id
            }
            other => panic!("{other:?}"),
        };
        let drinks = tag("Bebidas frías", &[cola.id, water.id]);
        let coke = tag("Cola", &[cola.id]);
        tag("Sin ventas", &[]);

        let day = today(&conn);
        let r = tags(&conn, &day, &day).unwrap();
        let rows: Vec<_> = r.tags.iter().map(|t| (t.id, t.total_cents, t.piece_milli, t.sale_count)).collect();
        assert_eq!(rows[0], (drinks, 2 * cola.price_cents + water.price_cents, 3000, 1));
        assert_eq!(rows[1], (coke, 2 * cola.price_cents, 2000, 1));
        assert_eq!((rows.len(), rows[2].1, rows[2].3), (3, 0, 0));
        assert_eq!((r.total_cents, r.untagged_cents), (total, pen.price_cents));

        let sold = tag_products(&conn, &day, &day, drinks).unwrap();
        assert_eq!(sold.iter().map(|p| p.product_id.unwrap()).collect::<Vec<_>>(), [cola.id, water.id]);
        // Un producto quitado del catálogo conserva sus ventas en la etiqueta.
        inventory::catalog::deactivate(&conn, cola.id).unwrap();
        assert_eq!(tags(&conn, &day, &day).unwrap().tags[0].total_cents, rows[0].1);
    }

    #[test]
    fn el_mes_de_prueba_tiene_productos_con_y_sin_costo() {
        let mut conn = open_in_memory();
        sample::fill(&mut conn).unwrap();
        let to = today(&conn);
        let from: String = conn.query_row("SELECT date(?1, '-30 days')", [&to], |r| r.get(0)).unwrap();
        let r = products(&conn, &from, &to).unwrap();
        let total = period(&conn, &from, &to).unwrap().summary.total_cents;
        assert_eq!(r.products.iter().map(|p| p.total_cents).sum::<i64>(), total);
        assert_eq!(r.profit.with_cost_cents + r.profit.without_cost_cents, total);
        assert!(r.profit.profit_cents > 0 && r.profit.without_cost_cents > 0);
        assert!(r.products.iter().any(|p| p.profit_cents.is_none()));
    }
}
