//! Módulos de negocio. Cada uno vive en su carpeta y se conecta a la interfaz
//! a través de `commands.rs`. El que falta (mercadopago) se agrega en su
//! fase.

pub mod backup;
pub mod inventory;
pub mod printing;
pub mod reports;
pub mod sales;
pub mod scanner;
pub mod settings;
pub mod updates;
pub mod whatsapp;
