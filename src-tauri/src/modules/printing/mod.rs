//! Impresiones (fase 2). Por ahora: la carpeta de impresiones, donde caen
//! los archivos que se descargan desde WhatsApp Web, y la lista de lo que
//! hay en ella. La bandeja con vista previa, la impresión y el cobro vienen
//! en las siguientes etapas (ver `docs/ESTADO.md`).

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
                name,
            },
        ));
    }
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    Ok(files.into_iter().map(|(_, f)| f).collect())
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
    fn iso_utc_da_la_fecha_correcta() {
        let t = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_796_870_096);
        assert_eq!(iso_utc(t), "2026-12-10T02:34:56Z");
        assert_eq!(iso_utc(SystemTime::UNIX_EPOCH), "1970-01-01T00:00:00Z");
    }
}
