<script lang="ts">
  // Sección "Actualizaciones" de Configuración (etapa 1.8, D31 y D32). Al
  // abrir el programa la versión nueva se instala sola; si el programa ya
  // estaba abierto, aquí aparece el aviso y el botón para instalarla. Rust no
  // deja instalar con una venta en curso y hace un respaldo antes.
  import Icon from "./Icon.svelte";
  import { checkForUpdates, installUpdate, updates } from "../updates.svelte";

  let { currentVersion }: { currentVersion: string } = $props();

  let checking = $state(false);
  let error = $state<string | null>(null);
  /** true después de una búsqueda hecha con el botón (para decir "ya tienes la más nueva"). */
  let checkedByHand = $state(false);
  let confirming = $state(false);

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

  function install() {
    confirming = false;
    installUpdate(false);
  }

  /** "9 de diciembre de 2026" en la hora de la PC. */
  function formatDate(iso: string): string {
    const d = new Date(iso);
    return isNaN(d.getTime()) ? "" : d.toLocaleDateString("es-MX", { day: "numeric", month: "long", year: "numeric" });
  }
</script>

<h2>Actualizaciones</h2>
<p class="hint">
  Al abrir el programa, si hay una versión nueva, se instala sola. Si el programa ya estaba abierto, aquí aparece el
  aviso para instalarla. Antes se guarda un respaldo, y nunca se actualiza a media venta. Hace falta internet.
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
      <button class="btn btn-primary" onclick={() => (confirming = true)}>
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

{#if error || updates.installError}
  <div class="infobar" role="alert">
    <Icon name="warning" />
    <span>{error ?? updates.installError}</span>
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
      <h2 id="update-title" class="plain"><Icon name="download-simple" />Instalar la versión {available.version}</h2>
      <p>Esto es lo que va a pasar:</p>
      <ol>
        <li>Se guarda un respaldo de toda la información.</li>
        <li>Se descarga la versión nueva. Puede tardar unos minutos.</li>
        <li>El programa se cierra solo y se vuelve a abrir ya actualizado.</li>
      </ol>
      <p>Los productos, ventas y cortes no se pierden.</p>
      <div class="dialog-actions">
        <button class="btn" onclick={() => (confirming = false)}><Icon name="arrow-left" />No, después</button>
        <button class="btn btn-primary" onclick={install}>
          <Icon name="download-simple" />
          Sí, instalar ahora
        </button>
      </div>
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
</style>
