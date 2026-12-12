-- 0010 · Cobro con tarjeta en la terminal Point de Mercado Pago (fase 3, D50).
--
-- La venta en curso vive en memoria (D22) y solo se guarda en `sales` al
-- cobrarse, pero la orden de Mercado Pago se crea ANTES, cuando se manda el
-- cobro a la terminal. Por eso `mp_orders.sale_id` pasa a poder estar vacío:
-- se llena cuando el pago se aprueba y se cierra la venta.
--
-- SQLite no deja quitar un NOT NULL, así que se rehace la tabla. La tabla
-- estaba vacía (nada la usaba), pero se copian sus renglones por si acaso.
-- DROP TABLE no dispara el trigger de "no se borran".

CREATE TABLE mp_orders_new (
    id                  INTEGER PRIMARY KEY,
    -- Venta que se cerró con este cobro; vacío mientras se espera o si no se pagó.
    sale_id             INTEGER REFERENCES sales(id),
    -- Lo que mandamos a Mercado Pago (también es la llave de idempotencia).
    external_reference  TEXT    NOT NULL UNIQUE,
    -- ID de la orden en Mercado Pago (ORD...); vacío si no se llegó a crear.
    mp_order_id         TEXT,
    terminal_id         TEXT    NOT NULL,
    amount_cents        INTEGER NOT NULL CHECK (amount_cents > 0),
    -- Estado según Mercado Pago (created, at_terminal, processed, canceled,
    -- expired, failed, refunded…) o del programa: 'sending' (aún no se sabe
    -- si se creó) y 'abandoned' (se dejó sin respuesta, ver D50).
    status              TEXT    NOT NULL,
    status_detail       TEXT,
    -- Ya terminó (aprobada, cancelada, vencida, rechazada o abandonada).
    finished            INTEGER NOT NULL DEFAULT 0 CHECK (finished IN (0, 1)),
    -- Se pidió cancelar desde el programa.
    cancel_requested    INTEGER NOT NULL DEFAULT 0 CHECK (cancel_requested IN (0, 1)),
    -- Datos del pago aprobado, para "Ventas de hoy" y para buscarlo en Mercado Pago.
    payment_id          TEXT,
    card_brand          TEXT,
    card_type           TEXT,
    card_last_digits    TEXT,
    raw_response        TEXT,
    created_at          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_at          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

INSERT INTO mp_orders_new (id, sale_id, external_reference, mp_order_id, terminal_id, amount_cents, status,
                           raw_response, created_at, updated_at, finished)
SELECT id, sale_id, external_reference, mp_order_id, terminal_id, amount_cents, status,
       raw_response, created_at, updated_at, 1
FROM mp_orders;

DROP TRIGGER no_delete_mp_orders;
DROP TABLE mp_orders;
ALTER TABLE mp_orders_new RENAME TO mp_orders;

CREATE TRIGGER no_delete_mp_orders BEFORE DELETE ON mp_orders
BEGIN SELECT RAISE(ABORT, 'Las órdenes de Mercado Pago no se borran'); END;

-- Solo un cobro con tarjeta a la vez.
CREATE UNIQUE INDEX one_pending_mp_order ON mp_orders(finished) WHERE finished = 0;
CREATE INDEX idx_mp_orders_sale ON mp_orders(sale_id);
