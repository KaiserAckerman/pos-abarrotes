//! Impresiones (fase 2). La carpeta de impresiones, donde caen los archivos
//! que se descargan desde WhatsApp Web, la lista de lo que hay en ella, sus
//! bytes para la vista previa y la impresión (que se hacen en la interfaz,
//! D37) y los .zip de "Descargar todo", que se abren solos. El cobro viene
//! después (ver `docs/ESTADO.md`).

pub mod convert;
pub mod jobs;
pub mod printers;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::error::{AppError, AppResult};

/// Nombre de la carpeta de impresiones, junto a la base de datos
/// (`%APPDATA%\<identificador>\impresiones`, ver `05-integraciones.md`).
pub const FOLDER_NAME: &str = "impresiones";

/// Carpeta de impresiones. Se crea si no existe.
pub fn folder(data_dir: &Path) -> AppResult<PathBuf> {
    let dir = data_dir.join(FOLDER_NAME);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Qué tipo de archivo es, para el ícono y, más adelante, para saber si
/// se puede imprimir directo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Pdf,
    Image,
    Word,
    Excel,
    Other,
}

pub fn kind_of(name: &str) -> FileKind {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "pdf" => FileKind::Pdf,
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "heic" => FileKind::Image,
        "doc" | "docx" | "odt" | "rtf" => FileKind::Word,
        "xls" | "xlsx" | "ods" | "csv" => FileKind::Excel,
        _ => FileKind::Other,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintFile {
    pub name: String,
    pub kind: FileKind,
    pub bytes: u64,
    /// Cuándo llegó (ISO 8601 UTC).
    pub received_at: String,
    /// De qué chat llegó, si se supo (D38).
    pub sender: Option<jobs::Sender>,
    /// Por imprimir, impreso o quitado (D41).
    pub status: jobs::Status,
    /// Cuándo se marcó como impreso o quitado.
    pub status_at: Option<String>,
}

/// Archivos de la carpeta de impresiones, los más nuevos primero. Las
/// descargas que no han terminado (`.crdownload`, `.tmp`, `.part`) no
/// aparecen.
pub fn list(dir: &Path) -> AppResult<Vec<PrintFile>> {
    let mut files: Vec<(SystemTime, PrintFile)> = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        if !meta.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if name.starts_with('.')
            || lower.ends_with(".crdownload")
            || lower.ends_with(".tmp")
            || lower.ends_with(".part")
        {
            continue;
        }
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        files.push((
            modified,
            PrintFile {
                kind: kind_of(&name),
                bytes: meta.len(),
                received_at: iso_utc(modified),
                sender: None,
                status: jobs::Status::Pending,
                status_at: None,
                name,
            },
        ));
    }
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    Ok(files.into_iter().map(|(_, f)| f).collect())
}

/// Días que se guardan los archivos ya impresos o quitados (D41).
pub const KEEP_DONE_DAYS: u32 = 7;
/// Días que se guarda cualquier archivo, aunque nadie lo haya marcado (D41).
pub const KEEP_ANY_DAYS: u64 = 15;

/// Borra de la carpeta los archivos que ya no hacen falta: los de `done`
/// (marcados como impresos o quitados hace más de `KEEP_DONE_DAYS` días) y
/// cualquiera que llegó hace más de `max_age`. Las descargas a medias no se
/// tocan. Devuelve los nombres borrados.
pub fn cleanup(dir: &Path, done: &std::collections::HashSet<String>, max_age: std::time::Duration, now: SystemTime) -> AppResult<Vec<String>> {
    let mut removed = Vec::new();
    if !dir.is_dir() {
        return Ok(removed);
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        let Some(name) = entry.file_name().to_str().map(str::to_string) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !meta.is_file()
            || name.starts_with('.')
            || lower.ends_with(".crdownload")
            || lower.ends_with(".tmp")
            || lower.ends_with(".part")
        {
            continue;
        }
        let modified = meta.modified().unwrap_or(now);
        let old = now.duration_since(modified).map(|age| age > max_age).unwrap_or(false);
        if done.contains(&name) || old {
            match std::fs::remove_file(entry.path()) {
                Ok(()) => removed.push(name),
                Err(e) => tracing::warn!(error = ?e, file = %name, "no se pudo borrar un archivo viejo de impresiones"),
            }
        }
    }
    Ok(removed)
}

