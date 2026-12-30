//! Arranque del programa: registro de errores, base de datos y comandos.

mod commands;
mod db;
mod error;
mod modules;

use tauri::Manager;

/// Abre la base y recupera la venta que haya quedado a medias (D24).
fn open_database(data_dir: &std::path::Path) -> error::AppResult<(db::Db, modules::sales::CurrentSale)> {
    let database = db::open(data_dir)?;
    // Si el programa se cerró (o se fue la luz) con una venta a medias,
    // se recupera tal como estaba.
    let pending = {
        let conn = database
            .conn
            .lock()
            .map_err(|_| error::AppError::User("La base de datos está ocupada.".into()))?;
        modules::sales::draft::load(&conn)?
    };
    if !pending.is_empty() {
        tracing::info!(lines = pending.lines().len(), "venta a medias recuperada");
    }
    Ok((database, pending))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// Si el programa se abrió para un trabajo aparte (escanear una hoja,
/// D46), lo hace y regresa el código de salida. Si no, `None` y se abre
/// normal.
pub fn helper() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some(modules::scanner::HELPER_FLAG) {
        return None;
    }
    #[cfg(windows)]
    {
        Some(modules::scanner::helper(&args[1..]))
    }
    #[cfg(not(windows))]
    {
        Some(2)
    }
}

pub fn run() {
    let mut builder = tauri::Builder::default();
    // Una sola ventana (D54): si el programa ya está abierto (por ejemplo,
    // porque abrió solo al encender la computadora), abrirlo otra vez trae esa
    // ventana al frente. Dos programas a la vez se pisarían la venta en curso.
    // Debe ser el primer plugin. En desarrollo no, para poder usar
    // `tauri dev` con el programa instalado abierto.
    if !tauri::is_dev() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_autostart::Builder::new().build())
        // Actualizaciones firmadas (D31). Solo se usan desde Rust: la interfaz
        // no tiene permiso para los comandos del plugin.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            // Registro de errores en %LOCALAPPDATA%\<identificador>\logs, un archivo por día.
            let log_dir = app.path().app_log_dir()?;
            let file_appender = tracing_appender::rolling::daily(&log_dir, "pos.log");
            tracing_subscriber::fmt()
                .with_writer(file_appender)
                .with_ansi(false)
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "info".into()),
                )
                .init();

            // Base de datos en %APPDATA%\<identificador>\pos.db
            // Si no abre (por ejemplo, una migración que falla), el programa
            // no se cierra sin decir nada: abre una pantalla con el problema
            // y qué hacer (1.9). La base no se toca: las migraciones van en
            // una sola transacción.
            let data_dir = app.path().app_data_dir()?;
            match open_database(&data_dir) {
                Ok((database, pending)) => {
                    app.manage(database);
                    app.manage(commands::SaleState(std::sync::Mutex::new(pending)));
                    app.manage(commands::StartupProblem(None));

                    // Respaldo diario (D30): al abrir, y cada media hora por si el
                    // programa se queda abierto de un día para otro. Va en otro hilo
                    // para no hacer esperar la ventana mientras se copia a la nube.
                    let handle = app.handle().clone();
                    std::thread::spawn(move || loop {
                        if let Err(e) = modules::backup::daily_if_needed(&handle.state::<db::Db>()) {
                            tracing::error!(error = ?e, "no se pudo hacer el respaldo diario");
                        }
                        // Archivos viejos de la carpeta de impresiones (D41).
                        if let Err(e) = commands::cleanup_print_folder(&handle.state::<db::Db>()) {
                            tracing::error!(error = ?e, "no se pudo limpiar la carpeta de impresiones");
                        }
                        std::thread::sleep(std::time::Duration::from_secs(30 * 60));
                    });
                }
                Err(e) => {
                    tracing::error!(error = ?e, "no se pudo abrir la base de datos");
                    app.manage(commands::StartupProblem(Some(commands::StartupInfo {
                        detail: commands::startup_detail(&e),
                        too_new: commands::is_too_new(&e),
                        data_dir: data_dir.display().to_string(),
                        log_dir: log_dir.display().to_string(),
                    })));
                }
            }
            app.manage(modules::updates::PendingUpdate::default());
            app.manage(modules::whatsapp::Downloads::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::startup_problem,
            commands::app_status,
            commands::autostart_status,
            commands::autostart_set,
            commands::current_sale,
            commands::sale_add_barcode,
            commands::sale_add_product,
            commands::sale_change_qty,
            commands::sale_set_qty,
            commands::sale_remove_line,
            commands::sale_undo_remove,
            commands::sale_cancel,
            commands::sale_pay_cash,
            commands::search_products,
            commands::load_demo_catalog,
            commands::remove_demo_catalog,
            commands::catalog_list,
            commands::catalog_find_barcode,
            commands::catalog_categories,
            commands::catalog_create,
            commands::catalog_update,
            commands::catalog_deactivate,
            commands::catalog_import_preview,
            commands::catalog_import,
            commands::catalog_template,
            commands::tag_list,
            commands::tag_save,
            commands::tag_remove,
            commands::tag_products,
            commands::tag_set_products,
            commands::quick_products,
            commands::stock_receive,
            commands::stock_correct,
            commands::stock_history,
            commands::sales_today,
            commands::sale_detail,
            commands::sale_cancel_completed,
            commands::cash_overview,
            commands::cash_set_opening,
            commands::cash_add_movement,
            commands::cash_cancel_movement,
            commands::cash_close,
            commands::backup_overview,
            commands::backup_now,
            commands::backup_set_sync_dir,
            commands::backup_restore,
            commands::update_check,
            commands::update_install,
            commands::startup_update_install,
            commands::whatsapp_show,
            commands::whatsapp_hide,
            commands::whatsapp_reload,
            commands::print_files,
            commands::print_mark,
            commands::scan_pages,
            commands::scan_page,
            commands::scanners_list,
            commands::scan_move,
            commands::scan_edit,
            commands::printers_list,
            commands::print_direct,
            commands::print_file_pdf,
            commands::scan_page_bytes,
            commands::scan_discard,
            commands::scan_save,
            commands::print_file_bytes,
            commands::print_file_open,
            commands::print_folder_open,
            commands::report_period,
            commands::report_products,
            commands::report_tags,
            commands::report_tag_products,
            commands::report_closings,
            commands::report_export,
            commands::test_mode_set,
            commands::mp_config,
            commands::mp_save_token,
            commands::mp_forget,
            commands::mp_terminals,
            commands::mp_use_terminal,
            commands::mp_terminal_standalone,
            commands::mp_set_enabled,
            commands::sale_card_start,
            commands::sale_card_check,
            commands::sale_card_cancel,
            commands::sale_card_abandon,
            commands::sale_card_simulate,
            commands::sale_pay_card_manual,
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar el programa");
}
