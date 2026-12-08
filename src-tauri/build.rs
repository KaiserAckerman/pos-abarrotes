fn main() {
    // Declaramos los comandos de la app para que cada ventana tenga que pedir
    // permiso explícito en `capabilities/`. Así la ventana de WhatsApp Web
    // (que se agregará después) no podrá llamar a ningún comando.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["app_status", "find_product_by_barcode"]),
    ))
    .expect("no se pudo preparar la compilación de Tauri");
}
