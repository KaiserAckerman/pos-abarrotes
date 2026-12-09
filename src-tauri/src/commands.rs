//! Capa delgada entre la interfaz y los módulos: aquí solo se recibe la
//! petición, se toma la conexión y se llama al módulo correspondiente.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::State;

use crate::db::{self, Db};
use crate::error::{AppError, AppResult};
use crate::modules::sales::{CurrentSale, SaleView};
use crate::modules::{inventory, settings};

/// Venta en curso compartida con los comandos (vive en memoria, ver `sales`).
#[derive(Default)]
pub struct SaleState(pub Mutex<CurrentSale>);

/// Cuántos resultados muestra la búsqueda por nombre.
const SEARCH_LIMIT: usize = 8;

fn lock(db: &Db) -> AppResult<MutexGuard<'_, rusqlite::Connection>> {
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
    pub demo_product_count: i64,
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
        demo_product_count: inventory::demo::count(&conn)?,
        features: settings::features(&conn)?,
    })
}

fn lock_sale(state: &SaleState) -> AppResult<MutexGuard<'_, CurrentSale>> {
    state
        .0
        .lock()
        .map_err(|_| AppError::User("La venta está ocupada. Cierra y vuelve a abrir el programa.".into()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    /// `false` si el código no está registrado (la venta no cambia).
    pub found: bool,
    pub sale: SaleView,
}

/// La venta en curso tal como está (al abrir la pantalla Vender).
#[tauri::command]
pub fn current_sale(sale: State<'_, SaleState>) -> AppResult<SaleView> {
    Ok(lock_sale(&sale)?.view())
}

/// Agrega a la venta el producto con ese código de barras (lector o tecleado + Enter).
#[tauri::command]
pub fn sale_add_barcode(db: State<'_, Db>, sale: State<'_, SaleState>, barcode: String) -> AppResult<ScanResult> {
    let product = inventory::find_by_barcode(&*lock(&db)?, &barcode)?;
    let mut current = lock_sale(&sale)?;
    match product {
        Some(p) => Ok(ScanResult { found: true, sale: current.add_product(&p)? }),
        None => Ok(ScanResult { found: false, sale: current.view() }),
    }
}

/// Agrega a la venta un producto elegido de la lista de búsqueda.
#[tauri::command]
pub fn sale_add_product(db: State<'_, Db>, sale: State<'_, SaleState>, product_id: i64) -> AppResult<SaleView> {
    let product = inventory::find_by_id(&*lock(&db)?, product_id)?
        .ok_or_else(|| AppError::User("Ese producto ya no está disponible.".into()))?;
    lock_sale(&sale)?.add_product(&product)
}

/// Botones + y − de un renglón.
#[tauri::command]
pub fn sale_change_qty(sale: State<'_, SaleState>, line_id: u64, delta: i64) -> AppResult<SaleView> {
    lock_sale(&sale)?.change_qty(line_id, delta)
}

/// Botón "Quitar" de un renglón.
#[tauri::command]
pub fn sale_remove_line(sale: State<'_, SaleState>, line_id: u64) -> AppResult<SaleView> {
    lock_sale(&sale)?.remove_line(line_id)
}

/// Botón "Deshacer" después de quitar un producto.
#[tauri::command]
pub fn sale_undo_remove(sale: State<'_, SaleState>) -> AppResult<SaleView> {
    lock_sale(&sale)?.undo_remove()
}

/// Búsqueda de productos por nombre (o parte del código) mientras se escribe.
#[tauri::command]
pub fn search_products(db: State<'_, Db>, query: String) -> AppResult<Vec<inventory::Product>> {
    inventory::search(&*lock(&db)?, &query, SEARCH_LIMIT)
}

/// Configuración: carga el catálogo de prueba. Devuelve cuántos se agregaron.
#[tauri::command]
pub fn load_demo_catalog(db: State<'_, Db>) -> AppResult<usize> {
    inventory::demo::load(&mut *lock(&db)?)
}

/// Configuración: quita el catálogo de prueba. Devuelve cuántos se quitaron.
#[tauri::command]
pub fn remove_demo_catalog(db: State<'_, Db>, sale: State<'_, SaleState>) -> AppResult<usize> {
    if !lock_sale(&sale)?.view().lines.is_empty() {
        return Err(AppError::User(
            "Hay una venta en curso. Termínala o quita sus productos antes de quitar los productos de prueba.".into(),
        ));
    }
    inventory::demo::remove(&mut *lock(&db)?)
}
