//! Respaldos de la base de datos (etapa 1.7, D30).
//!
//! - Cada respaldo es una copia completa de `pos.db` hecha con `VACUUM INTO`
//!   (`db::backup_to`), llamada `pos-<motivo>-AAAA-MM-DD-HHMMSS.db` con la
//!   fecha y hora de la PC, en la carpeta `backups/` junto a la base.
//! - Motivos: `diario` (el primero del día, al abrir el programa o si sigue
//!   abierto al cambiar el día), `corte` (al cerrar caja), `manual` ("Hacer
//!   respaldo ahora"), `antes-de-migrar`, `antes-de-cargar-catalogo` y
//!   `antes-de-restaurar`.
//! - Si hay carpeta en la nube (Google Drive para escritorio, OneDrive...),
//!   cada respaldo se copia también a su subcarpeta `Respaldos POS`. La copia
//!   se hace fuera del candado de la base, porque puede tardar.
//! - Retención: de `diario` y `corte` se guardan los últimos 30 (ajuste
//!   `backup.keep_daily`) más el último de cada mes; de los demás motivos,
//!   los últimos 10. Solo se borran archivos con el nombre de arriba; lo
//!   demás que haya en la carpeta no se toca.
//! - Restaurar reemplaza el contenido de la base con el de un respaldo (API
//!   de backup de SQLite, sin cerrar la conexión). Antes guarda un respaldo
//!   `antes-de-restaurar`, así que restaurar también se puede deshacer.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde::Serialize;

use crate::db::{self, Db};
use crate::error::{AppError, AppResult};

/// Subcarpeta que se crea dentro de la carpeta en la nube elegida.
pub const SYNC_SUBDIR: &str = "Respaldos POS";
const SYNC_KEY: &str = "backup.sync_dir";
const KEEP_DAILY_KEY: &str = "backup.keep_daily";
const DEFAULT_KEEP_DAILY: usize = 30;
/// De los motivos que no son diarios se guardan los últimos 10.
const KEEP_OTHERS: usize = 10;
/// Motivos que se guardan uno por día y llevan retención de 30 + mensual.
const DAILY_LABELS: &[&str] = &["diario", "corte"];

/// Un respaldo guardado.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupFile {
    pub name: String,
    /// Motivo: `diario`, `corte`, `manual`, `antes-de-migrar`...
    pub label: String,
    /// Fecha y hora en que se hizo, en la hora de la PC
    /// (`AAAA-MM-DDTHH:MM:SS`). Los respaldos anteriores a la 1.7 traen la
    /// hora UTC con `Z` al final.
    pub taken_at: String,
    pub size_bytes: u64,
    /// Está en la carpeta `backups/` de esta PC.
    pub local: bool,
    /// Está en la carpeta en la nube.
    pub synced: bool,
}

/// Nombre de archivo ya leído.
#[derive(Debug, Clone, PartialEq)]
struct Parsed {
    label: String,
    /// `AAAA-MM-DD-HHMMSS`: ordena por fecha.
    key: String,
    taken_at: String,
}

/// Lee `pos-<motivo>-AAAA-MM-DD-HHMMSS.db` (o el formato anterior,
/// `pos-<motivo>-<segundos>.db`). Devuelve `None` si el nombre no es de un
/// respaldo: el motivo solo puede llevar letras minúsculas y guiones, así
/// que un nombre válido nunca trae rutas.
fn parse_name(name: &str) -> Option<Parsed> {
    let stem = name.strip_prefix("pos-")?.strip_suffix(".db")?;
    let valid_label = |l: &str| {
        !l.is_empty() && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_lowercase() || c == '-')
    };
    // Formato actual: "-2026-12-09-181500" son 18 caracteres al final.
    if stem.len() > 18 && stem.is_char_boundary(stem.len() - 18) {
        let (label, tail) = stem.split_at(stem.len() - 18);
        let b = tail.as_bytes();
        let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
        if b[0] == b'-' && b[5] == b'-' && b[8] == b'-' && b[11] == b'-' && digits(1..5) && digits(6..8)
            && digits(9..11) && digits(12..18) && valid_label(label)
        {
            let t = &tail[1..];
            let taken_at = format!("{}T{}:{}:{}", &t[..10], &t[11..13], &t[13..15], &t[15..17]);
            return Some(Parsed { label: label.to_string(), key: t.to_string(), taken_at });
        }
    }
    // Formato anterior a la 1.7: segundos desde 1970 (UTC).
    let (label, secs) = stem.rsplit_once('-')?;
    if secs.len() < 9 || !secs.bytes().all(|c| c.is_ascii_digit()) || !valid_label(label) {
        return None;
    }
    let (key, taken_at) = utc_from_secs(secs.parse().ok()?);
    Some(Parsed { label: label.to_string(), key, taken_at })
}

