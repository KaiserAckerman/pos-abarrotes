fn main() {
    // Declaramos los comandos de la app para que cada ventana tenga que pedir
    // permiso explícito en `capabilities/`. Así la ventana de WhatsApp Web
    // (que se agregará después) no podrá llamar a ningún comando.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "app_status",
            "current_sale",
            "sale_add_barcode",
            "sale_add_product",
            "sale_change_qty",
            "sale_remove_line",
            "sale_undo_remove",
            "sale_cancel",
            "sale_pay_cash",
            "search_products",
            "load_demo_catalog",
            "remove_demo_catalog",
            "catalog_list",
            "catalog_find_barcode",
            "catalog_categories",
            "catalog_create",
            "catalog_update",
            "catalog_deactivate",
            "catalog_import_preview",
            "catalog_import",
            "quick_products",
            "stock_receive",
            "stock_correct",
            "stock_history",
            "sales_today",
            "sale_detail",
            "sale_cancel_completed",
            "cash_overview",
            "cash_set_opening",
            "cash_add_movement",
            "cash_cancel_movement",
            "cash_close",
            "backup_overview",
            "backup_now",
            "backup_set_sync_dir",
            "backup_restore",
            "update_check",
            "update_install",
        ]),
    ))
    .expect("no se pudo preparar la compilación de Tauri");
}
