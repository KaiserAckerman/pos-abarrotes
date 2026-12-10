-- 0006 · Impresiones y WhatsApp Web siempre encendidos (D36).
--
-- El dueño del proyecto pidió que las pestañas Impresiones y WhatsApp estén
-- siempre, sin botones para encenderlas o apagarlas. Los ajustes se quedan
-- en `true` para que la base diga lo mismo que el programa.

UPDATE settings SET value = 'true' WHERE key IN ('feature.printing', 'feature.whatsapp');
