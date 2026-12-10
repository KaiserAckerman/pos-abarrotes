//! Módulos de negocio. Cada uno vive en su carpeta y se conecta a la interfaz
//! a través de `commands.rs`. Los que faltan (printing, scanner,
//! whatsapp, mercadopago, reports) se agregan en sus fases.

pub mod backup;
pub mod inventory;
pub mod sales;
pub mod settings;
pub mod updates;
