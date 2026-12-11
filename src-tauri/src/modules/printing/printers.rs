//! Impresoras de Windows y "Imprimir" directo (D46). La lista sale de
//! Windows con el estado de cada impresora (lista, sin conexión, sin papel…)
//! y la impresión se manda desde el navegador interno sin abrir el cuadro de
//! impresión. El cuadro de siempre queda en "Opciones avanzadas".
//!
//! En otros sistemas (Mac) no hay lista y se usa el cuadro de impresión.

// Fuera de Windows casi todo esto no se usa (solo en las pruebas).
#![cfg_attr(not(windows), allow(dead_code))]

use serde::Serialize;

/// Cómo está una impresora, según Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PrinterState {
    Ready,
    Printing,
    Offline,
    PaperOut,
    PaperJam,
    NeedsAttention,
    Paused,
}

/// Una impresora que se puede elegir.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrinterInfo {
    pub name: String,
    pub is_default: bool,
    pub state: PrinterState,
}

// Valores de `PRINTER_INFO_2.Status` y `.Attributes` (winspool.h).
const PAUSED: u32 = 0x1;
const ERROR: u32 = 0x2;
const PAPER_JAM: u32 = 0x8;
const PAPER_OUT: u32 = 0x10;
const PAPER_PROBLEM: u32 = 0x40;
const OFFLINE: u32 = 0x80;
const BUSY: u32 = 0x200;
const PRINTING: u32 = 0x400;
const OUTPUT_BIN_FULL: u32 = 0x800;
const NOT_AVAILABLE: u32 = 0x1000;
const PROCESSING: u32 = 0x4000;
const NO_TONER: u32 = 0x40000;
const USER_INTERVENTION: u32 = 0x10_0000;
const OUT_OF_MEMORY: u32 = 0x20_0000;
const DOOR_OPEN: u32 = 0x40_0000;
const SERVER_UNKNOWN: u32 = 0x80_0000;
const ATTRIBUTE_WORK_OFFLINE: u32 = 0x400;

/// Traduce el estado de Windows a algo que se le pueda decir a la persona.
/// Lo más grave primero: si no hay conexión, no importa si tiene papel.
pub fn state_of(status: u32, attributes: u32) -> PrinterState {
    if attributes & ATTRIBUTE_WORK_OFFLINE != 0 || status & (OFFLINE | NOT_AVAILABLE | SERVER_UNKNOWN) != 0 {
        PrinterState::Offline
    } else if status & PAPER_JAM != 0 {
        PrinterState::PaperJam
    } else if status & (PAPER_OUT | PAPER_PROBLEM) != 0 {
        PrinterState::PaperOut
    } else if status & (ERROR | NO_TONER | USER_INTERVENTION | DOOR_OPEN | OUTPUT_BIN_FULL | OUT_OF_MEMORY) != 0 {
        PrinterState::NeedsAttention
    } else if status & PAUSED != 0 {
        PrinterState::Paused
    } else if status & (PRINTING | BUSY | PROCESSING) != 0 {
        PrinterState::Printing
    } else {
        PrinterState::Ready
    }
}

/// Ordena la lista: la predeterminada primero y luego por nombre.
pub fn sort(list: &mut [PrinterInfo]) {
    list.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
}

/// La impresora que se va a usar: la elegida si sigue en la lista; si no,
/// la predeterminada; si no, la primera.
pub fn pick<'a>(list: &'a [PrinterInfo], wanted: Option<&str>) -> Option<&'a PrinterInfo> {
    wanted
        .and_then(|w| list.iter().find(|p| p.name == w))
        .or_else(|| list.iter().find(|p| p.is_default))
        .or_else(|| list.first())
}

