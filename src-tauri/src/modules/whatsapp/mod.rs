//! WhatsApp Web en una ventana propia del programa (fase 2, D35).
//!
//! - La ventana abre `https://web.whatsapp.com` y **no tiene acceso a los
//!   comandos** del programa: en `capabilities/` solo la ventana `main` tiene
//!   permisos (D20).
//! - Lo que se descarga ahí (tocar un documento, o la flecha de descargar en
//!   una foto) se guarda en la carpeta de impresiones y se avisa a la ventana
//!   principal con el evento `print-file-arrived`.
//! - La sesión (el QR que se escanea con el celular) se queda guardada en el
//!   perfil del navegador interno del programa, así que solo se vincula una
//!   vez.
//! - Cerrar la ventana solo la esconde, para que WhatsApp no tenga que
//!   volver a cargar; al cerrar la ventana principal se cierra todo
//!   (`lib.rs`).
//! - Los enlaces a otras páginas se abren en el navegador de la PC, no aquí.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use tauri::webview::{DownloadEvent, NewWindowResponse, WebviewWindowBuilder};
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WindowEvent};

use crate::error::{AppError, AppResult};

/// Etiqueta de la ventana. No aparece en `capabilities/`: sin permisos.
pub const LABEL: &str = "whatsapp";

const HOME: &str = "https://web.whatsapp.com/";

/// Evento que recibe la ventana principal cuando llega un archivo. Lleva
/// el nombre del archivo (o vacío si no se supo, como en Mac).
pub const FILE_ARRIVED_EVENT: &str = "print-file-arrived";

/// Descargas que empezaron y no han terminado: dirección → archivo donde
/// se está guardando. Sirve para no dar el mismo nombre a dos descargas y
/// para saber el nombre al terminar (en Mac no lo dice).
#[derive(Default)]
pub struct Downloads(Mutex<HashMap<String, PathBuf>>);

/// ¿La dirección es de WhatsApp? Solo esas páginas se abren en la ventana.
pub fn is_whatsapp(url: &Url) -> bool {
    match url.scheme() {
        "https" => {}
        // Las descargas de WhatsApp Web son `blob:`; `about:blank` y `data:`
        // los usa la página por dentro.
        "blob" | "about" | "data" => return true,
        _ => return false,
    }
    let Some(host) = url.host_str() else { return false };
    let host = host.to_ascii_lowercase();
    ["whatsapp.com", "whatsapp.net"]
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// Abre un enlace externo en el navegador de la PC.
fn open_outside(url: &Url) {
    if matches!(url.scheme(), "http" | "https" | "mailto" | "tel") {
        if let Err(e) = tauri_plugin_opener::open_url(url.as_str(), None::<&str>) {
            tracing::warn!(error = ?e, "no se pudo abrir el enlace en el navegador");
        }
    }
}

/// Muestra la ventana de WhatsApp (la crea si no existe).
/// `user_agent`: si no está vacío, reemplaza el del navegador interno (por si
/// algún día WhatsApp Web no lo acepta; se pone en `settings`).
pub fn open(app: &AppHandle, print_dir: PathBuf, user_agent: Option<String>) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.unminimize();
        window
            .show()
            .and_then(|_| window.set_focus())
            .map_err(|e| AppError::User(format!("No se pudo mostrar WhatsApp. {e}")))?;
        return Ok(());
    }

    let url: Url = HOME.parse().expect("dirección fija válida");
    let download_app = app.clone();
    let mut builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url))
        .title("WhatsApp")
        .inner_size(1200.0, 820.0)
        .min_inner_size(900.0, 600.0)
        .center()
        .on_navigation(|url| {
            if is_whatsapp(url) {
                true
            } else {
                open_outside(url);
                false
            }
        })
        .on_new_window(|url, _features| {
            // Los enlaces que mandan en los chats piden ventana nueva: van al
            // navegador de la PC.
            open_outside(&url);
            NewWindowResponse::Deny
        })
        .on_download(move |_webview, event| on_download(&download_app, &print_dir, event));
    if let Some(ua) = user_agent.filter(|ua| !ua.trim().is_empty()) {
        builder = builder.user_agent(ua.trim());
    }
    let window = builder
        .build()
        .map_err(|e| AppError::User(format!("No se pudo abrir WhatsApp. {e}")))?;

    // Cerrar solo esconde: así no se vuelve a cargar cada vez.
    let hide = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = hide.hide();
        }
    });
    Ok(())
}

fn on_download(app: &AppHandle, print_dir: &std::path::Path, event: DownloadEvent<'_>) -> bool {
    let downloads = app.state::<Downloads>();
    let Ok(mut pending) = downloads.0.lock() else {
        return false;
    };
    match event {
        DownloadEvent::Requested { url, destination } => {
            // El navegador ya propone un nombre (el del archivo en el chat).
            let suggested = destination
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_string)
                .or_else(|| url.path_segments().and_then(|mut s| s.next_back()).map(str::to_string))
                .unwrap_or_default();
            if let Err(e) = std::fs::create_dir_all(print_dir) {
                tracing::error!(error = ?e, "no se pudo crear la carpeta de impresiones");
                return false;
            }
            let path = crate::modules::printing::unique_path(print_dir, &suggested, |p| pending.values().any(|v| v == p));
            tracing::info!(file = %path.display(), "descarga de WhatsApp");
            *destination = path.clone();
            pending.insert(url.to_string(), path);
            true
        }
        DownloadEvent::Finished { url, path, success } => {
            let reserved = pending.remove(url.as_str());
            drop(pending);
            if !success {
                tracing::warn!(url = %url, "una descarga de WhatsApp no terminó");
                return true;
            }
            let name = path
                .or(reserved)
                .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_string))
                .unwrap_or_default();
            if let Err(e) = app.emit_to("main", FILE_ARRIVED_EVENT, name) {
                tracing::warn!(error = ?e, "no se pudo avisar que llegó un archivo");
            }
            true
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_whatsapp_se_abre_en_la_ventana() {
        let ok = |s: &str| is_whatsapp(&s.parse().unwrap());
        assert!(ok("https://web.whatsapp.com/"));
        assert!(ok("https://static.whatsapp.net/rsrc.php"));
        assert!(ok("https://whatsapp.com/"));
        assert!(ok("blob:https://web.whatsapp.com/1234"));
        assert!(!ok("http://web.whatsapp.com/"));
        assert!(!ok("https://google.com/"));
        assert!(!ok("https://whatsapp.com.malo.example/"));
        assert!(!ok("https://notwhatsapp.com/"));
        assert!(!ok("file:///C:/Windows/win.ini"));
    }
}
