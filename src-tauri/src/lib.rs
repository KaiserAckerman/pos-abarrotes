//! Arranque del programa: registro de errores, base de datos y comandos.

mod commands;
mod db;
mod error;
mod modules;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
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
            let data_dir = app.path().app_data_dir()?;
            let database = db::open(&data_dir).map_err(|e| {
                tracing::error!(error = ?e, "no se pudo abrir la base de datos");
                e
            })?;
            app.manage(database);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_status,
            commands::find_product_by_barcode,
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar el programa");
}