/// Las impresoras instaladas en Windows, con su estado.
#[cfg(windows)]
pub fn list() -> Vec<PrinterInfo> {
    use windows::core::PWSTR;
    use windows::Win32::Graphics::Printing::{
        EnumPrintersW, GetDefaultPrinterW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_2W,
    };

    // SAFETY: se le pide a Windows el tamaño, se aparta un búfer alineado de
    // ese tamaño y se leen solo las `count` estructuras que llenó.
    unsafe {
        let default = {
            let mut len = 0u32;
            let _ = GetDefaultPrinterW(None, &mut len);
            let mut buf = vec![0u16; len.max(1) as usize];
            if GetDefaultPrinterW(Some(PWSTR(buf.as_mut_ptr())), &mut len).as_bool() {
                String::from_utf16_lossy(&buf[..len.saturating_sub(1) as usize])
            } else {
                String::new()
            }
        };

        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let (mut needed, mut count) = (0u32, 0u32);
        let _ = EnumPrintersW(flags, None, 2, None, &mut needed, &mut count);
        if needed == 0 {
            return Vec::new();
        }
        // u64 para que las estructuras queden alineadas.
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len() * 8);
        if let Err(e) = EnumPrintersW(flags, None, 2, Some(bytes), &mut needed, &mut count) {
            tracing::warn!(error = ?e, "no se pudo leer la lista de impresoras");
            return Vec::new();
        }
        let infos = std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_2W, count as usize);
        let mut out: Vec<PrinterInfo> = infos
            .iter()
            .filter(|i| !i.pPrinterName.is_null())
            .map(|i| {
                let name = i.pPrinterName.to_string().unwrap_or_default();
                PrinterInfo { is_default: name == default, state: state_of(i.Status, i.Attributes), name }
            })
            .filter(|p| !p.name.is_empty())
            .collect();
        sort(&mut out);
        out
    }
}

#[cfg(not(windows))]
pub fn list() -> Vec<PrinterInfo> {
    Vec::new()
}

/// Cómo se manda a imprimir.
#[derive(Debug, Clone)]
pub struct PrintJob {
    pub printer: String,
    pub copies: u32,
    pub grayscale: bool,
}

