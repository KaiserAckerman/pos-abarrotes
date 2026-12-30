-- 0011 · Etiquetas de productos (D56).
--
-- Un producto tiene una sola categoría, pero puede llevar varias etiquetas
-- ("Refrescos" y "Coca-Cola") para ver en Reportes cuánto se vende de cada
-- grupo. Las etiquetas no guardan ventas: quitar una no cambia ninguna.
CREATE TABLE tags (
    id          INTEGER PRIMARY KEY,
    name        TEXT    NOT NULL,
    -- El nombre sin mayúsculas, acentos, espacios ni signos: "Coca-Cola",
    -- "coca cola" y "CocaCola" son la misma etiqueta.
    match_key   TEXT    NOT NULL UNIQUE,
    created_at  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE product_tags (
    product_id  INTEGER NOT NULL REFERENCES products(id) ON DELETE CASCADE,
    tag_id      INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (product_id, tag_id)
) WITHOUT ROWID;

CREATE INDEX idx_product_tags_tag ON product_tags(tag_id);
