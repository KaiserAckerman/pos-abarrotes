//! Módulos de negocio. Cada uno vive en su carpeta y se conecta a la interfaz
//! a través de `commands.rs`. Los que faltan (mercadopago, reports) se
//! agregan en sus fases.

pub mod backup;
pub mod inventory;
pub mod printing;
pub mod sales;
pub mod scanner;
pub mod settings;
pub mod updates;
pub mod whatsapp;
