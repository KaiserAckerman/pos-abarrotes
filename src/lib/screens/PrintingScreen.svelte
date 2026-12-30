<script lang="ts">
  // Pantalla Impresiones (fase 2, D35 a D38): los archivos que se descargan
  // en la pestaña WhatsApp (los .zip de "Descargar todo" ya llegan abiertos)
  // con su miniatura y el chat que los mandó, verlos en grande, elegir
  // varios y "Acomodar e imprimir" (PrintLayoutDialog). Word, Excel y lo
  // demás se imprimen con "Abrir". Bandeja (D41): "Por imprimir" y "Ya
  // impresos o quitados"; al terminar de imprimir se pregunta si salió bien.
  // Cobrar las impresiones viene después.
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import Icon, { type IconName } from "../components/Icon.svelte";
  import PrintLayoutDialog from "../components/PrintLayoutDialog.svelte";
  import ScanDialog from "../components/ScanDialog.svelte";
  import {
    PRINT_FILE_ARRIVED,
    printFileOpen,
    printFiles,
    printFolderOpen,
    printMark,
    type PrintFile,
    type PrintStatus,
    type PrintFileKind,
    type PrintFolder,
  } from "../api";
  import { bigView, canPrint, isOffice, officeThumb, release, thumbnail, type Thumb } from "../printing";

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
  /** Word o Excel que se están convirtiendo en segundo plano. */
  let preparing = $state<string[]>([]);
  /** Nombres elegidos para imprimir. */
  let selected = $state<string[]>([]);

  // Ver en grande.
  let viewing = $state<PrintFile | null>(null);
  let viewPages = $state<string[]>([]);
  let viewError = $state<string | null>(null);

  /** Archivos que se están acomodando para imprimir. */
  let layoutFiles = $state<PrintFile[] | null>(null);

  /** Ventana de "Escanear" abierta. */
  let scanning = $state(false);

  /** Qué lista se ve: la de por imprimir o la de ya impresos o quitados. */
  let tab = $state<"pending" | "done">("pending");
  /** Lo último que se quitó o se marcó, para "Deshacer". */
  let undo = $state<{ names: string[]; text: string } | null>(null);

  let pending = $derived(folder ? folder.files.filter((f) => f.status === "pending") : []);
  let done = $derived(folder ? folder.files.filter((f) => f.status !== "pending") : []);
  let list = $derived(tab === "pending" ? pending : done);
  let shown = $derived(showAll ? list : list.slice(0, SHOWN));
  let selectedFiles = $derived(pending.filter((f) => selected.includes(f.name)));
  /** De los elegidos, los que se pueden imprimir desde aquí. */
  let selectedPrintable = $derived(selectedFiles.filter(canPrint));
  let selectedSheets = $derived(selectedPrintable.reduce((n, f) => n + (thumbs[f.name]?.pages || 1), 0));
  let todayPrintable = $derived(pending.filter((f) => canPrint(f) && isToday(f.receivedAt)));

  async function load() {
    try {
      folder = await printFiles();
      error = null;
      // Se quitan de la selección los que ya no están.
      selected = selected.filter((n) => folder!.files.some((f) => f.name === n && f.status === "pending"));
      loadThumbs();
    } catch (e) {
      error = String(e);
    }
  }

  /** Hace las miniaturas de lo que se ve, una por una. */
  async function loadThumbs() {
    for (const f of shown) {
      if (thumbs[f.name] || !canPrint(f) || isOffice(f)) continue;
      const t = await thumbnail(f);
      thumbs = { ...thumbs, [f.name]: t };
    }
    // Word y Excel al final: convertirlos tarda (abre Word sin ventana), y
    // así al tocar "Imprimir" ya están listos.
    for (const f of shown) {
      if (thumbs[f.name] || !isOffice(f) || f.status !== "pending") continue;
      preparing = [...preparing, f.name];
      const t = await officeThumb(f);
      preparing = preparing.filter((n) => n !== f.name);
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
    };
  });

  function toggle(f: PrintFile) {
    if (f.status !== "pending") return;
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
    } catch (e) {
      viewError = typeof e === "string" ? e : 'No se pudo mostrar este archivo. Prueba con "Abrir".';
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

  function filesText(n: number): string {
    return n === 1 ? "1 archivo" : `${n} archivos`;
  }

  /** Marca archivos y deja "Deshacer" para regresarlos a "Por imprimir". */
  async function mark(names: string[], status: PrintStatus) {
    if (names.length === 0) return;
    error = null;
    try {
      await printMark(names, status);
      selected = selected.filter((n) => !names.includes(n));
      const what = filesText(names.length);
      undo =
        status === "pending"
          ? null
          : { names, text: status === "printed" ? `${what} pasó a "Ya impresos".` : `Se quitó ${what} de "Por imprimir".` };
      if (undo && names.length > 1) undo.text = undo.text.replace("pasó", "pasaron");
    } catch (e) {
      error = String(e);
    }
    load();
  }

  async function undoLast() {
    if (!undo) return;
    const names = undo.names;
    undo = null;
    await mark(names, "pending");
  }

  function afterPrint() {
    const names = (layoutFiles ?? []).map((f) => f.name);
    layoutFiles = null;
    mark(names, "printed");
  }

  function scanSaved(name: string) {
    scanning = false;
    tab = "pending";
    fresh = [...fresh, name];
    load();
  }

  function switchTab(to: "pending" | "done") {
    tab = to;
    showAll = false;
    loadThumbs();
  }

  /** "Impreso hoy, 9:15 p. m." o "Quitado ayer, 8:00 a. m.". */
  function doneText(f: PrintFile): string {
    const word = f.status === "printed" ? "Impreso" : "Quitado";
    return f.statusAt ? `${word} ${formatWhen(f.statusAt)}` : word;
  }

  function print(files: PrintFile[]) {
    if (files.length === 0) return;
    if (viewing) closeView();
    layoutFiles = files;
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

<section class="printing">
  <header>
    <h1>Impresiones</h1>
    <div class="actions">
      <button class="btn" onclick={() => (scanning = true)}>
        <Icon name="scan" />
        Escanear
      </button>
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
    En WhatsApp, descarga el documento o la foto (en un grupo de fotos, "Descargar todo"), o usa "Escanear". Aquí toca
    los que vas a imprimir y luego "Imprimir".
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
      <div class="segmented" role="group" aria-label="Lista">
        <button class="seg" class:on={tab === "pending"} aria-pressed={tab === "pending"} onclick={() => switchTab("pending")}>
          Por imprimir ({pending.length})
        </button>
        <button class="seg" class:on={tab === "done"} aria-pressed={tab === "done"} onclick={() => switchTab("done")}>
          Ya impresos o quitados ({done.length})
        </button>
      </div>
      {#if tab === "pending" && todayPrintable.length > 1}
        <button class="btn" onclick={selectToday}>
          <Icon name="list-checks" />
          Elegir los {todayPrintable.length} de hoy
        </button>
      {/if}
    </div>
    {#if undo}
      <div class="notice undo" role="status">
        <Icon name="check-circle" />
        <span>{undo.text}</span>
        <button class="btn" onclick={undoLast}>
          <Icon name="arrow-counter-clockwise" />
          Deshacer
        </button>
      </div>
    {/if}
    {#if list.length === 0}
      <p class="label empty-list">
        {tab === "pending" ? "No hay nada por imprimir." : "Todavía no hay archivos impresos o quitados."}
      </p>
    {/if}
    <ul class="card files" class:hidden={list.length === 0}>
      {#each shown as f (f.name)}
        {@const on = selected.includes(f.name)}
        {@const ok = f.status === "pending"}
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
              {#if f.sender}
                <span class="sender">
                  <Icon name="user" size={20} />
                  De {[f.sender.name, f.sender.phone].filter(Boolean).join(", ")}
                </span>
              {/if}
              {#if f.status !== "pending"}
                <span class="done-text">
                  <Icon name={f.status === "printed" ? "check-circle" : "x-circle"} size={20} />
                  {doneText(f)}
                </span>
              {:else if preparing.includes(f.name)}
                <span class="label">Preparando para imprimir…</span>
              {:else if !canPrint(f)}
                <span class="label">Este se imprime con "Abrir".</span>
              {/if}
            </span>
          </button>
          <div class="row-actions">
            {#if canPrint(f)}
              <button class="btn" onclick={() => view(f)}>
                <Icon name="magnifying-glass" />
                Ver
              </button>
            {/if}
            <button class="btn" onclick={() => openFile(f)}>
              <Icon name="arrow-square-out" />
              Abrir
            </button>
            {#if f.status === "pending"}
              {#if canPrint(f)}
                <button class="btn btn-primary" onclick={() => print([f])}>
                  <Icon name="printer" />
                  Imprimir
                </button>
              {/if}
            {:else}
              <button class="btn" onclick={() => mark([f.name], "pending")}>
                <Icon name="arrow-counter-clockwise" />
                Regresar a Por imprimir
              </button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    {#if !showAll && list.length > SHOWN}
      <button class="btn more" onclick={() => ((showAll = true), loadThumbs())}>
        Ver los {list.length} archivos
      </button>
    {/if}
    <p class="label cleanup">
      Para no llenar la computadora, los archivos impresos o quitados se borran solos una semana después, y cualquier
      archivo, a los 15 días de haber llegado.
    </p>
  {/if}
</section>

{#if selectedFiles.length > 0}
  <div class="selection card" role="region" aria-label="Archivos elegidos">
    <span class="count">
      {selectedFiles.length === 1 ? "1 archivo elegido" : `${selectedFiles.length} archivos elegidos`}
      {#if selectedPrintable.length > 0 && !selectedPrintable.some(isOffice)}
        <span class="label">({sheetsText(selectedSheets)})</span>
      {/if}
    </span>
    <button class="btn" title="Ya no elegir ninguno" onclick={() => (selected = [])}>
      <Icon name="x" />
      Ninguno
    </button>
    <button class="btn" onclick={() => mark(selectedFiles.map((f) => f.name), "dismissed")}>
      <Icon name="x-circle" />
      Quitar
    </button>
    <button class="btn" onclick={() => mark(selectedFiles.map((f) => f.name), "printed")}>
      <Icon name="check" />
      Ya se imprimió
    </button>
    {#if selectedPrintable.length > 0}
      <button class="btn btn-primary" onclick={() => print(selectedPrintable)}>
        <Icon name="printer" />
        {selectedPrintable.length === 1 ? "Imprimir 1 archivo" : `Imprimir ${selectedPrintable.length} archivos`}
      </button>
    {/if}
  </div>
{/if}

{#if viewing}
  <div class="overlay">
    <div class="dialog viewer" role="dialog" aria-modal="true" aria-labelledby="view-title">
      <div class="viewer-head">
        <h2 id="view-title">{viewing.name}</h2>
        <div class="actions">
          <button class="btn btn-primary" onclick={() => viewing && print([viewing])}>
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
          <p class="label">{viewing && isOffice(viewing) ? "Preparando el documento… la primera vez tarda unos segundos." : "Cargando…"}</p>
        {:else}
          {#each viewPages as url, i (url)}
            <img src={url} alt={viewPages.length > 1 ? `Hoja ${i + 1}` : ""} />
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if scanning}
  <ScanDialog onClose={() => (scanning = false)} onSaved={scanSaved} />
{/if}

{#if layoutFiles}
  <PrintLayoutDialog files={layoutFiles} onClose={() => (layoutFiles = null)} onPrinted={afterPrint} />
{/if}

<style>
  .printing {
    max-width: 1200px;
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
    flex: none;
    flex-wrap: nowrap;
    gap: var(--space-gap);
  }
  .actions .btn:not(.btn-primary) :global(.icon),
  .list-head .btn :global(.icon),
  .row-actions .btn:not(.btn-primary) :global(.icon) {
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
  .sender {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-foreground);
  }
  .sender :global(.icon) {
    color: var(--cat-impresiones);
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
    max-width: 1160px;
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
  .segmented {
    display: flex;
    margin: var(--space-4) 0 var(--space-2);
  }
  .seg {
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    background: var(--color-card);
    color: var(--color-foreground);
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
  }
  .seg + .seg {
    border-left: none;
  }
  .seg:first-child {
    border-radius: var(--radius-control) 0 0 var(--radius-control);
  }
  .seg:last-child {
    border-radius: 0 var(--radius-control) var(--radius-control) 0;
  }
  .seg.on {
    border-color: var(--color-accent);
    background: var(--color-accent);
    color: var(--color-on-primary);
  }
  .undo {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: var(--space-2) 0;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius-control);
    background: var(--color-primary-soft);
  }
  .undo :global(.icon) {
    color: var(--color-primary-ink);
  }
  .undo .btn {
    margin-left: auto;
  }
  .undo .btn :global(.icon) {
    color: var(--color-accent);
  }
  .done-text {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-foreground);
  }
  .done-text :global(.icon) {
    color: var(--color-muted-foreground);
  }
  .hidden {
    display: none;
  }
  .empty-list,
  .cleanup {
    margin: var(--space-3) 0;
  }
  .row-actions {
    justify-content: flex-end;
  }
  .row-actions .btn {
    white-space: nowrap;
  }

  /* Pantallas chicas (D55) */
  @media screen and (max-height: 740px) {
    .printing {
      padding-top: var(--space-1);
      padding-bottom: 84px;
    }
    .thumb {
      width: 88px;
      height: 62px;
    }
    .files li {
      padding-top: 2px;
      padding-bottom: 2px;
    }
  }
</style>
