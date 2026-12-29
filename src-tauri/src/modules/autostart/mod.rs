//! "Abrir al encender la computadora" (D54).
//!
//! La elección no se guarda en la base: es de cada computadora y la lleva el
//! propio sistema (en Windows, el registro `Run` del usuario, el mismo que se
//! ve en Administrador de tareas → Inicio). Por eso siempre se le pregunta al
//! sistema, y si alguien lo apaga desde Windows, aquí también se ve apagado.

use serde::Serialize;
use tauri_plugin_autostart::ManagerExt;

use crate::error::{AppError, AppResult};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutostartStatus {
    /// `false` en modo desarrollo: ese ejecutable no abre sin `tauri dev`.
    pub available: bool,
    pub enabled: bool,
}

pub fn status(app: &tauri::AppHandle) -> AppResult<AutostartStatus> {
    let available = !tauri::is_dev();
    let enabled = app.autolaunch().is_enabled().map_err(|e| {
        tracing::error!(error = %e, "no se pudo leer el arranque automático");
        AppError::User("No se pudo saber si el programa abre al encender la computadora.".into())
    })?;
    Ok(AutostartStatus { available, enabled })
}

/// Enciende o apaga el arranque automático y regresa cómo quedó de verdad.
pub fn set(app: &tauri::AppHandle, on: bool) -> AppResult<AutostartStatus> {
    if tauri::is_dev() {
        return Err(AppError::User("Esto solo funciona en el programa instalado.".into()));
    }
    let manager = app.autolaunch();
    let result = if on { manager.enable() } else { manager.disable() };
    result.map_err(|e| {
        tracing::error!(error = %e, on, "no se pudo cambiar el arranque automático");
        AppError::User("No se pudo guardar el cambio. Inténtalo otra vez.".into())
    })?;
    tracing::info!(on, "arranque automático cambiado");
    status(app)
}
