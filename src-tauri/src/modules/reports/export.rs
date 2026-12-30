//! "Descargar en Excel" de Reportes (D45): un archivo .xlsx con lo del
//! periodo, en varias hojas, para revisarlo en Excel o dárselo al contador.
//!
//! - Resumen, Por día, Ventas (cada venta, también las canceladas),
//!   Productos, Etiquetas (si hay, D56) y Cortes.
//! - Los importes se guardan en la base en centavos; aquí se escriben como
//!   pesos con formato de moneda, porque es lo que se lee en Excel. Es solo
//!   para mostrar: nada de esto vuelve al programa.

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use rust_xlsxwriter::{Format, FormatAlign, Workbook, Worksheet, XlsxError};

use super::{period, products, tags};
use crate::error::{AppError, AppResult};
use crate::modules::sales::closing;

const MONEY: &str = "$#,##0.00";

fn xlsx(e: XlsxError) -> AppError {
    tracing::error!(error = ?e, "no se pudo armar el archivo de Excel");
    AppError::User("No se pudo armar el archivo de Excel.".into())
}

fn pesos(cents: i64) -> f64 {
    cents as f64 / 100.0
}

/// "2026-12-09T15:04:05Z" ya convertido a la hora de la PC por SQLite.
fn local(conn: &Connection, utc: &str) -> AppResult<(String, String)> {
    Ok(conn.query_row(
        "SELECT date(?1, 'localtime'), strftime('%H:%M', ?1, 'localtime')",
        [utc],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

const WEEKDAYS: [&str; 7] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];

struct Formats {
    head: Format,
    money: Format,
    bold: Format,
    bold_money: Format,
}

fn header(sheet: &mut Worksheet, f: &Formats, titles: &[(&str, f64)]) -> Result<(), XlsxError> {
    for (col, (title, width)) in titles.iter().enumerate() {
        sheet.write_string_with_format(0, col as u16, *title, &f.head)?;
        sheet.set_column_width(col as u16, *width)?;
    }
    sheet.set_freeze_panes(1, 0)?;
    Ok(())
}

/// Arma el libro y lo guarda en `dir` como "Reporte <desde> a <hasta>.xlsx"
/// (sin reemplazar uno que ya exista). Devuelve dónde quedó.
pub fn write(conn: &Connection, from: &str, to: &str, dir: &Path) -> AppResult<PathBuf> {
    let report = period(conn, from, to)?;
    let goods = products(conn, from, to)?;
    let tagged = tags(conn, from, to)?;
    let closings = closing::closed_between(conn, from, to)?;

    let f = Formats {
        head: Format::new().set_bold().set_background_color("EBF3FC").set_align(FormatAlign::Center),
        money: Format::new().set_num_format(MONEY),
        bold: Format::new().set_bold(),
        bold_money: Format::new().set_bold().set_num_format(MONEY),
    };
    let mut book = Workbook::new();

    // Resumen
    {
        let s = book.add_worksheet().set_name("Resumen").map_err(xlsx)?;
        s.set_column_width(0, 38).map_err(xlsx)?;
        s.set_column_width(1, 18).map_err(xlsx)?;
        let m = &report.summary;
        let rows: Vec<(&str, Option<i64>, Option<i64>)> = vec![
            ("Total vendido", Some(m.total_cents), None),
            ("Ventas", None, Some(m.sale_count)),
            ("Promedio por venta", Some(m.average_cents), None),
            ("Días con ventas", None, Some(m.days_with_sales)),
            ("Cobrado en efectivo", Some(m.cash_cents), None),
            ("Cobrado con tarjeta", Some(m.card_cents), None),
            ("Ventas canceladas (no cuentan)", None, Some(m.cancelled_count)),
            ("Importe de las canceladas", Some(m.cancelled_cents), None),
            ("Ganancia aproximada (productos con costo)", Some(goods.profit.profit_cents), None),
            ("Vendido de productos sin costo", Some(goods.profit.without_cost_cents), None),
        ];
        s.write_string_with_format(0, 0, format!("Reporte del {from} al {to}"), &f.bold).map_err(xlsx)?;
        for (i, (label, money, count)) in rows.into_iter().enumerate() {
            let row = i as u32 + 2;
            s.write_string(row, 0, label).map_err(xlsx)?;
            if let Some(c) = money {
                s.write_number_with_format(row, 1, pesos(c), &f.money).map_err(xlsx)?;
            }
            if let Some(n) = count {
                s.write_number(row, 1, n as f64).map_err(xlsx)?;
            }
        }
        s.write_string(13, 0, "La ganancia usa el costo que tiene hoy cada producto.").map_err(xlsx)?;
    }

    // Por día
    {
        let s = book.add_worksheet().set_name("Por día").map_err(xlsx)?;
        header(s, &f, &[("Fecha", 14.0), ("Día", 12.0), ("Ventas", 10.0), ("Vendido", 16.0)]).map_err(xlsx)?;
        for (i, d) in report.days.iter().enumerate() {
            let row = i as u32 + 1;
            s.write_string(row, 0, &d.date).map_err(xlsx)?;
            s.write_string(row, 1, WEEKDAYS[d.weekday.rem_euclid(7) as usize]).map_err(xlsx)?;
            s.write_number(row, 2, d.sale_count as f64).map_err(xlsx)?;
            s.write_number_with_format(row, 3, pesos(d.total_cents), &f.money).map_err(xlsx)?;
        }
        let total = report.days.len() as u32 + 1;
        s.write_string_with_format(total, 0, "Total", &f.bold).map_err(xlsx)?;
        s.write_number_with_format(total, 2, report.summary.sale_count as f64, &f.bold).map_err(xlsx)?;
        s.write_number_with_format(total, 3, pesos(report.summary.total_cents), &f.bold_money).map_err(xlsx)?;
    }

    // Ventas (cada una)
    {
        let s = book.add_worksheet().set_name("Ventas").map_err(xlsx)?;
        header(
            s,
            &f,
            &[("Folio", 10.0), ("Fecha", 14.0), ("Hora", 8.0), ("Estado", 12.0), ("Total", 14.0), ("Pago", 14.0), ("Motivo de cancelación", 34.0)],
        )
        .map_err(xlsx)?;
        let mut stmt = conn.prepare(
            "SELECT s.folio, s.completed_at, s.status, s.total_cents, s.cancel_reason,
                    (SELECT group_concat(DISTINCT p.method) FROM payments p WHERE p.sale_id = s.id)
             FROM sales s
             WHERE s.status IN ('completed', 'cancelled') AND date(s.completed_at, 'localtime') BETWEEN ?1 AND ?2
             ORDER BY s.completed_at, s.id",
        )?;
        let rows = stmt.query_map([from, to], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })?;
        for (i, row) in rows.enumerate() {
            let (folio, at, status, total, reason, methods) = row?;
            let (date, time) = local(conn, &at)?;
            let r = i as u32 + 1;
            match folio.parse::<u32>() {
                Ok(n) => s.write_number(r, 0, f64::from(n)).map_err(xlsx)?,
                Err(_) => s.write_string(r, 0, &folio).map_err(xlsx)?,
            };
            s.write_string(r, 1, &date).map_err(xlsx)?;
            s.write_string(r, 2, &time).map_err(xlsx)?;
            s.write_string(r, 3, if status == "cancelled" { "Cancelada" } else { "Cobrada" }).map_err(xlsx)?;
            s.write_number_with_format(r, 4, pesos(total), &f.money).map_err(xlsx)?;
            let pay = methods
                .unwrap_or_default()
                .split(',')
                .map(|m| match m {
                    "cash" => "Efectivo",
                    "card_mp" | "card_manual" => "Tarjeta",
                    "credit" => "Fiado",
                    _ => "",
                })
                .filter(|m| !m.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            s.write_string(r, 5, &pay).map_err(xlsx)?;
            if let Some(reason) = reason {
                s.write_string(r, 6, &reason).map_err(xlsx)?;
            }
        }
    }

    // Productos
    {
        let s = book.add_worksheet().set_name("Productos").map_err(xlsx)?;
        header(
            s,
            &f,
            &[("Producto", 36.0), ("Categoría", 16.0), ("Cantidad", 12.0), ("Unidad", 10.0), ("En ventas", 11.0), ("Vendido", 14.0), ("Ganancia aprox.", 16.0)],
        )
        .map_err(xlsx)?;
        for (i, p) in goods.products.iter().enumerate() {
            let r = i as u32 + 1;
            s.write_string(r, 0, &p.name).map_err(xlsx)?;
            s.write_string(r, 1, p.category.as_deref().unwrap_or(if p.product_id.is_none() { "Artículo varios" } else { "Sin categoría" }))
                .map_err(xlsx)?;
            s.write_number(r, 2, p.qty_milli as f64 / 1000.0).map_err(xlsx)?;
            s.write_string(r, 3, match p.unit.as_str() { "kg" => "kg", "service" => "servicio", _ => "pieza" }).map_err(xlsx)?;
            s.write_number(r, 4, p.sale_count as f64).map_err(xlsx)?;
            s.write_number_with_format(r, 5, pesos(p.total_cents), &f.money).map_err(xlsx)?;
            match p.profit_cents {
                Some(g) => s.write_number_with_format(r, 6, pesos(g), &f.money).map_err(xlsx)?,
                None => s.write_string(r, 6, "Sin costo").map_err(xlsx)?,
            };
        }
    }

    // Etiquetas (D56)
    if !tagged.tags.is_empty() {
        let s = book.add_worksheet().set_name("Etiquetas").map_err(xlsx)?;
        header(
            s,
            &f,
            &[("Etiqueta", 32.0), ("Vendido", 14.0), ("Piezas", 12.0), ("Kilos", 12.0), ("Servicios", 12.0), ("En ventas", 11.0)],
        )
        .map_err(xlsx)?;
        for (i, t) in tagged.tags.iter().enumerate() {
            let r = i as u32 + 1;
            s.write_string(r, 0, &t.name).map_err(xlsx)?;
            s.write_number_with_format(r, 1, pesos(t.total_cents), &f.money).map_err(xlsx)?;
            for (col, milli) in [(2, t.piece_milli), (3, t.kg_milli), (4, t.service_milli)] {
                s.write_number(r, col, milli as f64 / 1000.0).map_err(xlsx)?;
            }
            s.write_number(r, 5, t.sale_count as f64).map_err(xlsx)?;
        }
        let r = tagged.tags.len() as u32 + 1;
        s.write_string(r, 0, "Productos sin etiqueta").map_err(xlsx)?;
        s.write_number_with_format(r, 1, pesos(tagged.untagged_cents), &f.money).map_err(xlsx)?;
        s.write_string(r + 2, 0, "Un producto con varias etiquetas cuenta en cada una: no las sumes entre sí.").map_err(xlsx)?;
    }

    // Cortes
    {
        let s = book.add_worksheet().set_name("Cortes").map_err(xlsx)?;
        header(
            s,
            &f,
            &[
                ("Fecha", 14.0), ("Hora del corte", 14.0), ("Ventas", 10.0), ("Vendido", 14.0), ("Fondo", 12.0),
                ("Efectivo de ventas", 18.0), ("Entradas", 12.0), ("Salidas", 12.0), ("Debía haber", 14.0),
                ("Se contó", 14.0), ("Diferencia", 14.0), ("Nota", 30.0),
            ],
        )
        .map_err(xlsx)?;
        for (i, c) in closings.iter().rev().enumerate() {
            let r = i as u32 + 1;
            let (date, time) = local(conn, &c.closed_at)?;
            let t = &c.totals;
            s.write_string(r, 0, &date).map_err(xlsx)?;
            s.write_string(r, 1, &time).map_err(xlsx)?;
            s.write_number(r, 2, t.sale_count as f64).map_err(xlsx)?;
            for (col, cents) in [
                (3, t.total_cents),
                (4, t.opening_cash_cents),
                (5, t.cash_sales_cents),
                (6, t.cash_in_cents),
                (7, t.cash_out_cents),
                (8, t.expected_cash_cents),
                (9, c.counted_cash_cents),
                (10, c.difference_cents),
            ] {
                s.write_number_with_format(r, col, pesos(cents), &f.money).map_err(xlsx)?;
            }
            if let Some(note) = &c.note {
                s.write_string(r, 11, note).map_err(xlsx)?;
            }
        }
    }

    std::fs::create_dir_all(dir)?;
    let path = crate::modules::printing::unique_path(dir, &format!("Reporte {from} a {to}.xlsx"), |_| false);
    book.save(&path).map_err(xlsx)?;
    tracing::info!(?path, "reporte guardado en Excel");
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::modules::reports::sample;

    #[test]
    fn el_excel_del_mes_de_prueba_se_guarda_y_no_reemplaza_otro() {
        let mut conn = open_in_memory();
        sample::fill(&mut conn).unwrap();
        let to: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0)).unwrap();
        let from: String = conn.query_row("SELECT date(?1, '-30 days')", [&to], |r| r.get(0)).unwrap();
        let dir = std::env::temp_dir().join(format!("pos-test-excel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let first = write(&conn, &from, &to, &dir).unwrap();
        let second = write(&conn, &from, &to, &dir).unwrap();
        assert_ne!(first, second);
        assert!(first.file_name().unwrap().to_string_lossy().starts_with("Reporte "));
        // Es un .xlsx de verdad (un zip con sus hojas).
        let bytes = std::fs::read(&first).unwrap();
        assert_eq!(&bytes[..2], b"PK");
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert!(zip.by_name("xl/worksheets/sheet6.xml").is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
