//! Capa delgada entre la interfaz y los módulos: aquí solo se recibe la
//! petición, se toma la conexión y se llama al módulo correspondiente.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use serde::Serialize;
use tauri::State;

use crate::db::{self, Db};
use crate::error::{AppError, AppResult};
use crate::modules::sales::checkout::{self, DaySummary, Receipt};
use crate::modules::sales::closing::{self, CashOverview, Closing};
use crate::modules::sales::history::{self, SaleDetail, SaleSummary};
use crate::modules::sales::{draft, CurrentSale, SaleView};
use crate::modules::inventory::catalog::{self, Category, ListFilter, ProductDetail, ProductInput, ProductList};
use crate::modules::inventory::import::{self, ImportSummary};
use crate::modules::inventory::stock::{self, Movement};
use crate::modules::inventory::tags::{self, SaveTag, TagProduct, TagSummary};
use crate::modules::autostart::{self, AutostartStatus};
use crate::modules::backup::{self, BackupFile};
use crate::modules::updates::{self, PendingUpdate, UpdateCheck, UpdateProgress};
use crate::modules::reports::{self, PeriodReport, ProductRow, ProductsReport, TagsReport};
use crate::modules::mercadopago::{self, api as mp_api, CardCharge, MpConfig};
use crate::modules::{inventory, printing, scanner, settings, whatsapp};

/// Venta en curso compartida con los comandos (vive en memoria y se copia a
/// la base en cada cambio, ver `sales`).
#[derive(Default)]
pub struct SaleState(pub Mutex<CurrentSale>);

/// Si la base no abrió al arrancar, qué pasó y dónde están los archivos para
/// que soporte lo revise (1.9). `None` si todo abrió bien.
pub struct StartupProblem(pub Option<StartupInfo>);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupInfo {
    pub detail: String,
    /// La base es de una versión más nueva del programa: la salida es
    /// instalar la versión nueva, y la pantalla la busca e instala sola.
    pub too_new: bool,
    pub data_dir: String,
    pub log_dir: String,
}

/// ¿La base no abrió porque es de una versión más nueva del programa?
pub fn is_too_new(e: &AppError) -> bool {
    use rusqlite_migration::{Error, MigrationDefinitionError};
    matches!(e, AppError::Migration(Error::MigrationDefinition(MigrationDefinitionError::DatabaseTooFarAhead)))
}

/// Mensaje para la pantalla de "no se pudo abrir": si la base es de una
/// versión más nueva del programa lo dice, porque la salida es otra
/// (instalar la versión nueva, no la vieja).
pub fn startup_detail(e: &AppError) -> String {
    if is_too_new(e) {
        return "Los datos son de una versión más nueva del programa que la que está instalada.".into();
    }
    e.to_string()
}

/// Lo primero que pregunta la interfaz al abrir: si la base no abrió, no se
/// dibujan las pantallas (todos los demás comandos la necesitan).
#[tauri::command]
pub fn startup_problem(problem: State<'_, StartupProblem>) -> Option<StartupInfo> {
    problem.0.clone()
}

/// Cuántos resultados muestra la búsqueda por nombre.
const SEARCH_LIMIT: usize = 8;

/// Cuántos productos muestra la lista de la pantalla Productos.
const CATALOG_LIMIT: usize = 100;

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
    /// Ventas de la caja abierta (la del día).
    pub day: DaySummary,
    /// Volumen de los sonidos, de 0 a 100.
    pub sound_volume: i64,
    /// Está abierto el modo de prueba (D43): base aparte con ventas inventadas.
    pub test_mode: bool,
}

/// Estado general: versión, base de datos y módulos encendidos.
#[tauri::command]
pub fn app_status(app: tauri::AppHandle, db: State<'_, Db>) -> AppResult<AppStatus> {
    let conn = lock(&db)?;
    Ok(AppStatus {
        version: app.package_info().version.to_string(),
        db_path: db.path().display().to_string(),
        schema_version: db::schema_version(&conn)?,
        product_count: inventory::count_active(&conn)?,
        demo_product_count: inventory::demo::count(&conn)?,
        features: settings::features(&conn)?,
        day: checkout::day_summary(&conn)?,
        sound_volume: settings::sound_volume(&conn)?,
        test_mode: db.test_mode(),
    })
}

/// Configuración: ¿el programa abre solo al encender la computadora? (D54)
#[tauri::command]
pub fn autostart_status(app: tauri::AppHandle) -> AppResult<AutostartStatus> {
    autostart::status(&app)
}