/// Ruta de un archivo de la carpeta a partir de su nombre, sin dejar salir
/// de ella (el nombre llega de la interfaz).
pub fn path_of(dir: &Path, name: &str) -> AppResult<PathBuf> {
    let clean = sanitize(name);
    if clean != name {
        return Err(AppError::User("Ese archivo no está en la carpeta de impresiones.".into()));
    }
    let path = dir.join(&clean);
    if !path.is_file() {
        return Err(AppError::User("Ese archivo ya no está en la carpeta de impresiones.".into()));
    }
    Ok(path)
}

/// Tope para mandar un archivo a la interfaz (vista previa e impresión).
pub const MAX_PREVIEW_BYTES: u64 = 150 * 1024 * 1024;

/// Contenido de un archivo de la carpeta, para la vista previa y para
/// imprimir.
pub fn read(dir: &Path, name: &str) -> AppResult<Vec<u8>> {
    let path = path_of(dir, name)?;
    if std::fs::metadata(&path)?.len() > MAX_PREVIEW_BYTES {
        return Err(AppError::User("El archivo es demasiado grande para verlo aquí. Usa \"Abrir\".".into()));
    }
    Ok(std::fs::read(path)?)
}

/// Topes al abrir un .zip, para que un archivo raro no llene el disco.
const ZIP_MAX_FILES: usize = 300;
const ZIP_MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;

/// ¿Es un .zip? (por el nombre).
pub fn is_zip(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".zip")
}

/// Abre un .zip que llegó a la carpeta ("Descargar todo" de WhatsApp manda
/// las fotos de un grupo así) y deja sus archivos sueltos en la misma
/// carpeta, sin subcarpetas y sin reemplazar nada. Si sacó al menos uno,
/// el .zip se quita (ya no hace falta). Devuelve los nombres que quedaron.
pub fn extract_zip(dir: &Path, zip_path: &Path) -> AppResult<Vec<String>> {
    let bad = |e: zip::result::ZipError| {
        tracing::warn!(error = ?e, file = %zip_path.display(), "no se pudo abrir el .zip");
        AppError::User("No se pudo abrir el archivo .zip.".into())
    };
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file).map_err(bad)?;
    let mut names = Vec::new();
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(bad)?;
        if entry.is_dir() {
            continue;
        }
        // Solo el nombre del archivo, sin carpetas (ni `..`).
        let Some(inner) = entry.enclosed_name() else { continue };
        if inner.components().any(|c| c.as_os_str() == "__MACOSX") {
            continue;
        }
        let Some(base) = inner.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        if base.starts_with('.') {
            continue;
        }
        if names.len() >= ZIP_MAX_FILES {
            tracing::warn!(file = %zip_path.display(), "el .zip trae demasiados archivos; se sacaron los primeros");
            break;
        }
        total = total.saturating_add(entry.size());
        if total > ZIP_MAX_TOTAL_BYTES {
            tracing::warn!(file = %zip_path.display(), "el .zip es demasiado grande; se sacaron los primeros");
            break;
        }
        let target = unique_path(dir, &base, |_| false);
        let mut out = std::fs::File::create(&target)?;
        if let Err(e) = std::io::copy(&mut entry, &mut out) {
            drop(out);
            let _ = std::fs::remove_file(&target);
            return Err(e.into());
        }
        if let Some(n) = target.file_name().and_then(|n| n.to_str()) {
            names.push(n.to_string());
        }
    }
    if !names.is_empty() {
        std::fs::remove_file(zip_path)?;
    }
    Ok(names)
}

/// Deja un nombre de archivo seguro para Windows: sin carpetas, sin
/// caracteres prohibidos y no vacío.
pub fn sanitize(name: &str) -> String {
    // Solo la última parte, por si viene con carpetas.
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    // Windows no acepta nombres que terminan en punto o espacio.
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "archivo".into()
    } else {
        trimmed
    }
}

/// Ruta libre en la carpeta para un archivo nuevo: si ya hay uno con ese
/// nombre, agrega " (2)", " (3)"… como hace Windows. Nunca reemplaza.
/// También salta las rutas que `taken` diga que ya están apartadas
/// (descargas que empezaron y aún no terminan).
pub fn unique_path(dir: &Path, wanted: &str, taken: impl Fn(&Path) -> bool) -> PathBuf {
    let free = |p: &Path| !p.exists() && !taken(p);
    let name = sanitize(wanted);
    let first = dir.join(&name);
    if free(&first) {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name.as_str(), ""),
    };
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| free(p))
        .expect("siempre hay un número libre")
}

