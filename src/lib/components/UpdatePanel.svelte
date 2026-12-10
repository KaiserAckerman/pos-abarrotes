<script lang="ts">
  // Sección "Actualizaciones" de Configuración (etapa 1.8, D31): buscar una
  // versión nueva e instalarla con confirmación. Rust no deja instalar con
  // una venta en curso y hace un respaldo antes.
  import Icon from "./Icon.svelte";
  import { updateInstall, type UpdateProgress } from "../api";
  import { checkForUpdates, updates } from "../updates.svelte";

  let { currentVersion }: { currentVersion: string } = $props();

  let checking = $state(false);
  let error = $state<string | null>(null);
  /** true después de una búsqueda hecha con el botón (para decir "ya tienes la más nueva"). */
  let checkedByHand = $state(false);

  // Instalar: diálogo de confirmación y luego avance.
  let confirming = $state(false);
  let installing = $state(false);
  let progress = $state<UpdateProgress | null>(null);
  let installError = $state<string | null>(null);

  let available = $derived(updates.last?.available ?? null);

  async function check() {
    checking = true;
    error = null;
    try {
      await checkForUpdates();
      checkedByHand = true;
    } catch (e) {
      error = String(e);
    } finally {
      checking = false;
    }
  }

  function askInstall() {
    confirming = true;
    installError = null;
    progress = null;
  }

  async function install() {
    installing = true;
    installError = null;
    try {
      await updateInstall((p) => (progress = p));
    } catch (e) {
      installError = String(e);
      progress = null;
    } finally {
      installing = false;
    }
  }

  function percent(p: UpdateProgress): number | null {
    if (p.stage !== "download" || !p.total) return null;
    return Math.min(100, Math.round((p.downloaded / p.total) * 100));
  }

  /** "9 de diciembre de 2026" en la hora de la PC. */
  function formatDate(iso: string): string {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? "" : d.toLocaleDateString("es-MX", { day: "numeric", month: "long", year: "numeric" });
  }
</script>

<h2>Actualizaciones</h2>
<p class="hint">
  Cuando hay una versión nueva del programa, aquí se puede instalar. Antes se guarda un respaldo, y no se puede
  actualizar a media venta. Hace falta internet.
</p>

{#if available}
  <div class="panel">
    <p class="new">
      <Icon name="download-simple" />
      <span>Hay una versión nueva: <strong>{available.version}</strong> (tienes la {currentVersion}).</span>
    </p>
    {#if available.date && formatDate(available.date)}
      <p class="hint">Publicada el {formatDate(available.date)}.</p>
    {/if}
    {#if available.notes}
      <span class="label">Qué cambia</span>
      <div class="notes">{available.notes}</div>
    {/if}
    <div class="actions">
      <button class="btn btn-primary" onclick={askInstall}>
        <Icon name="download-simple" />
        Instalar la versión {available.version}
      </button>
    </div>
  </div>
{:else if checkedByHand && updates.last}
  <div class="ok" role="status">
    <Icon name="check-circle" />
    <span>Ya tienes la versión más nueva ({updates.last.currentVersion}).</span>
  </div>
{/if}

{#if error}
  <div class="infobar" role="alert">
    <Icon name="warning" />
    <span>{error}</span>
  </div>
{/if}

{#if !available}
  <div class="actions">
    <button class="btn" disabled={checking} onclick={check}>
      <Icon name="arrows-clockwise" />
      {checking ? "Buscando…" : "Buscar actualizaciones"}
    </button>
  </div>
{/if}

{#if confirming && available}
  <div class="overlay">
    <div class="dialog confirm" role="alertdialog" aria-modal="true" aria-labelledby="update-title">
      {#if !installing && !progress}
        <h2 id="update-title" class="plain"><Icon name="download-simple" />Instalar la versión {available.version}</h2>
        <p>Esto es lo que va a pasar:</p>
        <ol>
          <li>Se guarda un respaldo de toda la información.</li>
          <li>Se descarga la versión nueva. Puede tardar unos minutos.</li>
          <li>El programa se cierra solo y se vuelve a abrir ya actualizado.</li>
        </ol>
        <p>Los productos, ventas y cortes no se pierden.</p>
        {#if installError}
          <div class="infobar" role="alert">
            <Icon name="warning" />
            <span>{installError}</span>
          </div>
        {/if}
        <div class="dialog-actions">
          <button class="btn" onclick={() => (confirming = false)}><Icon name="arrow-left" />No, después</button>
          <button class="btn btn-primary" onclick={install}>
            <Icon name="download-simple" />
            {installError ? "Intentar otra vez" : "Sí, instalar ahora"}
          </button>
        </div>
      {:else}
        <h2 id="update-title" class="plain"><Icon name="arrows-clockwise" />Actualizando el programa</h2>
        {#if !progress || progress.stage === "backup"}
          <p>Guardando un respaldo…</p>
        {:else if progress.stage === "download"}
          {@const pct = percent(progress)}
          <p>Descargando la versión nueva{pct !== null ? `: ${pct} %` : "…"}</p>
          <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct ?? undefined}>
            <div class="fill" style:width="{pct ?? 5}%"></div>
          </div>
        {:else}
          <p>Listo. El programa se va a cerrar y se volverá a abrir solo en unos segundos. No apagues la computadora.</p>
        {/if}
        <p class="hint">No cierres el programa mientras tanto.</p>
      {/if}
    </div>
  </div>
{/if}

<style>
  h2 {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-title);
  }
  .hint {
    margin: 0 0 var(--space-2);
    font-size: var(--text-label);
    color: var(--color-muted-foreground);
  }
  .ok,
  .new {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: var(--space-2) 0;
  }
  .ok {
    color: var(--color-primary-ink);
  }
  .new :global(.icon) {
    color: var(--color-accent);
  }
  .infobar {
    margin: var(--space-2) 0;
  }
  .panel {
    margin-top: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
  }
  .panel p {
    margin: 0 0 var(--space-2);
  }
  .notes {
    margin-top: var(--space-1);
    white-space: pre-line;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-gap);
    margin-top: var(--space-3);
  }
  .actions .btn :global(.icon) {
    color: var(--color-accent);
  }
  .actions .btn-primary :global(.icon) {
    color: inherit;
  }
  .dialog .plain :global(.icon) {
    color: var(--color-accent);
  }
  .confirm p,
  .confirm ol {
    margin: var(--space-3) 0;
  }
  .confirm li + li {
    margin-top: var(--space-2);
  }
  .confirm .dialog-actions {
    margin-top: var(--space-4);
  }
  .bar {
    height: 16px;
    border-radius: var(--radius-control);
    background: var(--color-muted);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--color-primary);
    transition: width 0.2s;
  }
</style>
