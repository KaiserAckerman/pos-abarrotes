// Evita que se abra una ventana negra de consola junto al programa en Windows (solo en la versión final).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    pos_abarrotes_lib::run()
}
