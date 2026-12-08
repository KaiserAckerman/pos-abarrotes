//! Capa delgada entre la interfaz y los módulos: aquí solo se recibe la
//! petición, se toma la conexión y se llama al módulo correspondiente.

use std::collections::BTreeMap;

use serde::Serialize;
use tauri::State;

use crate::db::{self, Db};
use crate::error::{AppError, AppResult};
use crate::modules::{inventory, settings};

fn lock(db: &Db) -> AppResult<std::sync::MutexGuard<'_, rusqlite::Connection>> {
    db.conn
        .lock()
        .map_err(|_| AppError::User("La base de datos está ocupada. Cierra y vuelve a abrir el programa.".into()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub version: String,
    pub db_path: String,
    pub schema_version: i64,
    pub product_count: i64,
    pub features: BTreeMap<String, bool>,
}

/// Estado general: versión, base de datos y módulos encendidos.
#[tauri::command]
pub fn app_status(app: tauri::AppHandle, db: State<'_, Db>) -> AppResult<AppStatus> {
    let conn = lock(&db)?;
    Ok(AppStatus {
        version: app.package_info().version.to_string(),
        db_path: db.path.display().to_string(),
        schema_version: db::schema_version(&conn)?,
        product_count: inventory::count_active(&conn)?,
        features: settings::features(&conn)?,
    })
}

/// Busca un producto por su código de barras (lo que manda el lector).
#[tauri::command]
pub fn find_product_by_barcode(db: State<'_, Db>, barcode: String) -> AppResult<Option<inventory::Product>> {
    let conn = lock(&db)?;
    inventory::find_by_barcode(&conn, &barcode)
}
