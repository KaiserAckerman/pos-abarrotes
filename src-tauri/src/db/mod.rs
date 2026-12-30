//! Conexión a SQLite y migraciones.
//!
//! - Un solo archivo `pos.db` en la carpeta de datos de la app.
//! - En el modo de prueba (D43) se abre otro archivo, `pos-prueba.db`, con
//!   ventas inventadas: la base real no se toca.
//! - Modo WAL, `synchronous = FULL` y llaves foráneas activadas.
//! - Antes de aplicar migraciones pendientes se hace un respaldo automático
//!   en `backups/` (regla: las migraciones nunca destruyen datos).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard, RwLock};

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
    include_str!("../../migrations/0009_reports_on.sql"),
    include_str!("../../migrations/0010_mercadopago.sql"),
    include_str!("../../migrations/0011_tags.sql"),
];

/// Archivo de la base real.
pub const DB_FILE: &str = "pos.db";
/// Archivo de la base del modo de prueba (D43).
pub const TEST_DB_FILE: &str = "pos-prueba.db";
/// Si este archivo existe en la carpeta de datos, el programa abre la base
/// de prueba en lugar de la real.
pub const TEST_MODE_MARKER: &str = "modo-prueba";

/// ¿El programa debe abrir la base de prueba?
pub fn test_mode_on(data_dir: &Path) -> bool {
    data_dir.join(TEST_MODE_MARKER).exists()
}

static MIGRATIONS: LazyLock<Migrations<'static>> =
    LazyLock::new(|| Migrations::new(MIGRATION_FILES.iter().map(|sql| M::up(sql)).collect()));

/// Estado compartido con los comandos de Tauri.
pub struct Db {
    pub conn: Mutex<Connection>,
    /// Archivo abierto ahora (cambia al entrar o salir del modo de prueba).
    path: RwLock<PathBuf>,
    /// Está abierta la base del modo de prueba (D43), no la real.
    test_mode: AtomicBool,
}

impl Db {
    pub fn path(&self) -> PathBuf {
        self.path.read().map(|p| p.clone()).unwrap_or_default()
    }
    pub fn test_mode(&self) -> bool {
        self.test_mode.load(Ordering::SeqCst)
    }
}

/// Abre (o crea) la base de datos, hace respaldo si hay migraciones
/// pendientes y las aplica. Abre la de prueba si está la marca.
pub fn open(data_dir: &Path) -> AppResult<Db> {
    let test_mode = test_mode_on(data_dir);
    let (conn, path) = connect(data_dir, test_mode)?;
    Ok(Db { conn: Mutex::new(conn), path: RwLock::new(path), test_mode: AtomicBool::new(test_mode) })
}

fn connect(data_dir: &Path, test_mode: bool) -> AppResult<(Connection, PathBuf)> {
    std::fs::create_dir_all(data_dir)?;
    let path = data_dir.join(if test_mode { TEST_DB_FILE } else { DB_FILE });
    let existed = path.exists();

    let mut conn = Connection::open(&path)?;
    configure(&conn)?;

    let current = schema_version(&conn)?;
    let latest = latest_version();
    if existed && current > 0 && current < latest && !test_mode {
        let backup = backup_to(&conn, &data_dir.join("backups"), "antes-de-migrar")?;
        tracing::info!(?backup, current, latest, "respaldo previo a migración");
    }

    MIGRATIONS.to_latest(&mut conn)?;
    // La base de prueba se llena con un mes de ventas inventadas la primera
    // vez que se abre.
    if test_mode && !existed {
        crate::modules::reports::sample::fill(&mut conn)?;
    }
    tracing::info!(?path, version = latest, test_mode, "base de datos lista");
    Ok((conn, path))
}