/// Segundos desde 1970 → (`AAAA-MM-DD-HHMMSS`, `AAAA-MM-DDTHH:MM:SSZ`) en UTC.
fn utc_from_secs(secs: i64) -> (String, String) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Algoritmo "civil from days" de Howard Hinnant.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let (h, mi, s) = (rem / 3600, rem % 3600 / 60, rem % 60);
    (
        format!("{y:04}-{m:02}-{d:02}-{h:02}{mi:02}{s:02}"),
        format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z"),
    )
}

/// Carpeta local de respaldos: `backups/` junto a la base. La base del modo
/// de prueba (D43) usa `backups-prueba/`, para que sus respaldos nunca se
/// mezclen con los reales ni se puedan restaurar en la base real.
pub fn local_dir(db_path: &Path) -> PathBuf {
    let is_test = db_path.file_name().is_some_and(|n| n == crate::db::TEST_DB_FILE);
    db_path.parent().unwrap_or(Path::new(".")).join(if is_test { "backups-prueba" } else { "backups" })
}

/// Ajustes de respaldo que se leen con la base abierta y se usan después,
/// ya sin el candado.
#[derive(Debug, Clone)]
pub struct Policy {
    /// Carpeta en la nube elegida (sin la subcarpeta).
    pub sync_root: Option<PathBuf>,
    pub keep_daily: usize,
}

impl Policy {
    /// Carpeta donde se copian los respaldos: `<carpeta en la nube>/Respaldos POS`.
    pub fn sync_dir(&self) -> Option<PathBuf> {
        self.sync_root.as_ref().map(|r| r.join(SYNC_SUBDIR))
    }
}

fn setting(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
        .optional()?)
}

fn set_setting(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

pub fn policy(conn: &Connection) -> AppResult<Policy> {
    let sync_root = setting(conn, SYNC_KEY)?
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let keep_daily = setting(conn, KEEP_DAILY_KEY)?
        .and_then(|v| v.trim().parse::<usize>().ok())
        .unwrap_or(DEFAULT_KEEP_DAILY)
        .clamp(7, 365);
    Ok(Policy { sync_root, keep_daily })
}

/// Cambia la carpeta en la nube. Vacía: deja de copiar. Revisa que exista y
/// que se pueda escribir en ella (crea `Respaldos POS` y un archivo de
/// prueba que luego quita).
pub fn set_sync_root(conn: &Connection, root: &str) -> AppResult<()> {
    let root = root.trim().trim_matches('"').trim();
    if root.is_empty() {
        return set_setting(conn, SYNC_KEY, "");
    }
    let path = PathBuf::from(root);
    if !path.is_absolute() || !path.is_dir() {
        return Err(AppError::User(
            "No se encontró esa carpeta. Revisa que esté bien escrita y que Google Drive esté abierto.".into(),
        ));
    }
    let dir = path.join(SYNC_SUBDIR);
    let probe = dir.join("prueba-de-escritura.tmp");
    let writable = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(&probe, b"ok"))
        .and_then(|_| std::fs::remove_file(&probe));
    if let Err(e) = writable {
        tracing::warn!(error = ?e, ?dir, "no se puede escribir en la carpeta en la nube");
        return Err(AppError::User("No se pudo guardar nada en esa carpeta. Elige otra.".into()));
    }
    set_setting(conn, SYNC_KEY, &path.to_string_lossy())
}

