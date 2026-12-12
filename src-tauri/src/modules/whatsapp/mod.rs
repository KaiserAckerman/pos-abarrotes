//! WhatsApp Web dentro de la ventana del programa, como una pestaña más
//! (fase 2, D35 y D36).
//!
//! - Es un segundo navegador interno ("webview" con etiqueta `whatsapp`)
//!   puesto encima de la ventana principal, justo debajo de las pestañas.
//!   La interfaz le dice dónde va y de qué tamaño (`show`) y lo esconde al
//!   cambiar de pestaña (`hide`); no se cierra, así WhatsApp no tiene que
//!   volver a cargar.
//! - **No tiene acceso a los comandos** del programa: en `capabilities/` el
//!   permiso es solo para el navegador `main` (D20), y además es una página
//!   de internet, que Tauri no deja llamar a nada sin permiso explícito.
//! - Solo navega en páginas de WhatsApp; los demás enlaces se abren en el
//!   navegador de la PC.
//! - Lo que se descarga ahí (tocar un documento, o la flecha de descargar en
//!   una foto) se guarda en la carpeta de impresiones y se avisa a la
//!   interfaz con el evento `print-file-arrived`.
//! - La sesión (el QR que se escanea con el celular) se queda guardada en el
//!   perfil del navegador interno del programa, así que solo se vincula una
//!   vez.
//!
//! Todo lo que crea o mueve el navegador se llama desde comandos `async`:
//! en Windows, crear un navegador desde un comando normal lo deja en blanco
//! (se traba esperando al hilo principal). Eso fue lo que pasó en la primera
//! versión (ventana en blanco).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use tauri::webview::{DownloadEvent, NewWindowResponse, Webview, WebviewBuilder};
use tauri::{AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, Url, WebviewUrl};

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::modules::printing::jobs::{self, Sender};

/// Etiqueta del navegador de WhatsApp. No aparece en `capabilities/`.
pub const LABEL: &str = "whatsapp";

/// Ventana (y navegador) de la interfaz del programa.
const MAIN: &str = "main";

const HOME: &str = "https://web.whatsapp.com/";

/// Evento que recibe la interfaz cuando llega un archivo. Lleva el nombre
/// del archivo (o vacío si no se supo, como en Mac).
pub const FILE_ARRIVED_EVENT: &str = "print-file-arrived";

/// Descargas que empezaron y no han terminado, por dirección. Sirve para no
/// dar el mismo nombre a dos descargas, para saber el nombre al terminar
/// (en Mac no lo dice) y para guardar de qué chat vino (D38).
#[derive(Default)]
pub struct Downloads(Mutex<HashMap<String, PendingDownload>>);

pub struct PendingDownload {
    /// Archivo donde se está guardando.
    path: PathBuf,
    /// Chat que estaba abierto, cuando el script lo responde.
    sender: Option<Sender>,
}

/// Lee el chat abierto en WhatsApp Web: el nombre que se ve arriba del chat
/// y el identificador de algún mensaje (trae el número en los chats de una
/// persona). Si WhatsApp cambia su página y no encuentra nada, regresa
/// `null` y el archivo llega igual, sin chat.
const CHAT_SCRIPT: &str = r#"(function () {
  try {
    var main = document.querySelector('#main');
    if (!main) return null;
    var name = null;
    var header = main.querySelector('header');
    if (header) {
      var el = header.querySelector('span[dir="auto"][title]') || header.querySelector('span[dir="auto"]');
      if (el) name = (el.getAttribute('title') || el.textContent || '').trim() || null;
    }
    var jid = null;
    var msgs = main.querySelectorAll('[data-id*="@"]');
    for (var i = 0; i < msgs.length && !jid; i++) {
      var m = (msgs[i].getAttribute('data-id') || '').match(/(\d+@(?:c\.us|s\.whatsapp\.net|g\.us|lid))/);
      if (m) jid = m[1];
    }
    return { name: name, jid: jid };
  } catch (e) {
    return null;
  }
})()"#;

/// ¿La dirección es de WhatsApp? Solo esas páginas se abren en la pestaña.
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

fn ui_error(what: &str, e: impl std::fmt::Display) -> AppError {
    tracing::error!(error = %e, "{what}");
    AppError::User(format!("{what}. Cierra el programa y vuelve a abrirlo."))
}

