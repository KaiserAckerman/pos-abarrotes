// Estado compartido de las actualizaciones (etapa 1.8, D31): lo llena la
// revisión discreta al abrir (App.svelte) o el botón "Buscar
// actualizaciones" de Configuración, y lo leen la pestaña y el panel.
import { updateCheck, type UpdateCheck } from "./api";

export const updates = $state<{ last: UpdateCheck | null }>({ last: null });

/** Busca actualizaciones y guarda el resultado. Lanza el error amable de Rust si falla. */
export async function checkForUpdates(): Promise<UpdateCheck> {
  const result = await updateCheck();
  updates.last = result;
  return result;
}

/**
 * Revisión discreta al abrir: espera un poco para no estorbar el arranque y,
 * si no hay internet o falla, no dice nada (solo queda en el registro).
 */
export function checkQuietlyAfterStart(delayMs = 20_000): void {
  setTimeout(() => {
    checkForUpdates().catch(() => {});
  }, delayMs);
}