/// Carpetas en la nube que se encontraron en esta PC, para elegir con un
/// botón: Google Drive para escritorio ("Mi unidad" en alguna letra) y
/// OneDrive.
pub fn suggest_sync_roots() -> Vec<String> {
    let mut found = Vec::new();
    for letter in 'D'..='Z' {
        for name in ["Mi unidad", "My Drive"] {
            let p = PathBuf::from(format!("{letter}:\\{name}"));
            if p.is_dir() {
                found.push(p.to_string_lossy().into_owned());
            }
        }
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        for name in ["Google Drive", "Mi unidad", "My Drive"] {
            let p = Path::new(&home).join(name);
            if p.is_dir() {
                found.push(p.to_string_lossy().into_owned());
            }
        }
    }
    for var in ["OneDrive", "OneDriveConsumer"] {
        if let Some(p) = std::env::var_os(var).map(PathBuf::from) {
            let s = p.to_string_lossy().into_owned();
            if p.is_dir() && !found.contains(&s) {
                found.push(s);
            }
        }
    }
    found
}

/// Fecha de hoy en la PC (`AAAA-MM-DD`).
fn today(conn: &Connection) -> AppResult<String> {
    Ok(conn.query_row("SELECT strftime('%Y-%m-%d', 'now', 'localtime')", [], |r| r.get(0))?)
}

/// Respaldos de una carpeta (nombre, datos leídos del nombre y tamaño).
fn scan(dir: &Path) -> Vec<(String, Parsed, u64)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let parsed = parse_name(&name)?;
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            Some((name, parsed, meta.len()))
        })
        .collect()
}

/// Qué archivos sobran según la retención. Recibe nombres; los que no son
/// respaldos no se cuentan ni se devuelven.
fn select_to_delete(names: &[String], keep_daily: usize) -> Vec<String> {
    let mut by_label: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for name in names {
        if let Some(p) = parse_name(name) {
            by_label.entry(p.label).or_default().push((p.key, name.clone()));
        }
    }
    let mut delete = Vec::new();
    for (label, mut files) in by_label {
        files.sort_by(|a, b| b.cmp(a)); // del más nuevo al más viejo
        let daily = DAILY_LABELS.contains(&label.as_str());
        let keep_n = if daily { keep_daily } else { KEEP_OTHERS };
        let mut months_kept = HashSet::new();
        for (i, (key, name)) in files.iter().enumerate() {
            // El primero que aparece de cada mes es el último de ese mes.
            let newest_of_month = daily && months_kept.insert(key[..7].to_string());
            if i >= keep_n && !newest_of_month {
                delete.push(name.clone());
            }
        }
    }
    delete
}

/// Borra los respaldos que sobran en una carpeta. Devuelve cuántos borró.
pub fn prune(dir: &Path, keep_daily: usize) -> usize {
    let names: Vec<String> = scan(dir).into_iter().map(|(n, _, _)| n).collect();
    let mut removed = 0;
    for name in select_to_delete(&names, keep_daily) {
        match std::fs::remove_file(dir.join(&name)) {
            Ok(()) => removed += 1,
            Err(e) => tracing::warn!(error = ?e, %name, "no se pudo borrar un respaldo viejo"),
        }
    }
    removed
}

/// Copia un respaldo a otra carpeta. Primero con otro nombre y luego lo
/// renombra, para que la nube nunca suba un archivo a medias.
fn copy_to(file: &Path, dir: &Path) -> std::io::Result<()> {
    let name = file.file_name().ok_or_else(|| std::io::Error::other("respaldo sin nombre"))?;
    std::fs::create_dir_all(dir)?;
    let target = dir.join(name);
    let partial = dir.join(format!("{}.part", name.to_string_lossy()));
    std::fs::copy(file, &partial)?;
    std::fs::rename(&partial, &target)
}

/// Después de hacer un respaldo (ya sin el candado de la base): lo copia a
/// la carpeta en la nube y borra los viejos de las dos carpetas. Devuelve
/// `None` si no hay carpeta en la nube, o si se pudo copiar.
pub fn after_backup(file: &Path, policy: &Policy) -> Option<bool> {
    if let Some(local) = file.parent() {
        prune(local, policy.keep_daily);
    }
    let dir = policy.sync_dir()?;
    match copy_to(file, &dir) {
        Ok(()) => {
            prune(&dir, policy.keep_daily);
            Some(true)
        }
        Err(e) => {
            tracing::warn!(error = ?e, ?dir, "no se pudo copiar el respaldo a la carpeta en la nube");
            Some(false)
        }
    }
}

