-- 0007 · De qué chat llegó cada archivo de Impresiones (D38).
--
-- Al descargar algo en la pestaña WhatsApp se guarda un renglón en
-- `print_jobs` con el nombre del chat que estaba abierto (como está
-- guardado en el celular, o el número si no está guardado) y el número si
-- WhatsApp lo deja ver. Los dos pueden quedar vacíos: depende de la página
-- de WhatsApp.

ALTER TABLE print_jobs ADD COLUMN sender_name TEXT;
ALTER TABLE print_jobs ADD COLUMN sender_phone TEXT;

CREATE INDEX idx_print_jobs_file ON print_jobs(file_path);
