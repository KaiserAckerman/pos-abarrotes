//! Etiquetas de productos (D56): grupos libres como "Refrescos", "Coca-Cola"
//! o "Sabritas" para ver en Reportes cuánto se vende de cada uno.
//!
//! - Un producto puede llevar varias etiquetas; la categoría sigue siendo una.
//! - Se crean una sola vez y luego solo se eligen. Dos nombres que solo
//!   cambian en mayúsculas, acentos, espacios o signos son la misma etiqueta,
//!   y si el nombre se parece mucho a otra se pregunta antes de crearla.
//! - Quitar una etiqueta sí la borra, pero no toca productos ni ventas.

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::normalize;
use crate::error::{AppError, AppResult};

const MAX_NAME_CHARS: usize = 30;

/// Una etiqueta, como va dentro de un producto.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Tag {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TagSummary {
    pub id: i64,
    pub name: String,
    /// Productos del catálogo que la llevan (sin contar los quitados).
    pub product_count: i64,
}

/// Qué pasó al crear una etiqueta o cambiarle el nombre.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "result")]
pub enum SaveTag {
    Saved { tag: Tag },
    /// No se guardó nada: ya hay una igual (`same`) o muy parecida. Si solo
    /// se parece, se puede guardar de todos modos con `force`.
    Exists { tag: Tag, same: bool },
}

/// Un producto en "Elegir productos" de una etiqueta.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TagProduct {
    pub id: i64,
    pub name: String,
    pub barcode: Option<String>,
    pub category_name: Option<String>,
    pub tagged: bool,
}

fn user(msg: impl Into<String>) -> AppError {
    AppError::User(msg.into())
}

/// Lo que se compara entre dos nombres: solo letras y números.
fn match_key(name: &str) -> String {
    normalize(name).chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Cuántas letras hay que cambiar, poner o quitar para pasar de una a otra.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let changed = diagonal + usize::from(ca != *cb);
            diagonal = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

/// ¿Parecen la misma escrita diferente? Una letra de diferencia en nombres
/// cortos y dos en largos. Con números distintos ("Vino 1", "Vino 2") no.
fn looks_alike(a: &str, b: &str) -> bool {
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    if digits(a) != digits(b) {
        return false;
    }
    match a.chars().count().min(b.chars().count()) {
        0..=3 => false,
        4..=7 => distance(a, b) <= 1,
        _ => distance(a, b) <= 2,
    }
}

pub fn list(conn: &Connection) -> AppResult<Vec<TagSummary>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.name, COUNT(p.id)
         FROM tags t
         LEFT JOIN product_tags pt ON pt.tag_id = t.id
         LEFT JOIN products p ON p.id = pt.product_id AND p.active = 1
         GROUP BY t.id ORDER BY t.match_key",
    )?;
    let rows = stmt.query_map([], |r| Ok(TagSummary { id: r.get(0)?, name: r.get(1)?, product_count: r.get(2)? }))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Crea una etiqueta (`id` vacío) o le cambia el nombre.
