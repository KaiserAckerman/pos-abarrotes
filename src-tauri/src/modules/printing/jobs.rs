//! Renglones de `print_jobs`: de dónde llegó cada archivo de la carpeta de
//! impresiones y de qué chat (D38). La carpeta sigue siendo la que manda:
//! un archivo sin renglón (por ejemplo, uno que se copió a mano) se ve
//! igual, solo que sin chat.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;

/// Quién mandó el archivo, según el chat que estaba abierto al descargarlo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sender {
    /// Nombre del chat: el contacto como está guardado, el grupo, o el
    /// número si no está guardado.
    pub name: Option<String>,
    /// Número de teléfono, ya con formato (`+52 998 123 4567`).
    pub phone: Option<String>,
}

impl Sender {
    pub fn is_empty(&self) -> bool {
        self.name.is_none() && self.phone.is_none()
    }
}

/// Lo que devuelve el script que lee el chat abierto en WhatsApp Web.
#[derive(Debug, Deserialize)]
struct ChatInfo {
    name: Option<String>,
    jid: Option<String>,
}

/// Convierte la respuesta del script (JSON) en un `Sender`. Si algo no
/// cuadra, regresa uno vacío: el archivo llega igual.
pub fn sender_from_script(json: &str) -> Sender {
    let Ok(Some(info)) = serde_json::from_str::<Option<ChatInfo>>(json) else {
        return Sender::default();
    };
    let mut name = info.name.map(|n| clean(&n)).filter(|n| !n.is_empty());
    // El identificador del chat trae el número en los chats de una persona
    // (`5219981234567@c.us`); en grupos y en los `@lid` no hay número.
    let mut phone = info.jid.as_deref().and_then(|jid| {
        let (user, server) = jid.split_once('@')?;
        matches!(server, "c.us" | "s.whatsapp.net").then(|| format_phone(user)).flatten()
    });
    // Si el contacto no está guardado, el nombre del chat es el número.
    if let Some(n) = &name {
        if let Some(p) = looks_like_phone(n) {
            phone.get_or_insert(p);
            name = None;
        }
    }
    Sender { name, phone }
}

/// Sin saltos de línea ni espacios de más, y no muy largo.
fn clean(s: &str) -> String {
    let joined = s.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.chars().take(80).collect()
}

/// Si el texto es un número de teléfono (`+52 998 123 4567`), con formato.
fn looks_like_phone(s: &str) -> Option<String> {
    if !s.chars().all(|c| c.is_ascii_digit() || " +-()".contains(c)) {
        return None;
    }
    format_phone(&s.chars().filter(|c| c.is_ascii_digit()).collect::<String>())
}

/// `5219981234567` → `+52 998 123 4567`. Otros países: `+` y los dígitos.
pub fn format_phone(digits: &str) -> Option<String> {
    if !(8..=15).contains(&digits.len()) || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mx = digits
        .strip_prefix("521")
        .filter(|r| r.len() == 10)
        .or_else(|| digits.strip_prefix("52").filter(|r| r.len() == 10));
    Some(match mx {
        Some(r) => format!("+52 {} {} {}", &r[..3], &r[3..6], &r[6..]),
        None => format!("+{digits}"),
    })
}

/// Tipo de archivo para la columna `mime_type`.
fn mime_of(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => "application/pdf",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "heic" | "heif" => "image/heic",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
}

/// Anota un archivo que llegó de WhatsApp (nombre en la carpeta).
pub fn record_whatsapp(conn: &Connection, file_name: &str, sender: &Sender) -> AppResult<()> {
    conn.execute(
        "INSERT INTO print_jobs (source, file_path, original_name, mime_type, sender_name, sender_phone)
         VALUES ('whatsapp', ?1, ?1, ?2, ?3, ?4)",
        params![file_name, mime_of(file_name), sender.name, sender.phone],
    )?;
    Ok(())
}

