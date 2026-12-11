//! Conexión a SQLite y migraciones.
//!
//! - Un solo archivo `pos.db` en la carpeta de datos de la app.
//! - Modo WAL, `synchronous = FULL` y llaves foráneas activadas.
//! - Antes de aplicar migraciones pendientes se hace un respaldo automático
//!   en `backups/` (regla: las migraciones nunca destruyen datos).

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use rusqlite::Connection;
use rusqlite_migration::{Migrations, M};

use crate::error::AppResult;

/// Lista ordenada de migraciones. Para cambiar el esquema se AGREGA un archivo
/// nuevo al final (0003_..., 0004_...). Nunca se edita una que ya salió.
const MIGRATION_FILES: &[&str] = &[
    include_str!("../../migrations/0001_initial.sql"),
    include_str!("../../migrations/0002_seed.sql"),
    include_str!("../../migrations/0003_draft_sale.sql"),
    include_str!("../../migrations/0004_stock_movements_by_sale.sql"),
    include_str!("../../migrations/0005_cash_count.sql"),
    include_str!("../../migrations/0006_printing_always_on.sql"),
    include_str!("../../migrations/0007_print_job_sender.sql"),
    include_str!("../../migrations/0008_print_job_status.sql"),
];

static MIGRATIONS: LazyLock<Migrations<'static>> =
    LazyLock::new(|| Migrations::new(MIGRATION_FILES.iter().map(|sql| M::up(sql)).collect()));

/// Estado compartido con los comandos de Tauri.
pub struct Db {
    pub conn: Mutex<Connection>,
    pub path: PathBuf,
}

/// Abre (o crea) la base de datos, hace respaldo si hay migraciones
/// pendientes y las aplica.
pub fn open(data_dir: &Path) -> AppResult<Db> {
    std::fs::create_dir_all(data_dir)?;
    let path = data_dir.join("pos.db");
    let existed = path.exists();

    let mut conn = Connection::open(&path)?;
    configure(&conn)?;

    let current = schema_version(&conn)?;
    let latest = latest_version();
    if existed && current > 0 && current < latest {
        let backup = backup_to(&conn, &data_dir.join("backups"), "antes-de-migrar")?;
        tracing::info!(?backup, current, latest, "respaldo previo a migración");
    }

    MIGRATIONS.to_latest(&mut conn)?;
    tracing::info!(?path, version = latest, "base de datos lista");

    Ok(Db { conn: Mutex::new(conn), path })
}

/// Ajustes de la conexión que se aplican cada vez que se abre.
pub fn configure(conn: &Connection) -> AppResult<()> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    // FULL: cada venta terminada (y cada cambio del ticket en curso) queda
    // escrita en el disco antes de seguir, aunque se vaya la luz justo
    // después. Con NORMAL, un apagón podía perder la última transacción.
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    Ok(())
}

/// Versión del esquema guardada en la base (PRAGMA user_version).
pub fn schema_version(conn: &Connection) -> AppResult<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

/// Versión a la que llega el esquema con todas las migraciones aplicadas.
pub fn latest_version() -> i64 {
    MIGRATION_FILES.len() as i64
}

/// Aplica las migraciones pendientes (se usa al abrir y después de
/// restaurar un respaldo de una versión anterior).
pub fn migrate(conn: &mut Connection) -> AppResult<()> {
    MIGRATIONS.to_latest(conn)?;
    Ok(())
}

/// Copia consistente de la base con `VACUUM INTO`, con la fecha y hora de la
/// PC en el nombre: `pos-<motivo>-AAAA-MM-DD-HHMMSS.db` (ver
/// `modules::backup`). Devuelve la ruta del respaldo. Si en el mismo segundo
/// ya se hizo uno con el mismo motivo, devuelve ese.
pub fn backup_to(conn: &Connection, dir: &Path, label: &str) -> AppResult<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stamp: String =
        conn.query_row("SELECT strftime('%Y-%m-%d-%H%M%S', 'now', 'localtime')", [], |r| r.get(0))?;
    let file = dir.join(format!("pos-{label}-{stamp}.db"));
    if !file.exists() {
        conn.execute("VACUUM INTO ?1", [file.to_string_lossy()])?;
    }
    Ok(file)
}

/// Deja una base en una versión vieja del esquema (para probar respaldos de
/// versiones anteriores del programa).
#[cfg(test)]
pub fn migrate_to(conn: &mut Connection, version: usize) {
    MIGRATIONS.to_version(conn, version).unwrap();
}

#[cfg(test)]
pub fn open_in_memory() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    MIGRATIONS.to_latest(&mut conn).unwrap();
    conn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_valid() {
        MIGRATIONS.validate().unwrap();
    }

    #[test]
    fn seed_creates_services_and_flags() {
        let conn = open_in_memory();
        let services: i64 = conn
            .query_row("SELECT COUNT(*) FROM products WHERE unit = 'service'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(services, 4);
        let flags: i64 = conn
            .query_row("SELECT COUNT(*) FROM settings WHERE key LIKE 'feature.%'", [], |r| r.get(0))
            .unwrap();
        assert!(flags >= 3);
    }

    #[test]
    fn sales_cannot_be_deleted() {
        let conn = open_in_memory();
        conn.execute("INSERT INTO cash_sessions DEFAULT VALUES", []).unwrap();
        conn.execute("INSERT INTO sales (folio, cash_session_id) VALUES ('1', 1)", []).unwrap();
        assert!(conn.execute("DELETE FROM sales", []).is_err());
    }

    #[test]
    fn open_creates_file_and_backs_up_only_when_upgrading() {
        let dir = std::env::temp_dir().join(format!("pos-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        // Primera vez: base nueva, sin respaldo.
        let db = open(&dir).unwrap();
        assert!(db.path.exists());
        assert_eq!(schema_version(&db.conn.lock().unwrap()).unwrap(), latest_version());
        drop(db);
        assert!(!dir.join("backups").exists());

        // Simulamos una base de la versión anterior y volvemos a abrir: debe respaldar.
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        {
            let mut conn = Connection::open(dir.join("pos.db")).unwrap();
            MIGRATIONS.to_version(&mut conn, latest_version() as usize - 1).unwrap();
        }
        open(&dir).unwrap();
        let backups = std::fs::read_dir(dir.join("backups")).unwrap().count();
        assert_eq!(backups, 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
