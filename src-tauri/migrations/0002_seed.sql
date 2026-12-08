-- 0002 · Datos iniciales genéricos (sin datos reales de ninguna tienda).

INSERT INTO categories (name, color, sort_order) VALUES
    ('Abarrotes',   '#C46A00', 1),
    ('Bebidas',     '#1D6FD1', 2),
    ('Dulces',      '#B0306A', 3),
    ('Papelería',   '#6B4BC4', 4),
    ('Impresiones', '#0E7C66', 5);

-- Servicios precargados. El precio queda en 0 hasta que el dueño defina sus
-- precios desde la pantalla de Productos (pendiente en docs/07).
INSERT INTO products (name, category_id, price_cents, unit, track_stock, quick_button)
SELECT p.name, c.id, 0, 'service', 0, 1
FROM (SELECT 'Impresión B/N' AS name, 1 AS ord
      UNION ALL SELECT 'Impresión color', 2
      UNION ALL SELECT 'Copia', 3
      UNION ALL SELECT 'Escaneo', 4) AS p
JOIN categories c ON c.name = 'Impresiones'
ORDER BY p.ord;

-- Configuración y módulos opcionales (feature flags). Todo apagado al inicio.
INSERT INTO settings (key, value) VALUES
    ('store.name', ''),
    ('feature.printing', 'false'),
    ('feature.whatsapp', 'false'),
    ('feature.mercadopago', 'false'),
    ('feature.reports', 'false'),
    ('sound.volume', '70');