/// Si el chat se supo después de que terminó la descarga, se completa.
pub fn fill_sender(conn: &Connection, file_name: &str, sender: &Sender) -> AppResult<()> {
    conn.execute(
        "UPDATE print_jobs SET sender_name = ?2, sender_phone = ?3
         WHERE id = (SELECT MAX(id) FROM print_jobs WHERE file_path = ?1)
           AND sender_name IS NULL AND sender_phone IS NULL",
        params![file_name, sender.name, sender.phone],
    )?;
    Ok(())
}

/// Anota un PDF escaneado (D42).
pub fn record_scan(conn: &Connection, file_name: &str, pages: usize) -> AppResult<()> {
    conn.execute(
        "INSERT INTO print_jobs (source, file_path, original_name, mime_type, pages) VALUES ('scan', ?1, ?1, 'application/pdf', ?2)",
        params![file_name, pages as i64],
    )?;
    Ok(())
}

/// En qué va cada archivo de la bandeja (D41). `charged` (cobrado) llega con
/// el cobro de impresiones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Pending,
    Printed,
    Dismissed,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Printed => "printed",
            Status::Dismissed => "dismissed",
        }
    }

    fn parse(s: &str) -> Status {
        match s {
            "printed" | "charged" => Status::Printed,
            "dismissed" => Status::Dismissed,
            _ => Status::Pending,
        }
    }
}

/// Lo que se sabe de un archivo de la carpeta (el renglón más nuevo con su nombre).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobInfo {
    pub sender: Option<Sender>,
    pub status: Status,
    /// Cuándo se marcó como impreso o quitado (ISO 8601 UTC).
    pub status_at: Option<String>,
}

