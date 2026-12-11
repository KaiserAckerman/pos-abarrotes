//! Word y Excel a PDF (D47), para verlos e imprimirlos dentro del programa
//! igual que los PDF. La conversión la hace Word o Excel, si están
//! instalados (por PowerShell y su objeto COM, sin ventanas), o si no
//! LibreOffice. El PDF se guarda en `convertidos/` para no convertir dos
//! veces el mismo archivo, y se borra a los 15 días.
//!
//! Solo en Windows. En otros sistemas lo dice y queda "Abrir".

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::error::{AppError, AppResult};

use super::FileKind;

/// Carpeta (dentro de la carpeta de datos) con los PDF ya convertidos.
const FOLDER: &str = "convertidos";

/// Días que se guarda un PDF convertido.
pub const KEEP_DAYS: u64 = 15;

/// Lo que se puede convertir.
pub fn can_convert(kind: FileKind) -> bool {
    matches!(kind, FileKind::Word | FileKind::Excel)
}

pub fn folder(data_dir: &Path) -> AppResult<PathBuf> {
    let dir = data_dir.join(FOLDER);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Nombre del PDF convertido: cambia si cambia el archivo (nombre, tamaño o
/// fecha), así que un archivo nuevo con el mismo nombre se vuelve a
/// convertir.
pub fn cached_name(name: &str, bytes: u64, modified: SystemTime) -> String {
    let secs = modified.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // FNV-1a de 64 bits: corto y siempre igual (no hace falta que sea seguro).
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.as_bytes().iter().chain(&bytes.to_le_bytes()).chain(&secs.to_le_bytes()) {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}.pdf")
}

/// Borra los PDF convertidos de hace más de `max_age`.
pub fn cleanup(dir: &Path, max_age: Duration, now: SystemTime) -> AppResult<usize> {
    let mut removed = 0;
    if !dir.is_dir() {
        return Ok(0);
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        let old = meta.modified().ok().and_then(|m| now.duration_since(m).ok()).is_some_and(|age| age > max_age);
        if meta.is_file() && old && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

/// El PDF de `src` (de la carpeta de impresiones), convertido si hace falta.
/// Tarda (de unos segundos a un minuto la primera vez): se llama desde otro
/// hilo.
pub fn pdf_of(src: &Path, kind: FileKind, cache: &Path) -> AppResult<PathBuf> {
    if !can_convert(kind) {
        return Err(AppError::User("Este archivo no se puede convertir para imprimir. Usa \"Abrir\".".into()));
    }
    let meta = std::fs::metadata(src)?;
    let name = src.file_name().and_then(|n| n.to_str()).unwrap_or("archivo");
    let out = cache.join(cached_name(name, meta.len(), meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
    if out.is_file() {
        return Ok(out);
    }
    convert(src, kind, &out)?;
    Ok(out)
}

#[cfg(not(windows))]
fn convert(_src: &Path, _kind: FileKind, _out: &Path) -> AppResult<()> {
    Err(AppError::User("Los documentos de Word y Excel solo se pueden imprimir desde aquí en la computadora de la tienda (Windows). Usa \"Abrir\".".into()))
}

/// Script que convierte con Word o Excel. Los datos llegan por variables de
/// entorno. Escribe `OK`, `NOOFFICE` (no está instalado) o `ERR:<código>`.
#[cfg_attr(not(windows), allow(dead_code))]
const OFFICE_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
function Get-Code($err) {
  $e = $err.Exception
  while ($e.InnerException) { $e = $e.InnerException }
  return @(('{0:X8}' -f $e.HResult), $e.Message)
}
$app = $null
try {
  if ($env:POS_KIND -eq 'word') {
    try { $app = New-Object -ComObject Word.Application } catch { Write-Output 'NOOFFICE'; exit 0 }
    $app.Visible = $false
    $app.DisplayAlerts = 0
    $doc = $app.Documents.Open($env:POS_IN, $false, $true, $false)
    $doc.ExportAsFixedFormat($env:POS_OUT, 17)
    $doc.Close(0)
  } else {
    try { $app = New-Object -ComObject Excel.Application } catch { Write-Output 'NOOFFICE'; exit 0 }
    $app.Visible = $false
    $app.DisplayAlerts = $false
    $book = $app.Workbooks.Open($env:POS_IN, 0, $true)
    $book.ExportAsFixedFormat(0, $env:POS_OUT)
    $book.Close($false)
  }
  Write-Output 'OK'
} catch {
  $code = Get-Code $_
  Write-Output ('ERR:' + $code[0])
  Write-Output $code[1]
} finally {
  if ($app) {
    try { $app.Quit() } catch {}
    [void][Runtime.InteropServices.Marshal]::ReleaseComObject($app)
  }
}
"#;

/// Corre un programa sin ventana y espera hasta `limit`. Regresa lo que
/// escribió, o `None` si no se pudo abrir o se tardó demasiado.
#[cfg(windows)]
fn run(mut cmd: std::process::Command, limit: Duration) -> Option<String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = cmd
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .ok()?;
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() > limit => {
                let _ = child.kill();
                tracing::warn!("la conversión a PDF se tardó demasiado");
                return None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => return None,
        }
    }
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    Some(text)
}

/// LibreOffice, si está instalado en el lugar de siempre.
#[cfg(windows)]
fn libreoffice() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|base| PathBuf::from(base).join("LibreOffice").join("program").join("soffice.exe"))
        .find(|p| p.is_file())
}

#[cfg(windows)]
fn convert(src: &Path, kind: FileKind, out: &Path) -> AppResult<()> {
    // Se trabaja con una copia hecha leyendo y escribiendo los bytes: así no
    // lleva la marca de "descargado de internet" con la que Word abre en
    // vista protegida (y no deja exportar).
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("bin").to_ascii_lowercase();
    let work = out.with_extension("trabajo");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    let copy = work.join(format!("documento.{ext}"));
    std::fs::write(&copy, std::fs::read(src)?)?;
    let result = convert_copy(&copy, kind, out, &work);
    let _ = std::fs::remove_dir_all(&work);
    result
}

#[cfg(windows)]
fn convert_copy(copy: &Path, kind: FileKind, out: &Path, work: &Path) -> AppResult<()> {
    let limit = Duration::from_secs(120);
    let tmp_pdf = work.join("office.pdf");
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", OFFICE_SCRIPT])
        .env("POS_IN", copy)
        .env("POS_OUT", &tmp_pdf)
        .env("POS_KIND", if kind == FileKind::Word { "word" } else { "excel" });
    let office = run(cmd, limit);
    let first = office.as_deref().and_then(|t| t.lines().map(str::trim).find(|l| !l.is_empty())).unwrap_or("");
    if first == "OK" && tmp_pdf.is_file() {
        std::fs::rename(&tmp_pdf, out)?;
        tracing::info!("documento convertido a PDF con Office");
        return Ok(());
    }
    let office_installed = first != "NOOFFICE";
    if office_installed {
        tracing::warn!(answer = %office.as_deref().unwrap_or("(sin respuesta)").trim(), "Office no pudo convertir a PDF");
    }

    if let Some(soffice) = libreoffice() {
        let mut cmd = std::process::Command::new(soffice);
        cmd.args(["--headless", "--norestore", "--convert-to", "pdf", "--outdir"]).arg(work).arg(copy);
        let _ = run(cmd, limit);
        let produced = copy.with_extension("pdf");
        if produced.is_file() {
            std::fs::rename(&produced, out)?;
            tracing::info!("documento convertido a PDF con LibreOffice");
            return Ok(());
        }
        tracing::warn!("LibreOffice no pudo convertir a PDF");
        return Err(AppError::User("No se pudo preparar este documento para imprimir. Usa \"Abrir\".".into()));
    }

    Err(AppError::User(if office_installed {
        "No se pudo preparar este documento para imprimir. Usa \"Abrir\".".into()
    } else if kind == FileKind::Word {
        "Para imprimir documentos de Word desde aquí hace falta tener Word o LibreOffice en esta computadora. Mientras, usa \"Abrir\".".into()
    } else {
        "Para imprimir hojas de Excel desde aquí hace falta tener Excel o LibreOffice en esta computadora. Mientras, usa \"Abrir\".".into()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_nombre_cambia_si_cambia_el_archivo() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let a = cached_name("carta.docx", 1000, t);
        assert!(a.ends_with(".pdf") && a.len() == 20);
        assert_eq!(a, cached_name("carta.docx", 1000, t));
        assert_ne!(a, cached_name("carta.docx", 1001, t));
        assert_ne!(a, cached_name("carta (1).docx", 1000, t));
        assert_ne!(a, cached_name("carta.docx", 1000, t + Duration::from_secs(1)));
    }

    #[test]
    fn solo_word_y_excel() {
        assert!(can_convert(FileKind::Word) && can_convert(FileKind::Excel));
        assert!(!can_convert(FileKind::Pdf) && !can_convert(FileKind::Other));
        let dir = std::env::temp_dir().join(format!("pos-convertidos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("x.zip");
        std::fs::write(&src, b"x").unwrap();
        assert!(pdf_of(&src, FileKind::Other, &dir).is_err());
        // Un PDF ya convertido se usa tal cual.
        let doc = dir.join("carta.docx");
        std::fs::write(&doc, b"no es word").unwrap();
        let meta = std::fs::metadata(&doc).unwrap();
        let cached = dir.join(cached_name("carta.docx", meta.len(), meta.modified().unwrap()));
        std::fs::write(&cached, b"%PDF").unwrap();
        assert_eq!(pdf_of(&doc, FileKind::Word, &dir).unwrap(), cached);
        assert_eq!(cleanup(&dir, Duration::from_secs(60), SystemTime::now()).unwrap(), 0);
        assert_eq!(cleanup(&dir, Duration::from_secs(60), SystemTime::now() + Duration::from_secs(3600)).unwrap(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
