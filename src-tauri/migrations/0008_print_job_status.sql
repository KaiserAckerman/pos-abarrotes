-- Bandeja "Por imprimir" (fase 2.5, D41): cuándo se marcó cada archivo como
-- impreso o quitado. Con eso se borran de la carpeta los que ya pasaron.
ALTER TABLE print_jobs ADD COLUMN status_at TEXT;
