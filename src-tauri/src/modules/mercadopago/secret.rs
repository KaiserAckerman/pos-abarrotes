//! Dónde se guarda el Access Token de Mercado Pago (D50).
//!
//! No va en la base de datos: la base se respalda y se copia a la nube
//! (D30), y la credencial no debe viajar en los respaldos. En Windows va en
//! el **Administrador de credenciales** de Windows (como dice
//! `05-integraciones.md`), ligado al usuario de la PC. En otros sistemas
//! (desarrollo en Mac o Linux) va en un archivo de la carpeta de datos que
//! solo puede leer el usuario.
//!
//! Cada PC guarda la suya: la tienda y la casa tienen cuentas distintas.

use std::path::Path;

#[cfg(windows)]
use crate::error::AppError;
use crate::error::AppResult;

#[cfg(windows)]
const TARGET: &str = "POS Abarrotes/Mercado Pago";
#[cfg(not(windows))]
const FILE: &str = "mercadopago-token";

/// La credencial guardada, si hay.
pub fn load(data_dir: &Path) -> AppResult<Option<String>> {
    imp::load(data_dir)
}

pub fn save(data_dir: &Path, token: &str) -> AppResult<()> {
    imp::save(data_dir, token)
}

pub fn remove(data_dir: &Path) -> AppResult<()> {
    imp::remove(data_dir)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::core::{HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };

    pub fn load(_: &Path) -> AppResult<Option<String>> {
        let target = HSTRING::from(TARGET);
        let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
        // Si no hay credencial guardada, CredReadW falla (ERROR_NOT_FOUND).
        if unsafe { CredReadW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None, &mut cred) }.is_err() || cred.is_null() {
            return Ok(None);
        }
        let token = unsafe {
            let c = &*cred;
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            let token = String::from_utf8_lossy(bytes).into_owned();
            CredFree(cred as *const _);
            token
        };
        Ok(Some(token).filter(|t| !t.trim().is_empty()))
    }

    pub fn save(_: &Path, token: &str) -> AppResult<()> {
        let target = HSTRING::from(TARGET);
        let user = HSTRING::from("access_token");
        let mut blob = token.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_ptr() as *mut u16),
            UserName: PWSTR(user.as_ptr() as *mut u16),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        unsafe { CredWriteW(&cred, 0) }.map_err(|e| {
            tracing::error!(%e, "no se pudo guardar la credencial de Mercado Pago");
            AppError::User("No se pudo guardar la credencial en Windows.".into())
        })
    }

    pub fn remove(_: &Path) -> AppResult<()> {
        let target = HSTRING::from(TARGET);
        // Si no había, no pasa nada.
        let _ = unsafe { CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_GENERIC, None) };
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn load(data_dir: &Path) -> AppResult<Option<String>> {
        match std::fs::read_to_string(data_dir.join(FILE)) {
            Ok(t) => Ok(Some(t.trim().to_string()).filter(|t| !t.is_empty())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(data_dir: &Path, token: &str) -> AppResult<()> {
        let path = data_dir.join(FILE);
        std::fs::write(&path, token)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    pub fn remove(data_dir: &Path) -> AppResult<()> {
        match std::fs::remove_file(data_dir.join(FILE)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn saves_and_forgets_the_token() {
        let dir = std::env::temp_dir().join(format!("pos-mp-secret-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(load(&dir).unwrap(), None);
        save(&dir, "APP_USR-123").unwrap();
        assert_eq!(load(&dir).unwrap().as_deref(), Some("APP_USR-123"));
        remove(&dir).unwrap();
        remove(&dir).unwrap();
        assert_eq!(load(&dir).unwrap(), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