/// Entra o sale del modo de prueba SIN cerrar el programa: cambia la
/// conexión por la de la otra base (con el candado tomado, así ningún
/// comando ve una a medias). Al entrar, borra antes la base de prueba
/// vieja para que el mes inventado llegue hasta hoy. La marca queda para
/// que, si se cierra el programa, vuelva a abrir en el mismo modo.
/// Devuelve la conexión nueva con el candado tomado.
pub fn switch_test_mode(db: &Db, on: bool) -> AppResult<MutexGuard<'_, Connection>> {
    let mut conn = db
        .conn
        .lock()
        .map_err(|_| crate::error::AppError::User("La base de datos está ocupada.".into()))?;
    if on == db.test_mode() {
        return Ok(conn);
    }
    let path = db.path();
    let dir = path.parent().unwrap_or(Path::new("."));
    if on {
        // Estamos en la real: la de prueba no está abierta y se puede borrar.
        for suffix in ["", "-wal", "-shm"] {
            let file = dir.join(format!("{TEST_DB_FILE}{suffix}"));
            if file.exists() {
                std::fs::remove_file(&file)?;
            }
        }
    }
    let (next, next_path) = connect(dir, on)?;
    // Hasta aquí todo salió bien: ahora sí se cambia (la conexión vieja se
    // cierra al soltarla).
    let marker = dir.join(TEST_MODE_MARKER);
    if on {
        std::fs::write(&marker, "Mientras exista este archivo, el programa abre pos-prueba.db (ventas inventadas).\n")?;
    } else if marker.exists() {
        std::fs::remove_file(&marker)?;
    }
    *conn = next;
    if let Ok(mut p) = db.path.write() {
        *p = next_path;
    }
    db.test_mode.store(on, Ordering::SeqCst);
    tracing::warn!(on, "cambio de modo de prueba");
    Ok(conn)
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
        assert!(db.path().exists());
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

    #[test]
    fn el_modo_de_prueba_abre_otra_base_y_no_toca_la_real() {
        let dir = std::env::temp_dir().join(format!("pos-test-prueba-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        // Base real, sin ventas.
        let real = open(&dir).unwrap();
        assert!(!real.test_mode());
        drop(real);
        let real_size = std::fs::metadata(dir.join(DB_FILE)).unwrap().len();

        // Con la marca, abre la de prueba y la llena con el mes inventado.
        std::fs::write(dir.join(TEST_MODE_MARKER), "").unwrap();
        let test = open(&dir).unwrap();
        assert!(test.test_mode());
        assert!(test.path().ends_with(TEST_DB_FILE));
        let sales: i64 = test.conn.lock().unwrap().query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0)).unwrap();
        assert!(sales > 800);
        assert!(crate::modules::backup::local_dir(&test.path()).ends_with("backups-prueba"));
        drop(test);

        // Sin la marca vuelve a la real, que sigue sin ventas.
        std::fs::remove_file(dir.join(TEST_MODE_MARKER)).unwrap();
        let real = open(&dir).unwrap();
        let sales: i64 = real.conn.lock().unwrap().query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0)).unwrap();
        assert_eq!(sales, 0);
        assert!(std::fs::metadata(dir.join(DB_FILE)).unwrap().len() >= real_size);
        drop(real);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn entrar_y_salir_del_modo_de_prueba_sin_cerrar_el_programa() {
        let dir = std::env::temp_dir().join(format!("pos-test-cambio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let count = |db: &Db| -> i64 {
            db.conn.lock().unwrap().query_row("SELECT COUNT(*) FROM sales", [], |r| r.get(0)).unwrap()
        };

        let db = open(&dir).unwrap();
        assert_eq!(count(&db), 0);

        drop(switch_test_mode(&db, true).unwrap());
        assert!(db.test_mode());
        assert!(db.path().ends_with(TEST_DB_FILE));
        assert!(dir.join(TEST_MODE_MARKER).exists());
        assert!(count(&db) > 800);

        drop(switch_test_mode(&db, false).unwrap());
        assert!(!db.test_mode());
        assert!(db.path().ends_with(DB_FILE));
        assert!(!dir.join(TEST_MODE_MARKER).exists());
        assert_eq!(count(&db), 0);

        // Volver a entrar borra la base de prueba vieja y la arma de nuevo.
        drop(switch_test_mode(&db, true).unwrap());
        assert!(count(&db) > 800);
        drop(switch_test_mode(&db, false).unwrap());
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
