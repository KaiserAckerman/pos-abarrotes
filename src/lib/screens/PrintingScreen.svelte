<script lang="ts">
  // Pantalla Impresiones (fase 2, D35 a D37): los archivos que se descargan
  // en la pestaña WhatsApp (los .zip de "Descargar todo" ya llegan abiertos)
  // con su miniatura, verlos en grande, elegir varios e imprimirlos juntos
  // con el diálogo de impresión de Windows. Word, Excel y lo demás se
  // imprimen con "Abrir". Cobrar las impresiones viene después.
  import { onMount, tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import Icon, { type IconName } from "../components/Icon.svelte";
  import {
    PRINT_FILE_ARRIVED,
    printFileOpen,
    printFiles,
    printFolderOpen,
    type PrintFile,
    type PrintFileKind,
    type PrintFolder,
  } from "../api";
  import {
    bigView,
    canPrint,
    imagesReady,
    preparePages,
    release,
    thumbnail,
    type PrintProgress,
    type Thumb,
  } from "../printing";

  let { onWhatsapp }: { onWhatsapp: () => void } = $props();

  /** Cuántos archivos se ven antes de "Ver todos". */
  const SHOWN = 30;

  const kinds: Record<PrintFileKind, { icon: IconName; label: string }> = {
    pdf: { icon: "file-pdf", label: "PDF" },
    image: { icon: "image", label: "Foto" },
    word: { icon: "file-doc", label: "Documento de Word" },
    excel: { icon: "file-xls", label: "Hoja de Excel" },
    other: { icon: "file", label: "Otro tipo de archivo" },
  };

  let folder = $state<PrintFolder | null>(null);
  let error = $state<string | null>(null);
  let showAll = $state(false);
  /** Archivos que llegaron con esta pantalla abierta: se marcan como nuevos. */
  let fresh = $state<string[]>([]);
  /** Miniaturas ya hechas, por nombre. */
  let thumbs = $state<Record<string, Thumb>>({});
  /** Nombres elegidos para imprimir. */
  let selected = $state<string[]>([]);

  // Ver en grande.
  let viewing = $state<PrintFile | null>(null);
  let viewPages = $state<string[]>([]);
  let viewError = $state<string | null>(null);

  // Imprimir.
  let printing = $state<PrintProgress | null>(null);
  let printPages = $state<string[]>([]);
  let printArea = $state<HTMLDivElement | null>(null);

  let shown = $derived(folder ? (showAll ? folder.files : folder.files.slice(0, SHOWN)) : []);
  let selectedFiles = $derived(folder ? folder.files.filter((f) => selected.includes(f.name)) : []);
  let selectedSheets = $derived(selectedFiles.reduce((n, f) => n + (thumbs[f.name]?.pages || 1), 0));
  let todayPrintable = $derived(folder ? folder.files.filter((f) => canPrint(f) && isToday(f.receivedAt)) : []);

  async function load() {
    try {
      folder = await printFiles();
      error = null;
      // Se quitan de la selección los que ya no están.
      selected = selected.filter((n) => folder!.files.some((f) => f.name === n));
      loadThumbs();
    } catch (e) {
      error = String(e);
    }
  }

  /** Hace las miniaturas de lo que se ve, una por una. */
  async function loadThumbs() {
    for (const f of shown) {
      if (thumbs[f.name] || !canPrint(f)) continue;
      const t = await thumbnail(f);
      thumbs = { ...thumbs, [f.name]: t };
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
      release(viewPages);
      release(printPages);
    };
  });

  function toggle(f: PrintFile) {
    if (!canPrint(f)) return;
    selected = selected.includes(f.name) ? selected.filter((n) => n !== f.name) : [...selected, f.name];
  }

  function selectToday() {
    selected = todayPrintable.map((f) => f.name);
  }

  async function view(f: PrintFile) {
    viewing = f;
    viewPages = [];
    viewError = null;
    try {
      const pages = await bigView(f);
      if (viewing === f) viewPages = pages;
      else release(pages);
    } catch {
      viewError = 'No se pudo mostrar este archivo. Prueba con "Abrir".';
    }
  }

  function closeView() {
    release(viewPages);
    viewPages = [];
    viewing = null;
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

  /** Arma una hoja por foto o página y abre el diálogo de impresión. */
  async function print(files: PrintFile[]) {
    if (files.length === 0 || printing) return;
    error = null;
    printing = { done: 0, total: files.length };
    try {
      release(printPages);
      printPages = await preparePages(files, (p) => (printing = p));
      await tick();
      if (printArea) {
        // La hoja de impresión va directo en <body>: al imprimir se esconde
        // todo lo demás (app.css).
        document.body.appendChild(printArea);
        await imagesReady(printArea);
      }
      printing = null;
      await tick();
      window.print();
    } catch {
      error = 'No se pudieron preparar los archivos para imprimir. Prueba con "Abrir".';
    } finally {
      printing = null;
    }
  }

  /** Al cerrar el diálogo de impresión se liberan las hojas. */
  function afterPrint() {
    setTimeout(() => {
      release(printPages);
      printPages = [];
    }, 500);
  }

  function sameDay(a: Date, b: Date): boolean {
    return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
  }

  function isToday(iso: string): boolean {
    return sameDay(new Date(iso), new Date());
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

  function sheetsText(n: number): string {
    return n === 1 ? "1 hoja" : `${n} hojas`;
  }

  function describe(f: PrintFile): string {
    const pages = thumbs[f.name]?.pages;
    const sheets = f.kind === "pdf" && pages ? `, ${sheetsText(pages)}` : "";
    return `${kinds[f.kind].label}${sheets}, ${formatSize(f.bytes)}, llegó ${formatWhen(f.receivedAt)}`;
  }
</script>

<svelte:window onafterprint={afterPrint} />

<section class="printing">
  <header>
    <h1>Impresiones</h1>
    <div class="actions">
      <button class="btn" onclick={onWhatsapp}>
        <Icon name="whatsapp-logo" />
        Ir a WhatsApp
      </button>
      <button class="btn" onclick={openFolder}>
        <Icon name="folder-simple" />
        Abrir carpeta
      </button>
    </div>
  </header>

  <p class="hint">
    En WhatsApp, descarga el documento o la foto (en un grupo de fotos, "Descargar todo"). Aquí toca los que vas a
    imprimir y luego "Imprimir".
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
    <div class="list-head">
      <h2>Archivos que llegaron</h2>
      {#if todayPrintable.length > 1}
        <button class="btn" onclick={selectToday}>
          <Icon name="list-checks" />
          Elegir los {todayPrintable.length} de hoy
        </button>
      {/if}
    </div>
    <ul class="card files">
      {#each shown as f (f.name)}
        {@const on = selected.includes(f.name)}
        {@const ok = canPrint(f)}
        <li class:fresh={fresh.includes(f.name)} class:on>
          <button
            class="pick"
            disabled={!ok}
            aria-pressed={ok ? on : undefined}
            aria-label={ok ? (on ? `Quitar ${f.name}` : `Elegir ${f.name}`) : f.name}
            onclick={() => toggle(f)}
          >
            {#if ok}
              <span class="check" class:checked={on}>
                {#if on}<Icon name="check" size={24} />{/if}
              </span>
            {/if}
            <span class="thumb">
              {#if thumbs[f.name]?.url}
                <img src={thumbs[f.name].url} alt="" />
              {:else}
                <Icon name={kinds[f.kind].icon} size={40} />
              {/if}
            </span>
            <span class="info">
              <span class="name">{f.name}</span>
              <span class="label">
                {describe(f)}
                {#if fresh.includes(f.name)}<strong class="new">Nuevo</strong>{/if}
              </span>
              {#if !ok}
                <span class="label">Este se imprime con "Abrir".</span>
              {/if}
            </span>
          </button>
          <div class="row-actions">
            {#if ok}
              <button class="btn" onclick={() => view(f)}>
                <Icon name="magnifying-glass" />
                Ver
              </button>
            {/if}
            <button class="btn" onclick={() => openFile(f)}>
              <Icon name="arrow-square-out" />
              Abrir
            </button>
          </div>
        </li>
      {/each}
    </ul>
    {#if !showAll && folder.files.length > SHOWN}
      <button class="btn more" onclick={() => ((showAll = true), loadThumbs())}>
        Ver los {folder.files.length} archivos
      </button>
    {/if}
  {/if}
</section>

{#if selectedFiles.length > 0}
  <div class="selection card" role="region" aria-label="Archivos elegidos">
    <span class="count">
      {selectedFiles.length === 1 ? "1 archivo elegido" : `${selectedFiles.length} archivos elegidos`}
      <span class="label">({sheetsText(selectedSheets)})</span>
    </span>
    <button class="btn" onclick={() => (selected = [])}>
      <Icon name="x" />
      Quitar selección
    </button>
    <button class="btn btn-primary" disabled={printing !== null} onclick={() => print(selectedFiles)}>
      <Icon name="printer" />
      {selectedFiles.length === 1 ? "Imprimir 1 archivo" : `Imprimir ${selectedFiles.length} archivos`}
    </button>
  </div>
{/if}

{#if viewing}
  <div class="overlay">
    <div class="dialog viewer" role="dialog" aria-modal="true" aria-labelledby="view-title">
      <div class="viewer-head">
        <h2 id="view-title">{viewing.name}</h2>
        <div class="actions">
          <button class="btn btn-primary" disabled={printing !== null} onclick={() => viewing && print([viewing])}>
            <Icon name="printer" />
            Imprimir este
          </button>
          <button class="btn" onclick={closeView}>
            <Icon name="x" />
            Cerrar
          </button>
        </div>
      </div>
      <div class="viewer-body">
        {#if viewError}
          <div class="infobar" role="alert">
            <Icon name="warning" />
            <span>{viewError}</span>
          </div>
        {:else if viewPages.length === 0}
          <p class="label">Cargando…</p>
        {:else}
          {#each viewPages as url, i (url)}
            <img src={url} alt={viewPages.length > 1 ? `Hoja ${i + 1}` : ""} />
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if printing}
  <div class="overlay">
    <div class="dialog" role="status">
      <h2><Icon name="printer" />Preparando para imprimir…</h2>
      <p>
        Archivo {Math.min(printing.done + 1, printing.total)} de {printing.total}. Luego se abre la ventana para
        elegir la impresora, las copias y el color.
      </p>
    </div>
  </div>
{/if}

<!-- Hojas que se mandan a la impresora: una por foto o página de PDF. -->
{#if printPages.length > 0}
  <div class="print-area" bind:this={printArea}>
    {#each printPages as url (url)}
      <div class="print-sheet"><img src={url} alt="" /></div>
    {/each}
  </div>
{/if}

<style>
  .printing {
    max-width: 1100px;
    max-height: 100%;
    overflow-y: auto;
    padding: var(--space-5);
    padding-bottom: 120px;
  }
  header,
  .list-head {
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
  .actions,
  .row-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-gap);
  }
  .actions .btn:not(.btn-primary) :global(.icon),
  .list-head .btn :global(.icon),
  .row-actions .btn :global(.icon) {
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
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4) var(--space-2) var(--space-2);
    border-bottom: 1px solid var(--color-divider);
  }
  .files li:last-child {
    border-bottom: none;
  }
  .files li.fresh {
    background: var(--color-primary-soft);
  }
  .files li.on {
    background: var(--color-accent-soft);
  }
  .pick {
    display: flex;
    flex: 1;
    align-items: center;
    gap: var(--space-3);
    min-width: 0;
    min-height: var(--control-min-height);
    padding: var(--space-2);
    border: none;
    border-radius: var(--radius-control);
    background: transparent;
    color: inherit;
    text-align: left;
  }
  .pick:disabled {
    cursor: default;
  }
  .check {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    border: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
  }
  .check.checked {
    border-color: var(--color-accent);
    background: var(--color-accent);
    color: var(--color-on-primary);
  }
  .thumb {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    width: 120px;
    height: 90px;
    overflow: hidden;
    border: 1px solid var(--color-divider);
    border-radius: var(--radius-control);
    background: var(--color-muted);
    color: var(--cat-impresiones);
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: contain;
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
  .more {
    margin-top: var(--space-3);
  }
  .selection {
    position: fixed;
    right: var(--space-5);
    bottom: var(--space-5);
    left: var(--space-5);
    z-index: 5;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: var(--space-gap);
    max-width: 1060px;
    padding: var(--space-3) var(--space-4);
    box-shadow: var(--shadow-dialog);
  }
  .selection .count {
    flex: 1;
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
  }
  .selection .btn:not(.btn-primary) :global(.icon) {
    color: var(--color-accent);
  }
  .viewer {
    display: flex;
    flex-direction: column;
    width: min(1200px, 100%);
    height: calc(100vh - 2 * var(--space-5));
  }
  .viewer-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding-bottom: var(--space-3);
  }
  .viewer-head h2 {
    margin: 0;
    font-size: var(--text-title);
    overflow-wrap: anywhere;
  }
  .viewer-body {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-4);
    overflow-y: auto;
    border-radius: var(--radius-control);
    background: var(--color-muted);
  }
  .viewer-body img {
    max-width: 100%;
    box-shadow: var(--shadow-card);
  }
</style>
