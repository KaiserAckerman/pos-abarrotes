//! Actualizaciones del programa (etapa 1.8, D31).
//!
//! - Las versiones se publican en GitHub Releases con un `latest.json`
//!   firmado (ver `.github/workflows/release.yml`). El programa lo consulta
//!   con `tauri-plugin-updater`, que revisa la firma con la llave pública de
//!   `tauri.conf.json` antes de instalar: un instalador sin la firma correcta
//!   nunca se instala.
//! - Todo pasa en Rust: la interfaz no tiene permiso para los comandos del
//!   plugin, solo para `update_check` y `update_install` (D20).
//! - Nunca se instala con una venta en curso, y antes de instalar se hace un
//!   respaldo `antes-de-actualizar`. Al abrir la versión nueva, `db::open`
//!   hace otro (`antes-de-migrar`) si hay migraciones pendientes.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::{AppError, AppResult};

/// La versión nueva encontrada por la última búsqueda, lista para instalar.
#[derive(Default)]
pub struct PendingUpdate(pub Mutex<Option<Update>>);

impl PendingUpdate {
    fn set(&self, update: Option<Update>) {
        if let Ok(mut slot) = self.0.lock() {
            *slot = update;
        }
    }

    /// Copia de la versión encontrada (sin dejar el candado tomado mientras
    /// se descarga).
    pub fn get(&self) -> Option<Update> {
        self.0.lock().ok().and_then(|slot| slot.clone())
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    /// Notas de la versión (la sección de `CHANGELOG.md`).
    pub notes: Option<String>,
    /// Cuándo se publicó (ISO 8601), si el archivo lo dice.
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheck {
    pub current_version: String,
    /// `None` si ya se tiene la versión más nueva.
    pub available: Option<UpdateInfo>,
}

/// Avance de la instalación, para la barra de la interfaz.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "stage", rename_all = "camelCase")]
pub enum UpdateProgress {
    /// Haciendo el respaldo antes de actualizar.
    Backup,
    /// Descargando: bytes recibidos y total (si el servidor lo dice).
    #[serde(rename_all = "camelCase")]
    Download { downloaded: u64, total: Option<u64> },
    /// Abriendo el instalador; el programa se cierra y vuelve a abrir solo.
    Install,
}

/// `true` si esta versión del programa trae la llave pública para revisar
/// las firmas. Sin ella no se busca nada: nunca se instalaría sin revisar.
pub fn is_configured<R: Runtime>(app: &AppHandle<R>) -> bool {
    pubkey_is_set(app.config().plugins.0.get("updater"))
}

fn pubkey_is_set(updater_config: Option<&serde_json::Value>) -> bool {
    updater_config
        .and_then(|c| c.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

const NOT_CONFIGURED: &str =
    "Esta versión del programa todavía no puede buscar actualizaciones. Pide ayuda a quien te instaló el programa.";

const NO_INTERNET: &str =
    "No se pudo buscar actualizaciones. Revisa que la computadora tenga internet e inténtalo otra vez.";

/// Busca una versión nueva y la guarda en `pending` para instalarla después.
pub async fn check<R: Runtime>(app: &AppHandle<R>, pending: &PendingUpdate) -> AppResult<UpdateCheck> {
    let current_version = app.package_info().version.to_string();
    if !is_configured(app) {
        return Err(AppError::User(NOT_CONFIGURED.into()));
    }
    let updater = app.updater().map_err(|e| {
        tracing::error!(error = ?e, "no se pudo preparar el actualizador");
        AppError::User(NOT_CONFIGURED.into())
    })?;
    let found = updater.check().await.map_err(|e| {
        tracing::warn!(error = ?e, "no se pudo buscar actualizaciones");
        AppError::User(NO_INTERNET.into())
    })?;
    let available = found.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone().filter(|b| !b.trim().is_empty()),
        date: u.date.map(|d| d.to_string()),
    });
    tracing::info!(current = %current_version, available = ?available.as_ref().map(|a| &a.version), "búsqueda de actualizaciones");
    pending.set(found);
    Ok(UpdateCheck { current_version, available })
}

/// Descarga la versión encontrada, revisando la firma. `on_progress` recibe
/// el avance en porcentaje redondeado (no en cada pedazo).
pub async fn download(update: &Update, mut on_progress: impl FnMut(UpdateProgress)) -> AppResult<Vec<u8>> {
    let mut downloaded: u64 = 0;
    let mut last_step: Option<u64> = None;
    update
        .download(
            |chunk, total| {
                downloaded += chunk as u64;
                // Un aviso por cada 1 % (o cada MB si no se sabe el total).
                let step = match total {
                    Some(t) if t > 0 => downloaded * 100 / t,
                    _ => downloaded / 1_000_000,
                };
                if last_step != Some(step) {
                    last_step = Some(step);
                    on_progress(UpdateProgress::Download { downloaded, total });
                }
            },
            || {},
        )
        .await
        .map_err(|e| {
            tracing::warn!(error = ?e, "no se pudo descargar la actualización");
            AppError::User(
                "No se pudo descargar la actualización. Revisa que haya internet e inténtalo otra vez. El programa sigue igual."
                    .into(),
            )
        })
}

/// Abre el instalador (revisa la firma otra vez). En Windows el programa se
/// cierra aquí mismo y el instalador lo vuelve a abrir al terminar.
pub fn install(update: &Update, bytes: &[u8]) -> AppResult<()> {
    update.install(bytes).map_err(|e| {
        tracing::error!(error = ?e, "no se pudo instalar la actualización");
        AppError::User("No se pudo instalar la actualización. El programa sigue igual; inténtalo otra vez más tarde.".into())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pubkey_must_be_present_and_not_blank() {
        assert!(!pubkey_is_set(None));
        assert!(!pubkey_is_set(Some(&json!({}))));
        assert!(!pubkey_is_set(Some(&json!({ "pubkey": "" }))));
        assert!(!pubkey_is_set(Some(&json!({ "pubkey": "   " }))));
        assert!(pubkey_is_set(Some(&json!({ "pubkey": "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWdu" }))));
    }

    #[test]
    fn progress_is_sent_with_stage_tag() {
        let v = serde_json::to_value(UpdateProgress::Download { downloaded: 10, total: Some(100) }).unwrap();
        assert_eq!(v, json!({ "stage": "download", "downloaded": 10, "total": 100 }));
        assert_eq!(serde_json::to_value(UpdateProgress::Backup).unwrap(), json!({ "stage": "backup" }));
        assert_eq!(serde_json::to_value(UpdateProgress::Install).unwrap(), json!({ "stage": "install" }));
    }
}
