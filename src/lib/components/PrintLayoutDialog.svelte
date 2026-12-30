<script lang="ts">
  // "Acomodar e imprimir" (fase 2.3, D38; ajustes D39). Recibe los archivos
  // elegidos en Impresiones, los convierte en imágenes (una por foto o página
  // de PDF) y deja escoger cuántas van por hoja (1, 2, 4, 6 o 9), si se ven
  // completas o llenan su espacio, si van a color o en blanco y negro, y el
  // orden, giro y cuáles se quitan. "Cómo se ven" y "Impresión" cambian todas
  // las fotos, o solo la elegida si hay una. Cada hoja se puede ver en grande
  // para acercar y recorrer la foto. "Imprimir" manda todas las hojas a la
  // impresora elegida sin abrir el cuadro de impresión (D46); "Opciones
  // avanzadas" abre el cuadro de siempre. Fuera de Windows solo hay cuadro.
  import { onMount, tick } from "svelte";
  import Icon from "./Icon.svelte";
  import DevicePicker from "./DevicePicker.svelte";
  import { printDirect, printersList, type DeviceList, type PrintFile, type PrinterInfo } from "../api";
  import { printerOption, printerWarning } from "../devices";
  import {
    MAX_SIZE,
    PER_SHEET,
    gridOf,
    imagesReady,
    placeStyle,
    prepareItems,
    releaseItems,
    turnedUrl,
    turnsFor,
    type Fit,
    type Ink,
    type PerSheet,
    type PrintItem,
    type PrintProgress,
  } from "../printing";

  let {
    files,
    onClose,
    onPrinted,
  }: {
    files: PrintFile[];
    onClose: () => void;
    /** "Sí, salieron bien": se marcan los archivos como impresos (D41). */
    onPrinted: () => void;
  } = $props();

  /** Después de abrir el cuadro de impresión se pregunta si salió bien. */
  let askPrinted = $state(false);

  /** Lo que se cambió solo en una foto. Lo que falta sale de lo de todas. */
  interface Adjust {
    fit?: Fit;
    ink?: Ink;
    /** 0 = completa, 1 = llena el espacio, más = más cerca. */
    size?: number;
    panX?: number;
    panY?: number;
  }

  let progress = $state<PrintProgress | null>({ done: 0, total: 0 });
  let error = $state<string | null>(null);
  /** Todas las imágenes preparadas (para liberarlas al cerrar). */
  let all: PrintItem[] = [];
  /** Las que se van a imprimir, en orden. */
  let items = $state<PrintItem[]>([]);
  /** Vueltas pedidas con "Girar", por imagen. */
  let manual = $state<Record<string, number>>({});
  /** Imagen ya girada que se muestra, por imagen. */
  let shownUrl = $state<Record<string, string>>({});
  let perSheet = $state<PerSheet>(1);
  let fit = $state<Fit>("contain");
  let ink = $state<Ink>("color");
  let adjust = $state<Record<string, Adjust>>({});
  let picked = $state<string | null>(null);
  /** Hoja que se ve en grande, o null. */
  let big = $state<number | null>(null);
  let printArea = $state<HTMLDivElement | null>(null);
  let sending = $state(false);
  /** Impresoras de Windows (null mientras se buscan). */
  let printers = $state<DeviceList<PrinterInfo> | null>(null);
  let printersLoading = $state(false);
  let printer = $state<string | null>(null);
  let copies = $state(1);
  let printError = $state<string | null>(null);
  let direct = $derived(printers?.supported === true && printer !== null);
  let printerNow = $derived(printers?.devices.find((p) => p.name === printer));

  let grid = $derived(gridOf(perSheet));
  let sheets = $derived.by(() => {
    const out: PrintItem[][] = [];
    for (let i = 0; i < items.length; i += perSheet) out.push(items.slice(i, i + perSheet));
    return out;
  });
  let pickedIndex = $derived(picked ? items.findIndex((it) => it.key === picked) : -1);
  let pickedItem = $derived(pickedIndex >= 0 ? items[pickedIndex] : null);
  let colorSheets = $derived(sheets.filter((sh) => sh.some((it) => inkOf(it) === "color")).length);

  async function loadPrinters() {
    printersLoading = true;
    try {
      const list = await printersList();
      printers = list;
      if (!printer || !list.devices.some((p) => p.name === printer)) printer = list.chosen;
    } catch {
      printers = { supported: false, devices: [], chosen: null };
    } finally {
      printersLoading = false;
    }
  }

  onMount(() => {
    loadPrinters();
    (async () => {
      try {
        all = await prepareItems(files, (p) => (progress = p));
        items = [...all];
        progress = null;
      } catch (e) {
        // Los avisos de Rust (por ejemplo, que falta Word) ya vienen en español.
        error = typeof e === "string" ? e : 'No se pudieron preparar los archivos. Prueba con "Abrir".';
        progress = null;
      }
    })();
    return () => {
      releaseItems(all);
    };
  });

  // Cada vez que cambia el acomodo o el giro, se preparan las imágenes giradas.
  $effect(() => {
    const ps = perSheet;
    const turnsNow = manual;
    for (const it of items) {
      const turns = turnsFor(it, ps, turnsNow[it.key] ?? 0);
      turnedUrl(it, turns).then((url) => {
        if (shownUrl[it.key] !== url) shownUrl = { ...shownUrl, [it.key]: url };
      });
    }
  });

  // Si la hoja en grande deja de existir (se quitaron fotos o cambió
  // "Por hoja"), se queda en la última.
  $effect(() => {
    if (big !== null && big >= sheets.length) big = sheets.length > 0 ? sheets.length - 1 : null;
  });

  function fitOf(it: PrintItem): Fit {
    return adjust[it.key]?.fit ?? fit;
  }
  function inkOf(it: PrintItem): Ink {
    return adjust[it.key]?.ink ?? ink;
  }
  function sizeOf(it: PrintItem): number {
    return adjust[it.key]?.size ?? (fitOf(it) === "cover" ? 1 : 0);
  }
  function styleOf(it: PrintItem): string {
    const a = adjust[it.key] ?? {};
    return placeStyle(it, turnsFor(it, perSheet, manual[it.key] ?? 0), sizeOf(it), a.panX ?? 0, a.panY ?? 0, inkOf(it));
  }
  function setAdjust(key: string, change: Adjust) {
    adjust = { ...adjust, [key]: { ...adjust[key], ...change } };
  }

  /** Completas / Llenar: la foto elegida, o todas (y se olvida lo de cada una). */
  function chooseFit(f: Fit) {
    if (pickedItem) {
      setAdjust(pickedItem.key, { fit: f, size: undefined, panX: undefined, panY: undefined });
      return;
    }
    fit = f;
    const next: Record<string, Adjust> = {};
    for (const [k, a] of Object.entries(adjust)) next[k] = { ink: a.ink };
    adjust = next;
  }

  /** Color / blanco y negro: la foto elegida, o todas. */
  function chooseInk(i: Ink) {
    if (pickedItem) {
      setAdjust(pickedItem.key, { ink: i });
      return;
    }
    ink = i;
    const next: Record<string, Adjust> = {};
    for (const [k, a] of Object.entries(adjust)) next[k] = { ...a, ink: undefined };
    adjust = next;
  }

  function setSize(it: PrintItem, value: number) {
    setAdjust(it.key, { size: Math.round(Math.min(Math.max(value, 0), MAX_SIZE) * 100) / 100 });
  }

  function center(it: PrintItem) {
    setAdjust(it.key, { panX: 0, panY: 0 });
  }

  function move(delta: number) {
    if (pickedIndex < 0) return;
    const to = pickedIndex + delta;
    if (to < 0 || to >= items.length) return;
    const next = [...items];
    [next[pickedIndex], next[to]] = [next[to], next[pickedIndex]];
    items = next;
  }

  function rotate() {
    if (!picked) return;
    manual = { ...manual, [picked]: ((manual[picked] ?? 0) + 1) % 4 };
    setAdjust(picked, { panX: 0, panY: 0 });
  }

  function remove() {
    if (pickedIndex < 0) return;
    const next = items.filter((_, i) => i !== pickedIndex);
    picked = next[Math.min(pickedIndex, next.length - 1)]?.key ?? null;
    items = next;
  }

  function openBig(s: number) {
    big = s;
    if (!sheets[s].some((it) => it.key === picked)) picked = sheets[s][0]?.key ?? null;
  }

  // Arrastrar la foto en la hoja en grande para recorrerla.
  let drag: { key: string; id: number; x: number; y: number; panX: number; panY: number; spareX: number; spareY: number } | null =
    null;

  function startDrag(e: PointerEvent, it: PrintItem) {
    picked = it.key;
    const cell = e.currentTarget as HTMLElement;
    const img = cell.querySelector("img");
    if (!img) return;
    const c = cell.getBoundingClientRect();
    const r = img.getBoundingClientRect();
    const a = adjust[it.key] ?? {};
    drag = {
      key: it.key,
      id: e.pointerId,
      x: e.clientX,
      y: e.clientY,
      panX: a.panX ?? 0,
      panY: a.panY ?? 0,
      spareX: (r.width - c.width) / 2,
      spareY: (r.height - c.height) / 2,
    };
    cell.setPointerCapture(e.pointerId);
  }

  function onDrag(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.id) return;
    const clamp = (v: number) => Math.min(Math.max(v, -1), 1);
    const change: Adjust = {};
    if (drag.spareX > 1) change.panX = clamp(drag.panX + (e.clientX - drag.x) / drag.spareX);
    if (drag.spareY > 1) change.panY = clamp(drag.panY + (e.clientY - drag.y) / drag.spareY);
    if (change.panX !== undefined || change.panY !== undefined) setAdjust(drag.key, change);
  }

  function endDrag(e: PointerEvent) {
    if (drag && e.pointerId === drag.id) drag = null;
  }

  /** Deja lista la hoja de impresión (imágenes giradas y cargadas). */
  async function preparePrint() {
    await Promise.all(items.map((it) => turnedUrl(it, turnsFor(it, perSheet, manual[it.key] ?? 0))));
    await tick();
    if (printArea) {
      // La hoja de impresión va directo en <body>: al imprimir se esconde
      // todo lo demás (app.css).
      document.body.appendChild(printArea);
      await imagesReady(printArea);
    }
  }

  /** "Imprimir": directo a la impresora elegida (en Windows). */
  async function print() {
    if (items.length === 0) return;
    if (!direct || !printer) return advanced();
    sending = true;
    printError = null;
    try {
      await preparePrint();
      await printDirect(printer, copies, colorSheets === 0);
      askPrinted = true;
    } catch (e) {
      printError = String(e);
      loadPrinters();
    } finally {
      sending = false;
    }
  }

  /** "Opciones avanzadas": el cuadro de impresión de siempre. */
  async function advanced() {
    if (items.length === 0) return;
    sending = true;
    printError = null;
    try {
      await preparePrint();
      window.print();
      askPrinted = true;
    } finally {
      sending = false;
    }
  }

  function sheetsText(n: number): string {
    return n === 1 ? "1 hoja" : `${n} hojas`;
  }

  /** "3 hojas a color", "2 hojas en blanco y negro" o "1 a color y 2 en blanco y negro". */
  function inkSummary(total: number, color: number): string {
    if (color === total) return `${sheetsText(total)} a color`;
    if (color === 0) return `${sheetsText(total)} en blanco y negro`;
    return `${color} a color y ${total - color} en blanco y negro`;
  }

  const fits: { id: Fit; label: string }[] = [
    { id: "contain", label: "Completas" },
    { id: "cover", label: "Llenar el espacio" },
  ];
  const inks: { id: Ink; label: string }[] = [
    { id: "color", label: "A color" },
    { id: "gray", label: "Blanco y negro" },
  ];
