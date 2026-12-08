-- 0001 · Esquema inicial (ver docs/03-modelo-de-datos.md)
-- Reglas: dinero en centavos (INTEGER), cantidades en milésimas (qty_milli),
-- fechas en texto ISO 8601 UTC, y nada se borra físicamente en ventas,
-- pagos ni movimientos de inventario.

CREATE TABLE categories (
    id          INTEGER PRIMARY KEY,
    name        TEXT    NOT NULL UNIQUE,
    color       TEXT    NOT NULL,
    sort_order  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE products (
    id               INTEGER PRIMARY KEY,
    barcode          TEXT    UNIQUE,
    name             TEXT    NOT NULL,
    category_id      INTEGER REFERENCES categories(id),
    price_cents      INTEGER NOT NULL CHECK (price_cents >= 0),
    cost_cents       INTEGER CHECK (cost_cents >= 0),
    unit             TEXT    NOT NULL DEFAULT 'piece' CHECK (unit IN ('piece', 'kg', 'service')),
    stock_milli      INTEGER NOT NULL DEFAULT 0,
    min_stock_milli  INTEGER,
    track_stock      INTEGER NOT NULL DEFAULT 1 CHECK (track_stock IN (0, 1)),
    quick_button     INTEGER NOT NULL DEFAULT 0 CHECK (quick_button IN (0, 1)),
    active           INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE cash_sessions (
    id                   INTEGER PRIMARY KEY,
    opened_at            TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    closed_at            TEXT,
    opening_cash_cents   INTEGER NOT NULL DEFAULT 0 CHECK (opening_cash_cents >= 0),
    counted_cash_cents   INTEGER,
    expected_cash_cents  INTEGER,
    note                 TEXT
);

CREATE TABLE sales (
    id               INTEGER PRIMARY KEY,
    folio            TEXT    NOT NULL,
    cash_session_id  INTEGER NOT NULL REFERENCES cash_sessions(id),
    status           TEXT    NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'completed', 'cancelled')),
    subtotal_cents   INTEGER NOT NULL DEFAULT 0,
    total_cents      INTEGER NOT NULL DEFAULT 0,
    created_at       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    completed_at     TEXT,
    cancelled_at     TEXT,
    cancel_reason    TEXT,
    customer_id      INTEGER -- reservado para fiado
);

CREATE TABLE print_jobs (
    id             INTEGER PRIMARY KEY,
    source         TEXT    NOT NULL CHECK (source IN ('whatsapp', 'scan', 'manual')),
    file_path      TEXT    NOT NULL,
    original_name  TEXT    NOT NULL,
    mime_type      TEXT    NOT NULL,
    pages          INTEGER,
    status         TEXT    NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'printed', 'charged', 'dismissed')),
    copies         INTEGER NOT NULL DEFAULT 1 CHECK (copies >= 1),
    color          INTEGER NOT NULL DEFAULT 0 CHECK (color IN (0, 1)),
    received_at    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    printed_at     TEXT
);

CREATE TABLE sale_items (
    id                INTEGER PRIMARY KEY,
    sale_id           INTEGER NOT NULL REFERENCES sales(id),
    product_id        INTEGER REFERENCES products(id), -- NULL para "artículo varios"
    name_snapshot     TEXT    NOT NULL,
    unit_price_cents  INTEGER NOT NULL CHECK (unit_price_cents >= 0),
    qty_milli         INTEGER NOT NULL CHECK (qty_milli > 0),
    line_total_cents  INTEGER NOT NULL,
    print_job_id      INTEGER REFERENCES print_jobs(id)
);

CREATE TABLE mp_orders (
    id                  INTEGER PRIMARY KEY,
    sale_id             INTEGER NOT NULL REFERENCES sales(id),
    external_reference  TEXT    NOT NULL UNIQUE,
    mp_order_id         TEXT,
    terminal_id         TEXT    NOT NULL,
    amount_cents        INTEGER NOT NULL CHECK (amount_cents > 0),
    status              TEXT    NOT NULL,
    raw_response        TEXT,
    created_at          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE payments (
    id                   INTEGER PRIMARY KEY,
    sale_id              INTEGER NOT NULL REFERENCES sales(id),
    method               TEXT    NOT NULL CHECK (method IN ('cash', 'card_mp', 'card_manual', 'credit')),
    amount_cents         INTEGER NOT NULL CHECK (amount_cents > 0),
    cash_received_cents  INTEGER,
    change_cents         INTEGER,
    mp_order_id          INTEGER REFERENCES mp_orders(id),
    created_at           TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE stock_movements (
    id           INTEGER PRIMARY KEY,
    product_id   INTEGER NOT NULL REFERENCES products(id),
    qty_milli    INTEGER NOT NULL,
    reason       TEXT    NOT NULL CHECK (reason IN ('sale', 'sale_cancel', 'purchase', 'adjustment', 'initial')),
    ref_sale_id  INTEGER REFERENCES sales(id),
    note         TEXT,
    created_at   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE settings (
    key    TEXT PRIMARY KEY,
    value  TEXT NOT NULL
);

-- Índices
CREATE INDEX idx_sales_created_at ON sales(created_at);
CREATE INDEX idx_sales_status ON sales(status);
CREATE INDEX idx_sale_items_sale ON sale_items(sale_id);
CREATE INDEX idx_sale_items_product ON sale_items(product_id);
CREATE INDEX idx_stock_movements_product ON stock_movements(product_id, created_at);
CREATE INDEX idx_print_jobs_status ON print_jobs(status, received_at);
CREATE INDEX idx_payments_sale ON payments(sale_id);

-- Las ventas, pagos y movimientos de inventario no se borran (se cancelan o se ajustan).
CREATE TRIGGER no_delete_sales BEFORE DELETE ON sales
BEGIN SELECT RAISE(ABORT, 'Las ventas no se borran: se cancelan'); END;
CREATE TRIGGER no_delete_sale_items BEFORE DELETE ON sale_items
BEGIN SELECT RAISE(ABORT, 'Las partidas de venta no se borran'); END;
CREATE TRIGGER no_delete_payments BEFORE DELETE ON payments
BEGIN SELECT RAISE(ABORT, 'Los pagos no se borran'); END;
CREATE TRIGGER no_delete_stock_movements BEFORE DELETE ON stock_movements
BEGIN SELECT RAISE(ABORT, 'Los movimientos de inventario no se borran: se ajustan'); END;
CREATE TRIGGER no_delete_mp_orders BEFORE DELETE ON mp_orders
BEGIN SELECT RAISE(ABORT, 'Las órdenes de Mercado Pago no se borran'); END;