/// En Mac el navegador interno (WKWebView) no dice qué versión de Safari es,
/// y WhatsApp Web lo toma por un Safari viejo ("WhatsApp funciona con Safari
/// 15 o versiones posteriores"). Se presenta como el Safari que en realidad
/// es (mismo motor WebKit). En Windows (WebView2) WhatsApp ya lo reconoce
/// como Microsoft Edge, que es lo que es, y no se cambia nada.
#[cfg(target_os = "macos")]
const DEFAULT_USER_AGENT: Option<&str> = Some(
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15",
);
#[cfg(not(target_os = "macos"))]
const DEFAULT_USER_AGENT: Option<&str> = None;

/// El que se usa: el de `settings` si se puso uno, si no el de este sistema.
fn user_agent_for(configured: Option<String>) -> Option<String> {
    configured
        .map(|ua| ua.trim().to_string())
        .filter(|ua| !ua.is_empty())
        .or_else(|| DEFAULT_USER_AGENT.map(str::to_string))
}

/// El navegador de WhatsApp; lo crea (escondido) si todavía no existe.
/// `user_agent`: si no está vacío, reemplaza el del navegador interno (por si
/// algún día WhatsApp Web no lo acepta; se pone en `settings`).
pub fn ensure(app: &AppHandle, print_dir: PathBuf, user_agent: Option<String>) -> AppResult<Webview> {
    if let Some(webview) = app.get_webview(LABEL) {
        return Ok(webview);
    }
    let window = app
        .get_window(MAIN)
        .ok_or_else(|| AppError::User("No se encontró la ventana del programa.".into()))?;

    let url: Url = HOME.parse().expect("dirección fija válida");
    let download_app = app.clone();
    let mut builder = WebviewBuilder::new(LABEL, WebviewUrl::External(url))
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
        .on_download(move |webview, event| on_download(&download_app, &webview, &print_dir, event));
    if let Some(ua) = user_agent_for(user_agent) {
        builder = builder.user_agent(&ua);
    }
    tracing::info!("se crea la pestaña de WhatsApp");
    let webview = window
        .add_child(builder, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0))
        .map_err(|e| ui_error("No se pudo abrir WhatsApp", e))?;
    webview.hide().map_err(|e| ui_error("No se pudo acomodar WhatsApp", e))?;
    Ok(webview)
}

/// Pone WhatsApp en el lugar que le toca en la pantalla (en píxeles de la
/// interfaz, desde la esquina de arriba a la izquierda) y lo muestra.
pub fn show(webview: &Webview, x: f64, y: f64, width: f64, height: f64) -> AppResult<()> {
    let (dx, dy) = main_offset(webview);
    let (x, y) = (x + dx, y + dy);
    let bounds = tauri::Rect {
        position: LogicalPosition::new(x.max(0.0), y.max(0.0)).into(),
        size: LogicalSize::new(width.max(1.0), height.max(1.0)).into(),
    };
    webview
        .set_bounds(bounds)
        .and_then(|_| webview.show())
        .map_err(|e| ui_error("No se pudo mostrar WhatsApp", e))
}

/// Dónde empieza la interfaz del programa dentro de la ventana, en las
/// mismas medidas que usa `set_bounds`. En Mac la ventana cuenta desde
/// arriba de la barra del título, así que WhatsApp salía corrido hacia
/// arriba más o menos lo que mide esa barra (D53). La interfaz está en ese
/// mismo lugar, así que se suma lo que ella esté corrida. En Windows la
/// interfaz empieza en 0, 0.
#[cfg(target_os = "macos")]
fn main_offset(webview: &Webview) -> (f64, f64) {
    let main = webview.window().get_webview("main");
    let Some(bounds) = main.and_then(|m| m.bounds().ok()) else { return (0.0, 0.0) };
    let scale = webview.window().scale_factor().unwrap_or(1.0);
    let pos = bounds.position.to_logical::<f64>(scale);
    (pos.x, pos.y)
}

#[cfg(not(target_os = "macos"))]
fn main_offset(_webview: &Webview) -> (f64, f64) {
    (0.0, 0.0)
}

/// Esconde WhatsApp (al cambiar de pestaña). Sigue cargado.
pub fn hide(app: &AppHandle) -> AppResult<()> {
    if let Some(webview) = app.get_webview(LABEL) {
        webview.hide().map_err(|e| ui_error("No se pudo esconder WhatsApp", e))?;
    }
    Ok(())
}

