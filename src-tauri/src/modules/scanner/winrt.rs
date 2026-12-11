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

use std::sync::mpsc;
use std::time::Duration;

use windows::core::HRESULT;
use windows_future::{
    AsyncOperationCompletedHandler, AsyncOperationWithProgressCompletedHandler, AsyncStatus, IAsyncOperation,
    IAsyncOperationWithProgress,
};

use super::ScanColor;

/// "Se tardó demasiado" (ERROR_TIMEOUT como HRESULT).
const TIMED_OUT: HRESULT = HRESULT(0x8007_05B4_u32 as i32);

/// Lo que se espera a que el escáner termine una hoja.
const SCAN_LIMIT: Duration = Duration::from_secs(170);

/// El resultado de una operación que ya terminó: si falló, con el código de
/// `ErrorCode`, que es el que dice qué pasó.
fn finished<T>(status: AsyncStatus, results: windows::core::Result<T>, code: windows::core::Result<HRESULT>) -> windows::core::Result<T> {
    if status == AsyncStatus::Completed {
        return results;
    }
    match code {
        Ok(c) if c.is_err() => Err(Error::from(c)),
        _ => results,
    }
}

// Se espera con el aviso de "terminó" y sin preguntar antes el estado: con
// algunos escáneres, preguntar el estado de una operación recién creada
// contesta 80000019 ("no se inició correctamente") mientras el escaneo sí
// arranca, y el escáner se queda ocupado con esa hoja. Eso hacía
// `.join()` de windows-future.

fn wait_op<T: windows::core::RuntimeType + 'static>(op: &IAsyncOperation<T>, limit: Duration) -> windows::core::Result<T> {
    let (tx, rx) = mpsc::channel();
    op.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, status| {
        let _ = tx.send(status);
        Ok(())
    }))?;
    let result = match rx.recv_timeout(limit) {
        Ok(status) => finished(status, op.GetResults(), op.ErrorCode()),
        Err(_) => {
            let _ = op.Cancel();
            Err(Error::from(TIMED_OUT))
        }
    };
    let _ = op.Close();
    result
}

fn wait_progress<T: windows::core::RuntimeType + 'static, P: windows::core::RuntimeType + 'static>(
    op: &IAsyncOperationWithProgress<T, P>,
    limit: Duration,
) -> windows::core::Result<T> {
    let (tx, rx) = mpsc::channel();
    op.SetCompleted(&AsyncOperationWithProgressCompletedHandler::new(move |_, status| {
        let _ = tx.send(status);
        Ok(())
    }))?;
    let result = match rx.recv_timeout(limit) {
        Ok(status) => finished(status, op.GetResults(), op.ErrorCode()),
        Err(_) => {
            let _ = op.Cancel();
            Err(Error::from(TIMED_OUT))
        }
    };
    let _ = op.Close();
    result
}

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
    let all = wait_op(&DeviceInformation::FindAllAsyncAqsFilter(&selector)?, Duration::from_secs(30))?;
    let mut out = Vec::new();
    for i in 0..all.Size()? {
        let d = all.GetAt(i)?;
        out.push(Found { id: d.Id()?.to_string(), name: d.Name()?.to_string(), enabled: d.IsEnabled().unwrap_or(true) });
    }
    Ok(out)
}

/// El mejor formato que acepta el escáner: JPEG, o PNG o BMP (que después
/// se pasan a JPEG).
fn best_format(
    png_first: bool,
    supported: impl Fn(ImageScannerFormat) -> windows::core::Result<bool>,
) -> Option<ImageScannerFormat> {
    let order = if png_first {
        [ImageScannerFormat::Png, ImageScannerFormat::Jpeg, ImageScannerFormat::DeviceIndependentBitmap]
    } else {
        [ImageScannerFormat::Jpeg, ImageScannerFormat::Png, ImageScannerFormat::DeviceIndependentBitmap]
    };
    order.into_iter().find(|f| supported(*f).unwrap_or(false))
}

/// Ajusta el vidrio: color o grises, la resolución y el formato. Lo que el
/// escáner no acepte se deja como venga.
fn configure_flatbed(scanner: &ImageScanner, color: ScanColor, dpi: u32, png_first: bool) -> windows::core::Result<()> {
    let cfg = scanner.FlatbedConfiguration()?;
    let mode = match color {
        ScanColor::Color => ImageScannerColorMode::Color,
        ScanColor::Gray => ImageScannerColorMode::Grayscale,
    };
    if cfg.IsColorModeSupported(mode).unwrap_or(false) {
        let _ = cfg.SetColorMode(mode);
    }
    let _ = cfg.SetDesiredResolution(ImageScannerResolution { DpiX: dpi as f32, DpiY: dpi as f32 });
    if let Some(f) = best_format(png_first, |f| cfg.IsFormatSupported(f)) {
        let _ = cfg.SetFormat(f);
    }
    Ok(())
}

/// En "Configuración automática" solo se puede escoger el formato.
fn configure_auto(scanner: &ImageScanner) -> windows::core::Result<()> {
    let cfg = scanner.AutoConfiguration()?;
    if let Some(f) = best_format(false, |f| cfg.IsFormatSupported(f)) {
        let _ = cfg.SetFormat(f);
    }
    Ok(())
}

