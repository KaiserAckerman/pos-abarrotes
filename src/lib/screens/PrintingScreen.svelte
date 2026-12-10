<script lang="ts">
  // Pantalla Impresiones (fase 2, D35). Primera parte: abrir WhatsApp Web en
  // su propia ventana y ver los archivos que se descargaron ahí, que caen
  // solos en la carpeta de impresiones. La vista previa, imprimir desde el
  // programa y cobrar las impresiones vienen en las siguientes etapas; por
  // ahora "Abrir" usa el programa de la computadora (y desde ahí se imprime).
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import Icon, { type IconName } from "../components/Icon.svelte";
  import {
    PRINT_FILE_ARRIVED,
    printFileOpen,
    printFiles,
    printFolderOpen,
    whatsappOpen,
    type PrintFile,
    type PrintFileKind,
    type PrintFolder,
  } from "../api";

  let { whatsapp, onSettings }: { whatsapp: boolean; onSettings: () => void } = $props();

  /** Cuántos archivos se ven antes de "Ver todos". */
  const SHOWN = 30;

  const kinds: Record<PrintFileKind, { icon: IconName; label: string }> = {
    pdf: { icon: "file-pdf", label: "PDF" },
    image: { icon: "image", label: "Foto o imagen" },
    word: { icon: "file-doc", label: "Documento de Word" },
    excel: { icon: "file-xls", label: "Hoja de Excel" },
    other: { icon: "file", label: "Otro tipo de archivo" },
  };

  let folder = $state<PrintFolder | null>(null);
  let error = $state<string | null>(null);
  let opening = $state(false);
  let showAll = $state(false);
  /** Archivos que llegaron con esta pantalla abierta: se marcan como nuevos. */
  let fresh = $state<string[]>([]);

  let shown = $derived(folder ? (showAll ? folder.files : folder.files.slice(0, SHOWN)) : []);

  async function load() {
    try {
      folder = await printFiles();
      error = null;
    } catch (e) {
      error = String(e);
    }
  }

  onMount(() => {
    load();
    const stop = listen<string>(PRINT_FILE_ARRIVED, (event) => {
      if (event.payload) fresh = [...fresh, event.payload];
      load();
    });
    return () => {
      stop.then((unlisten) => unlisten());
    };
  });

  async function openWhatsapp() {
    opening = true;
    error = null;
    try {
      await whatsappOpen();
    } catch (e) {
      error = String(e);
    } finally {
      opening = false;
    }
  }

  async function openFile(f: PrintFile) {
    error = null;
    try {
      await printFileOpen(f.name);
    } catch (e) {
      error = String(e);
      load();
    }
  }

  async function openFolder() {
    error = null;
    try {
      await printFolderOpen();
    } catch (e) {
      error = String(e);
    }
  }

  function sameDay(a: Date, b: Date): boolean {
    return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
  }

  /** "hoy, 9:15 p. m.", "ayer, 8:00 a. m." o "lunes 7 de diciembre, 9:15 p. m.". */
  function formatWhen(iso: string): string {
    const d = new Date(iso);
    const time = d.toLocaleTimeString("es-MX", { hour: "numeric", minute: "2-digit" });
    const today = new Date();
    const yesterday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1);
    if (sameDay(d, today)) return `hoy, ${time}`;
    if (sameDay(d, yesterday)) return `ayer, ${time}`;
    const day = d.toLocaleDateString("es-MX", { weekday: "long", day: "numeric", month: "long" });
    return `${day}, ${time}`;
  }

  function formatSize(bytes: number): string {
    if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
</script>

<section class="printing">
  <header>
    <h1>Impresiones</h1>
    <div class="actions">
      {#if whatsapp}
        <button class="btn btn-primary" disabled={opening} onclick={openWhatsapp}>
          <Icon name="whatsapp-logo" />
          {opening ? "Abriendo WhatsApp…" : "Abrir WhatsApp"}
        </button>
      {/if}
      <button class="btn" onclick={openFolder}>
        <Icon name="folder-simple" />
        Abrir carpeta
      </button>
    </div>
  </header>

  {#if !whatsapp}
    <div class="infobar" role="status">
      <Icon name="info" />
      <span>WhatsApp está apagado. Se enciende en Configuración, en Módulos.</span>
      <button class="btn" onclick={onSettings}><Icon name="gear" />Ir a Configuración</button>
    </div>
  {/if}

  <p class="hint">
    En WhatsApp, toca el documento o la flecha de descargar de la foto que te mandaron. El archivo aparece aquí
    abajo, listo para abrirlo e imprimirlo.
  </p>

  {#if error}
    <div class="infobar" role="alert">
      <Icon name="warning" />
      <span>{error}</span>
    </div>
  {/if}

  {#if folder === null}
    <p class="label">Cargando…</p>
  {:else if folder.files.length === 0}
    <div class="card empty">
      <Icon name="printer" size={48} />
      <p>Todavía no llega ningún archivo.</p>
      <p class="label">La primera vez, WhatsApp pide escanear un código con el celular de la tienda.</p>
    </div>
  {:else}
    <h2>Archivos que llegaron</h2>
    <ul class="card files">
      {#each shown as f (f.name)}
        <li class:fresh={fresh.includes(f.name)}>
          <span class="kind"><Icon name={kinds[f.kind].icon} size={36} /></span>
          <div class="info">
            <span class="name">{f.name}</span>
            <span class="label">
              {kinds[f.kind].label}, {formatSize(f.bytes)}, llegó {formatWhen(f.receivedAt)}
              {#if fresh.includes(f.name)}<strong class="new">Nuevo</strong>{/if}
            </span>
          </div>
          <button class="btn" onclick={() => openFile(f)}>
            <Icon name="arrow-square-out" />
            Abrir
          </button>
        </li>
      {/each}
    </ul>
    {#if !showAll && folder.files.length > SHOWN}
      <button class="btn more" onclick={() => (showAll = true)}>Ver los {folder.files.length} archivos</button>
    {/if}
  {/if}
</section>

<style>
  .printing {
    max-width: 1100px;
    max-height: 100%;
    overflow-y: auto;
    padding: var(--space-5);
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  h1 {
    margin: 0;
    font-size: var(--text-page);
  }
  h2 {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-title);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-gap);
  }
  .actions .btn:not(.btn-primary) :global(.icon) {
    color: var(--color-accent);
  }
  .hint {
    margin: var(--space-3) 0;
    color: var(--color-muted-foreground);
  }
  .infobar {
    margin: var(--space-3) 0;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-5);
    padding: var(--space-6);
    color: var(--color-muted-foreground);
    text-align: center;
  }
  .empty p {
    margin: 0;
    color: var(--color-foreground);
  }
  .empty p.label {
    color: var(--color-muted-foreground);
  }
  .files {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .files li {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    padding: var(--space-3) var(--space-4);
    border-bottom: 1px solid var(--color-divider);
  }
  .files li:last-child {
    border-bottom: none;
  }
  .files li.fresh {
    background: var(--color-primary-soft);
  }
  .kind {
    display: inline-flex;
    color: var(--cat-impresiones);
  }
  .info {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }
  .name {
    font-size: var(--text-item);
    overflow-wrap: anywhere;
  }
  .new {
    margin-left: var(--space-2);
    color: var(--color-primary-ink);
  }
  .files .btn :global(.icon) {
    color: var(--color-accent);
  }
  .more {
    margin-top: var(--space-3);
  }
</style>
