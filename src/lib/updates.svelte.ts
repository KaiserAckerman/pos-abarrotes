// Estado compartido de las actualizaciones (etapa 1.8, D31 y D32).
//
// - Al abrir el programa: si hay versión nueva y no hay venta en curso, se
//   instala sola (respaldo, descarga e instalador; el programa se vuelve a
//   abrir actualizado). Si hay una venta recuperada o no hay internet, no
//   pasa nada: queda el aviso en Configuración.
// - Con el programa ya abierto: se revisa cada 6 horas y, si hay versión
//   nueva, solo aparece el aviso en Configuración ("Versión nueva").
import { startupUpdateInstall, updateCheck, updateInstall, type UpdateCheck, type UpdateProgress } from "./api";

/** Cuánto esperar después de abrir antes de buscar (que la ventana cargue). */
const STARTUP_DELAY_MS = 3_000;
/** Cada cuánto revisar mientras el programa sigue abierto. */
const PERIODIC_MS = 6 * 60 * 60 * 1000;

interface Installing {
  version: string;
  /** true si empezó sola al abrir el programa. */
  automatic: boolean;
  progress: UpdateProgress | null;
}

export const updates = $state<{
  last: UpdateCheck | null;
  /** Instalación en curso (muestra la pantalla de avance). */
  installing: Installing | null;
  /** Por qué no se pudo instalar la última vez (se muestra en Configuración). */
  installError: string | null;
}>({ last: null, installing: null, installError: null });

/** Busca actualizaciones y guarda el resultado. Lanza el error amable de Rust si falla. */
export async function checkForUpdates(): Promise<UpdateCheck> {
  const result = await updateCheck();
  updates.last = result;
  return result;
}

/**
 * Instala la versión encontrada. Mientras tanto se muestra la pantalla de
 * avance (UpdateOverlay). `dataTooNew`: el programa no abrió porque sus
 * datos son de una versión más nueva (se instala sin respaldo). En Windows el programa se cierra y se vuelve a
 * abrir, así que si esta función regresa es porque algo falló.
 */
export async function installUpdate(automatic: boolean, dataTooNew = false): Promise<void> {
  const version = updates.last?.available?.version;
  if (!version || updates.installing) return;
  updates.installError = null;
  updates.installing = { version, automatic, progress: null };
  try {
    await (dataTooNew ? startupUpdateInstall : updateInstall)((p) => {
      if (updates.installing) updates.installing.progress = p;
    });
  } catch (e) {
    updates.installError = String(e);
  } finally {
    updates.installing = null;
  }
}

/** true si Rust dijo que no se puede por la venta en curso. */
function isSaleInProgress(message: string | null): boolean {
  return !!message && message.includes("venta en curso");
}

/**
 * Al abrir el programa: busca y, si hay versión nueva, la instala sola. Sin
 * internet no dice nada. Con una venta recuperada no instala (queda el aviso).
 * Después sigue revisando cada 6 horas, solo para avisar.
 */
export function startAutomaticUpdates(): void {
  setTimeout(async () => {
    try {
      const result = await checkForUpdates();
      if (result.available) {
        await installUpdate(true);
        // La venta en curso no es un error: solo se deja el aviso.
        if (isSaleInProgress(updates.installError)) updates.installError = null;
      }
    } catch {
      // Sin internet o sin llave: se queda como está, sin avisar.
    }
  }, STARTUP_DELAY_MS);

  setInterval(() => {
    if (!updates.installing) checkForUpdates().catch(() => {});
  }, PERIODIC_MS);
}