/// Lo que se sabe de cada archivo, por nombre.
pub fn infos(conn: &Connection) -> AppResult<HashMap<String, JobInfo>> {
    let mut stmt = conn.prepare(
        "SELECT file_path, sender_name, sender_phone, status, status_at FROM print_jobs
         WHERE id IN (SELECT MAX(id) FROM print_jobs GROUP BY file_path)",
    )?;
    let rows = stmt.query_map([], |r| {
        let sender = Sender { name: r.get(1)?, phone: r.get(2)? };
        Ok((
            r.get::<_, String>(0)?,
            JobInfo {
                sender: (!sender.is_empty()).then_some(sender),
                status: Status::parse(&r.get::<_, String>(3)?),
                status_at: r.get(4)?,
            },
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Marca archivos como impresos, quitados o de vuelta en "Por imprimir". Si
/// un archivo no tiene renglón (lo pusieron a mano en la carpeta), se le crea
/// uno. Todo en una transacción.
pub fn set_status(conn: &mut Connection, names: &[String], status: Status) -> AppResult<()> {
    let tx = conn.transaction()?;
    for name in names {
        let id: Option<i64> =
            tx.query_row("SELECT MAX(id) FROM print_jobs WHERE file_path = ?1", [name], |r| r.get(0)).optional()?.flatten();
        let id = match id {
            Some(id) => id,
            None => {
                tx.execute(
                    "INSERT INTO print_jobs (source, file_path, original_name, mime_type) VALUES ('manual', ?1, ?1, ?2)",
                    params![name, mime_of(name)],
                )?;
                tx.last_insert_rowid()
            }
        };
        tx.execute(
            "UPDATE print_jobs SET
               status = ?2,
               status_at = CASE WHEN ?2 = 'pending' THEN NULL ELSE strftime('%Y-%m-%dT%H:%M:%SZ', 'now') END,
               printed_at = CASE WHEN ?2 = 'printed' THEN strftime('%Y-%m-%dT%H:%M:%SZ', 'now') ELSE printed_at END
             WHERE id = ?1",
            params![id, status.as_str()],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Archivos marcados como impresos o quitados hace más de `days` días: ya se
/// pueden borrar de la carpeta.
pub fn done_before(conn: &Connection, days: u32) -> AppResult<HashSet<String>> {
    let mut stmt = conn.prepare(
        "SELECT file_path FROM print_jobs
         WHERE id IN (SELECT MAX(id) FROM print_jobs GROUP BY file_path)
           AND status IN ('printed', 'charged', 'dismissed')
           AND status_at IS NOT NULL
           AND status_at <= strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?1)",
    )?;
    let rows = stmt.query_map([format!("-{days} days")], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn lee_nombre_y_numero_del_chat() {
        let s = sender_from_script(r#"{"name":"Juan Pérez","jid":"5219981234567@c.us"}"#);
        assert_eq!(s.name.as_deref(), Some("Juan Pérez"));
        assert_eq!(s.phone.as_deref(), Some("+52 998 123 4567"));

        // Contacto sin guardar: el nombre del chat es el número.
        let s = sender_from_script(r#"{"name":"+52 998 765 4321","jid":"123456@lid"}"#);
        assert_eq!(s.name, None);
        assert_eq!(s.phone.as_deref(), Some("+52 998 765 4321"));

        // Grupo: sin número.
        let s = sender_from_script(r#"{"name":"  Tareas\n 3°B ","jid":"120363@g.us"}"#);
        assert_eq!(s.name.as_deref(), Some("Tareas 3°B"));
        assert_eq!(s.phone, None);

        assert!(sender_from_script("null").is_empty());
        assert!(sender_from_script("no es json").is_empty());
        assert_eq!(format_phone("14155550100").as_deref(), Some("+14155550100"));
        assert_eq!(format_phone("12"), None);
    }

    #[test]
    fn guarda_y_completa_el_chat() {
        let conn = open_in_memory();
        let juan = Sender { name: Some("Juan".into()), phone: Some("+52 998 123 4567".into()) };
        record_whatsapp(&conn, "foto.jpg", &juan).unwrap();
        record_whatsapp(&conn, "tarea.pdf", &Sender::default()).unwrap();
        assert_eq!(infos(&conn).unwrap().values().filter(|i| i.sender.is_some()).count(), 1);
        fill_sender(&conn, "tarea.pdf", &juan).unwrap();
        let all = infos(&conn).unwrap();
        assert_eq!(all["tarea.pdf"].sender.as_ref(), Some(&juan));
        // No reemplaza uno que ya tenía.
        fill_sender(&conn, "foto.jpg", &Sender { name: Some("Otro".into()), phone: None }).unwrap();
        assert_eq!(infos(&conn).unwrap()["foto.jpg"].sender.as_ref(), Some(&juan));
        let mime: String =
            conn.query_row("SELECT mime_type FROM print_jobs WHERE file_path = 'tarea.pdf'", [], |r| r.get(0)).unwrap();
        assert_eq!(mime, "application/pdf");
    }

    #[test]
    fn marca_impreso_quitado_y_de_vuelta() {
        let mut conn = open_in_memory();
        record_whatsapp(&conn, "foto.jpg", &Sender::default()).unwrap();
        assert_eq!(infos(&conn).unwrap()["foto.jpg"].status, Status::Pending);

        // Uno que llegó a mano a la carpeta también se puede marcar.
        set_status(&mut conn, &["foto.jpg".into(), "a-mano.pdf".into()], Status::Printed).unwrap();
        let all = infos(&conn).unwrap();
        assert_eq!(all["foto.jpg"].status, Status::Printed);
        assert!(all["foto.jpg"].status_at.is_some());
        assert_eq!(all["a-mano.pdf"].status, Status::Printed);
        let printed_at: Option<String> =
            conn.query_row("SELECT printed_at FROM print_jobs WHERE file_path = 'foto.jpg'", [], |r| r.get(0)).unwrap();
        assert!(printed_at.is_some());

        set_status(&mut conn, &["foto.jpg".into()], Status::Pending).unwrap();
        let all = infos(&conn).unwrap();
        assert_eq!(all["foto.jpg"].status, Status::Pending);
        assert_eq!(all["foto.jpg"].status_at, None);

        // Recién marcados: todavía no se borran.
        set_status(&mut conn, &["foto.jpg".into()], Status::Dismissed).unwrap();
        assert!(done_before(&conn, 7).unwrap().is_empty());
        conn.execute("UPDATE print_jobs SET status_at = '2020-01-01T00:00:00Z' WHERE file_path = 'foto.jpg'", []).unwrap();
        let old = done_before(&conn, 7).unwrap();
        assert!(old.contains("foto.jpg") && !old.contains("a-mano.pdf"));
    }
}
