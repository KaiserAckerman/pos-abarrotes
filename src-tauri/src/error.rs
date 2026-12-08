//! Tipo de error común. Los mensajes que llegan a la interfaz van en español
//! sencillo; el detalle técnico se queda en el archivo de registro.

use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Hubo un problema con la base de datos.")]
    Database(#[from] rusqlite::Error),

    #[error("No se pudo actualizar la base de datos.")]
    Migration(#[from] rusqlite_migration::Error),

    #[error("No se pudo leer o guardar un archivo.")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    User(String),
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Guardamos el detalle en el log y mandamos a la interfaz solo el mensaje amable.
        tracing::error!(error = ?self, "error enviado a la interfaz");
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
