//! Configuración clave-valor y feature flags (módulos que se activan o apagan).

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension};

use crate::error::AppResult;

/// Devuelve los módulos opcionales y si están encendidos.
/// La clave `feature.printing` se devuelve como `printing`.
pub fn features(conn: &Connection) -> AppResult<BTreeMap<String, bool>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings WHERE key LIKE 'feature.%'")?;
    let rows = stmt.query_map([], |r| {
        let key: String = r.get(0)?;
        let value: String = r.get(1)?;
        Ok((key.trim_start_matches("feature.").to_string(), value == "true"))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Navegador que dice ser la pestaña de WhatsApp (`whatsapp.user_agent`).
/// Vacío = el del navegador interno, que WhatsApp Web acepta. Solo se toca
/// por soporte si algún día lo rechaza.
pub fn whatsapp_user_agent(conn: &Connection) -> AppResult<Option<String>> {
    let value: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = 'whatsapp.user_agent'", [], |r| r.get(0))
        .optional()?;
    Ok(value.filter(|v| !v.trim().is_empty()))
}

/// Volumen de los sonidos (0 a 100). Si falta o no es número, 70.
pub fn sound_volume(conn: &Connection) -> AppResult<i64> {
    let value: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = 'sound.volume'", [], |r| r.get(0))
        .optional()?;
    Ok(value.and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(70).clamp(0, 100))
}

/// Fondo con el que se abre cada caja nueva (D28). Si falta o no es
/// número, 0.
pub fn default_float_cents(conn: &Connection) -> AppResult<i64> {
    let value: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = 'cash.default_float_cents'", [], |r| r.get(0))
        .optional()?;
    Ok(value.and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0).max(0))
}

/// Guarda el fondo de cada día.
pub fn set_default_float_cents(conn: &Connection, cents: i64) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES ('cash.default_float_cents', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [cents.to_string()],
    )?;
    Ok(())
}

/// Impresora elegida la última vez (`printing.printer`, D46).
pub const PRINTER: &str = "printing.printer";
/// Escáner elegido la última vez (`scanner.device`, D46).
pub const SCANNER: &str = "scanner.device";

/// Lee un valor de texto. Vacío cuenta como que no hay.
pub fn text(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    let value: Option<String> =
        conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
    Ok(value.filter(|v| !v.trim().is_empty()))
}

/// Guarda un valor de texto.
pub fn set_text(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn mercadopago_empieza_apagado_y_reportes_siempre_esta() {
        let conn = open_in_memory();
        let f = features(&conn).unwrap();
        assert_eq!(f.get("mercadopago"), Some(&false));
        // Migración 0009 (D43).
        assert_eq!(f.get("reports"), Some(&true));
    }

    #[test]
    fn printing_y_whatsapp_siempre_encendidos() {
        // Migración 0006 (D36).
        let conn = open_in_memory();
        let f = features(&conn).unwrap();
        assert_eq!(f.get("printing"), Some(&true));
        assert_eq!(f.get("whatsapp"), Some(&true));
        assert_eq!(whatsapp_user_agent(&conn).unwrap(), None);
    }

    #[test]
    fn sound_volume_has_a_safe_default() {
        let conn = open_in_memory();
        assert_eq!(sound_volume(&conn).unwrap(), 70);
        conn.execute("UPDATE settings SET value = 'mucho' WHERE key = 'sound.volume'", []).unwrap();
        assert_eq!(sound_volume(&conn).unwrap(), 70);
        conn.execute("UPDATE settings SET value = '250' WHERE key = 'sound.volume'", []).unwrap();
        assert_eq!(sound_volume(&conn).unwrap(), 100);
    }

    #[test]
    fn recuerda_impresora_y_escaner() {
        let conn = open_in_memory();
        assert_eq!(text(&conn, PRINTER).unwrap(), None);
        set_text(&conn, PRINTER, "Multifuncional").unwrap();
        set_text(&conn, PRINTER, "Otra").unwrap();
        assert_eq!(text(&conn, PRINTER).unwrap().as_deref(), Some("Otra"));
        set_text(&conn, SCANNER, " ").unwrap();
        assert_eq!(text(&conn, SCANNER).unwrap(), None);
    }
}