/// Por qué falló un escaneo: el error y lo que pasó en cada paso (para el
/// registro, porque este código corre en un proceso aparte sin registro).
pub struct Failure {
    pub error: Error,
    pub notes: Vec<String>,
}

/// En qué orden probar las partes del escáner.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// Primero el vidrio con los ajustes pedidos, luego automático.
    FlatbedFirst,
    /// Primero "Configuración automática" (lo que hace la app Escáner).
    AutoFirst,
    /// Como venga: automático (o el vidrio) sin cambiar ningún ajuste.
    Plain,
    /// El vidrio en PNG (lo que guarda la app Escáner de Windows).
    FlatbedPng,
}

fn describe(e: &Error) -> String {
    format!("{:08X} {}", e.code().0 as u32, e.message())
}

/// Escanea una hoja con el escáner `id` y deja el archivo en `folder`.
/// Prueba con el vidrio y los ajustes pedidos y con "Configuración
/// automática" (lo que hace la app Escáner de Windows), en el orden de
/// `order`. Regresa la ruta del archivo que dejó el escáner.
pub fn scan(id: &str, color: ScanColor, dpi: u32, folder: &Path, order: Order) -> Result<PathBuf, Failure> {
    let mut notes = Vec::new();
    init();
    let fail = |step: &str, e: Error, mut notes: Vec<String>| {
        notes.push(format!("{step}: {}", describe(&e)));
        Failure { error: e, notes }
    };
    let opening = ImageScanner::FromIdAsync(&HSTRING::from(id)).and_then(|op| wait_op(&op, Duration::from_secs(60)));
    let scanner = match opening {
        Ok(s) => s,
        Err(e) => return Err(fail("abrir el escáner", e, notes)),
    };
    let target = match StorageFolder::GetFolderFromPathAsync(&HSTRING::from(folder.to_string_lossy().as_ref()))
        .and_then(|op| wait_op(&op, Duration::from_secs(30)))
    {
        Ok(t) => t,
        Err(e) => return Err(fail("abrir la carpeta", e, notes)),
    };

    let flatbed = scanner.IsScanSourceSupported(ImageScannerScanSource::Flatbed).unwrap_or(false);
    let auto = scanner.IsScanSourceSupported(ImageScannerScanSource::AutoConfigured).unwrap_or(false);
    let mut sources = Vec::new();
    match order {
        Order::FlatbedFirst | Order::FlatbedPng => {
            if flatbed {
                sources.push(ImageScannerScanSource::Flatbed);
            }
            if auto {
                sources.push(ImageScannerScanSource::AutoConfigured);
            }
        }
        Order::AutoFirst | Order::Plain => {
            if auto {
                sources.push(ImageScannerScanSource::AutoConfigured);
            }
            if flatbed {
                sources.push(ImageScannerScanSource::Flatbed);
            }
        }
    }
    if sources.is_empty() {
        match scanner.DefaultScanSource() {
            Ok(s) => sources.push(s),
            Err(e) => return Err(fail("parte del escáner", e, notes)),
        }
    }

    let mut first: Option<Error> = None;
    for source in sources {
        if first.as_ref().is_some_and(|e| is_device_error(e.code().0 as u32)) {
            // Papel, tapa, ocupado: con otra configuración sería igual.
            break;
        }
        let name = if source == ImageScannerScanSource::Flatbed {
            "vidrio"
        } else if source == ImageScannerScanSource::AutoConfigured {
            "automático"
        } else {
            "predeterminado"
        };
        let prepared = if order == Order::Plain {
            Ok(())
        } else if source == ImageScannerScanSource::Flatbed {
            configure_flatbed(&scanner, color, dpi, order == Order::FlatbedPng)
        } else if source == ImageScannerScanSource::AutoConfigured {
            configure_auto(&scanner)
        } else {
            Ok(())
        };
        if let Err(e) = prepared {
            notes.push(format!("{name}: no aceptó los ajustes ({})", describe(&e)));
        }
        let attempt = scanner.ScanFilesToFolderAsync(source, &target).and_then(|op| wait_progress(&op, SCAN_LIMIT));
        match attempt {
            Ok(result) => {
                let files = result.ScannedFiles().and_then(|f| {
                    if f.Size()? > 0 {
                        Ok(Some(PathBuf::from(f.GetAt(0)?.Path()?.to_string())))
                    } else {
                        Ok(None)
                    }
                });
                match files {
                    Ok(Some(path)) => return Ok(path),
                    Ok(None) => notes.push(format!("{name}: no regresó ningún archivo")),
                    Err(e) => {
                        notes.push(format!("{name}: no se pudo leer el archivo ({})", describe(&e)));
                        first.get_or_insert(e);
                    }
                }
            }
            Err(e) => {
                notes.push(format!("{name}: {}", describe(&e)));
                first.get_or_insert(e);
            }
        }
    }
    Err(Failure { error: first.unwrap_or_else(|| Error::from(E_FAIL)), notes })
}

/// Errores del propio escáner (facilidad WIA, 0x8021xxxx) o cancelado.
pub fn is_device_error(code: u32) -> bool {
    code >> 16 == 0x8021 || code == 0x8000_4004
}
