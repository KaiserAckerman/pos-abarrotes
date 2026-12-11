//! Escaneo con el sistema de escáneres de Windows (`Windows.Devices.Scanners`),
//! el mismo que usa la app Escáner de Windows (D46). Funciona con escáneres
//! que el método anterior (WIA por PowerShell) no podía usar, como las
//! multifuncionales en red con el controlador de Windows o con "Impresión
//! protegida", que contestaban con el código 80004002.
//!
//! Todo es bloqueante. El escaneo corre en un proceso aparte (el mismo
//! programa con `--escanear`, ver `scanner::helper`): al terminar ese proceso
//! Windows suelta el escáner aunque algo se haya quedado a medias. Cuando
//! escaneaba dentro del programa, después de la primera hoja el escáner se
//! quedaba "ocupado" (también para la app Escáner de Windows) hasta cerrar
//! el programa.

use std::path::{Path, PathBuf};

use windows::core::{Error, HSTRING};
use windows::Devices::Enumeration::DeviceInformation;
use windows::Devices::Scanners::{
    ImageScanner, ImageScannerColorMode, ImageScannerFormat, ImageScannerResolution, ImageScannerScanSource,
};
use windows::Storage::StorageFolder;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

use super::ScanColor;

/// Un escáner que Windows conoce.
pub struct Found {
    pub id: String,
    pub name: String,
    pub enabled: bool,
}

/// Prepara el hilo para usar las funciones de Windows. Si ya estaba
/// preparado, no pasa nada.
fn init() {
    // SAFETY: solo prepara el hilo actual; un segundo llamado regresa un
    // error que no importa.
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
}

/// Los escáneres instalados en Windows.
pub fn list() -> windows::core::Result<Vec<Found>> {
    init();
    let selector = ImageScanner::GetDeviceSelector()?;
    let all = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.join()?;
    let mut out = Vec::new();
    for i in 0..all.Size()? {
        let d = all.GetAt(i)?;
        out.push(Found { id: d.Id()?.to_string(), name: d.Name()?.to_string(), enabled: d.IsEnabled().unwrap_or(true) });
    }
    Ok(out)
}

/// El mejor formato que acepta el escáner: JPEG, o PNG o BMP (que después
/// se pasan a JPEG).
fn best_format(supported: impl Fn(ImageScannerFormat) -> windows::core::Result<bool>) -> Option<ImageScannerFormat> {
    [ImageScannerFormat::Jpeg, ImageScannerFormat::Png, ImageScannerFormat::DeviceIndependentBitmap]
        .into_iter()
        .find(|f| supported(*f).unwrap_or(false))
}

/// Ajusta el vidrio: color o grises, la resolución y el formato. Lo que el
/// escáner no acepte se deja como venga.
fn configure_flatbed(scanner: &ImageScanner, color: ScanColor, dpi: u32) -> windows::core::Result<()> {
    let cfg = scanner.FlatbedConfiguration()?;
    let mode = match color {
        ScanColor::Color => ImageScannerColorMode::Color,
        ScanColor::Gray => ImageScannerColorMode::Grayscale,
    };
    if cfg.IsColorModeSupported(mode).unwrap_or(false) {
        let _ = cfg.SetColorMode(mode);
    }
    let _ = cfg.SetDesiredResolution(ImageScannerResolution { DpiX: dpi as f32, DpiY: dpi as f32 });
    if let Some(f) = best_format(|f| cfg.IsFormatSupported(f)) {
        let _ = cfg.SetFormat(f);
    }
    Ok(())
}

/// En "Configuración automática" solo se puede escoger el formato.
fn configure_auto(scanner: &ImageScanner) -> windows::core::Result<()> {
    let cfg = scanner.AutoConfiguration()?;
    if let Some(f) = best_format(|f| cfg.IsFormatSupported(f)) {
        let _ = cfg.SetFormat(f);
    }
    Ok(())
}

/// Escanea una hoja con el escáner `id` y deja el archivo en `folder`.
/// Primero intenta con el vidrio y los ajustes pedidos; si falla, con
/// "Configuración automática" (lo que hace la app Escáner de Windows).
/// Regresa la ruta del archivo que dejó el escáner.
pub fn scan(id: &str, color: ScanColor, dpi: u32, folder: &Path) -> windows::core::Result<PathBuf> {
    init();
    let scanner = ImageScanner::FromIdAsync(&HSTRING::from(id))?.join()?;
    let target = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(folder.to_string_lossy().as_ref()))?.join()?;

    let mut sources = Vec::new();
    if scanner.IsScanSourceSupported(ImageScannerScanSource::Flatbed).unwrap_or(false) {
        sources.push(ImageScannerScanSource::Flatbed);
    }
    if scanner.IsScanSourceSupported(ImageScannerScanSource::AutoConfigured).unwrap_or(false) {
        sources.push(ImageScannerScanSource::AutoConfigured);
    }
    if sources.is_empty() {
        sources.push(scanner.DefaultScanSource()?);
    }

    let mut first: Option<Error> = None;
    for source in sources {
        if first.as_ref().is_some_and(|e| is_device_error(e.code().0 as u32)) {
            // Papel, tapa, ocupado: con otra configuración sería igual.
            break;
        }
        let prepared = if source == ImageScannerScanSource::Flatbed {
            configure_flatbed(&scanner, color, dpi)
        } else if source == ImageScannerScanSource::AutoConfigured {
            configure_auto(&scanner)
        } else {
            Ok(())
        };
        if let Err(e) = prepared {
            tracing::warn!(error = ?e, source = source.0, "el escáner no aceptó los ajustes");
        }
        match scanner.ScanFilesToFolderAsync(source, &target).and_then(|op| {
            let result = op.join();
            // Si falló, el código de verdad está en ErrorCode: GetResults
            // solo dice 80000019 ("no se empezó bien").
            let result = result.map_err(|e| match op.ErrorCode() {
                Ok(code) if code.is_err() => Error::from(code),
                _ => e,
            });
            let _ = op.Close();
            result
        }) {
            Ok(result) => {
                let files = result.ScannedFiles()?;
                if files.Size()? > 0 {
                    let path = PathBuf::from(files.GetAt(0)?.Path()?.to_string());
                    tracing::info!(source = source.0, file = %path.display(), "hoja escaneada con Windows");
                    return Ok(path);
                }
                tracing::warn!(source = source.0, "el escáner no regresó ningún archivo");
            }
            Err(e) => {
                tracing::warn!(error = ?e, source = source.0, "falló el escaneo con Windows");
                first.get_or_insert(e);
            }
        }
    }
    Err(first.unwrap_or_else(|| Error::from(E_FAIL)))
}

/// Errores del propio escáner (facilidad WIA, 0x8021xxxx) o cancelado.
pub fn is_device_error(code: u32) -> bool {
    code >> 16 == 0x8021 || code == 0x8000_4004
}
