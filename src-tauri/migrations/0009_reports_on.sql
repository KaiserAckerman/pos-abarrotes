-- 0009 · Reportes (fase 4, D43).
--
-- La pestaña Reportes ya no es opcional: siempre está, como Impresiones y
-- WhatsApp (D36). Solo lee ventas que ya existen; no cambia nada.
UPDATE settings SET value = 'true' WHERE key = 'feature.reports';
