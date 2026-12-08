//! Configuración clave-valor y feature flags (módulos que se activan o apagan).

use std::collections::BTreeMap;

use rusqlite::Connection;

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
}