</script>

{#snippet sheetGrid(sheet: PrintItem[], s: number, large: boolean)}
  <div
    class="sheet print-grid"
    class:large
    style:grid-template-columns="repeat({grid.cols}, minmax(0, 1fr))"
    style:grid-template-rows="repeat({grid.rows}, minmax(0, 1fr))"
  >
    {#each sheet as it (it.key)}
      {#if large}
        <div
          class="print-cell cell grab"
          class:picked={picked === it.key}
          role="button"
          tabindex="0"
          aria-pressed={picked === it.key}
          aria-label={it.label}
          onpointerdown={(e) => startDrag(e, it)}
          onpointermove={onDrag}
          onpointerup={endDrag}
          onpointercancel={endDrag}
          onkeydown={(e) => {
            if (e.key === "Enter" || e.key === " ") picked = it.key;
          }}
        >
          {#if shownUrl[it.key]}<img src={shownUrl[it.key]} alt="" style={styleOf(it)} draggable="false" />{/if}
          <span class="frame"></span>
        </div>
      {:else}
        <div class="print-cell cell" class:picked={picked === it.key}>
          {#if shownUrl[it.key]}<img src={shownUrl[it.key]} alt="" style={styleOf(it)} />{/if}
          <button
            class="hit"
            aria-pressed={picked === it.key}
            aria-label={it.label}
            onclick={() => (picked = picked === it.key ? null : it.key)}
          ></button>
        </div>
      {/if}
    {/each}
  </div>
{/snippet}

{#snippet inkTag(sheet: PrintItem[])}
  {@const color = sheet.some((it) => inkOf(it) === "color")}
  <span class="ink-tag" class:gray={!color}>
    <Icon name="palette" size={18} />
    {color ? "A color" : "Blanco y negro"}
  </span>
{/snippet}

<div class="overlay">
  <div class="dialog layout" role="dialog" aria-modal="true" aria-labelledby="layout-title">
    <div class="head">
      <h2 id="layout-title"><Icon name="printer" />Acomodar e imprimir</h2>
      <button class="btn" onclick={onClose}>
        <Icon name="arrow-left" />
        Regresar
      </button>
    </div>

    {#if progress}
      <div class="busy">
        <p>Preparando archivo {Math.min(progress.done + 1, Math.max(progress.total, 1))} de {progress.total || files.length}…</p>
      </div>
    {:else if error}
      <div class="infobar" role="alert">
        <Icon name="warning" />
        <span>{error}</span>
      </div>
    {:else}
      {#if big === null}
        <div class="options">
          <div class="group" role="group" aria-label="Por hoja">
            <span class="label">Por hoja</span>
            <div class="segmented">
              {#each PER_SHEET as n (n)}
                <button class="seg" class:on={perSheet === n} aria-pressed={perSheet === n} onclick={() => (perSheet = n)}>
                  {n}
                </button>
              {/each}
            </div>
          </div>
          <div class="group" role="group" aria-label="Cómo se ven">
            <span class="label">{pickedItem ? "Cómo se ve la foto elegida" : "Cómo se ven todas"}</span>
            <div class="segmented">
              {#each fits as f (f.id)}
                {@const on = pickedItem ? fitOf(pickedItem) === f.id : fit === f.id}
                <button class="seg" class:on aria-pressed={on} onclick={() => chooseFit(f.id)}>
                  {f.label}
                </button>
              {/each}
            </div>
          </div>
          <div class="group" role="group" aria-label="Impresión">
            <span class="label">{pickedItem ? "Impresión de la foto elegida" : "Impresión de todas"}</span>
            <div class="segmented">
              {#each inks as i (i.id)}
                {@const on = pickedItem ? inkOf(pickedItem) === i.id : ink === i.id}
                <button class="seg" class:on aria-pressed={on} onclick={() => chooseInk(i.id)}>
                  {i.label}
                </button>
              {/each}
            </div>
          </div>
        </div>

        <div class="tools" role="group" aria-label="Foto elegida">
          <span class="picked-name">
            {#if pickedItem}
              {pickedItem.label}
            {:else}
              <span class="label">Toca una foto de las hojas para cambiar solo esa.</span>
            {/if}
          </span>
          {#if pickedItem}
            <button class="btn" onclick={() => (picked = null)}>
              <Icon name="x" />
              Volver a cambiar todas
            </button>
          {/if}
          <button class="btn" disabled={pickedIndex <= 0} onclick={() => move(-1)}>
            <Icon name="arrow-left" />
            Antes
          </button>
          <button class="btn" disabled={pickedIndex < 0 || pickedIndex >= items.length - 1} onclick={() => move(1)}>
            <Icon name="arrow-right" />
            Después
          </button>
          <button class="btn" disabled={!pickedItem} onclick={rotate}>
            <Icon name="arrow-clockwise" />
            Girar
          </button>
          <button class="btn btn-danger" disabled={!pickedItem} onclick={remove}>
            <Icon name="trash" />
            Quitar
          </button>
        </div>
      {/if}

      {#if big !== null && sheets[big]}
        <div class="bigview">
          <div class="bigsheet">
            {@render sheetGrid(sheets[big], big, true)}
          </div>
          <div class="side">
            <div class="side-head">
              <strong>Hoja {big + 1} de {sheets.length}</strong>
              {@render inkTag(sheets[big])}
            </div>
            <div class="nav">
              <button class="btn" disabled={big <= 0} onclick={() => openBig(big! - 1)}>
                <Icon name="caret-left" />
                Anterior
              </button>
              <button class="btn" disabled={big >= sheets.length - 1} onclick={() => openBig(big! + 1)}>
                Siguiente
                <Icon name="caret-right" />
              </button>
            </div>
            {#if pickedItem && sheets[big].some((it) => it.key === picked)}
              {@const it = pickedItem}
              {@const size = sizeOf(it)}
              <span class="picked-name">{it.label}</span>
              <div class="group" role="group" aria-label="Cómo se ve">
                <span class="label">Cómo se ve</span>
                <div class="segmented">
                  {#each fits as f (f.id)}
                    <button class="seg" class:on={fitOf(it) === f.id} aria-pressed={fitOf(it) === f.id} onclick={() => chooseFit(f.id)}>
                      {f.label}
                    </button>
                  {/each}
                </div>
              </div>
              <div class="group" role="group" aria-label="Impresión">
                <span class="label">Impresión</span>
                <div class="segmented">
                  {#each inks as i (i.id)}
                    <button class="seg" class:on={inkOf(it) === i.id} aria-pressed={inkOf(it) === i.id} onclick={() => chooseInk(i.id)}>
                      {i.label}
                    </button>
                  {/each}
                </div>
              </div>
              <div class="group">
                <span class="label">Tamaño de la foto</span>
                <div class="size-row">
                  <button class="btn icon-only" aria-label="Más chica" onclick={() => setSize(it, size - 0.05)}>
                    <Icon name="magnifying-glass-minus" />
                  </button>
                  <input
                    type="range"
                    min="0"
                    max={MAX_SIZE}
                    step="0.01"
                    value={size}
                    aria-label="Tamaño de la foto"
                    oninput={(e) => setSize(it, Number((e.currentTarget as HTMLInputElement).value))}
                  />
                  <button class="btn icon-only" aria-label="Más grande" onclick={() => setSize(it, size + 0.05)}>
                    <Icon name="magnifying-glass-plus" />
                  </button>
                </div>
                <div class="size-marks">
                  <button class="btn" onclick={() => setSize(it, 0)}>Completa</button>
                  <button class="btn" onclick={() => setSize(it, 1)}>Llena el espacio</button>
                </div>
              </div>
              <p class="hint">
                <Icon name="info" size={20} />
                <span>Arrastra la foto con el mouse para recorrerla y escoger qué parte se corta.</span>
              </p>
              <div class="nav">
                <button class="btn" onclick={() => center(it)}>
                  <Icon name="crosshair-simple" />
                  Centrar
                </button>
                <button class="btn" onclick={rotate}>
                  <Icon name="arrow-clockwise" />
                  Girar
                </button>
              </div>
            {:else}
              <p class="label">Toca una foto de esta hoja para acomodarla.</p>
            {/if}
            <button class="btn btn-primary done" onclick={() => (big = null)}>
              <Icon name="check" />
              Listo, ver todas las hojas
            </button>
          </div>
        </div>
      {:else}
        <div class="preview">
          {#if items.length === 0}
            <p class="label">Quitaste todas. Regresa para elegir otros archivos.</p>
          {/if}
          {#each sheets as sheet, s (s)}
            <div class="sheet-box">
              <div class="sheet-wrap">
                {@render sheetGrid(sheet, s, false)}
                <button class="expand" title="Ver en grande" aria-label="Ver la hoja {s + 1} en grande" onclick={() => openBig(s)}>
                  <Icon name="arrows-out" size={22} />
                </button>
              </div>
              <span class="sheet-label">
                <span class="label">Hoja {s + 1}</span>
                {@render inkTag(sheet)}
              </span>
            </div>
          {/each}
        </div>
      {/if}
    {/if}

    {#if printError}
      <div class="infobar" role="alert">
        <Icon name="warning" />
        <span>{printError}</span>
      </div>
    {/if}

    <div class="foot">
      <div class="summary">
        <span class="count">{inkSummary(sheets.length, colorSheets)}</span>
        {#if sheets.length > 0 && colorSheets === 0}
          <span class="label">
            {direct
              ? "Se imprime en blanco y negro para no gastar tinta de color."
              : 'En el cuadro de impresión elige también "Blanco y negro" para no gastar tinta de color.'}
          </span>
        {/if}
        {#if direct && printerWarning(printerNow)}
          <span class="label printer-warn">
            <Icon name="warning" size={20} />
            {printerWarning(printerNow)}
          </span>
        {/if}
      </div>
      <div class="send">
        {#if printers?.supported}
          <DevicePicker
            label="Impresora"
            up
            options={printers.devices.map(printerOption)}
            chosen={printer}
            loading={printersLoading}
            disabled={sending}
            emptyText="No se encontró ninguna impresora"
            onChoose={(id) => (printer = id)}
            onRefresh={loadPrinters}
          />
          <div class="copies" role="group" aria-label="Copias">
            <span class="label">Copias</span>
            <div class="stepper">
              <button class="btn icon-only" aria-label="Una copia menos" disabled={copies <= 1 || sending} onclick={() => (copies -= 1)}>
                <Icon name="minus" />
              </button>
              <span class="n">{copies}</span>
              <button class="btn icon-only" aria-label="Una copia más" disabled={copies >= 99 || sending} onclick={() => (copies += 1)}>
                <Icon name="plus" />
              </button>
            </div>
          </div>
        {/if}
        <div class="go">
          <button class="btn btn-primary" disabled={progress !== null || items.length === 0 || sending || (printers?.supported && printersLoading && !printer)} onclick={print}>
            <Icon name="printer" />
            {#if sending}
              {direct ? "Mandando a imprimir…" : "Abriendo…"}
            {:else}
              Imprimir {sheetsText(sheets.length)}{direct && copies > 1 ? `, ${copies} copias` : ""}
            {/if}
          </button>
          {#if direct}
            <button class="advanced" disabled={progress !== null || items.length === 0 || sending} onclick={advanced}>
              <Icon name="sliders-horizontal" size={20} />
              Opciones avanzadas
            </button>
          {/if}
        </div>
      </div>
    </div>
  </div>
</div>

{#if askPrinted}
  <div class="overlay">
    <div class="dialog ask" role="alertdialog" aria-modal="true" aria-labelledby="ask-title">
      <h2 id="ask-title"><Icon name="printer" />¿Salieron bien las hojas?</h2>
      <p>
        Si ya salieron, {files.length === 1 ? "el archivo pasa" : `los ${files.length} archivos pasan`} a "Ya impresos"
        y dejan de estar en "Por imprimir".
      </p>
      <div class="ask-actions">
        <button class="btn" onclick={() => (askPrinted = false)}>
          <Icon name="arrow-left" />
          No, volver a acomodar
        </button>
        <button class="btn btn-primary" onclick={onPrinted}>
          <Icon name="check" />
          Sí, ya salieron
        </button>
      </div>
    </div>
  </div>
{/if}

<!-- Lo que se manda a la impresora: las mismas hojas, del tamaño de la hoja. -->
{#if !progress && items.length > 0}
  <div class="print-area" bind:this={printArea}>
    {#each sheets as sheet, s (s)}
      <div
        class="print-sheet print-grid"
        style:grid-template-columns="repeat({grid.cols}, minmax(0, 1fr))"
        style:grid-template-rows="repeat({grid.rows}, minmax(0, 1fr))"
      >
        {#each sheet as it (it.key)}
          <div class="print-cell">
            {#if shownUrl[it.key]}<img src={shownUrl[it.key]} alt="" style={styleOf(it)} />{/if}
          </div>
        {/each}
      </div>
    {/each}
  </div>
{/if}

<style>
  .layout {
    display: flex;
    flex-direction: column;
    width: min(1300px, 100%);
    height: calc(100vh - 2 * var(--space-5));
    gap: var(--space-3);
  }
  .head,
  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .head h2 {
    margin: 0;
  }
  .layout .head h2 :global(.icon) {
    color: var(--color-accent);
  }
  .head .btn :global(.icon),
  .tools .btn:not(.btn-danger) :global(.icon) {
    color: var(--color-accent);
  }
  .tools .btn-danger :global(.icon) {
    color: var(--color-destructive);
  }
  .busy {
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: center;
  }
  .options {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-5);
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .segmented {
    display: flex;
  }
  .seg {
    min-width: 64px;
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    background: var(--color-card);
    color: var(--color-foreground);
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
  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-gap);
  }
  .picked-name {
    flex: 1;
    min-width: 200px;
    overflow-wrap: anywhere;
  }
  .preview {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    align-content: flex-start;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-4);
    overflow-y: auto;
    border-radius: var(--radius-control);
    background: var(--color-muted);
  }
  .sheet-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-1);
  }
  .sheet {
    display: grid;
    gap: 4px;
    /* Hoja carta en chiquito (8.5 × 11). */
    width: 230px;
    height: 298px;
    min-height: 0;
    padding: 8px;
    background: #ffffff;
    box-shadow: var(--shadow-card);
  }
  .cell {
    position: relative;
  }
  .hit {
    position: absolute;
    inset: 0;
    padding: 0;
    border: 3px solid transparent;
    background: transparent;
  }
  .cell.picked .hit {
    border-color: var(--color-accent);
    background: rgba(15, 108, 189, 0.12);
  }
  .count {
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
  }
  .sheet-wrap {
    position: relative;
  }
  .expand {
    position: absolute;
    top: -12px;
    right: -12px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 44px;
    height: 44px;
    padding: 0;
    border: 1px solid var(--color-border);
    border-radius: 50%;
    background: var(--color-card);
    color: var(--color-accent);
    box-shadow: var(--shadow-card);
  }
  .expand:hover {
    border-color: var(--color-accent);
  }
  .sheet-label,
  .side-head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .ink-tag {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    border-radius: var(--radius-control);
    background: #ebf3fc;
    color: var(--color-accent);
    font-size: var(--text-label);
    font-weight: var(--weight-semibold);
  }
  .ink-tag.gray {
    background: #e6e6e6;
    color: #242424;
  }
  .bigview {
    display: flex;
    flex: 1;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-4);
    border-radius: var(--radius-control);
    background: var(--color-muted);
  }
  .bigsheet {
    display: flex;
    flex: 1;
    justify-content: center;
    min-width: 0;
    min-height: 0;
  }
  .sheet.large {
    width: auto;
    max-width: 100%;
    height: 100%;
    aspect-ratio: 230 / 298;
    padding: 3.5%;
    gap: 6px;
  }
  .grab {
    cursor: grab;
    touch-action: none;
  }
  .grab:active {
    cursor: grabbing;
  }
  .frame {
    position: absolute;
    inset: 0;
    border: 3px solid transparent;
    pointer-events: none;
  }
  .cell.picked .frame {
    border-color: var(--color-accent);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    width: 380px;
    flex: none;
    overflow-y: auto;
  }
  .side .btn :global(.icon),
  .nav .btn :global(.icon) {
    color: var(--color-accent);
  }
  .side .btn-primary :global(.icon) {
    color: inherit;
  }
  .nav {
    display: flex;
    gap: var(--space-gap);
  }
  .nav .btn {
    flex: 1;
    padding: 0 var(--space-2);
  }
  .side .seg {
    flex: 1;
    padding: 0 var(--space-2);
  }
  .side .segmented {
    width: 100%;
  }
  .size-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .size-row input {
    flex: 1;
    min-width: 0;
    accent-color: var(--color-accent);
  }
  .icon-only {
    padding: 0 var(--space-2);
  }
  .size-marks {
    display: flex;
    gap: var(--space-gap);
  }
  .size-marks .btn {
    flex: 1;
    padding: 0 var(--space-2);
  }
  .hint {
    display: flex;
    gap: var(--space-2);
    margin: 0;
  }
  .hint :global(.icon) {
    color: var(--color-accent);
  }
  .done {
    margin-top: auto;
  }
  .summary {
    display: flex;
    flex-direction: column;
    flex: 1 1 260px;
    gap: 2px;
    min-width: 0;
  }
  .printer-warn {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--color-warning-ink);
  }
  .printer-warn :global(.icon) {
    color: var(--color-warning-icon);
  }
  .send {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: flex-end;
    gap: var(--space-3);
  }
  .send > :global(.picker) {
    flex: 0 1 440px;
    min-width: 300px;
  }
  .copies {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .copies .label {
    font-size: var(--text-label);
  }
  .stepper {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
  .stepper .n {
    min-width: 2.5ch;
    text-align: center;
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
  }
  .go {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: var(--space-1);
  }
  .advanced {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-1);
    padding: var(--space-1);
    border: none;
    background: none;
    color: var(--color-accent);
    font: inherit;
    font-size: var(--text-label);
    text-decoration: underline;
    cursor: pointer;
  }
  .advanced:disabled {
    color: var(--color-muted-foreground);
    cursor: default;
  }
  .ask {
    width: min(640px, 100%);
  }
  .ask h2 {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
  }
  .ask h2 :global(.icon),
  .ask-actions .btn:not(.btn-primary) :global(.icon) {
    color: var(--color-accent);
  }
  .ask-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: var(--space-gap);
  }

  /* Pantallas chicas (D55) */
  @media screen and (max-height: 740px) {
    /* Impresora, copias e "Imprimir" en un solo renglón: más espacio para las hojas */
    .send {
      flex-wrap: nowrap;
    }
    .go .btn {
      white-space: nowrap;
    }
    /* Hoja en grande: controles en dos columnas, para verlos todos sin bajar */
    .side {
      display: grid;
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
      align-content: start;
      align-items: center;
      width: 620px;
    }
    .side .seg {
      flex: auto;
      white-space: nowrap;
    }
    .side > .picked-name,
    .side > .hint,
    .side > .label,
    .side > .group:has(.size-row) {
      grid-column: 1 / -1;
    }
  }
</style>
