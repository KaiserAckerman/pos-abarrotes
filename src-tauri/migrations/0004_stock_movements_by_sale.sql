-- 0004 · Inventario (etapa 1.4).
--
-- Al cancelar una venta ya cobrada se buscan sus movimientos de inventario
-- para regresarlos exactamente como salieron.
CREATE INDEX idx_stock_movements_sale ON stock_movements(ref_sale_id);
