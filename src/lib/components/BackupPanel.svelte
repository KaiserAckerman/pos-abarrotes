<script lang="ts">
  // Sección "Respaldos" de Configuración (etapa 1.7, D30): estado de los
  // respaldos, "Hacer respaldo ahora", carpeta en la nube y restaurar con
  // confirmación doble.
  import Icon from "./Icon.svelte";
  import {
    backupNow,
    backupOverview,
    backupRestore,
    backupSetSyncDir,
    type BackupFile,
    type BackupOverview,
  } from "../api";

  /** Cuántos respaldos se ven antes de "Ver todos". */
  const SHOWN = 10;

  const labelNames: Record<string, string> = {
    diario: "Respaldo del día",
    corte: "Al hacer el corte de caja",
    manual: "Hecho desde Configuración",
    "antes-de-migrar": "Al abrir una versión nueva del programa",
    "antes-de-actualizar": "Antes de instalar una actualización",
    "antes-de-cargar-catalogo": "Antes de cargar el catálogo",
    "antes-de-restaurar": "Antes de restaurar otro respaldo",
  };

  let overview = $state<BackupOverview | null>(null);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);
  let busy = $state(false);
  let showAll = $state(false);

  // Elegir carpeta en la nube.
  let choosing = $state(false);
  let folder = $state("");

  // Restaurar: 1 = primera confirmación, 2 = segunda, 3 = listo.
  let restoring = $state<BackupFile | null>(null);
  let restoreStep = $state<1 | 2 | 3>(1);
  let restoreError = $state<string | null>(null);

  let latest = $derived(overview?.backups.find((b) => b.local) ?? overview?.backups[0] ?? null);
  let shown = $derived(overview ? (showAll ? overview.backups : overview.backups.slice(0, SHOWN)) : []);

  async function load() {
    try {
      overview = await backupOverview();
    } catch (e) {
      error = String(e);
    }
  }
  load();

  function sameDay(a: Date, b: Date): boolean {
    return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
  }

  /** "hoy, 9:15 p. m.", "ayer, 8:00 a. m." o "lunes 7 de diciembre de 2026, 9:15 p. m.". */
  function formatWhen(iso: string): string {
    const d = new Date(iso);
    const time = d.toLocaleTimeString("es-MX", { hour: "numeric", minute: "2-digit" });
    const today = new Date();
    const yesterday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1);
    if (sameDay(d, today)) return `hoy, ${time}`;
    if (sameDay(d, yesterday)) return `ayer, ${time}`;
    const day = d.toLocaleDateString("es-MX", { weekday: "long", day: "numeric", month: "long", year: "numeric" });
    return `${day}, ${time}`;
  }

  function where(b: BackupFile): string {
    if (b.local && b.synced) return "En esta computadora y en la nube";
    if (b.local) return "Solo en esta computadora";
    return "Solo en la nube";
  }

  async function makeBackup() {
    busy = true;
    error = null;
    message = null;
    try {
      const r = await backupNow();
      overview = r.overview;
      message =
        r.copied === false
          ? "Se guardó el respaldo en esta computadora, pero no se pudo copiar a la nube."
          : r.copied
            ? "Listo. Se guardó el respaldo en esta computadora y en la nube."
            : "Listo. Se guardó el respaldo en esta computadora.";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function startChoosing() {
    folder = overview?.syncRoot ?? overview?.suggestions[0] ?? "";
    choosing = true;
    error = null;
    message = null;
  }

  async function saveFolder(path: string) {
    busy = true;
    error = null;
    try {
      overview = await backupSetSyncDir(path);
      choosing = false;
      message = path.trim()
        ? "Listo. Desde ahora cada respaldo también se copia a la nube."
        : "Los respaldos ya no se copian a la nube. Solo quedan en esta computadora.";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function askRestore(b: BackupFile) {
    restoring = b;
    restoreStep = 1;
    restoreError = null;
  }

  async function restore() {
    if (!restoring) return;
    busy = true;
    restoreError = null;
    try {
      await backupRestore(restoring.name);
      restoreStep = 3;
    } catch (e) {
      restoreError = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<h2>Respaldos</h2>
<p class="hint">
  El programa guarda una copia de toda la información al abrir cada día, al hacer el corte de caja y antes de cambios
  grandes. Se guardan los últimos {overview?.keepDaily ?? 30} días y uno de cada mes.
</p>

{#if overview}
  {#if latest}
    <div class="ok">
      <Icon name="check-circle" />
      <span>Último respaldo: {formatWhen(latest.takenAt)} ({labelNames[latest.label] ?? latest.label}).</span>
    </div>
  {:else}
    <p>Todavía no hay respaldos. Se hará uno solo en unos minutos, o puedes hacerlo ahora.</p>
  {/if}

  {#if !overview.syncRoot}
    <div class="infobar" role="status">
      <Icon name="cloud-warning" />
      <span>
        Los respaldos solo están en esta computadora. Si se descompone, se pierden. Elige la carpeta de Google Drive
        para que también se guarden en la nube.
      </span>
    </div>
  {:else if !overview.syncReachable}
    <div class="infobar" role="status">
      <Icon name="cloud-warning" />
      <span>No se encuentra la carpeta en la nube ({overview.syncRoot}). Revisa que Google Drive esté abierto.</span>
    </div>
  {:else if latest && !latest.synced}
    <div class="infobar" role="status">
      <Icon name="cloud-warning" />
      <span>El último respaldo no se pudo copiar a la nube. Revisa que Google Drive esté abierto.</span>
    </div>
  {:else}
    <div class="ok">
      <Icon name="cloud-check" />
      <span>También se guardan en la nube, en <span class="path">{overview.syncDir}</span></span>
    </div>
  {/if}

  {#if message}
    <div class="ok" role="status">
      <Icon name="check-circle" />
      <span>{message}</span>
    </div>
  {/if}
  {#if error}
    <div class="infobar" role="alert">
      <Icon name="warning" />
      <span>{error}</span>
    </div>
  {/if}

  {#if choosing}
    <div class="panel">
      <p>
        Elige la carpeta de Google Drive (o de otra nube) de esta computadora. Ahí se creará la carpeta
        <strong>Respaldos POS</strong>.
      </p>
      {#if overview.suggestions.length > 0}
        <span class="label">Carpetas encontradas</span>
        <div class="choices">
          {#each overview.suggestions as s (s)}
            <button class="choice" class:selected={folder === s} aria-pressed={folder === s} onclick={() => (folder = s)}>
              {#if folder === s}<Icon name="check" />{:else}<Icon name="folder-simple" />{/if}
              <span class="path">{s}</span>
            </button>
          {/each}
        </div>
      {:else}
        <p class="hint">No se encontró Google Drive en esta computadora. Si ya está instalado, escribe la ruta.</p>
      {/if}
      <label class="field">
        <span class="label">Ruta de la carpeta</span>
        <input bind:value={folder} autocomplete="off" spellcheck="false" placeholder="Ejemplo: G:\Mi unidad" />
      </label>
      <div class="actions">
        <button class="btn btn-primary" disabled={busy || !folder.trim()} onclick={() => saveFolder(folder)}>
          <Icon name="check" />
          Guardar esta carpeta
        </button>
        <button class="btn" disabled={busy} onclick={() => (choosing = false)}>
          <Icon name="arrow-left" />
          No, regresar
        </button>
        {#if overview.syncRoot}
          <button class="btn btn-danger" disabled={busy} onclick={() => saveFolder("")}>
            <Icon name="x-circle" />
            Dejar de copiar a la nube
          </button>
        {/if}
      </div>
    </div>
  {:else}
    <div class="actions">
      <button class="btn" disabled={busy} onclick={makeBackup}>
        <Icon name="floppy-disk" />
        {busy ? "Guardando respaldo…" : "Hacer respaldo ahora"}
      </button>
      <button class="btn" disabled={busy} onclick={startChoosing}>
        <Icon name="folder-simple" />
        {overview.syncRoot ? "Cambiar carpeta en la nube" : "Elegir carpeta en la nube"}
      </button>
    </div>
  {/if}

  {#if overview.backups.length > 0}
    <h3>Respaldos guardados</h3>
    <p class="hint">
      Restaurar regresa toda la información a como estaba en ese momento. Úsalo solo si algo salió mal.
    </p>
    <ul class="backups">
      {#each shown as b (b.name)}
        <li>
          <div class="info">
            <span class="when">{formatWhen(b.takenAt)}</span>
            <span class="label">{labelNames[b.label] ?? b.label}. {where(b)}.</span>
          </div>
          <button class="btn" disabled={busy} onclick={() => askRestore(b)}>
            <Icon name="clock-counter-clockwise" />
            Restaurar
          </button>
        </li>
      {/each}
    </ul>
    {#if !showAll && overview.backups.length > SHOWN}
      <div class="actions">
        <button class="btn" onclick={() => (showAll = true)}>
          Ver los {overview.backups.length} respaldos
        </button>
      </div>
    {/if}
  {/if}
{:else if error}
  <div class="infobar" role="alert">
    <Icon name="warning" />
    <span>{error}</span>
  </div>
{:else}
  <p class="label">Cargando…</p>
{/if}

{#if restoring}
  <div class="overlay">
    <div class="dialog confirm" role="alertdialog" aria-modal="true" aria-labelledby="restore-title">
      {#if restoreStep === 1}
        <h2 id="restore-title"><Icon name="warning" />Restaurar el respaldo</h2>
        <p>
          La información del programa (productos, precios, existencias, ventas y cortes) va a regresar a como estaba en el respaldo de
          <strong>{formatWhen(restoring.takenAt)}</strong>, y lo que se hizo después ya no se va a ver.
        </p>
        <p>Antes de restaurar se guarda un respaldo de cómo está todo ahora, por si hay que regresar.</p>
        <div class="dialog-actions">
          <button class="btn" onclick={() => (restoring = null)}><Icon name="arrow-left" />No, regresar</button>
          <button class="btn btn-primary" onclick={() => (restoreStep = 2)}>Sí, continuar</button>
        </div>
      {:else if restoreStep === 2}
        <h2 id="restore-title"><Icon name="warning" />¿Seguro que quieres restaurar?</h2>
        <p>
          Este paso cambia toda la información del programa por la del respaldo de
          <strong>{formatWhen(restoring.takenAt)}</strong>.
        </p>
        {#if restoreError}
          <div class="infobar" role="alert">
            <Icon name="warning" />
            <span>{restoreError}</span>
          </div>
        {/if}
        <div class="dialog-actions">
          <button class="btn" disabled={busy} onclick={() => (restoring = null)}>
            <Icon name="arrow-left" />No, regresar
          </button>
          <button class="btn btn-danger-filled" disabled={busy} onclick={restore}>
            <Icon name="clock-counter-clockwise" />
            {busy ? "Restaurando…" : "Sí, restaurar el respaldo"}
          </button>
        </div>
      {:else}
        <h2 id="restore-title" class="done"><Icon name="check-circle" />Respaldo restaurado</h2>
        <p>
          La información ya está como en el respaldo de {formatWhen(restoring.takenAt)}, y el programa se va a
          volver a abrir en Vender.
        </p>
        <div class="dialog-actions">
          <button class="btn btn-primary" onclick={() => location.reload()}><Icon name="check" />Seguir</button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  h2 {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-title);
  }
  h3 {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-item);
  }
  .hint {
    margin: 0 0 var(--space-2);
    font-size: var(--text-label);
    color: var(--color-muted-foreground);
  }
  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: var(--space-2) 0;
    color: var(--color-primary-ink);
  }
  .infobar {
    margin: var(--space-2) 0;
  }
  .path {
    word-break: break-all;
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
  .actions .btn-danger :global(.icon) {
    color: var(--color-destructive);
  }
  .panel {
    margin-top: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
  }
  .panel p {
    margin: 0 0 var(--space-3);
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: var(--space-2) 0 var(--space-3);
  }
  .choice {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-foreground);
    font: inherit;
    text-align: left;
  }
  .choice.selected {
    border-color: var(--color-accent);
    border-width: 2px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  input {
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    font: inherit;
    font-size: var(--text-item);
    color: var(--color-foreground);
    background: var(--color-card);
    min-width: 0;
  }
  input::placeholder {
    color: var(--color-muted-foreground);
  }
  input:focus {
    outline: none;
    border-bottom-color: var(--color-accent);
  }
  .backups {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .backups li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--color-divider);
  }
  .info {
    display: flex;
    flex-direction: column;
  }
  .when {
    display: inline-block;
  }
  .when::first-letter {
    text-transform: uppercase;
  }
  .confirm p {
    margin: var(--space-3) 0;
  }
  .confirm .dialog-actions {
    margin-top: var(--space-4);
  }
  .done :global(.icon) {
    color: var(--color-primary-ink);
  }
</style>
