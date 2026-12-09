-- 0003 · Venta en curso guardada en la base (D24, reemplaza en parte a D22).
--
-- El ticket que se va armando se copia aquí en cada cambio para que, si se
-- va la luz o se cierra el programa, al volver a abrir aparezca como estaba.
-- Es una tabla de trabajo, no un registro: sus renglones se reemplazan en
-- cada cambio y se vacían al terminar o cancelar la venta. Las ventas
-- terminadas van en `sales` / `sale_items`, que nunca se borran.

CREATE TABLE draft_sale_lines (
    line_id           INTEGER PRIMARY KEY, -- id del renglón dentro de la venta en curso
    position          INTEGER NOT NULL,    -- orden en el ticket
    product_id        INTEGER NOT NULL REFERENCES products(id),
    name              TEXT    NOT NULL,
    unit              TEXT    NOT NULL,
    unit_price_cents  INTEGER NOT NULL CHECK (unit_price_cents >= 0),
    qty_milli         INTEGER NOT NULL CHECK (qty_milli > 0)
);

-- Una caja abierta a la vez (D25): el corte del día la cierra.
CREATE UNIQUE INDEX idx_cash_sessions_one_open ON cash_sessions((closed_at IS NULL)) WHERE closed_at IS NULL;
CREATE INDEX idx_sales_cash_session ON sales(cash_session_id);
CREATE UNIQUE INDEX idx_sales_folio ON sales(folio);
