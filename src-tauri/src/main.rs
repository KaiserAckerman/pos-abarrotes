// Evita que se abra una ventana negra de consola junto al programa en Windows (solo en la versión final).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `--escanear`: el programa se abre sin ventana solo para escanear una hoja.
    if let Some(code) = pos_abarrotes_lib::helper() {
        std::process::exit(code);
    }
    pos_abarrotes_lib::run()
}
