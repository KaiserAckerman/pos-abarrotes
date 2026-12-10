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

/// Enciende o apaga un módulo opcional (Configuración → Módulos). Solo
/// acepta módulos que ya existen en `settings` (sembrados en 0002).
pub fn set_feature(conn: &Connection, key: &str, on: bool) -> AppResult<()> {
    let changed = conn.execute(
        "UPDATE settings SET value = ?2 WHERE key = 'feature.' || ?1",
        rusqlite::params![key, if on { "true" } else { "false" }],
    )?;
    if changed == 0 {
        return Err(crate::error::AppError::User("Ese módulo no existe.".into()));
    }
    Ok(())
}

/// Navegador que dice ser la ventana de WhatsApp (`whatsapp.user_agent`).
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn features_start_turned_off() {
        let conn = open_in_memory();
        let f = features(&conn).unwrap();
        assert_eq!(f.get("printing"), Some(&false));
        assert_eq!(f.get("mercadopago"), Some(&false));
    }

    #[test]
    fn set_feature_enciende_y_rechaza_desconocidos() {
        let conn = open_in_memory();
        set_feature(&conn, "printing", true).unwrap();
        assert_eq!(features(&conn).unwrap().get("printing"), Some(&true));
        set_feature(&conn, "printing", false).unwrap();
        assert_eq!(features(&conn).unwrap().get("printing"), Some(&false));
        assert!(set_feature(&conn, "inventado", true).is_err());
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
}