pub fn save(conn: &mut Connection, id: Option<i64>, name: &str, force: bool) -> AppResult<SaveTag> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let key = match_key(&name);
    if key.is_empty() {
        return Err(user("Escribe el nombre de la etiqueta."));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(user(format!("El nombre es muy largo. Usa máximo {MAX_NAME_CHARS} letras.")));
    }
    let tx = conn.transaction()?;
    let others: Vec<(Tag, String)> = {
        let mut stmt = tx.prepare("SELECT id, name, match_key FROM tags WHERE id IS NOT ?1 ORDER BY match_key")?;
        let rows = stmt.query_map([id], |r| Ok((Tag { id: r.get(0)?, name: r.get(1)? }, r.get(2)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    if let Some((tag, _)) = others.iter().find(|(_, k)| *k == key) {
        return Ok(SaveTag::Exists { tag: tag.clone(), same: true });
    }
    if !force {
        let closest = others.iter().filter(|(_, k)| looks_alike(k, &key)).min_by_key(|(_, k)| distance(k, &key));
        if let Some((tag, _)) = closest {
            return Ok(SaveTag::Exists { tag: tag.clone(), same: false });
        }
    }
    let id = match id {
        None => {
            tx.execute("INSERT INTO tags (name, match_key) VALUES (?1, ?2)", params![name, key])?;
            tx.last_insert_rowid()
        }
        Some(id) => {
            if tx.execute("UPDATE tags SET name = ?1, match_key = ?2 WHERE id = ?3", params![name, key, id])? == 0 {
                return Err(user("Esa etiqueta ya no existe."));
            }
            id
        }
    };
    tx.commit()?;
    Ok(SaveTag::Saved { tag: Tag { id, name } })
}

/// "Quitar etiqueta" (ya confirmado): se les quita a los productos y se
/// borra. Los productos y las ventas no cambian.
pub fn remove(conn: &Connection, id: i64) -> AppResult<()> {
    if conn.execute("DELETE FROM tags WHERE id = ?1", [id])? == 0 {
        return Err(user("Esa etiqueta ya no existe."));
    }
    Ok(())
}

/// Productos del catálogo para "Elegir productos", con la misma búsqueda que
/// la lista de Productos. Van todos, porque "Marcar todos" debe abarcarlos.
pub fn products(conn: &Connection, tag_id: i64, query: &str) -> AppResult<Vec<TagProduct>> {
    let query = normalize(query.trim());
    let words: Vec<&str> = query.split_whitespace().collect();
    let mut stmt = conn.prepare(
        "SELECT p.id, p.name, p.barcode, c.name,
                EXISTS (SELECT 1 FROM product_tags pt WHERE pt.product_id = p.id AND pt.tag_id = ?1)
         FROM products p LEFT JOIN categories c ON c.id = p.category_id
         WHERE p.active = 1 ORDER BY p.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([tag_id], |r| {
        Ok(TagProduct {
            id: r.get(0)?,
            name: r.get(1)?,
            barcode: r.get(2)?,
            category_name: r.get(3)?,
            tagged: r.get(4)?,
        })
    })?;
    let mut found = Vec::new();
    for product in rows {
        let product = product?;
        if super::matches_words(&words, &product.name, product.barcode.as_deref()) {
            found.push(product);
        }
    }
    Ok(found)
}

/// Pone y quita una etiqueta a muchos productos de una vez.
pub fn set_products(conn: &mut Connection, tag_id: i64, add: &[i64], remove: &[i64]) -> AppResult<()> {
    let tx = conn.transaction()?;
    ensure_exists(&tx, tag_id)?;
    {
        let mut put = tx.prepare(
            "INSERT OR IGNORE INTO product_tags (product_id, tag_id)
             SELECT id, ?2 FROM products WHERE id = ?1 AND active = 1",
        )?;
        for id in add {
            put.execute([*id, tag_id])?;
        }
        let mut take = tx.prepare("DELETE FROM product_tags WHERE product_id = ?1 AND tag_id = ?2")?;
        for id in remove {
            take.execute([*id, tag_id])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Deja un producto exactamente con estas etiquetas (formulario de producto).
pub(super) fn set_for_product(tx: &Connection, product_id: i64, tag_ids: &[i64]) -> AppResult<()> {
    tx.execute("DELETE FROM product_tags WHERE product_id = ?1", [product_id])?;
    for tag_id in tag_ids.iter().collect::<BTreeSet<_>>() {
        ensure_exists(tx, *tag_id)?;
        tx.execute("INSERT INTO product_tags (product_id, tag_id) VALUES (?1, ?2)", [product_id, *tag_id])?;
    }
    Ok(())
}

/// Etiqueta de ejemplo para el modo de prueba (`reports::sample`).
pub fn create_sample(tx: &Connection, name: &str, product_ids: &[i64]) -> AppResult<()> {
    tx.execute("INSERT INTO tags (name, match_key) VALUES (?1, ?2)", params![name, match_key(name)])?;
    let tag_id = tx.last_insert_rowid();
    for id in product_ids {
        tx.execute("INSERT INTO product_tags (product_id, tag_id) VALUES (?1, ?2)", [*id, tag_id])?;
    }
    Ok(())
}

fn ensure_exists(conn: &Connection, tag_id: i64) -> AppResult<()> {
    let found: Option<i64> = conn.query_row("SELECT 1 FROM tags WHERE id = ?1", [tag_id], |r| r.get(0)).optional()?;
    found.map(|_| ()).ok_or_else(|| user("Esa etiqueta ya no existe. Elige otra."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::modules::inventory::{catalog, demo};

    fn create(conn: &mut Connection, name: &str) -> Tag {
        match save(conn, None, name, false).unwrap() {
            SaveTag::Saved { tag } => tag,
            other => panic!("no se creó {name}: {other:?}"),
        }
    }

    #[test]
    fn no_deja_crear_dos_veces_la_misma_etiqueta() {
        let mut conn = open_in_memory();
        let coke = create(&mut conn, "  Coca-Cola ");
        assert_eq!(coke.name, "Coca-Cola");
        for same in ["coca cola", "CocaCola", "Cóca   Cola", "COCA-COLA"] {
            for force in [false, true] {
                assert_eq!(
                    save(&mut conn, None, same, force).unwrap(),
                    SaveTag::Exists { tag: coke.clone(), same: true },
                    "{same}"
                );
            }
        }
        assert!(save(&mut conn, None, " - ", false).is_err());
        assert!(save(&mut conn, None, &"a".repeat(31), false).is_err());
        assert_eq!(list(&conn).unwrap().len(), 1);
    }

    #[test]
    fn avisa_si_se_parece_mucho_pero_deja_crearla() {
        let mut conn = open_in_memory();
        let coke = create(&mut conn, "Coca-Cola");
        let soda = create(&mut conn, "Refrescos");
        assert_eq!(save(&mut conn, None, "Cocca cola", false).unwrap(), SaveTag::Exists { tag: coke, same: false });
        assert_eq!(save(&mut conn, None, "refresco", false).unwrap(), SaveTag::Exists { tag: soda, same: false });
        assert!(matches!(save(&mut conn, None, "refresco", true).unwrap(), SaveTag::Saved { .. }));
        // Estas no se parecen: se crean sin preguntar.
        for name in ["Pan", "Pam", "Sabritas", "Bimbo", "Coca", "Vino 1", "Vino 2"] {
            create(&mut conn, name);
        }
    }

    #[test]
    fn cambiar_nombre_y_quitar() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let a = create(&mut conn, "Botanas");
        let b = create(&mut conn, "Sabritas");
        // Puede corregir su propio nombre, pero no tomar el de otra.
        assert!(matches!(save(&mut conn, Some(a.id), "BOTANAS", false).unwrap(), SaveTag::Saved { .. }));
        assert!(matches!(save(&mut conn, Some(a.id), "sabritas", true).unwrap(), SaveTag::Exists { same: true, .. }));
        assert!(save(&mut conn, Some(999), "Otra", false).is_err());

        let chips = products(&conn, b.id, "papas fritas").unwrap()[0].id;
        set_products(&mut conn, b.id, &[chips], &[]).unwrap();
        remove(&conn, b.id).unwrap();
        assert!(remove(&conn, b.id).is_err());
        assert_eq!(list(&conn).unwrap().len(), 1);
        assert!(catalog::get(&conn, chips).unwrap().unwrap().tags.is_empty());
    }

    #[test]
    fn etiquetar_muchos_de_una_vez() {
        let mut conn = open_in_memory();
        demo::load(&mut conn).unwrap();
        let soda = create(&mut conn, "Refrescos");
        let found = products(&conn, soda.id, "refresco").unwrap();
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|p| !p.tagged));
        let ids: Vec<i64> = found.iter().map(|p| p.id).collect();
        set_products(&mut conn, soda.id, &ids, &[]).unwrap();
        set_products(&mut conn, soda.id, &ids, &[]).unwrap(); // repetir no duplica
        assert_eq!(list(&conn).unwrap()[0].product_count, 2);
        assert!(products(&conn, soda.id, "refresco").unwrap().iter().all(|p| p.tagged));
        // Sin texto van todos los del catálogo, no solo los primeros.
        assert_eq!(products(&conn, soda.id, "").unwrap().len(), 36);

        set_products(&mut conn, soda.id, &[], &ids[..1]).unwrap();
        assert_eq!(list(&conn).unwrap()[0].product_count, 1);
        // Un producto quitado del catálogo ya no se cuenta ni se etiqueta.
        catalog::deactivate(&conn, ids[1]).unwrap();
        assert_eq!(list(&conn).unwrap()[0].product_count, 0);
        assert!(set_products(&mut conn, 999, &ids, &[]).is_err());
        // Los productos de prueba con etiqueta se pueden quitar.
        demo::remove(&mut conn).unwrap();
    }
}