/// Hace un respaldo y lo copia a la nube. El respaldo se hace con el
/// candado; la copia, después de soltarlo.
pub fn create(db: &Db, label: &str) -> AppResult<(PathBuf, Option<bool>)> {
    let (file, policy) = {
        let conn = lock(db)?;
        (db::backup_to(&conn, &local_dir(&db.path()), label)?, policy(&conn)?)
    };
    let copied = after_backup(&file, &policy);
    Ok((file, copied))
}

fn lock(db: &Db) -> AppResult<std::sync::MutexGuard<'_, Connection>> {
    db.conn
        .lock()
        .map_err(|_| AppError::User("La base de datos está ocupada. Cierra y vuelve a abrir el programa.".into()))
}

/// Respaldo diario: si hoy todavía no hay uno, lo hace. Si la carpeta en la
/// nube no tiene el respaldo más nuevo (por ejemplo, porque Google Drive no
/// estaba abierto), lo vuelve a copiar. Se llama al abrir el programa y cada
/// media hora mientras sigue abierto.
pub fn daily_if_needed(db: &Db) -> AppResult<Option<PathBuf>> {
    let dir = local_dir(&db.path());
    let (made, policy) = {
        let conn = lock(db)?;
        let today = today(&conn)?;
        let has_today = scan(&dir).iter().any(|(_, p, _)| p.label == "diario" && p.key.starts_with(&today));
        let made = if has_today { None } else { Some(db::backup_to(&conn, &dir, "diario")?) };
        (made, policy(&conn)?)
    };
    match &made {
        Some(file) => {
            tracing::info!(?file, "respaldo diario");
            after_backup(file, &policy);
        }
        None => {
            if let (Some(sync), Some(newest)) = (policy.sync_dir(), newest(&dir)) {
                if !sync.join(&newest).exists() {
                    after_backup(&dir.join(&newest), &policy);
                }
            }
        }
    }
    Ok(made)
}

/// Nombre del respaldo más nuevo de una carpeta.
fn newest(dir: &Path) -> Option<String> {
    scan(dir).into_iter().max_by(|a, b| a.1.key.cmp(&b.1.key)).map(|(n, _, _)| n)
}

/// Todos los respaldos (de esta PC y de la nube, sin repetir), del más
/// nuevo al más viejo.
pub fn list(local: &Path, sync: Option<&Path>) -> Vec<BackupFile> {
    let mut all: BTreeMap<String, (Parsed, BackupFile)> = BTreeMap::new();
    let mut add = |dir: &Path, is_local: bool| {
        for (name, parsed, size) in scan(dir) {
            let entry = all.entry(name.clone()).or_insert_with(|| {
                let file = BackupFile {
                    name,
                    label: parsed.label.clone(),
                    taken_at: parsed.taken_at.clone(),
                    size_bytes: size,
                    local: false,
                    synced: false,
                };
                (parsed, file)
            });
            if is_local {
                entry.1.local = true;
            } else {
                entry.1.synced = true;
            }
        }
    };
    add(local, true);
    if let Some(sync) = sync {
        add(sync, false);
    }
    let mut files: Vec<(Parsed, BackupFile)> = all.into_values().collect();
    files.sort_by(|a, b| b.0.key.cmp(&a.0.key).then_with(|| b.1.name.cmp(&a.1.name)));
    files.into_iter().map(|(_, f)| f).collect()
}

/// Revisa que un archivo sea un respaldo sano de este programa y que esta
/// versión lo pueda abrir. Devuelve su versión de base de datos.
pub fn validate(path: &Path) -> AppResult<i64> {
    let not_ours = || AppError::User("Ese archivo no es un respaldo del programa. Elige otro.".into());
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(|e| {
            tracing::warn!(error = ?e, ?path, "no se pudo abrir el respaldo");
            AppError::User("No se pudo abrir ese respaldo. Elige otro.".into())
        })?;
    let check: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(|e| {
        tracing::warn!(error = ?e, ?path, "respaldo ilegible");
        not_ours()
    })?;
    if check != "ok" {
        tracing::warn!(%check, ?path, "respaldo dañado");
        return Err(AppError::User("Ese respaldo está dañado. Elige otro.".into()));
    }
    let version = db::schema_version(&conn).map_err(|_| not_ours())?;
    let has_products: bool = conn
        .query_row("SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'products')", [], |r| {
            r.get(0)
        })
        .map_err(|_| not_ours())?;
    if version < 1 || !has_products {
        return Err(not_ours());
    }
    if version > db::latest_version() {
        return Err(AppError::User(
            "Ese respaldo es de una versión más nueva del programa. Actualiza el programa antes de restaurarlo.".into(),
        ));
    }
    Ok(version)
}