/// Fecha en ISO 8601 UTC sin depender de otra librería de fechas.
fn iso_utc(time: SystemTime) -> String {
    let secs = time.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Algoritmo de días a fecha civil (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_quita_carpetas_y_caracteres_prohibidos() {
        assert_eq!(sanitize("..\\..\\Windows\\win.ini"), "win.ini");
        assert_eq!(sanitize("a/b/tarea: final?.pdf"), "tarea_ final_.pdf");
        assert_eq!(sanitize("  "), "archivo");
        assert_eq!(sanitize(".."), "archivo");
        assert_eq!(sanitize("foto.jpg. "), "foto.jpg");
    }

    #[test]
    fn unique_path_no_reemplaza() {
        let dir = std::env::temp_dir().join(format!("pos-print-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = unique_path(&dir, "tarea.pdf", |_| false);
        assert_eq!(first.file_name().unwrap(), "tarea.pdf");
        std::fs::write(&first, b"1").unwrap();
        let second = unique_path(&dir, "tarea.pdf", |_| false);
        assert_eq!(second.file_name().unwrap(), "tarea (2).pdf");
        std::fs::write(&second, b"2").unwrap();
        assert_eq!(unique_path(&dir, "tarea.pdf", |_| false).file_name().unwrap(), "tarea (3).pdf");
        let apartado = dir.join("tarea (3).pdf");
        assert_eq!(unique_path(&dir, "tarea.pdf", |p| p == apartado).file_name().unwrap(), "tarea (4).pdf");
        std::fs::write(dir.join("LEEME"), b"x").unwrap();
        assert_eq!(unique_path(&dir, "LEEME", |_| false).file_name().unwrap(), "LEEME (2)");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn list_ignora_descargas_a_medias_y_no_deja_salir() {
        let dir = std::env::temp_dir().join(format!("pos-print-list-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.pdf"), b"%PDF").unwrap();
        std::fs::write(dir.join("b.jpg.crdownload"), b"x").unwrap();
        let files = list(&dir).unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].kind, FileKind::Pdf);
        assert!(path_of(&dir, "a.pdf").is_ok());
        assert!(path_of(&dir, "../a.pdf").is_err());
        assert!(path_of(&dir, "no-existe.pdf").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn extract_zip_saca_los_archivos_sin_carpetas() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("pos-print-zip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("foto1.jpg"), b"ya estaba").unwrap();
        let zip_path = dir.join("fotos.zip");
        {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            w.start_file("WhatsApp/foto1.jpg", opts).unwrap();
            w.write_all(b"uno").unwrap();
            w.start_file("foto2.jpg", opts).unwrap();
            w.write_all(b"dos").unwrap();
            w.start_file("__MACOSX/._foto2.jpg", opts).unwrap();
            w.write_all(b"basura").unwrap();
            w.start_file("../../salir.txt", opts).unwrap();
            w.write_all(b"no").unwrap();
            w.add_directory("vacia/", opts).unwrap();
            w.finish().unwrap();
        }
        let mut names = extract_zip(&dir, &zip_path).unwrap();
        names.sort();
        assert_eq!(names, vec!["foto1 (2).jpg", "foto2.jpg"]);
        assert!(!zip_path.exists(), "el .zip se quita al sacar los archivos");
        assert_eq!(std::fs::read(dir.join("foto1.jpg")).unwrap(), b"ya estaba");
        assert_eq!(read(&dir, "foto2.jpg").unwrap(), b"dos");
        assert!(!dir.join("salir.txt").exists());
        assert!(!dir.parent().unwrap().join("salir.txt").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn iso_utc_da_la_fecha_correcta() {
        let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_796_870_096);
        assert_eq!(iso_utc(t), "2026-12-10T02:34:56Z");
        assert_eq!(iso_utc(SystemTime::UNIX_EPOCH), "1970-01-01T00:00:00Z");
    }

    #[test]
    fn borra_los_impresos_viejos_y_los_muy_viejos() {
        let dir = std::env::temp_dir().join(format!("pos-limpieza-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["impreso.pdf", "nuevo.jpg", "viejo.jpg", "bajando.pdf.crdownload"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let now = SystemTime::now();
        let month_ago = now - std::time::Duration::from_secs(40 * 86_400);
        for name in ["viejo.jpg", "bajando.pdf.crdownload"] {
            std::fs::File::options().write(true).open(dir.join(name)).unwrap().set_modified(month_ago).unwrap();
        }
        let done: std::collections::HashSet<String> = ["impreso.pdf".to_string()].into();
        let mut removed = cleanup(&dir, &done, std::time::Duration::from_secs(KEEP_ANY_DAYS * 86_400), now).unwrap();
        removed.sort();
        assert_eq!(removed, vec!["impreso.pdf", "viejo.jpg"]);
        assert!(dir.join("nuevo.jpg").exists());
        assert!(dir.join("bajando.pdf.crdownload").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
