-- 0005 · Corte de caja (etapa 1.5, D28).
--
-- Entradas y salidas de efectivo de la caja durante el día (por ejemplo,
-- pagarle a un proveedor con dinero de la caja o meter cambio). Son
-- opcionales: si no se usan, el efectivo esperado es fondo + efectivo de
-- las ventas. No se borran: un error se cancela (cancelled_at) y deja de
-- contar, y solo mientras la caja siga abierta.
CREATE TABLE cash_movements (
    id               INTEGER PRIMARY KEY,
    cash_session_id  INTEGER NOT NULL REFERENCES cash_sessions(id),
    kind             TEXT    NOT NULL CHECK (kind IN ('in', 'out')),
    amount_cents     INTEGER NOT NULL CHECK (amount_cents > 0),
    note             TEXT,
    created_at       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    cancelled_at     TEXT
);
CREATE INDEX idx_cash_movements_session ON cash_movements(cash_session_id);

CREATE TRIGGER no_delete_cash_movements BEFORE DELETE ON cash_movements
BEGIN SELECT RAISE(ABORT, 'Las entradas y salidas de efectivo no se borran: se cancelan'); END;

-- Un corte ya hecho no se puede cambiar.
CREATE TRIGGER no_update_closed_cash_sessions BEFORE UPDATE ON cash_sessions
WHEN OLD.closed_at IS NOT NULL
BEGIN SELECT RAISE(ABORT, 'Un corte de caja ya hecho no se cambia'); END;
CREATE TRIGGER no_delete_cash_sessions BEFORE DELETE ON cash_sessions
BEGIN SELECT RAISE(ABORT, 'Las cajas no se borran'); END;

-- Fondo con el que empieza cada caja nueva. En 0 hasta que el dueño diga
-- si deja fondo (pregunta abierta en docs/07).
INSERT INTO settings (key, value) VALUES ('cash.default_float_cents', '0');