/// Busca un respaldo por su nombre, primero en esta PC y luego en la nube.
pub fn find(name: &str, local: &Path, sync: Option<&Path>) -> AppResult<PathBuf> {
    if parse_name(name).is_none() {
        return Err(AppError::User("Ese archivo no es un respaldo del programa. Elige otro.".into()));
    }
    std::iter::once(local)
        .chain(sync)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
        .ok_or_else(|| AppError::User("Ya no se encontró ese respaldo. Vuelve a abrir Configuración.".into()))
}

/// Reemplaza el contenido de la base con el de un respaldo (ya confirmado
/// dos veces). Antes guarda un respaldo `antes-de-restaurar` en `local`. Si
/// el respaldo es de una versión anterior, se le aplican las migraciones. La
/// carpeta en la nube elegida se conserva aunque el respaldo no la tenga.
/// Devuelve la ruta del respaldo `antes-de-restaurar`.
pub fn restore(conn: &mut Connection, source: &Path, local: &Path) -> AppResult<PathBuf> {
    validate(source)?;
    let sync_root = setting(conn, SYNC_KEY)?;
    let safety = db::backup_to(conn, local, "antes-de-restaurar")?;

    let replace = |conn: &mut Connection, from: &Path| -> AppResult<()> {
        conn.restore(rusqlite::MAIN_DB, from, None::<fn(rusqlite::backup::Progress)>)?;
        db::migrate(conn)?;
        db::configure(conn)?;
        Ok(())
    };
    if let Err(e) = replace(conn, source) {
        tracing::error!(error = ?e, ?source, "falló la restauración; se regresa a como estaba");
        replace(conn, &safety)?;
        return Err(AppError::User("No se pudo restaurar ese respaldo. La información se quedó como estaba.".into()));
    }
    if let Some(root) = sync_root {
        set_setting(conn, SYNC_KEY, &root)?;
    }
    Ok(safety)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pos-backup-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_current_and_old_names() {
        let p = parse_name("pos-corte-2026-12-09-213005.db").unwrap();
        assert_eq!(p.label, "corte");
        assert_eq!(p.key, "2026-12-09-213005");
        assert_eq!(p.taken_at, "2026-12-09T21:30:05");

        let p = parse_name("pos-antes-de-cargar-catalogo-2026-01-31-080000.db").unwrap();
        assert_eq!(p.label, "antes-de-cargar-catalogo");

        // 1765314000 = 2025-12-09 21:00:00 UTC
        let p = parse_name("pos-antes-de-migrar-1765314000.db").unwrap();
        assert_eq!(p.label, "antes-de-migrar");
        assert_eq!(p.key, "2025-12-09-210000");
        assert_eq!(p.taken_at, "2025-12-09T21:00:00Z");
    }

    #[test]
    fn rejects_names_that_are_not_backups() {
        for name in [
            "pos.db",
            "pos-corte-2026-12-09-213005.db-wal",
            "pos-corte-2026-12-09-213005.db.part",
            "pos--2026-12-09-213005.db",
            "pos-../x-2026-12-09-213005.db",
            "pos-Corte-2026-12-09-213005.db",
            "otro-corte-2026-12-09-213005.db",
            "pos-corte-12.db",
            "notas.txt",
        ] {
            assert!(parse_name(name).is_none(), "{name}");
        }
    }

    #[test]
    fn retention_keeps_recent_daily_and_one_per_month() {
        // 40 respaldos diarios: del 1 de enero al 9 de febrero de 2026.
        let mut list = Vec::new();
        for day in 1..=40 {
            let (m, d) = if day <= 31 { (1, day) } else { (2, day - 31) };
            list.push(format!("pos-diario-2026-{m:02}-{d:02}-080000.db"));
        }
        // Algunos de otros motivos.
        for i in 0..12 {
            list.push(format!("pos-manual-2026-02-01-1000{i:02}.db"));
        }
        list.push("notas.txt".into());

        let delete = select_to_delete(&list, 30);
        // Diarios: quedan los 30 más nuevos (11 ene a 9 feb) y el último de
        // enero ya está entre ellos; se borran del 1 al 10 de enero.
        let daily_deleted: Vec<_> = delete.iter().filter(|n| n.contains("diario")).collect();
        assert_eq!(daily_deleted.len(), 10);
        assert!(daily_deleted.iter().all(|n| n.as_str() < "pos-diario-2026-01-11"));
        // Otros motivos: quedan los 10 más nuevos.
        let manual_deleted: Vec<_> = delete.iter().filter(|n| n.contains("manual")).collect();
        assert_eq!(manual_deleted, vec!["pos-manual-2026-02-01-100001.db", "pos-manual-2026-02-01-100000.db"]);
        assert!(!delete.iter().any(|n| n == "notas.txt"));
    }

    #[test]
    fn retention_keeps_last_of_each_old_month() {
        let list = names(&[
            "pos-corte-2026-03-02-210000.db",
            "pos-corte-2026-03-01-210000.db",
            "pos-corte-2026-02-28-210000.db",
            "pos-corte-2026-02-27-210000.db",
            "pos-corte-2026-01-31-210000.db",
            "pos-corte-2026-01-30-210000.db",
        ]);
        let mut delete = select_to_delete(&list, 2);
        delete.sort();
        assert_eq!(delete, vec!["pos-corte-2026-01-30-210000.db", "pos-corte-2026-02-27-210000.db"]);
    }

    #[test]
    fn prune_only_touches_backup_files() {
        let dir = temp_dir("prune");
        for i in 0..12 {
            std::fs::write(dir.join(format!("pos-manual-2026-02-01-1000{i:02}.db")), b"x").unwrap();
        }
        std::fs::write(dir.join("mis-notas.txt"), b"x").unwrap();
        assert_eq!(prune(&dir, 30), 2);
        assert!(dir.join("mis-notas.txt").exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 11);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn daily_backup_once_per_day_and_copied_to_cloud_folder() {
        let dir = temp_dir("daily");
        let cloud = dir.join("nube");
        std::fs::create_dir_all(&cloud).unwrap();
        let db = db::open(&dir.join("datos")).unwrap();
        set_sync_root(&db.conn.lock().unwrap(), &cloud.to_string_lossy()).unwrap();

        let first = daily_if_needed(&db).unwrap();
        assert!(first.is_some());
        assert!(daily_if_needed(&db).unwrap().is_none(), "solo uno por día");

        let local = list(&local_dir(&db.path()), policy(&db.conn.lock().unwrap()).unwrap().sync_dir().as_deref());
        assert_eq!(local.len(), 1);
        assert_eq!(local[0].label, "diario");
        assert!(local[0].local && local[0].synced);

        // Si se borra de la nube (Drive cerrado, por ejemplo), se vuelve a copiar.
        std::fs::remove_file(cloud.join(SYNC_SUBDIR).join(&local[0].name)).unwrap();
        daily_if_needed(&db).unwrap();
        assert!(cloud.join(SYNC_SUBDIR).join(&local[0].name).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sync_folder_must_exist() {
        let conn = db::open_in_memory();
        assert!(set_sync_root(&conn, "/no/existe/esta/carpeta").is_err());
        assert!(policy(&conn).unwrap().sync_root.is_none());
        set_sync_root(&conn, "").unwrap();
        assert!(policy(&conn).unwrap().sync_root.is_none());
    }

    #[test]
    fn restore_brings_back_old_data_and_keeps_a_safety_copy() {
        let dir = temp_dir("restore");
        let cloud = dir.join("nube");
        std::fs::create_dir_all(&cloud).unwrap();
        let db = db::open(&dir.join("datos")).unwrap();
        let local = local_dir(&db.path());
        let mut conn = db.conn.lock().unwrap();
        let count = |c: &Connection| -> i64 { c.query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0)).unwrap() };
        let before = count(&conn);

        let backup = db::backup_to(&conn, &local, "manual").unwrap();
        conn.execute("INSERT INTO products (name, price_cents) VALUES ('Nuevo', 1000)", []).unwrap();
        // La carpeta en la nube se elige después del respaldo: no se debe perder al restaurar.
        set_sync_root(&conn, &cloud.to_string_lossy()).unwrap();
        assert_eq!(count(&conn), before + 1);

        let safety = restore(&mut conn, &backup, &local).unwrap();
        assert_eq!(count(&conn), before);
        assert!(safety.file_name().unwrap().to_string_lossy().starts_with("pos-antes-de-restaurar-"));
        assert!(policy(&conn).unwrap().sync_root.is_some());
        // La base sigue completa y con sus reglas.
        assert_eq!(db::schema_version(&conn).unwrap(), db::latest_version());
        let fk: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        assert_eq!(fk, 1);

        // Y se puede deshacer con el respaldo de seguridad.
        restore(&mut conn, &safety, &local).unwrap();
        assert_eq!(count(&conn), before + 1);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_de_un_respaldo_viejo_lo_pone_al_dia_y_uno_mas_nuevo_se_rechaza() {
        let dir = temp_dir("viejo");
        let db = db::open(&dir.join("datos")).unwrap();
        let local = local_dir(&db.path());

        // Un respaldo como los de la 0.1.0 (esquema 5), con un producto.
        let old = dir.join("pos-manual-2026-12-09-120000.db");
        {
            let mut c = Connection::open(&old).unwrap();
            db::migrate_to(&mut c, 5);
            c.execute("INSERT INTO products (name, price_cents) VALUES ('Del respaldo viejo', 1500)", []).unwrap();
        }
        let mut conn = db.conn.lock().unwrap();
        restore(&mut conn, &old, &local).unwrap();
        assert_eq!(db::schema_version(&conn).unwrap(), db::latest_version());
        let found: i64 = conn
            .query_row("SELECT COUNT(*) FROM products WHERE name = 'Del respaldo viejo'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(found, 1);
        // Lo que agregaron las migraciones nuevas ya está (0007: chat de cada archivo).
        let has_sender: bool = conn
            .query_row("SELECT EXISTS (SELECT 1 FROM pragma_table_info('print_jobs') WHERE name = 'sender_name')", [], |r| r.get(0))
            .unwrap();
        assert!(has_sender);

        // Uno de una versión más nueva del programa no se restaura y no cambia nada.
        let newer = dir.join("pos-manual-2026-12-31-120000.db");
        {
            let c = Connection::open(&newer).unwrap();
            c.execute("CREATE TABLE products (id INTEGER)", []).unwrap();
            c.pragma_update(None, "user_version", db::latest_version() + 1).unwrap();
        }
        let before: i64 = conn.query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0)).unwrap();
        let err = restore(&mut conn, &newer, &local).unwrap_err().to_string();
        assert!(err.contains("más nueva"), "{err}");
        let after: i64 = conn.query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0)).unwrap();
        assert_eq!(before, after);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_rejects_files_that_are_not_backups() {
        let dir = temp_dir("bad");
        let db = db::open(&dir.join("datos")).unwrap();
        let local = local_dir(&db.path());
        let bad = dir.join("pos-manual-2026-01-01-000000.db");
        std::fs::write(&bad, b"esto no es una base de datos").unwrap();
        let mut conn = db.conn.lock().unwrap();
        assert!(restore(&mut conn, &bad, &local).is_err());
        // No se hizo el respaldo de seguridad porque ni siquiera se intentó.
        assert!(scan(&local).is_empty());

        let empty = dir.join("vacia.db");
        Connection::open(&empty).unwrap().execute("CREATE TABLE x (a)", []).unwrap();
        assert!(validate(&empty).is_err());
        assert!(find("../pos.db", &local, None).is_err());
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_migrates_older_backups() {
        let dir = temp_dir("older");
        let db = db::open(&dir.join("datos")).unwrap();
        let local = local_dir(&db.path());
        let old = dir.join("pos-manual-2026-01-01-000000.db");
        {
            let mut c = Connection::open(&old).unwrap();
            rusqlite_migration::Migrations::new(vec![rusqlite_migration::M::up(include_str!(
                "../../../migrations/0001_initial.sql"
            ))])
            .to_latest(&mut c)
            .unwrap();
        }
        let mut conn = db.conn.lock().unwrap();
        restore(&mut conn, &old, &local).unwrap();
        assert_eq!(db::schema_version(&conn).unwrap(), db::latest_version());
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