/// Imprime la página que se ve en `webview` (las hojas de "Acomodar e
/// imprimir", con los estilos de impresión de app.css) en la impresora
/// elegida, sin abrir el cuadro de impresión. Espera a que Windows reciba
/// el trabajo.
#[cfg(windows)]
pub async fn print_webview(webview: tauri::Webview, job: PrintJob) -> Result<(), String> {
    use std::sync::mpsc;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment6, ICoreWebView2PrintSettings2, ICoreWebView2_16, ICoreWebView2_2,
        COREWEBVIEW2_PRINT_COLLATION_COLLATED, COREWEBVIEW2_PRINT_COLOR_MODE_COLOR,
        COREWEBVIEW2_PRINT_COLOR_MODE_GRAYSCALE, COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT, COREWEBVIEW2_PRINT_STATUS,
        COREWEBVIEW2_PRINT_STATUS_PRINTER_UNAVAILABLE, COREWEBVIEW2_PRINT_STATUS_SUCCEEDED,
    };
    use webview2_com::PrintCompletedHandler;
    use windows::core::{Interface, HSTRING};

    let (tx, rx) = mpsc::channel::<windows::core::Result<COREWEBVIEW2_PRINT_STATUS>>();
    let sent = webview.with_webview(move |pw| {
        let fail = tx.clone();
        // SAFETY: llamadas a WebView2 en el hilo de la ventana, que es donde
        // Tauri corre este bloque.
        let start = || -> windows::core::Result<()> {
            unsafe {
                let core = pw.controller().CoreWebView2()?;
                let env: ICoreWebView2Environment6 = core.cast::<ICoreWebView2_2>()?.Environment()?.cast()?;
                let settings = env.CreatePrintSettings()?;
                settings.SetOrientation(COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT)?;
                settings.SetShouldPrintBackgrounds(true)?;
                settings.SetShouldPrintHeaderAndFooter(false)?;
                // Los mismos 6 mm de app.css (@page), en pulgadas.
                let margin = 6.0 / 25.4;
                settings.SetMarginTop(margin)?;
                settings.SetMarginBottom(margin)?;
                settings.SetMarginLeft(margin)?;
                settings.SetMarginRight(margin)?;
                let more: ICoreWebView2PrintSettings2 = settings.cast()?;
                more.SetPrinterName(&HSTRING::from(job.printer.as_str()))?;
                more.SetCopies(job.copies.clamp(1, 99) as i32)?;
                more.SetCollation(COREWEBVIEW2_PRINT_COLLATION_COLLATED)?;
                more.SetColorMode(if job.grayscale {
                    COREWEBVIEW2_PRINT_COLOR_MODE_GRAYSCALE
                } else {
                    COREWEBVIEW2_PRINT_COLOR_MODE_COLOR
                })?;
                let done = tx.clone();
                let handler = PrintCompletedHandler::create(Box::new(move |result, status| {
                    let _ = done.send(result.map(|()| status));
                    Ok(())
                }));
                core.cast::<ICoreWebView2_16>()?.Print(&settings, &handler)?;
                Ok(())
            }
        };
        if let Err(e) = start() {
            let _ = fail.send(Err(e));
        }
    });
    if let Err(e) = sent {
        tracing::error!(error = ?e, "no se pudo usar el navegador interno para imprimir");
        return Err("No se pudo imprimir directo.".into());
    }
    let answer = tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(std::time::Duration::from_secs(180)))
        .await
        .map_err(|_| "No se pudo imprimir directo.".to_string())?;
    match answer {
        Ok(Ok(status)) if status == COREWEBVIEW2_PRINT_STATUS_SUCCEEDED => Ok(()),
        Ok(Ok(status)) if status == COREWEBVIEW2_PRINT_STATUS_PRINTER_UNAVAILABLE => {
            Err("La impresora no contesta. Revisa que esté prendida y conectada, o elige otra.".into())
        }
        Ok(Ok(status)) => {
            tracing::warn!(status = status.0, "la impresión directa no salió");
            Err("No se pudo mandar a imprimir. Prueba con \"Opciones avanzadas\".".into())
        }
        Ok(Err(e)) => {
            tracing::warn!(error = ?e, "falló la impresión directa");
            Err("No se pudo imprimir directo en esta computadora. Usa \"Opciones avanzadas\".".into())
        }
        Err(_) => Err("La impresora tardó demasiado en contestar. Revisa la impresora y vuelve a intentarlo.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traduce_el_estado_de_windows() {
        assert_eq!(state_of(0, 0), PrinterState::Ready);
        assert_eq!(state_of(0x0100_0000, 0), PrinterState::Ready); // ahorro de energía
        assert_eq!(state_of(PRINTING, 0), PrinterState::Printing);
        assert_eq!(state_of(0, ATTRIBUTE_WORK_OFFLINE), PrinterState::Offline);
        assert_eq!(state_of(OFFLINE | PAPER_OUT, 0), PrinterState::Offline);
        assert_eq!(state_of(PAPER_JAM | PAPER_OUT, 0), PrinterState::PaperJam);
        assert_eq!(state_of(PAPER_OUT, 0), PrinterState::PaperOut);
        assert_eq!(state_of(DOOR_OPEN, 0), PrinterState::NeedsAttention);
        assert_eq!(state_of(NO_TONER, 0), PrinterState::NeedsAttention);
        assert_eq!(state_of(PAUSED, 0), PrinterState::Paused);
    }

    #[test]
    fn elige_la_impresora() {
        let p = |name: &str, is_default: bool| PrinterInfo { name: name.into(), is_default, state: PrinterState::Ready };
        let mut list = vec![p("zeta", false), p("Microsoft Print to PDF", false), p("Multifuncional", true)];
        sort(&mut list);
        assert_eq!(list.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Multifuncional", "Microsoft Print to PDF", "zeta"]);
        assert_eq!(pick(&list, Some("zeta")).unwrap().name, "zeta");
        assert_eq!(pick(&list, Some("ya no existe")).unwrap().name, "Multifuncional");
        assert_eq!(pick(&list, None).unwrap().name, "Multifuncional");
        assert!(pick(&[], None).is_none());
    }
}
