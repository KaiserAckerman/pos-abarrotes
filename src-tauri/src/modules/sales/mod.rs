//! Ventas.
//!
//! - `CurrentSale` (este archivo): la venta en curso, el ticket que se va
//!   armando. Vive en memoria, dentro de Rust, así que cambiar de pestaña no
//!   la pierde. Las partidas de venta guardadas no se borran nunca (regla del
//!   proyecto) y aquí el usuario agrega y quita cosas todo el tiempo, por eso
//!   no se arma directamente en `sale_items`.
//! - `draft`: copia de la venta en curso en la base, que se reescribe en cada
//!   cambio para recuperarla si se va la luz (D24).
//! - `checkout`: caja del día (D25) y cobro en efectivo, que guarda la venta
//!   completa en una sola transacción.
//! - `history`: ventas cobradas de la caja del día y su cancelación (1.4).
//! - `closing`: fondo, entradas y salidas de efectivo y corte de caja (1.5).
//!
//! Dinero en centavos (`i64`) y cantidades en milésimas (`qty_milli`).

pub mod checkout;
pub mod closing;
pub mod draft;
pub mod history;

use rusqlite::Connection;
use serde::Serialize;

use crate::error::{AppError, AppResult};
use crate::modules::inventory::{stock, Product};

/// Una unidad (pieza, kilo o servicio) en milésimas.
pub const ONE_UNIT_MILLI: i64 = 1000;
/// Tope por renglón, para que un dedazo no deje 5,000 piezas.
pub const MAX_QTY_MILLI: i64 = 999 * ONE_UNIT_MILLI;
/// Unidad de los productos que se venden por peso.
pub const UNIT_KG: &str = "kg";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaleLine {
    /// Identificador del renglón dentro de esta venta (no es de la base).
    pub line_id: u64,
    pub product_id: i64,
    pub name: String,
    pub unit: String,
    /// Precio al momento de agregarlo; si luego cambia el catálogo, el
    /// ticket no se mueve.
    pub unit_price_cents: i64,
    pub qty_milli: i64,
    pub line_total_cents: i64,
}

/// Lo que la interfaz necesita para dibujar la venta.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaleView {
    pub lines: Vec<SaleLine>,
    pub total_cents: i64,
    /// Artículos en milésimas (para "3 artículos"): piezas sumadas y cada
    /// producto por kilo como uno.
    pub item_count_milli: i64,
    /// Último renglón agregado o modificado, para resaltarlo.
    pub last_line_id: Option<u64>,
    /// Si se puede deshacer el último "Quitar".
    pub can_undo_remove: bool,
    /// La venta se recuperó al abrir el programa (había quedado a medias).
    /// Se apaga con el siguiente cambio.
    pub recovered: bool,
    /// Renglones con más de lo que hay registrado: "Revisar inventario"
    /// (D54). Solo avisa. Lo llena `view_with_stock`; en `view` va vacío.
    pub check_stock_line_ids: Vec<u64>,
}

#[derive(Debug, Default, Clone)]
pub struct CurrentSale {
    lines: Vec<SaleLine>,
    next_line_id: u64,
    last_line_id: Option<u64>,
    /// Último renglón quitado y en qué posición estaba, para "Deshacer".
    last_removed: Option<(usize, SaleLine)>,
    recovered: bool,
}

/// Importe de un renglón: precio × cantidad, redondeado al centavo
/// (la mitad hacia arriba). Con piezas enteras siempre es exacto.
pub fn line_total(unit_price_cents: i64, qty_milli: i64) -> i64 {
    (unit_price_cents * qty_milli + ONE_UNIT_MILLI / 2).div_euclid(ONE_UNIT_MILLI)
}