/// "Volver a cargar": abre otra vez la página de WhatsApp, por si se trabó.
pub fn reload(app: &AppHandle) -> AppResult<()> {
    if let Some(webview) = app.get_webview(LABEL) {
        let url: Url = HOME.parse().expect("dirección fija válida");
        webview.navigate(url).map_err(|e| ui_error("No se pudo volver a cargar WhatsApp", e))?;
    }
    Ok(())
}

/// Avisa a la interfaz que llegó un archivo.
fn notify(app: &AppHandle, name: String) {
    if let Err(e) = app.emit_to(EventTarget::webview(MAIN), FILE_ARRIVED_EVENT, name) {
        tracing::warn!(error = ?e, "no se pudo avisar que llegó un archivo");
    }
}

/// Anota en `print_jobs` los archivos que llegaron, con su chat.
fn record(app: &AppHandle, names: &[String], sender: &Sender) {
    let db = app.state::<Db>();
    let Ok(conn) = db.conn.lock() else { return };
    for name in names {
        if let Err(e) = jobs::record_whatsapp(&conn, name, sender) {
            tracing::warn!(error = ?e, "no se pudo anotar el archivo que llegó");
        }
    }
}

fn on_download(app: &AppHandle, webview: &Webview, print_dir: &std::path::Path, event: DownloadEvent<'_>) -> bool {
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
            let path =
                crate::modules::printing::unique_path(print_dir, &suggested, |p| pending.values().any(|v| v.path == p));
            tracing::info!(file = %path.display(), "descarga de WhatsApp");
            *destination = path.clone();
            let key = url.to_string();
            pending.insert(key.clone(), PendingDownload { path: path.clone(), sender: None });
            drop(pending);

            // De qué chat viene (D38). La respuesta llega después; si la
            // descarga ya terminó, se completa el renglón.
            let app = app.clone();
            let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            let asked = webview.eval_with_callback(CHAT_SCRIPT, move |json| {
                let sender = jobs::sender_from_script(&json);
                if sender.is_empty() {
                    return;
                }
                let downloads = app.state::<Downloads>();
                if let Ok(mut pending) = downloads.0.lock() {
                    if let Some(p) = pending.get_mut(&key) {
                        p.sender = Some(sender);
                        return;
                    }
                }
                let db = app.state::<Db>();
                if let Ok(conn) = db.conn.lock() {
                    let _ = jobs::fill_sender(&conn, &file_name, &sender);
                }
                notify(&app, String::new());
            });
            if let Err(e) = asked {
                tracing::warn!(error = ?e, "no se pudo leer el chat de la descarga");
            }
            true
        }
        DownloadEvent::Finished { url, path, success } => {
            let reserved = pending.remove(url.as_str());
            drop(pending);
            if !success {
                tracing::warn!(url = %url, "una descarga de WhatsApp no terminó");
                return true;
            }
            let sender = reserved.as_ref().and_then(|p| p.sender.clone()).unwrap_or_default();
            let Some(file) = path.or(reserved.map(|p| p.path)) else {
                notify(app, String::new());
                return true;
            };
            let name = file.file_name().and_then(|n| n.to_str()).map(str::to_string).unwrap_or_default();
            if crate::modules::printing::is_zip(&name) {
                // "Descargar todo" de un grupo de fotos llega como .zip: se
                // abre solo, en otro hilo para no trabar la pantalla.
                let app = app.clone();
                let dir = print_dir.to_path_buf();
                std::thread::spawn(move || match crate::modules::printing::extract_zip(&dir, &file) {
                    Ok(names) if !names.is_empty() => {
                        record(&app, &names, &sender);
                        names.into_iter().for_each(|n| notify(&app, n));
                    }
                    Ok(_) => notify(&app, name),
                    Err(e) => {
                        tracing::warn!(error = ?e, "no se pudo abrir el .zip de WhatsApp");
                        record(&app, std::slice::from_ref(&name), &sender);
                        notify(&app, name);
                    }
                });
            } else {
                record(app, std::slice::from_ref(&name), &sender);
                notify(app, name);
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
    fn el_agente_de_settings_gana_y_en_mac_hay_uno_de_safari() {
        assert_eq!(user_agent_for(Some("  Prueba/1.0 ".into())).as_deref(), Some("Prueba/1.0"));
        let default = user_agent_for(Some("   ".into()));
        assert_eq!(default, user_agent_for(None));
        if cfg!(target_os = "macos") {
            assert!(default.unwrap().contains("Version/18"));
        } else {
            assert!(default.is_none());
        }
    }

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
