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

/// Volumen de los sonidos (0 a 100). Si falta o no es número, 70.
pub fn sound_volume(conn: &Connection) -> AppResult<i64> {
    let value: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = 'sound.volume'", [], |r| r.get(0))
        .optional()?;
    Ok(value.and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(70).clamp(0, 100))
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
    fn sound_volume_has_a_safe_default() {
        let conn = open_in_memory();
        assert_eq!(sound_volume(&conn).unwrap(), 70);
        conn.execute("UPDATE settings SET value = 'mucho' WHERE key = 'sound.volume'", []).unwrap();
        assert_eq!(sound_volume(&conn).unwrap(), 70);
        conn.execute("UPDATE settings SET value = '250' WHERE key = 'sound.volume'", []).unwrap();
        assert_eq!(sound_volume(&conn).unwrap(), 100);
    }
}