impl CurrentSale {
    pub fn view(&self) -> SaleView {
        SaleView {
            lines: self.lines.clone(),
            total_cents: self.total_cents(),
            // Un producto por kilo cuenta como un artículo, pese lo que pese.
            item_count_milli: self
                .lines
                .iter()
                .map(|l| if l.unit == UNIT_KG { ONE_UNIT_MILLI } else { l.qty_milli })
                .sum(),
            last_line_id: self.last_line_id,
            can_undo_remove: self.last_removed.is_some(),
            recovered: self.recovered,
            check_stock_line_ids: Vec::new(),
        }
    }

    /// La venta con los avisos de inventario, según la existencia de ahora.
    pub fn view_with_stock(&self, conn: &Connection) -> AppResult<SaleView> {
        let mut view = self.view();
        for line in &self.lines {
            if stock::runs_short(conn, line.product_id, line.qty_milli)? {
                view.check_stock_line_ids.push(line.line_id);
            }
        }
        Ok(view)
    }

    /// Los renglones tal como están (para guardarlos o cobrarlos).
    pub fn lines(&self) -> &[SaleLine] {
        &self.lines
    }

    pub fn total_cents(&self) -> i64 {
        self.lines.iter().map(|l| l.line_total_cents).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Reconstruye una venta recuperada de la base al abrir el programa.
    pub fn restore(lines: Vec<SaleLine>) -> Self {
        let next_line_id = lines.iter().map(|l| l.line_id).max().unwrap_or(0);
        CurrentSale {
            recovered: !lines.is_empty(),
            last_line_id: lines.last().map(|l| l.line_id),
            lines,
            next_line_id,
            last_removed: None,
        }
    }

    /// Agrega una unidad del producto. Si ya está en la venta, le suma uno
    /// a ese renglón en lugar de repetirlo.
    ///
    /// Productos por kilo (1.9): el renglón nuevo empieza en 1 kg y la
    /// interfaz pide el peso enseguida. Si ya estaba, no se suma otro kilo:
    /// solo se marca como el último tocado para corregir su peso.
    pub fn add_product(&mut self, product: &Product) -> AppResult<SaleView> {
        self.last_removed = None;
        self.recovered = false;
        if let Some(line) = self.lines.iter_mut().find(|l| l.product_id == product.id) {
            let line_id = line.line_id;
            if line.unit == UNIT_KG {
                self.last_line_id = Some(line_id);
                return Ok(self.view());
            }
            return self.change_qty(line_id, 1);
        }
        self.next_line_id += 1;
        let line = SaleLine {
            line_id: self.next_line_id,
            product_id: product.id,
            name: product.name.clone(),
            unit: product.unit.clone(),
            unit_price_cents: product.price_cents,
            qty_milli: ONE_UNIT_MILLI,
            line_total_cents: line_total(product.price_cents, ONE_UNIT_MILLI),
        };
        self.last_line_id = Some(line.line_id);
        self.lines.push(line);
        Ok(self.view())
    }

    /// Suma o resta unidades a un renglón (`+` y `−`). Nunca baja de una
    /// unidad: para quitar el producto está el botón "Quitar".
    pub fn change_qty(&mut self, line_id: u64, delta_units: i64) -> AppResult<SaleView> {
        let line = self.line_mut(line_id)?;
        let qty = line
            .qty_milli
            .saturating_add(delta_units.saturating_mul(ONE_UNIT_MILLI))
            .clamp(ONE_UNIT_MILLI, MAX_QTY_MILLI);
        line.qty_milli = qty;
        line.line_total_cents = line_total(line.unit_price_cents, qty);
        self.last_line_id = Some(line_id);
        self.last_removed = None;
        self.recovered = false;
        Ok(self.view())
    }

    /// Pone la cantidad exacta de un renglón: el peso de un producto por kilo
    /// (en gramos, o sea milésimas de kilo) o las piezas tecleadas.
    pub fn set_qty(&mut self, line_id: u64, qty_milli: i64) -> AppResult<SaleView> {
        let line = self.line_mut(line_id)?;
        if qty_milli <= 0 {
            return Err(AppError::User(if line.unit == UNIT_KG {
                "Escribe cuánto pesó, por ejemplo 0.250 para un cuarto de kilo.".into()
            } else {
                "La cantidad debe ser de al menos 1.".into()
            }));
        }
        if qty_milli > MAX_QTY_MILLI {
            return Err(AppError::User("Esa cantidad es demasiado grande. Revisa lo que escribiste.".into()));
        }
        if line.unit != UNIT_KG && qty_milli % ONE_UNIT_MILLI != 0 {
            return Err(AppError::User("Este producto se vende por pieza: escribe piezas enteras.".into()));
        }
        line.qty_milli = qty_milli;
        line.line_total_cents = line_total(line.unit_price_cents, qty_milli);
        self.last_line_id = Some(line_id);
        self.last_removed = None;
        self.recovered = false;
        Ok(self.view())
    }

    /// Quita un renglón. Se puede deshacer hasta la siguiente acción.
    pub fn remove_line(&mut self, line_id: u64) -> AppResult<SaleView> {
        let index = self.index_of(line_id)?;
        let line = self.lines.remove(index);
        self.last_removed = Some((index, line));
        self.recovered = false;
        if self.last_line_id == Some(line_id) {
            self.last_line_id = None;
        }
        Ok(self.view())
    }

    /// Regresa el último renglón quitado a su lugar.
    pub fn undo_remove(&mut self) -> AppResult<SaleView> {
        if let Some((index, line)) = self.last_removed.take() {
            self.last_line_id = Some(line.line_id);
            self.lines.insert(index.min(self.lines.len()), line);
        }
        Ok(self.view())
    }

    /// Deja la venta vacía ("Cancelar venta" y después de cobrar).
    pub fn clear(&mut self) {
        *self = CurrentSale {
            next_line_id: self.next_line_id,
            ..Default::default()
        };
    }

    fn index_of(&self, line_id: u64) -> AppResult<usize> {
        self.lines
            .iter()
            .position(|l| l.line_id == line_id)
            .ok_or_else(|| AppError::User("Ese producto ya no está en la venta.".into()))
    }

    fn line_mut(&mut self, line_id: u64) -> AppResult<&mut SaleLine> {
        let index = self.index_of(line_id)?;
        Ok(&mut self.lines[index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(id: i64, price_cents: i64) -> Product {
        Product {
            id,
            barcode: Some(format!("200{id}")),
            name: format!("Producto {id}"),
            price_cents,
            unit: "piece".into(),
            stock_milli: 0,
            track_stock: true,
        }
    }

    #[test]
    fn empty_sale_totals_zero() {
        let sale = CurrentSale::default();
        let v = sale.view();
        assert!(v.lines.is_empty());
        assert_eq!(v.total_cents, 0);
        assert_eq!(v.item_count_milli, 0);
    }

    #[test]
    fn adding_the_same_product_twice_adds_to_its_line() {
        let mut sale = CurrentSale::default();
        sale.add_product(&product(1, 2200)).unwrap();
        sale.add_product(&product(2, 1550)).unwrap();
        let v = sale.add_product(&product(1, 2200)).unwrap();

        assert_eq!(v.lines.len(), 2);
        assert_eq!(v.lines[0].qty_milli, 2000);
        assert_eq!(v.lines[0].line_total_cents, 4400);
        assert_eq!(v.total_cents, 4400 + 1550);
        assert_eq!(v.item_count_milli, 3000);
        assert_eq!(v.last_line_id, Some(v.lines[0].line_id));
    }

    #[test]
    fn plus_and_minus_never_go_below_one() {
        let mut sale = CurrentSale::default();
        let id = sale.add_product(&product(1, 300)).unwrap().lines[0].line_id;
        assert_eq!(sale.change_qty(id, 1).unwrap().total_cents, 600);
        assert_eq!(sale.change_qty(id, -1).unwrap().total_cents, 300);
        let v = sale.change_qty(id, -1).unwrap();
        assert_eq!(v.lines[0].qty_milli, 1000);
        assert_eq!(v.total_cents, 300);
    }

    #[test]
    fn quantity_has_a_ceiling() {
        let mut sale = CurrentSale::default();
        let id = sale.add_product(&product(1, 100)).unwrap().lines[0].line_id;
        let v = sale.change_qty(id, 5000).unwrap();
        assert_eq!(v.lines[0].qty_milli, MAX_QTY_MILLI);
        assert_eq!(v.total_cents, 999 * 100);
        // Ni con números absurdos se desborda.
        assert_eq!(
            sale.change_qty(id, i64::MAX).unwrap().lines[0].qty_milli,
            MAX_QTY_MILLI
        );
        assert_eq!(
            sale.change_qty(id, i64::MIN).unwrap().lines[0].qty_milli,
            ONE_UNIT_MILLI
        );
    }

    #[test]
    fn remove_and_undo_put_the_line_back_in_place() {
        let mut sale = CurrentSale::default();
        sale.add_product(&product(1, 100)).unwrap();
        sale.add_product(&product(2, 200)).unwrap();
        sale.add_product(&product(3, 300)).unwrap();
        let middle = sale.view().lines[1].line_id;

        let v = sale.remove_line(middle).unwrap();
        assert_eq!(v.total_cents, 400);
        assert!(v.can_undo_remove);

        let v = sale.undo_remove().unwrap();
        assert_eq!(v.total_cents, 600);
        assert_eq!(v.lines[1].line_id, middle);
        assert!(!v.can_undo_remove);
    }

    #[test]
    fn undo_is_only_for_the_last_action() {
        let mut sale = CurrentSale::default();
        let id = sale.add_product(&product(1, 100)).unwrap().lines[0].line_id;
        sale.remove_line(id).unwrap();
        sale.add_product(&product(2, 200)).unwrap();
        let v = sale.undo_remove().unwrap();
        assert_eq!(v.lines.len(), 1);
        assert_eq!(v.total_cents, 200);
    }

    #[test]
    fn marks_lines_that_sell_more_than_there_is() {
        use crate::modules::inventory::{demo, find_by_barcode};
        let mut conn = crate::db::open_in_memory();
        demo::load(&mut conn).unwrap();
        let p = |i: usize| find_by_barcode(&conn, demo::DEMO_PRODUCTS[i].barcode).unwrap().unwrap();
        let (a, b) = (p(0), p(1));
        conn.execute("UPDATE products SET stock_milli = 1000 WHERE id = ?1", [a.id]).unwrap();
        conn.execute("UPDATE products SET stock_milli = 0 WHERE id IN (?1, ?2)", [b.id, b.id]).unwrap();
        // Solo al primero le han puesto existencia alguna vez.
        conn.execute("INSERT INTO stock_movements (product_id, qty_milli, reason) VALUES (?1, 1000, 'purchase')", [a.id])
            .unwrap();
        conn.execute("DROP TRIGGER no_delete_stock_movements", []).unwrap();
        conn.execute("DELETE FROM stock_movements WHERE product_id = ?1", [b.id]).unwrap();

        let mut sale = CurrentSale::default();
        let id = sale.add_product(&a).unwrap().lines[0].line_id;
        sale.add_product(&b).unwrap();
        assert!(sale.view_with_stock(&conn).unwrap().check_stock_line_ids.is_empty());
        sale.change_qty(id, 1).unwrap();
        assert_eq!(sale.view_with_stock(&conn).unwrap().check_stock_line_ids, vec![id]);
        sale.change_qty(id, -1).unwrap();
        assert!(sale.view_with_stock(&conn).unwrap().check_stock_line_ids.is_empty());
    }

    #[test]
    fn unknown_line_gives_a_friendly_error() {
        let mut sale = CurrentSale::default();
        assert!(sale.change_qty(99, 1).is_err());
        assert!(sale.remove_line(99).is_err());
    }

    fn by_kilo(id: i64, price_cents: i64) -> Product {
        Product { unit: UNIT_KG.into(), ..product(id, price_cents) }
    }

    #[test]
    fn weight_sets_the_exact_kilos() {
        let mut sale = CurrentSale::default();
        let id = sale.add_product(&by_kilo(1, 4590)).unwrap().lines[0].line_id;
        // 0.750 kg a $45.90 = $34.425 → $34.43
        let v = sale.set_qty(id, 750).unwrap();
        assert_eq!(v.lines[0].qty_milli, 750);
        assert_eq!(v.lines[0].line_total_cents, 3443);
        assert_eq!(v.total_cents, 3443);
        assert_eq!(v.last_line_id, Some(id));
        // Cuenta como un artículo, no como 0.75.
        assert_eq!(v.item_count_milli, ONE_UNIT_MILLI);
    }

    #[test]
    fn scanning_a_kilo_product_again_does_not_add_another_kilo() {
        let mut sale = CurrentSale::default();
        let id = sale.add_product(&by_kilo(1, 1000)).unwrap().lines[0].line_id;
        sale.set_qty(id, 500).unwrap();
        sale.add_product(&product(2, 300)).unwrap();
        let v = sale.add_product(&by_kilo(1, 1000)).unwrap();
        assert_eq!(v.lines.len(), 2);
        assert_eq!(v.lines[0].qty_milli, 500);
        assert_eq!(v.last_line_id, Some(id));
    }

    #[test]
    fn exact_quantity_is_checked() {
        let mut sale = CurrentSale::default();
        let kg = sale.add_product(&by_kilo(1, 1000)).unwrap().lines[0].line_id;
        let pc = sale.add_product(&product(2, 300)).unwrap().lines[1].line_id;
        assert!(sale.set_qty(kg, 0).is_err());
        assert!(sale.set_qty(kg, -5).is_err());
        assert!(sale.set_qty(kg, MAX_QTY_MILLI + 1).is_err());
        // Las piezas no llevan fracciones.
        assert!(sale.set_qty(pc, 1500).is_err());
        assert_eq!(sale.set_qty(pc, 3000).unwrap().lines[1].line_total_cents, 900);
        // Un error no cambia nada.
        assert_eq!(sale.view().lines[0].qty_milli, 1000);
    }

    #[test]
    fn line_total_rounds_to_the_cent() {
        assert_eq!(line_total(1550, 1000), 1550);
        assert_eq!(line_total(1550, 3000), 4650);
        // Para cuando haya productos por kilo: 0.333 kg a $100.00 = $33.30
        assert_eq!(line_total(10000, 333), 3330);
        // 0.005 kg a $1.00 = 0.5 centavos → 1 centavo
        assert_eq!(line_total(100, 5), 1);
    }

    #[test]
    fn restore_keeps_lines_and_continues_ids() {
        let mut sale = CurrentSale::default();
        sale.add_product(&product(1, 100)).unwrap();
        sale.add_product(&product(2, 250)).unwrap();
        let lines = sale.lines().to_vec();

        let mut restored = CurrentSale::restore(lines.clone());
        let v = restored.view();
        assert!(v.recovered);
        assert_eq!(v.lines, lines);
        assert_eq!(v.total_cents, 350);

        // El siguiente cambio apaga el aviso y no repite ids.
        let v = restored.add_product(&product(3, 1)).unwrap();
        assert!(!v.recovered);
        assert!(v.lines[2].line_id > lines[1].line_id);

        assert!(!CurrentSale::restore(Vec::new()).view().recovered);
    }

    #[test]
    fn clear_empties_the_sale_but_keeps_new_line_ids_unique() {
        let mut sale = CurrentSale::default();
        let first = sale.add_product(&product(1, 100)).unwrap().lines[0].line_id;
        sale.clear();
        assert!(sale.view().lines.is_empty());
        let second = sale.add_product(&product(1, 100)).unwrap().lines[0].line_id;
        assert_ne!(first, second);
    }
}