/// Configuración: enciende o apaga "Abrir al encender la computadora".
#[tauri::command]
pub fn autostart_set(app: tauri::AppHandle, on: bool) -> AppResult<AutostartStatus> {
    autostart::set(&app, on)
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

/// Aplica un cambio a la venta en curso. El cambio se hace sobre una copia,
/// se guarda en la base y solo entonces se da por hecho: si no se pudo
/// guardar, la venta en pantalla y la guardada no se separan.
///
/// Regresa también la venta ya cambiada, con sus avisos de inventario (D54).
///
/// Orden de candados en todos los comandos: primero la venta, luego la base.
fn update_sale<T>(
    db: &Db,
    sale: &SaleState,
    change: impl FnOnce(&mut CurrentSale, &rusqlite::Connection) -> AppResult<T>,
) -> AppResult<(T, SaleView)> {
    let mut current = lock_sale(sale)?;
    let mut conn = lock(db)?;
    // Mientras la terminal espera el pago, el ticket no cambia (D50).
    mercadopago::ensure_none_pending(&conn)?;
    let mut next = current.clone();
    let result = change(&mut next, &conn)?;
    draft::save(&mut conn, &next)?;
    let view = next.view_with_stock(&conn)?;
    *current = next;
    Ok((result, view))
}

/// La venta en curso tal como está (al abrir la pantalla Vender). Si el
/// programa se cerró con una venta a medias, viene marcada como recuperada.
#[tauri::command]
pub fn current_sale(db: State<'_, Db>, sale: State<'_, SaleState>) -> AppResult<SaleView> {
    let current = lock_sale(&sale)?;
    let conn = lock(&db)?;
    current.view_with_stock(&conn)
}

/// Agrega a la venta el producto con ese código de barras (lector o tecleado + Enter).
#[tauri::command]
pub fn sale_add_barcode(db: State<'_, Db>, sale: State<'_, SaleState>, barcode: String) -> AppResult<ScanResult> {
    let (found, sale) = update_sale(&db, &sale, |current, conn| match inventory::find_by_barcode(conn, &barcode)? {
        Some(p) => current.add_product(&p).map(|_| true),
        None => Ok(false),
    })?;
    Ok(ScanResult { found, sale })
}

/// Agrega a la venta un producto elegido de la lista de búsqueda.
#[tauri::command]
pub fn sale_add_product(db: State<'_, Db>, sale: State<'_, SaleState>, product_id: i64) -> AppResult<SaleView> {
    let (_, view) = update_sale(&db, &sale, |current, conn| {
        let product = inventory::find_by_id(conn, product_id)?
            .ok_or_else(|| AppError::User("Ese producto ya no está disponible.".into()))?;
        current.add_product(&product)
    })?;
    Ok(view)
}

/// Botones + y − de un renglón.
#[tauri::command]
pub fn sale_change_qty(db: State<'_, Db>, sale: State<'_, SaleState>, line_id: u64, delta: i64) -> AppResult<SaleView> {
    Ok(update_sale(&db, &sale, |current, _| current.change_qty(line_id, delta))?.1)
}

/// Peso de un producto por kilo (o piezas exactas), capturado con el
/// teclado numérico.
#[tauri::command]
pub fn sale_set_qty(db: State<'_, Db>, sale: State<'_, SaleState>, line_id: u64, qty_milli: i64) -> AppResult<SaleView> {
    Ok(update_sale(&db, &sale, |current, _| current.set_qty(line_id, qty_milli))?.1)
}

/// Botón "Quitar" de un renglón.
#[tauri::command]
pub fn sale_remove_line(db: State<'_, Db>, sale: State<'_, SaleState>, line_id: u64) -> AppResult<SaleView> {
    Ok(update_sale(&db, &sale, |current, _| current.remove_line(line_id))?.1)
}

/// Botón "Deshacer" después de quitar un producto.
#[tauri::command]
pub fn sale_undo_remove(db: State<'_, Db>, sale: State<'_, SaleState>) -> AppResult<SaleView> {
    Ok(update_sale(&db, &sale, |current, _| current.undo_remove())?.1)
}

/// "Cancelar venta" (ya confirmado en la interfaz): deja el ticket vacío.
/// La venta nunca se guardó en `sales`, así que no hay nada que anular.
#[tauri::command]
pub fn sale_cancel(db: State<'_, Db>, sale: State<'_, SaleState>) -> AppResult<SaleView> {
    let (_, view) = update_sale(&db, &sale, |current, _| {
        current.clear();
        Ok(())
    })?;
    Ok(view)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashResult {
    pub receipt: Receipt,
    /// La venta en curso, ya vacía y lista para la siguiente.
    pub sale: SaleView,
}

/// "Terminar venta" en efectivo: guarda todo en una transacción y deja la
/// venta en curso vacía. Si falla, el ticket queda como estaba.
#[tauri::command]
pub fn sale_pay_cash(db: State<'_, Db>, sale: State<'_, SaleState>, cash_received_cents: i64) -> AppResult<CashResult> {
    let mut current = lock_sale(&sale)?;
    let mut conn = lock(&db)?;
    mercadopago::ensure_none_pending(&conn)?;
    let receipt = checkout::complete_cash_sale(&mut conn, &current, cash_received_cents)?;
    current.clear();
    Ok(CashResult { receipt, sale: current.view() })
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
    let current = lock_sale(&sale)?;
    if !current.is_empty() {
        return Err(AppError::User(
            "Hay una venta en curso. Termínala o cancélala antes de quitar los productos de prueba.".into(),
        ));
    }
    inventory::demo::remove(&mut *lock(&db)?)
}

/// Productos: lista (todos o los que coinciden con lo escrito).
#[tauri::command]
pub fn catalog_list(db: State<'_, Db>, query: String, filter: ListFilter) -> AppResult<ProductList> {
    catalog::list(&*lock(&db)?, &query, filter, CATALOG_LIMIT)
}

/// Productos: busca por código exacto (lector en la pantalla Productos).
/// Si no existe, la interfaz abre el alta con ese código ("Alta rápida").
#[tauri::command]
pub fn catalog_find_barcode(db: State<'_, Db>, barcode: String) -> AppResult<Option<ProductDetail>> {
    let conn = lock(&db)?;
    match inventory::find_by_barcode(&conn, &barcode)? {
        Some(p) => catalog::get(&conn, p.id),
        None => Ok(None),
    }
}

/// Categorías para el formulario de producto.
#[tauri::command]
pub fn catalog_categories(db: State<'_, Db>) -> AppResult<Vec<Category>> {
    catalog::categories(&*lock(&db)?)
}

/// Alta de un producto.
#[tauri::command]
pub fn catalog_create(db: State<'_, Db>, product: ProductInput) -> AppResult<ProductDetail> {
    catalog::create(&mut *lock(&db)?, &product)
}

/// Edición de un producto (el cambio de precio ya se confirmó en la interfaz).
#[tauri::command]
pub fn catalog_update(db: State<'_, Db>, id: i64, product: ProductInput) -> AppResult<ProductDetail> {
    catalog::update(&mut *lock(&db)?, id, &product)
}

/// "Quitar producto" (ya confirmado): se desactiva, no se borra. Si está en
/// la venta en curso, se puede seguir cobrando con el precio que ya tenía.
#[tauri::command]
pub fn catalog_deactivate(db: State<'_, Db>, id: i64) -> AppResult<()> {
    catalog::deactivate(&*lock(&db)?, id)
}

/// Cargar desde Excel o CSV, paso 1: revisa el archivo sin guardar nada y
/// dice cuántos productos son nuevos, cuántos se actualizan y qué renglones
/// tienen problemas.
#[tauri::command]
pub fn catalog_import_preview(db: State<'_, Db>, file_name: String, bytes: Vec<u8>) -> AppResult<ImportSummary> {
    import::run(&mut *lock(&db)?, &file_name, &bytes, false)
}

/// Cargar desde Excel o CSV, paso 2 (ya confirmado): respalda la base y
/// guarda los renglones buenos en una sola transacción.
#[tauri::command]
pub fn catalog_import(db: State<'_, Db>, file_name: String, bytes: Vec<u8>) -> AppResult<ImportSummary> {
    let file = db::backup_to(&*lock(&db)?, &backup::local_dir(&db.path()), "antes-de-cargar-catalogo")?;
    tracing::info!(?file, "respaldo antes de cargar el catálogo");
    let summary = import::run(&mut *lock(&db)?, &file_name, &bytes, true)?;
    tracing::info!(file = %file_name, new = summary.new_count, updated = summary.updated_count,
        problems = summary.problem_count, "catálogo cargado desde archivo");
    Ok(summary)
}

/// "Descargar plantilla" en Cargar desde Excel (1.9): guarda un CSV con
/// los encabezados en la carpeta Descargas y regresa dónde quedó.
#[tauri::command]
pub fn catalog_template(app: tauri::AppHandle) -> AppResult<String> {
    use tauri::Manager;
    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().document_dir())
        .map_err(|_| AppError::User("No se encontró la carpeta Descargas.".into()))?;
    Ok(import::save_template(&dir)?.display().to_string())
}

/// Etiquetas (D56) y cuántos productos lleva cada una.
#[tauri::command]
pub fn tag_list(db: State<'_, Db>) -> AppResult<Vec<TagSummary>> {
    tags::list(&*lock(&db)?)
}

/// Crea una etiqueta (sin `id`) o le cambia el nombre. Si ya hay una igual o
/// muy parecida no guarda nada y dice cuál; `force` acepta la parecida.
#[tauri::command]
pub fn tag_save(db: State<'_, Db>, id: Option<i64>, name: String, force: bool) -> AppResult<SaveTag> {
    tags::save(&mut *lock(&db)?, id, &name, force)
}

/// "Quitar etiqueta" (ya confirmado). No cambia productos ni ventas.
#[tauri::command]
pub fn tag_remove(db: State<'_, Db>, id: i64) -> AppResult<()> {
    tags::remove(&*lock(&db)?, id)
}

/// Productos para elegir cuáles llevan una etiqueta.
#[tauri::command]
pub fn tag_products(db: State<'_, Db>, tag_id: i64, query: String) -> AppResult<Vec<TagProduct>> {
    tags::products(&*lock(&db)?, tag_id, &query)
}

/// Pone y quita una etiqueta a muchos productos de una vez.
#[tauri::command]
pub fn tag_set_products(db: State<'_, Db>, tag_id: i64, add: Vec<i64>, remove: Vec<i64>) -> AppResult<()> {
    tags::set_products(&mut *lock(&db)?, tag_id, &add, &remove)
}

/// Botones rápidos de la pantalla Vender.
#[tauri::command]
pub fn quick_products(db: State<'_, Db>) -> AppResult<Vec<ProductDetail>> {
    catalog::quick_products(&*lock(&db)?)
}

/// "Llegó mercancía": suma lo que llegó a la existencia.
#[tauri::command]
pub fn stock_receive(db: State<'_, Db>, product_id: i64, qty_milli: i64) -> AppResult<ProductDetail> {
    stock::receive(&mut *lock(&db)?, product_id, qty_milli)
}

/// "Corregir existencia" (ya confirmado): deja la existencia en lo contado.
#[tauri::command]
pub fn stock_correct(db: State<'_, Db>, product_id: i64, counted_milli: i64, reason: String) -> AppResult<ProductDetail> {
    stock::correct(&mut *lock(&db)?, product_id, counted_milli, &reason)
}

/// Últimos movimientos de inventario de un producto.
#[tauri::command]
pub fn stock_history(db: State<'_, Db>, product_id: i64) -> AppResult<Vec<Movement>> {
    stock::history(&*lock(&db)?, product_id, stock::HISTORY_LIMIT)
}

/// "Ventas de hoy": las ventas cobradas de la caja abierta.
#[tauri::command]
pub fn sales_today(db: State<'_, Db>) -> AppResult<Vec<SaleSummary>> {
    history::today(&*lock(&db)?)
}

/// Una venta cobrada con sus productos.
#[tauri::command]
pub fn sale_detail(db: State<'_, Db>, sale_id: i64) -> AppResult<SaleDetail> {
    history::detail(&*lock(&db)?, sale_id)
}

/// Cancela una venta ya cobrada (confirmado en la interfaz). No borra nada:
/// la marca como cancelada y regresa su inventario.
#[tauri::command]
pub fn sale_cancel_completed(db: State<'_, Db>, sale_id: i64, reason: String) -> AppResult<SaleDetail> {
    history::cancel(&mut *lock(&db)?, sale_id, &reason)
}

/// Pantalla Caja: la caja abierta con sus cuentas, el fondo de cada día y
/// los últimos cortes.
#[tauri::command]
pub fn cash_overview(db: State<'_, Db>) -> AppResult<CashOverview> {
    closing::overview(&*lock(&db)?)
}

/// Cambia el fondo de la caja de hoy (y, si se pide, el de cada día).
#[tauri::command]
pub fn cash_set_opening(db: State<'_, Db>, amount_cents: i64, every_day: bool) -> AppResult<CashOverview> {
    let mut conn = lock(&db)?;
    closing::set_opening(&mut conn, amount_cents, every_day)?;
    closing::overview(&conn)
}

/// Registra una entrada (`in`) o salida (`out`) de efectivo.
#[tauri::command]
pub fn cash_add_movement(db: State<'_, Db>, kind: String, amount_cents: i64, note: String) -> AppResult<CashOverview> {
    let mut conn = lock(&db)?;
    closing::add_movement(&mut conn, &kind, amount_cents, &note)?;
    closing::overview(&conn)
}

/// Cancela una entrada o salida capturada por error (confirmado en la interfaz).
#[tauri::command]
pub fn cash_cancel_movement(db: State<'_, Db>, movement_id: i64) -> AppResult<CashOverview> {
    let conn = lock(&db)?;
    closing::cancel_movement(&conn, movement_id)?;
    closing::overview(&conn)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloseResult {
    pub closing: Closing,
    /// `true` si se guardó el respaldo de la base al cerrar la caja.
    pub backed_up: bool,
}

/// "Hacer corte" (ya confirmado): cierra la caja con lo contado y luego
/// guarda un respaldo de la base. Si el respaldo falla, el corte se queda
/// hecho y la interfaz avisa.
#[tauri::command]
pub fn cash_close(
    db: State<'_, Db>,
    sale: State<'_, SaleState>,
    counted_cash_cents: i64,
    note: String,
) -> AppResult<CloseResult> {
    // Orden de candados: primero la venta, luego la base.
    let current = lock_sale(&sale)?;
    if !current.is_empty() {
        return Err(AppError::User(
            "Hay una venta en curso en Vender. Termínala o cancélala antes de hacer el corte.".into(),
        ));
    }
    let closing = closing::close(&mut *lock(&db)?, counted_cash_cents, &note)?;
    // El corte ya quedó guardado. El respaldo (y su copia a la nube, que
    // puede tardar) se hace después, sin detener la venta.
    drop(current);
    let backed_up = match backup::create(&db, "corte") {
        Ok((file, copied)) => {
            tracing::info!(?file, ?copied, "respaldo al cerrar caja");
            true
        }
        Err(e) => {
            tracing::error!(error = ?e, "no se pudo respaldar al cerrar caja");
            false
        }
    };
    Ok(CloseResult { closing, backed_up })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupOverview {
    /// Carpeta de respaldos de esta PC.
    pub local_dir: String,
    /// Carpeta en la nube elegida (sin la subcarpeta), si hay.
    pub sync_root: Option<String>,
    /// Donde se copian: `<carpeta en la nube>/Respaldos POS`.
    pub sync_dir: Option<String>,
    /// `false` si hay carpeta en la nube pero ahorita no se encuentra
    /// (Google Drive cerrado, disco desconectado).
    pub sync_reachable: bool,
    /// Respaldos de esta PC y de la nube, del más nuevo al más viejo.
    pub backups: Vec<BackupFile>,
    /// Carpetas en la nube encontradas en esta PC, para elegir con un botón.
    pub suggestions: Vec<String>,
    /// Cuántos respaldos diarios (y de corte) se guardan.
    pub keep_daily: usize,
}

fn backup_overview_of(db: &Db) -> AppResult<BackupOverview> {
    let policy = backup::policy(&*lock(db)?)?;
    let local = backup::local_dir(&db.path());
    let sync = policy.sync_dir();
    let sync_reachable = policy.sync_root.as_ref().is_some_and(|r| r.is_dir());
    Ok(BackupOverview {
        local_dir: local.display().to_string(),
        sync_root: policy.sync_root.as_ref().map(|p| p.display().to_string()),
        sync_dir: sync.as_ref().map(|p| p.display().to_string()),
        sync_reachable,
        backups: backup::list(&local, sync.as_deref().filter(|_| sync_reachable)),
        suggestions: backup::suggest_sync_roots(),
        keep_daily: policy.keep_daily,
    })
}

/// Sección Respaldos de Configuración.
#[tauri::command]
pub fn backup_overview(db: State<'_, Db>) -> AppResult<BackupOverview> {
    backup_overview_of(&db)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupNowResult {
    pub name: String,
    /// `null` si no hay carpeta en la nube; `false` si no se pudo copiar.
    pub copied: Option<bool>,
    pub overview: BackupOverview,
}

/// "Hacer respaldo ahora".
#[tauri::command]
pub fn backup_now(db: State<'_, Db>) -> AppResult<BackupNowResult> {
    let (file, copied) = backup::create(&db, "manual")?;
    tracing::info!(?file, ?copied, "respaldo hecho a mano");
    Ok(BackupNowResult {
        name: file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        copied,
        overview: backup_overview_of(&db)?,
    })
}

/// Elige la carpeta en la nube (vacía: deja de copiar). Si se eligió una,
/// copia ahí el respaldo más nuevo para que se vea que funciona.
#[tauri::command]
pub fn backup_set_sync_dir(db: State<'_, Db>, path: String) -> AppResult<BackupOverview> {
    if db.test_mode() {
        return Err(AppError::User("En el modo de prueba no se elige carpeta en la nube.".into()));
    }
    backup::set_sync_root(&*lock(&db)?, &path)?;
    if !path.trim().is_empty() {
        backup::daily_if_needed(&db)?;
    }
    backup_overview_of(&db)
}

/// "Restaurar este respaldo" (ya confirmado dos veces). No se puede con una
/// venta en curso. Antes de reemplazar la información guarda un respaldo de
/// cómo estaba, así que también se puede deshacer.
#[tauri::command]
pub fn backup_restore(db: State<'_, Db>, sale: State<'_, SaleState>, name: String) -> AppResult<Option<BackupFile>> {
    if db.test_mode() {
        return Err(AppError::User("En el modo de prueba no se restauran respaldos. Sal del modo de prueba primero.".into()));
    }
    // Orden de candados: primero la venta, luego la base.
    let mut current = lock_sale(&sale)?;
    if !current.is_empty() {
        return Err(AppError::User(
            "Hay una venta en curso en Vender. Termínala o cancélala antes de restaurar.".into(),
        ));
    }
    let mut conn = lock(&db)?;
    let policy = backup::policy(&conn)?;
    let local = backup::local_dir(&db.path());
    let sync = policy.sync_dir();
    let source = backup::find(&name, &local, sync.as_deref())?;
    let safety = backup::restore(&mut conn, &source, &local)?;
    tracing::warn!(?source, ?safety, "se restauró un respaldo");
    // La venta en curso pasa a ser la que traía el respaldo (normalmente ninguna).
    *current = draft::load(&conn)?;
    drop(conn);
    drop(current);
    Ok(backup::list(&local, sync.as_deref()).into_iter().find(|b| b.name == name))
}

/// "Buscar actualizaciones" (y la revisión discreta al abrir). No cambia
/// nada: solo dice si hay versión nueva y la deja lista para instalar.
#[tauri::command]
pub async fn update_check(app: tauri::AppHandle, pending: State<'_, PendingUpdate>) -> AppResult<UpdateCheck> {
    updates::check(&app, &pending).await
}

/// Instala la versión nueva cuando el programa no abrió porque sus datos son
/// de una versión más nueva (por ejemplo, se reinstaló un instalador viejo).
/// Solo sirve en ese caso. No hace respaldo porque la base no se abrió ni se
/// toca: la versión nueva la abre tal como está.
#[tauri::command]
pub async fn startup_update_install(
    app: tauri::AppHandle,
    problem: State<'_, StartupProblem>,
    pending: State<'_, PendingUpdate>,
    on_progress: tauri::ipc::Channel<UpdateProgress>,
) -> AppResult<()> {
    if !problem.0.as_ref().is_some_and(|p| p.too_new) {
        return Err(AppError::User("Esto solo se usa cuando el programa no pudo abrir sus datos.".into()));
    }
    let update = pending
        .get()
        .ok_or_else(|| AppError::User("Primero busca actualizaciones.".into()))?;
    let bytes = updates::download(&update, |p| {
        let _ = on_progress.send(p);
    })
    .await?;
    let _ = on_progress.send(UpdateProgress::Install);
    tracing::warn!(version = %update.version, "instalando la versión nueva porque los datos son más nuevos");
    updates::install(&update, &bytes)?;
    app.restart()
}

/// Error si hay una venta en curso. Suelta el candado al regresar, así que se
/// puede usar antes de un `await`.
fn ensure_no_sale(sale: &SaleState) -> AppResult<()> {
    if lock_sale(sale)?.is_empty() {
        Ok(())
    } else {
        Err(AppError::User(
            "Hay una venta en curso en Vender. Termínala o cancélala antes de actualizar.".into(),
        ))
    }
}

/// "Instalar actualización" (ya confirmado). Nunca con una venta en curso
/// (se revisa antes de empezar y otra vez antes de abrir el instalador).
/// Primero hace el respaldo `antes-de-actualizar`, luego descarga y revisa la
/// firma, y al final abre el instalador: en Windows el programa se cierra y
/// el instalador lo vuelve a abrir ya actualizado.
#[tauri::command]
pub async fn update_install(
    app: tauri::AppHandle,
    db: State<'_, Db>,
    sale: State<'_, SaleState>,
    pending: State<'_, PendingUpdate>,
    on_progress: tauri::ipc::Channel<UpdateProgress>,
) -> AppResult<()> {
    let update = pending
        .get()
        .ok_or_else(|| AppError::User("Primero busca actualizaciones.".into()))?;
    ensure_no_sale(&sale)?;

    let _ = on_progress.send(UpdateProgress::Backup);
    let (file, copied) = backup::create(&db, "antes-de-actualizar")?;
    tracing::info!(?file, ?copied, version = %update.version, "respaldo antes de actualizar");

    let bytes = updates::download(&update, |p| {
        let _ = on_progress.send(p);
    })
    .await?;

    // Mientras se descargaba alguien pudo empezar a vender.
    ensure_no_sale(&sale)?;
    let _ = on_progress.send(UpdateProgress::Install);
    tracing::warn!(version = %update.version, "abriendo el instalador de la actualización");
    updates::install(&update, &bytes)?;
    // En Windows no se llega aquí: el instalador cierra el programa. En otros
    // sistemas la versión nueva ya quedó en su lugar y basta con reiniciar.
    app.restart()
}

// --- Impresiones y WhatsApp Web (fase 2, D35) ---

/// Carpeta de impresiones, junto a la base de datos.
fn print_dir(db: &Db) -> AppResult<std::path::PathBuf> {
    let path = db.path();
    let data_dir = path
        .parent()
        .ok_or_else(|| AppError::User("No se encontró la carpeta de datos del programa.".into()))?;
    printing::folder(data_dir)
}

/// Muestra la pestaña WhatsApp en el lugar que le deja la interfaz (en
/// píxeles, debajo de las pestañas). La primera vez crea el navegador de
/// WhatsApp, que no puede llamar a ningún comando. Es `async` a propósito:
/// en Windows, crear un navegador desde un comando normal lo deja en blanco.
#[tauri::command]
pub async fn whatsapp_show(
    app: tauri::AppHandle,
    db: State<'_, Db>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> AppResult<()> {
    let dir = print_dir(&db)?;
    let user_agent = settings::whatsapp_user_agent(&*lock(&db)?)?;
    let webview = whatsapp::ensure(&app, dir, user_agent)?;
    whatsapp::show(&webview, x, y, width, height)
}

/// Esconde la pestaña WhatsApp al ir a otra pestaña (sigue cargada).
#[tauri::command]
pub async fn whatsapp_hide(app: tauri::AppHandle) -> AppResult<()> {
    whatsapp::hide(&app)
}

/// "Volver a cargar WhatsApp", por si la página se trabó.
#[tauri::command]
pub async fn whatsapp_reload(app: tauri::AppHandle) -> AppResult<()> {
    whatsapp::reload(&app)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintFolder {
    pub path: String,
    pub files: Vec<printing::PrintFile>,
}

/// Archivos que llegaron a la carpeta de impresiones, los más nuevos primero.
#[tauri::command]
pub fn print_files(db: State<'_, Db>) -> AppResult<PrintFolder> {
    let dir = print_dir(&db)?;
    let mut files = printing::list(&dir)?;
    let infos = printing::jobs::infos(&*lock(&db)?)?;
    for f in &mut files {
        if let Some(info) = infos.get(&f.name) {
            f.sender = info.sender.clone();
            f.status = info.status;
            f.status_at = info.status_at.clone();
        }
    }
    Ok(PrintFolder { path: dir.display().to_string(), files })
}

/// "Ya se imprimió", "Quitar de la lista" o "Regresar a Por imprimir" (D41),
/// para uno o varios archivos de la carpeta.
#[tauri::command]
pub fn print_mark(db: State<'_, Db>, names: Vec<String>, status: printing::jobs::Status) -> AppResult<()> {
    let dir = print_dir(&db)?;
    for name in &names {
        printing::path_of(&dir, name)?;
    }
    printing::jobs::set_status(&mut *lock(&db)?, &names, status)
}

/// Borra de la carpeta de impresiones lo que ya no hace falta (D41): lo
/// impreso o quitado hace más de una semana y cualquier archivo de hace más
/// de 15 días. Se llama al abrir el programa y cada media hora.
pub fn cleanup_print_folder(db: &Db) -> AppResult<()> {
    let dir = print_dir(db)?;
    let done = printing::jobs::done_before(&*lock(db)?, printing::KEEP_DONE_DAYS)?;
    let max_age = std::time::Duration::from_secs(printing::KEEP_ANY_DAYS * 86_400);
    let removed = printing::cleanup(&dir, &done, max_age, std::time::SystemTime::now())?;
    if !removed.is_empty() {
        tracing::info!(count = removed.len(), "archivos viejos borrados de impresiones");
    }
    let cache = convert_dir(db)?;
    let max_age = std::time::Duration::from_secs(printing::convert::KEEP_DAYS * 86_400);
    printing::convert::cleanup(&cache, max_age, std::time::SystemTime::now())?;
    Ok(())
}

fn convert_dir(db: &Db) -> AppResult<std::path::PathBuf> {
    let path = db.path();
    let data_dir = path
        .parent()
        .ok_or_else(|| AppError::User("No se encontró la carpeta de datos del programa.".into()))?;
    printing::convert::folder(data_dir)
}

/// Solo una conversión a PDF a la vez (Word no se lleva bien con dos).
static CONVERTING: Mutex<()> = Mutex::new(());

/// Un documento de Word o Excel de la carpeta de impresiones como PDF, para
/// verlo e imprimirlo igual que los PDF (D47). La primera vez tarda.
#[tauri::command]
pub async fn print_file_pdf(db: State<'_, Db>, name: String) -> AppResult<tauri::ipc::Response> {
    let src = printing::path_of(&print_dir(&db)?, &name)?;
    let cache = convert_dir(&db)?;
    let kind = printing::kind_of(&name);
    let pdf = tauri::async_runtime::spawn_blocking(move || {
        let _one = CONVERTING.lock().unwrap_or_else(|e| e.into_inner());
        printing::convert::pdf_of(&src, kind, &cache)
    })
    .await
    .map_err(|e| AppError::User(format!("No se pudo preparar el documento: {e}")))??;
    Ok(tauri::ipc::Response::new(std::fs::read(pdf)?))
}

/// Contenido de un archivo de la carpeta de impresiones, para la vista
/// previa y para imprimir (D37). Va como bytes, no como texto.
#[tauri::command]
pub fn print_file_bytes(db: State<'_, Db>, name: String) -> AppResult<tauri::ipc::Response> {
    let bytes = printing::read(&print_dir(&db)?, &name)?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Abre un archivo de la carpeta con su programa (el visor de PDF, Fotos,
/// Word…). Mientras no exista la vista previa (siguiente etapa), así se
/// imprime.
#[tauri::command]
pub fn print_file_open(db: State<'_, Db>, name: String) -> AppResult<()> {
    let path = printing::path_of(&print_dir(&db)?, &name)?;
    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| {
        tracing::warn!(error = ?e, file = %path.display(), "no se pudo abrir el archivo");
        AppError::User("No se pudo abrir el archivo. Puede que la PC no tenga un programa para ese tipo.".into())
    })
}

/// Abre la carpeta de impresiones en el Explorador.
#[tauri::command]
pub fn print_folder_open(db: State<'_, Db>) -> AppResult<()> {
    let dir = print_dir(&db)?;
    tauri_plugin_opener::open_path(&dir, None::<&str>).map_err(|e| {
        tracing::warn!(error = ?e, "no se pudo abrir la carpeta de impresiones");
        AppError::User("No se pudo abrir la carpeta de impresiones.".into())
    })
}

// --- Impresoras e "Imprimir" directo (D46) ---

/// Impresoras instaladas con su estado, y cuál se usará.
#[tauri::command]
pub async fn printers_list(db: State<'_, Db>) -> AppResult<DeviceList<printing::printers::PrinterInfo>> {
    let saved = settings::text(&*lock(&db)?, settings::PRINTER)?;
    let devices = tauri::async_runtime::spawn_blocking(printing::printers::list)
        .await
        .map_err(|e| AppError::User(format!("No se pudo leer la lista de impresoras: {e}")))?;
    let chosen = printing::printers::pick(&devices, saved.as_deref()).map(|p| p.name.clone());
    Ok(DeviceList { supported: cfg!(windows), devices, chosen })
}

/// "Imprimir": manda lo que se ve (las hojas de "Acomodar e imprimir") a la
/// impresora elegida sin abrir el cuadro de impresión, y la recuerda.
#[tauri::command]
pub async fn print_direct(
    webview: tauri::Webview,
    db: State<'_, Db>,
    printer: String,
    copies: u32,
    grayscale: bool,
) -> AppResult<()> {
    if printer.trim().is_empty() {
        return Err(AppError::User("Elige una impresora.".into()));
    }
    settings::set_text(&*lock(&db)?, settings::PRINTER, &printer)?;
    #[cfg(windows)]
    {
        let job = printing::printers::PrintJob { printer, copies, grayscale };
        printing::printers::print_webview(webview, job).await.map_err(AppError::User)
    }
    #[cfg(not(windows))]
    {
        let _ = (webview, copies, grayscale);
        Err(AppError::User("Aquí no se puede imprimir directo. Usa \"Opciones avanzadas\".".into()))
    }
}

// --- Escáner (fase 2.6, D42) ---

fn scan_dir(db: &Db) -> AppResult<std::path::PathBuf> {
    let path = db.path();
    let data_dir = path
        .parent()
        .ok_or_else(|| AppError::User("No se encontró la carpeta de datos del programa.".into()))?;
    scanner::work_dir(data_dir)
}

/// Solo un escaneo a la vez.
static SCANNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Hojas escaneadas que esperan a guardarse (por si se cerró la ventana a medias).
#[tauri::command]
pub fn scan_pages(db: State<'_, Db>) -> AppResult<Vec<scanner::ScannedPage>> {
    scanner::pages(&scan_dir(&db)?)
}

/// "Escanear hoja": escanea una hoja más y regresa todas las del escaneo.
/// Con `onto` (credencial de dos lados, D51) escanea la vuelta y la junta
/// con esa hoja, que es el frente, en lugar de agregar otra.
/// Tarda; corre en otro hilo para no trabar la ventana.
#[tauri::command]
pub async fn scan_page(
    db: State<'_, Db>,
    color: scanner::ScanColor,
    device: Option<String>,
    onto: Option<String>,
) -> AppResult<Vec<scanner::ScannedPage>> {
    use std::sync::atomic::Ordering;
    let dir = scan_dir(&db)?;
    if let Some(id) = device.as_deref() {
        settings::set_text(&*lock(&db)?, settings::SCANNER, id)?;
    }
    if SCANNING.swap(true, Ordering::SeqCst) {
        return Err(AppError::User("Ya se está escaneando una hoja. Espera a que termine.".into()));
    }
    let result = async {
        let front = onto.as_deref().map(|id| scanner::page_path(&dir, id)).transpose()?;
        let out = match &front {
            Some(_) => dir.join(scanner::BACK_FILE),
            None => scanner::next_page_path(&dir)?,
        };
        tauri::async_runtime::spawn_blocking(move || {
            scanner::scan_page(&out, color, device.as_deref())?;
            let Some(front) = front else { return Ok(()) };
            let joined = scanner::overlay_page(&front, &out);
            let _ = std::fs::remove_file(&out);
            joined
        })
        .await
        .map_err(|e| AppError::User(format!("No se pudo escanear: {e}")))??;
        scanner::pages(&dir)
    }
    .await;
    SCANNING.store(false, Ordering::SeqCst);
    result
}

/// Lista de escáneres o impresoras para elegir (D46).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceList<T> {
    /// En esta computadora se puede elegir (Windows).
    pub supported: bool,
    pub devices: Vec<T>,
    /// El que se usará si no se elige otro.
    pub chosen: Option<String>,
}

/// Escáneres instalados, y cuál se usará.
#[tauri::command]
pub async fn scanners_list(db: State<'_, Db>) -> AppResult<DeviceList<scanner::ScannerInfo>> {
    let saved = settings::text(&*lock(&db)?, settings::SCANNER)?;
    let devices = tauri::async_runtime::spawn_blocking(scanner::scanners)
        .await
        .map_err(|e| AppError::User(format!("No se pudo leer la lista de escáneres: {e}")))?;
    let chosen = scanner::pick_scanner(&devices, saved.as_deref()).map(|s| s.id.clone());
    Ok(DeviceList { supported: cfg!(windows), devices, chosen })
}

/// Imagen de una hoja escaneada, para verla antes de guardar.
#[tauri::command]
pub fn scan_page_bytes(db: State<'_, Db>, id: String) -> AppResult<tauri::ipc::Response> {
    let path = scanner::page_path(&scan_dir(&db)?, &id)?;
    Ok(tauri::ipc::Response::new(std::fs::read(path)?))
}

/// Mueve una hoja antes o después en el PDF.
#[tauri::command]
pub fn scan_move(db: State<'_, Db>, id: String, delta: i32) -> AppResult<Vec<scanner::ScannedPage>> {
    let dir = scan_dir(&db)?;
    scanner::move_page(&dir, &id, delta)?;
    scanner::pages(&dir)
}

/// Gira o recorta una hoja escaneada.
#[tauri::command]
pub async fn scan_edit(
    db: State<'_, Db>,
    id: String,
    turns: u8,
    crop: Option<scanner::Crop>,
) -> AppResult<Vec<scanner::ScannedPage>> {
    let dir = scan_dir(&db)?;
    let path = scanner::page_path(&dir, &id)?;
    tauri::async_runtime::spawn_blocking(move || scanner::edit_page(&path, turns, crop))
        .await
        .map_err(|e| AppError::User(format!("No se pudo cambiar la hoja: {e}")))??;
    scanner::pages(&dir)
}

/// Quita una hoja (o todas, si no se dice cuál) del escaneo en curso.
#[tauri::command]
pub fn scan_discard(db: State<'_, Db>, id: Option<String>) -> AppResult<Vec<scanner::ScannedPage>> {
    let dir = scan_dir(&db)?;
    scanner::discard(&dir, id.as_deref())?;
    scanner::pages(&dir)
}

/// "Guardar PDF": junta las hojas en un PDF en la carpeta de impresiones
/// (aparece en "Por imprimir") y vacía el escaneo en curso. Regresa el
/// nombre del archivo.
#[tauri::command]
pub fn scan_save(db: State<'_, Db>) -> AppResult<String> {
    let dir = scan_dir(&db)?;
    let pages = scanner::pages(&dir)?;
    let images = pages
        .iter()
        .map(|p| std::fs::read(dir.join(&p.id)))
        .collect::<Result<Vec<_>, _>>()?;
    let pdf = scanner::pdf_from_jpegs(&images, scanner::DPI)?;
    let conn = lock(&db)?;
    let stamp: String = conn.query_row("SELECT strftime('%Y-%m-%d %H.%M', 'now', 'localtime')", [], |r| r.get(0))?;
    let target = printing::unique_path(&print_dir(&db)?, &scanner::pdf_name(&stamp), |_| false);
    std::fs::write(&target, pdf)?;
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_string)
        .ok_or_else(|| AppError::User("No se pudo guardar el escaneo.".into()))?;
    printing::jobs::record_scan(&conn, &name, pages.len())?;
    drop(conn);
    scanner::discard(&dir, None)?;
    tracing::info!(file = %name, pages = pages.len(), "escaneo guardado");
    Ok(name)
}

/// Pestaña Reportes: resumen, ventas por día y por hora de un periodo
/// (fechas "AAAA-MM-DD" de la PC, las dos incluidas).
#[tauri::command]
pub fn report_period(db: State<'_, Db>, from: String, to: String) -> AppResult<PeriodReport> {
    reports::period(&*lock(&db)?, &from, &to)
}

/// Reportes: productos más vendidos, por categoría y ganancia aproximada.
#[tauri::command]
pub fn report_products(db: State<'_, Db>, from: String, to: String) -> AppResult<ProductsReport> {
    reports::products(&*lock(&db)?, &from, &to)
}

/// Reportes: cuánto se vendió de cada etiqueta (D56).
#[tauri::command]
pub fn report_tags(db: State<'_, Db>, from: String, to: String) -> AppResult<TagsReport> {
    reports::tags(&*lock(&db)?, &from, &to)
}

/// Reportes: qué productos de una etiqueta se vendieron.
#[tauri::command]
pub fn report_tag_products(db: State<'_, Db>, from: String, to: String, tag_id: i64) -> AppResult<Vec<ProductRow>> {
    reports::tag_products(&*lock(&db)?, &from, &to, tag_id)
}

/// Reportes: cortes de caja hechos en el periodo (cualquier fecha).
#[tauri::command]
pub fn report_closings(db: State<'_, Db>, from: String, to: String) -> AppResult<Vec<Closing>> {
    let conn = lock(&db)?;
    reports::check_period(&conn, &from, &to)?;
    closing::closed_between(&conn, &from, &to)
}

/// "Descargar en Excel": guarda el reporte del periodo en Descargas y lo
/// abre con el programa de la PC (Excel). Regresa dónde quedó.
#[tauri::command]
pub fn report_export(app: tauri::AppHandle, db: State<'_, Db>, from: String, to: String) -> AppResult<String> {
    use tauri::Manager;
    let dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().document_dir())
        .map_err(|_| AppError::User("No se encontró la carpeta Descargas.".into()))?;
    let path = reports::export::write(&*lock(&db)?, &from, &to, &dir)?;
    // Si no hay programa para abrirlo, queda guardado de todos modos.
    if let Err(e) = tauri_plugin_opener::open_path(&path, None::<&str>) {
        tracing::warn!(error = ?e, ?path, "no se pudo abrir el reporte de Excel");
    }
    Ok(path.display().to_string())
}

/// Entra o sale del modo de prueba (ya confirmado en la interfaz) sin
/// cerrar el programa: cambia a la otra base y carga su venta en curso. La
/// interfaz se vuelve a dibujar después. Nunca con una venta en curso.
#[tauri::command]
pub fn test_mode_set(db: State<'_, Db>, sale: State<'_, SaleState>, on: bool) -> AppResult<()> {
    // Orden de candados: primero la venta, luego la base.
    let mut current = lock_sale(&sale)?;
    if !current.is_empty() {
        return Err(AppError::User(
            "Hay una venta en curso en Vender. Termínala o cancélala antes de cambiar de modo.".into(),
        ));
    }
    let conn = db::switch_test_mode(&db, on)?;
    *current = draft::load(&conn)?;
    Ok(())
}

// --- Mercado Pago Point (fase 3, D50) ---
//
// Las llamadas a Mercado Pago son `async` y nunca se hacen con un candado
// tomado: se lee lo necesario, se suelta, se llama y se vuelve a tomar.

fn data_dir(db: &Db) -> AppResult<std::path::PathBuf> {
    db.path()
        .parent()
        .map(|p| p.to_path_buf())
        .ok_or_else(|| AppError::User("No se encontró la carpeta de datos del programa.".into()))
}

/// Cliente con la credencial de esta PC.
fn mp_client(db: &Db) -> AppResult<mp_api::Client> {
    let token = mercadopago::secret::load(&data_dir(db)?)?.ok_or_else(|| {
        AppError::User("Falta la credencial de Mercado Pago. Ponla en Configuración, Mercado Pago.".into())
    })?;
    mp_api::Client::new(&token).map_err(|e| AppError::User(e.friendly()))
}

fn mp_error(e: mp_api::ApiError) -> AppError {
    tracing::warn!(error = %e, "Mercado Pago");
    AppError::User(e.friendly())
}

fn mp_config_of(db: &Db) -> AppResult<MpConfig> {
    let has_token = mercadopago::secret::load(&data_dir(db)?)?.is_some();
    mercadopago::config(&*lock(db)?, has_token)
}

/// Configuración, Mercado Pago.
#[tauri::command]
pub fn mp_config(db: State<'_, Db>) -> AppResult<MpConfig> {
    mp_config_of(&db)
}

/// Guarda la credencial (Access Token) de esta PC después de revisar con
/// Mercado Pago que sirve. Nunca se regresa a la interfaz.
#[tauri::command]
pub async fn mp_save_token(db: State<'_, Db>, token: String) -> AppResult<MpConfig> {
    let token = token.trim().to_string();
    if token.len() < 20 || token.contains(char::is_whitespace) {
        return Err(AppError::User(
            "Eso no parece una credencial. Copia completo el Access Token de Mercado Pago (empieza con APP_USR- o TEST-).".into(),
        ));
    }
    let client = mp_api::Client::new(&token).map_err(mp_error)?;
    let account = client.me().await.map_err(mp_error)?;
    mercadopago::secret::save(&data_dir(&db)?, &token)?;
    {
        let conn = lock(&db)?;
        let name = account.nickname.clone().unwrap_or_else(|| format!("Cuenta {}", account.id));
        settings::set_text(&conn, mercadopago::ACCOUNT, &name)?;
    }
    tracing::info!(account = account.id, "credencial de Mercado Pago guardada");
    mp_config_of(&db)
}

/// Quita la credencial y la terminal de esta PC.
#[tauri::command]
pub fn mp_forget(db: State<'_, Db>) -> AppResult<MpConfig> {
    {
        let conn = lock(&db)?;
        mercadopago::ensure_none_pending(&conn)?;
        settings::set_text(&conn, mercadopago::ACCOUNT, "")?;
        settings::set_text(&conn, mercadopago::TERMINAL, "")?;
    }
    mercadopago::secret::remove(&data_dir(&db)?)?;
    tracing::info!("credencial de Mercado Pago quitada");
    mp_config_of(&db)
}

/// Terminales de la cuenta.
#[tauri::command]
pub async fn mp_terminals(db: State<'_, Db>) -> AppResult<Vec<mp_api::Terminal>> {
    let client = mp_client(&db)?;
    client.terminals().await.map_err(mp_error)
}

/// Usar esta terminal en esta PC: la pasa a modo PDV (conectada al
/// programa) si no lo está, la guarda y enciende el botón "Tarjeta".
#[tauri::command]
pub async fn mp_use_terminal(db: State<'_, Db>, terminal_id: String) -> AppResult<MpConfig> {
    let terminal_id = terminal_id.trim().to_string();
    if terminal_id.is_empty() {
        return Err(AppError::User("Elige una terminal.".into()));
    }
    mercadopago::ensure_none_pending(&*lock(&db)?)?;
    if !mercadopago::is_test_terminal(&terminal_id) {
        let client = mp_client(&db)?;
        let mode = client
            .terminals()
            .await
            .map_err(mp_error)?
            .into_iter()
            .find(|t| t.id == terminal_id)
            .ok_or_else(|| AppError::User("Esa terminal no está en la cuenta de Mercado Pago.".into()))?
            .operating_mode;
        if mode.as_deref() != Some("PDV") {
            client.set_mode(&terminal_id, "PDV").await.map_err(mp_error)?;
            tracing::info!(%terminal_id, "terminal pasada a modo PDV");
        }
    }
    {
        let conn = lock(&db)?;
        settings::set_text(&conn, mercadopago::TERMINAL, &terminal_id)?;
        mercadopago::set_enabled(&conn, true)?;
    }
    mp_config_of(&db)
}

/// Deja la terminal elegida cobrando sola, sin el programa (modo
/// STANDALONE), por ejemplo antes de llevársela o si el programa no se va a
/// usar. Necesita internet.
#[tauri::command]
pub async fn mp_terminal_standalone(db: State<'_, Db>) -> AppResult<MpConfig> {
    let terminal_id = {
        let conn = lock(&db)?;
        mercadopago::ensure_none_pending(&conn)?;
        settings::text(&conn, mercadopago::TERMINAL)?
    }
    .ok_or_else(|| AppError::User("No hay terminal elegida.".into()))?;
    if !mercadopago::is_test_terminal(&terminal_id) {
        mp_client(&db)?.set_mode(&terminal_id, "STANDALONE").await.map_err(mp_error)?;
    }
    settings::set_text(&*lock(&db)?, mercadopago::TERMINAL, "")?;
    tracing::info!(%terminal_id, "terminal pasada a modo STANDALONE");
    mp_config_of(&db)
}

/// Mostrar u ocultar el botón "Tarjeta" en Vender. Sin terminal elegida,
/// "Tarjeta" solo ofrece "Tarjeta (manual)".
#[tauri::command]
pub fn mp_set_enabled(db: State<'_, Db>, on: bool) -> AppResult<MpConfig> {
    mercadopago::set_enabled(&*lock(&db)?, on)?;
    mp_config_of(&db)
}

/// Pregunta a Mercado Pago por el cobro pendiente y, si ya se pagó, cierra
/// la venta. Sin respuesta, regresa el estado guardado con `offline`.
async fn card_refresh(db: &Db, sale: &SaleState) -> AppResult<CardCharge> {
    let Some(order) = mercadopago::pending(&*lock(db)?)? else {
        return Ok(CardCharge::none());
    };
    let client = mp_client(db)?;
    // Si no se supo si la orden se creó (se cortó la conexión), se vuelve a
    // mandar con la misma referencia: Mercado Pago regresa la misma orden.
    let answer = match &order.mp_order_id {
        Some(id) => client.get_order(id).await,
        None => client.create_order(&order.external_reference, &order.terminal_id, order.amount_cents).await,
    };
    let (mp_order, raw) = match answer {
        Ok(v) => v,
        Err(e) if e.is_offline() => {
            tracing::warn!(error = %e, "sin respuesta de Mercado Pago, se sigue intentando");
            return Ok(CardCharge::of(&order, &order.status, None, true));
        }
        Err(e) => {
            // Si nunca se creó y Mercado Pago no la acepta, ya no hay nada que esperar.
            if order.mp_order_id.is_none() {
                mercadopago::finish(&*lock(db)?, order.row_id, "error", Some(&e.to_string()))?;
            }
            return Err(mp_error(e));
        }
    };

    // Orden de candados: primero la venta, luego la base.
    let mut current = lock_sale(sale)?;
    let mut conn = lock(db)?;
    mercadopago::record(&conn, order.row_id, &mp_order, &raw)?;
    let detail = mp_order.payment().and_then(|p| p.status_detail.clone()).or(mp_order.status_detail.clone());
    let mut view = CardCharge::of(&order, &mp_order.status, detail.as_deref(), false);
    if mercadopago::outcome(&mp_order.status) == mercadopago::Outcome::Approved {
        let receipt = checkout::complete_sale(
            &mut conn,
            &current,
            checkout::Payment::CardMp { mp_order_row: order.row_id },
        )?;
        current.clear();
        view.receipt = Some(receipt);
        view.sale = Some(current.view());
    }
    Ok(view)
}

/// "Tarjeta": manda el total de la venta a la terminal.
#[tauri::command]
pub async fn sale_card_start(db: State<'_, Db>, sale: State<'_, SaleState>) -> AppResult<CardCharge> {
    let order = {
        let current = lock_sale(&sale)?;
        let conn = lock(&db)?;
        if let Some(p) = mercadopago::pending(&conn)? {
            // Ya hay uno (por ejemplo, se cerró el programa a medias): se retoma.
            return Ok(CardCharge::of(&p, &p.status, None, false));
        }
        checkout::validate_chargeable(&current)?;
        let terminal = settings::text(&conn, mercadopago::TERMINAL)?.ok_or_else(|| {
            AppError::User("No hay terminal elegida. Elígela en Configuración, Mercado Pago, o cobra con \"Tarjeta (manual)\".".into())
        })?;
        let client_ok = mercadopago::secret::load(&data_dir(&db)?)?.is_some();
        if !client_ok {
            return Err(AppError::User(
                "Falta la credencial de Mercado Pago. Ponla en Configuración, Mercado Pago.".into(),
            ));
        }
        mercadopago::start(&conn, &terminal, current.total_cents())?
    };
    let client = mp_client(&db)?;
    match client.create_order(&order.external_reference, &order.terminal_id, order.amount_cents).await {
        Ok((mp_order, raw)) => {
            mercadopago::record(&*lock(&db)?, order.row_id, &mp_order, &raw)?;
            tracing::info!(row = order.row_id, order = %mp_order.id, "cobro mandado a la terminal");
            Ok(CardCharge::of(&order, &mp_order.status, mp_order.status_detail.as_deref(), false))
        }
        // No salió: no hay nada en la terminal.
        Err(e @ mp_api::ApiError::NotSent(_)) => {
            mercadopago::finish(&*lock(&db)?, order.row_id, "not_sent", Some(&e.to_string()))?;
            Err(mp_error(e))
        }
        // Salió pero no se supo la respuesta: puede estar en la terminal.
        // Se sigue preguntando (la siguiente vez se repite con la misma referencia).
        Err(e @ mp_api::ApiError::NoAnswer(_)) => {
            tracing::warn!(error = %e, "no se supo si el cobro llegó a Mercado Pago");
            Ok(CardCharge::of(&order, "sending", None, true))
        }
        Err(e) => {
            mercadopago::finish(&*lock(&db)?, order.row_id, "error", Some(&e.to_string()))?;
            Err(mp_error(e))
        }
    }
}

/// Cómo va el cobro con tarjeta (la interfaz pregunta cada 2 segundos).
/// También sirve al abrir Vender para retomar uno que quedó a medias.
#[tauri::command]
pub async fn sale_card_check(db: State<'_, Db>, sale: State<'_, SaleState>) -> AppResult<CardCharge> {
    card_refresh(&db, &sale).await
}

/// "Cancelar cobro": cancela la orden antes de que el cliente pague. Si la
/// terminal ya la tenía, Mercado Pago la cancela después: la interfaz sigue
/// preguntando hasta que diga "cancelado" (o "aprobado", si el cliente
/// alcanzó a pagar).
#[tauri::command]
pub async fn sale_card_cancel(db: State<'_, Db>, sale: State<'_, SaleState>) -> AppResult<CardCharge> {
    // Primero se pregunta: si ya se pagó, se cierra la venta y no se cancela.
    let now = card_refresh(&db, &sale).await;
    if let Ok(v) = &now {
        if v.state != "waiting" {
            return now;
        }
    }
    let Some(order) = mercadopago::pending(&*lock(&db)?)? else {
        return Ok(CardCharge::none());
    };
    let Some(order_id) = order.mp_order_id.clone() else {
        // Nunca se supo si llegó a Mercado Pago y no hay conexión para saberlo.
        return Err(AppError::User(
            "No hay conexión con Mercado Pago para cancelar. Si la terminal muestra el cobro, cancélalo en la terminal y luego toca \"Dejar de esperar\".".into(),
        ));
    };
    let client = mp_client(&db)?;
    match client.cancel_order(&order_id).await {
        Ok((status, mp_order)) => {
            let conn = lock(&db)?;
            mercadopago::set_cancel_requested(&conn, order.row_id)?;
            if let Some(o) = mp_order.filter(|o| o.id == order_id) {
                mercadopago::record(&conn, order.row_id, &o, "")?;
            }
            tracing::info!(row = order.row_id, status, "cancelación pedida");
            let order = mercadopago::pending(&conn)?;
            Ok(match order {
                Some(o) => CardCharge::of(&o, &o.status, None, false),
                None => {
                    let mut v = CardCharge::none();
                    v.state = "ended".into();
                    v.message = mercadopago::message("canceled", None, true);
                    v
                }
            })
        }
        Err(e) => Err(mp_error(e)),
    }
}

/// "Dejar de esperar": da por terminado un cobro que no contesta (por
/// ejemplo, sin internet). Ya confirmado en la interfaz: si el cliente
/// llegara a pagar en la terminal, ese pago no quedaría en ninguna venta.
#[tauri::command]
pub fn sale_card_abandon(db: State<'_, Db>) -> AppResult<CardCharge> {
    let conn = lock(&db)?;
    if let Some(o) = mercadopago::pending(&conn)? {
        mercadopago::finish(&conn, o.row_id, "abandoned", None)?;
        tracing::warn!(row = o.row_id, order = ?o.mp_order_id, "se dejó de esperar un cobro con tarjeta");
    }
    let mut v = CardCharge::none();
    v.state = "ended".into();
    v.message = mercadopago::message("abandoned", None, false);
    Ok(v)
}

/// Solo con la terminal virtual de pruebas: simula lo que haría el cliente.
#[tauri::command]
pub async fn sale_card_simulate(db: State<'_, Db>, status: String) -> AppResult<()> {
    if !matches!(status.as_str(), "processed" | "failed" | "canceled" | "expired") {
        return Err(AppError::User("Esa simulación no existe.".into()));
    }
    let order = mercadopago::pending(&*lock(&db)?)?
        .ok_or_else(|| AppError::User("No hay cobro con tarjeta en espera.".into()))?;
    if !mercadopago::is_test_terminal(&order.terminal_id) {
        return Err(AppError::User("Solo se puede simular con la terminal de prueba.".into()));
    }
    let id = order
        .mp_order_id
        .ok_or_else(|| AppError::User("El cobro todavía no llega a Mercado Pago.".into()))?;
    mp_client(&db)?.simulate(&id, &status).await.map_err(mp_error)
}

/// "Tarjeta (manual)": se cobró directo en la terminal, sin el programa
/// (por ejemplo, sin internet). Cierra la venta con un pago `card_manual`.
#[tauri::command]
pub fn sale_pay_card_manual(db: State<'_, Db>, sale: State<'_, SaleState>) -> AppResult<CashResult> {
    let mut current = lock_sale(&sale)?;
    let mut conn = lock(&db)?;
    mercadopago::ensure_none_pending(&conn)?;
    let receipt = checkout::complete_sale(&mut conn, &current, checkout::Payment::CardManual)?;
    current.clear();
    Ok(CashResult { receipt, sale: current.view() })
}
