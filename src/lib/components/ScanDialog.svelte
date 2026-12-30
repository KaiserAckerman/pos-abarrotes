<script lang="ts">
  // "Escanear" (fase 2.6, D42): una hoja a la vez con el escáner de la
  // multifuncional. Las hojas se ven antes de guardar; "Guardar PDF" las junta
  // en un solo PDF que aparece en "Por imprimir". Arriba se elige el
  // escáner, con su estado (D46). Cada hoja se puede mover antes o después,
  // y ver en grande para girarla o recortarla. Mientras escanea, una barra
  // dice cuánto falta, calculado con lo que tardaron las hojas anteriores.
  // "Credencial (frente y vuelta)" (D51): el frente se escanea en la mitad de
  // arriba del vidrio y la vuelta en la de abajo; Rust junta las dos en la
  // misma hoja, como al volver a meter la hoja a la copiadora.
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import DevicePicker from "./DevicePicker.svelte";
  import {
    scanDiscard,
    scanEdit,
    scanMove,
    scanPage,
    scanPageBytes,
    scanPages,
    scanSave,
    scannersList,
    type DeviceList,
    type ScanColor,
    type ScanCrop,
    type ScannedPage,
    type ScannerInfo,
  } from "../api";
  import { scannerOption } from "../devices";

  let { onClose, onSaved }: { onClose: () => void; onSaved: (name: string) => void } = $props();

  let color = $state<ScanColor>("color");
  let pages = $state<ScannedPage[]>([]);
  let urls = $state<Record<string, string>>({});
  let scanning = $state(false);
  let saving = $state(false);
  let error = $state<string | null>(null);
  let confirmCancel = $state(false);
  let scanners = $state<DeviceList<ScannerInfo> | null>(null);
  let scannersLoading = $state(false);
  let scanner = $state<string | null>(null);

  /** Qué se escanea: hojas sueltas o una credencial de dos lados. */
  let kind = $state<"sheets" | "card">("sheets");
  /** Hoja con el frente de la credencial que espera su vuelta, o null. */
  let waitingBack = $state<string | null>(null);
  let backStep = $derived(kind === "card" && waitingBack !== null && pages.some((p) => p.id === waitingBack));

  function chooseKind(k: "sheets" | "card") {
    kind = k;
    waitingBack = null;
  }

  async function loadScanners() {
    scannersLoading = true;
    try {
      const list = await scannersList();
      scanners = list;
      if (!scanner || !list.devices.some((d) => d.id === scanner)) scanner = list.chosen;
    } catch {
      scanners = { supported: false, devices: [], chosen: null };
    } finally {
      scannersLoading = false;
    }
  }

  onMount(() => {
    loadScanners();
    scanPages()
      .then(show)
      .catch((e) => (error = String(e)));
    return () => {
      for (const u of Object.values(urls)) URL.revokeObjectURL(u);
    };
  });

  /** Pone la lista y carga las miniaturas que falten. */
  async function show(list: ScannedPage[]) {
    pages = list;
    for (const [id, u] of Object.entries(urls)) {
      if (!list.some((p) => p.id === id)) {
        URL.revokeObjectURL(u);
        const { [id]: _, ...rest } = urls;
        urls = rest;
      }
    }
    for (const p of list) {
      if (urls[p.id]) continue;
      try {
        const bytes = await scanPageBytes(p.id);
        urls = { ...urls, [p.id]: URL.createObjectURL(new Blob([bytes], { type: "image/jpeg" })) };
      } catch {
        // Sin miniatura; la hoja sigue en la lista.
      }
    }
  }

  // --- Cuánto falta ---

  /** Segundos que tardó una hoja, en promedio (se guarda en esta computadora). */
  const SECONDS_KEY = "pos.scanSeconds";
  function expectedSeconds(): number {
    const saved = Number(localStorage.getItem(SECONDS_KEY));
    return saved > 3 && saved < 300 ? saved : 25;
  }
  let expected = $state(25);
  let elapsed = $state(0);
  let progressTimer: ReturnType<typeof setInterval> | null = null;
  let progress = $derived(Math.min(elapsed / expected, 0.95));
  let remaining = $derived(Math.max(Math.round(expected - elapsed), 0));

  async function scan() {
    error = null;
    scanning = true;
    expected = expectedSeconds();
    elapsed = 0;
    const started = performance.now();
    progressTimer = setInterval(() => (elapsed = (performance.now() - started) / 1000), 250);
    try {
      if (backStep && waitingBack) {
        // La hoja del frente cambia: se vuelve a cargar su imagen.
        const front = waitingBack;
        const list = await scanPage(color, scanner, front);
        waitingBack = null;
        if (urls[front]) URL.revokeObjectURL(urls[front]);
        const { [front]: _, ...rest } = urls;
        urls = rest;
        await show(list);
      } else {
        const list = await scanPage(color, scanner);
        if (kind === "card") waitingBack = list[list.length - 1]?.id ?? null;
        await show(list);
      }
      const took = (performance.now() - started) / 1000;
      // Promedio que se va ajustando, para no brincar por una hoja lenta.
      localStorage.setItem(SECONDS_KEY, String(Math.round(expected * 0.5 + took * 0.5)));
    } catch (e) {
      error = String(e);
    } finally {
      if (progressTimer) clearInterval(progressTimer);
      progressTimer = null;
      scanning = false;
    }
  }

  // --- Orden y cambios de cada hoja ---

  let busy = $state(false);
  /** Hoja que se ve en grande, o null. */
  let big = $state<string | null>(null);
  let bigIndex = $derived(big ? pages.findIndex((p) => p.id === big) : -1);
  /** Recorte que se está marcando, en fracciones de la imagen. */
  let cropping = $state(false);
  let crop = $state<ScanCrop | null>(null);
  let bigImg = $state<HTMLImageElement | null>(null);
  let dragFrom: { x: number; y: number; id: number } | null = null;

  async function move(id: string, delta: number) {
    const i = pages.findIndex((p) => p.id === id);
    const j = i + delta;
    if (i < 0 || j < 0 || j >= pages.length) return;
    error = null;
    busy = true;
    try {
      const other = pages[j].id;
      const list = await scanMove(id, delta);
      // Los archivos se intercambiaron: también sus imágenes.
      const a = urls[id];
      const b = urls[other];
      urls = { ...urls, [id]: b, [other]: a };
      if (big === id) big = other;
      if (waitingBack === id) waitingBack = other;
      else if (waitingBack === other) waitingBack = id;
      await show(list);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  // --- Girar al instante ---
  // La hoja se ve girada en cuanto se toca el botón; el archivo se gira
  // después, sin que haya que esperar. Si se toca varias veces seguidas, los
  // giros se juntan en uno solo.

  /** Cuartos de vuelta que se ven pero que el archivo todavía no tiene. */
  let shownTurns = $state<Record<string, number>>({});
  /** Giros que todavía no se mandan a guardar. */
  const queuedTurns: Record<string, number> = {};
  /** Hojas cuyo giro se está guardando. */
  let rotating = $state<string[]>([]);
  let pendingRotation = $derived(rotating.length > 0 || Object.values(shownTurns).some((t) => t % 4 !== 0));

  function rotate(id: string, turns: number) {
    error = null;
    shownTurns = { ...shownTurns, [id]: ((shownTurns[id] ?? 0) + turns) % 4 };
    queuedTurns[id] = ((queuedTurns[id] ?? 0) + turns) % 4;
    if (!rotating.includes(id)) saveRotation(id);
  }

  /** Imagen nueva ya decodificada, para cambiarla sin parpadeo. */
  async function loadUrl(id: string): Promise<string> {
    const bytes = await scanPageBytes(id);
    const url = URL.createObjectURL(new Blob([bytes], { type: "image/jpeg" }));
    try {
      const img = new Image();
      img.src = url;
      await img.decode();
    } catch {
      // Se ve igual cuando cargue.
    }
    return url;
  }

  async function saveRotation(id: string) {
    rotating = [...rotating, id];
    try {
      while ((queuedTurns[id] ?? 0) % 4 !== 0) {
        const turns = queuedTurns[id];
        queuedTurns[id] = 0;
        const list = await scanEdit(id, turns, null);
        const url = await loadUrl(id);
        if (urls[id]) URL.revokeObjectURL(urls[id]);
        urls = { ...urls, [id]: url };
        shownTurns = { ...shownTurns, [id]: (((shownTurns[id] ?? 0) - turns) % 4 + 4) % 4 };
        pages = list;
      }
    } catch (e) {
      error = String(e);
      queuedTurns[id] = 0;
      shownTurns = { ...shownTurns, [id]: 0 };
    } finally {
      rotating = rotating.filter((r) => r !== id);
    }
  }

  /** Giro que se ve (CSS); en cuarto de vuelta se achica para que quepa. */
  function turnStyle(id: string, scale: number): string | undefined {
    const t = shownTurns[id] ?? 0;
    if (t === 0) return undefined;
    return `rotate(${t * 90}deg)${t % 2 === 1 ? ` scale(${scale})` : ""}`;
  }

  // Tamaño de la hoja en grande y del espacio que tiene, para el giro.
  let areaW = $state(0);
  let areaH = $state(0);
  let bodyRect = $state<DOMRectReadOnly | undefined>();
  let bigScale = $derived(
    areaW > 0 && areaH > 0 && bodyRect ? Math.min(bodyRect.width / areaH, bodyRect.height / areaW) : 1,
  );

  /** Recorta y vuelve a cargar su imagen. */
  async function edit(id: string, turns: number, area: ScanCrop | null) {
    error = null;
    busy = true;
    try {
      const list = await scanEdit(id, turns, area);
      if (urls[id]) URL.revokeObjectURL(urls[id]);
      const { [id]: _, ...rest } = urls;
      urls = rest;
      await show(list);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function openBig(id: string) {
    big = id;
    cropping = false;
    crop = null;
  }

  function fraction(e: PointerEvent) {
    const r = bigImg!.getBoundingClientRect();
    return {
      x: Math.min(Math.max((e.clientX - r.left) / r.width, 0), 1),
      y: Math.min(Math.max((e.clientY - r.top) / r.height, 0), 1),
    };
  }

  function cropStart(e: PointerEvent) {
    if (!cropping || !bigImg) return;
    const p = fraction(e);
    dragFrom = { ...p, id: e.pointerId };
    crop = { x: p.x, y: p.y, w: 0, h: 0 };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function cropMove(e: PointerEvent) {
    if (!dragFrom || e.pointerId !== dragFrom.id) return;
    const p = fraction(e);
    crop = {
      x: Math.min(dragFrom.x, p.x),
      y: Math.min(dragFrom.y, p.y),
      w: Math.abs(p.x - dragFrom.x),
      h: Math.abs(p.y - dragFrom.y),
    };
  }

  function cropEnd(e: PointerEvent) {
    if (dragFrom && e.pointerId === dragFrom.id) dragFrom = null;
  }

  async function applyCrop() {
    if (!big || !crop || crop.w < 0.05 || crop.h < 0.05) return;
    await edit(big, 0, crop);
    cropping = false;
    crop = null;
  }

  async function remove(id: string) {
    error = null;
    if (waitingBack === id) waitingBack = null;
    try {
      await show(await scanDiscard(id));
    } catch (e) {
      error = String(e);
    }
  }

  async function save() {
    error = null;
    saving = true;
    try {
      const name = await scanSave();
      onSaved(name);
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }

  async function cancel() {
    if (pages.length > 0 && !confirmCancel) {
      confirmCancel = true;
      return;
    }
    try {
      await scanDiscard(null);
    } catch {
      // Se borran la próxima vez.
    }
    onClose();
  }

  function sheetsText(n: number): string {
    return n === 1 ? "1 hoja" : `${n} hojas`;
  }
</script>

<div class="overlay">
  <div class="dialog scan" role="dialog" aria-modal="true" aria-labelledby="scan-title">
    <div class="head">
      <h2 id="scan-title"><Icon name="scan" />Escanear</h2>
      {#if scanners?.supported}
        <DevicePicker
          label="Escáner"
          options={scanners.devices.map(scannerOption)}
          chosen={scanner}
          loading={scannersLoading}
          disabled={scanning}
          emptyText="No se encontró ningún escáner"
          onChoose={(id) => (scanner = id)}
          onRefresh={loadScanners}
        />
      {/if}
      <div class="segmented" role="group" aria-label="Qué vas a escanear">
        <button class="seg" class:on={kind === "sheets"} aria-pressed={kind === "sheets"} disabled={scanning} onclick={() => chooseKind("sheets")}>
          Hojas
        </button>
        <button class="seg" class:on={kind === "card"} aria-pressed={kind === "card"} disabled={scanning} onclick={() => chooseKind("card")}>
          Credencial (frente y vuelta)
        </button>
      </div>
      <div class="segmented" role="group" aria-label="Color">
        <button class="seg" class:on={color === "color"} aria-pressed={color === "color"} disabled={scanning} onclick={() => (color = "color")}>
          A color
        </button>
        <button class="seg" class:on={color === "gray"} aria-pressed={color === "gray"} disabled={scanning} onclick={() => (color = "gray")}>
          Blanco y negro
        </button>
      </div>
    </div>

    {#if kind === "card"}
      <div class="card-hint">
        <div class="glass" aria-hidden="true">
          <span class="half" class:on={!backStep}>Frente</span>
          <span class="half" class:on={backStep}>Vuelta</span>
        </div>
        <p class="hint">
          {#if backStep}
            <strong>Paso 2 de 2.</strong> Voltea la credencial y ponla boca abajo en la <strong>mitad de abajo</strong> del vidrio.
            Cierra la tapa y toca "Escanear la vuelta". Las dos caras quedan en la misma hoja.
          {:else}
            <strong>Paso 1 de 2.</strong> Pon la credencial boca abajo en la <strong>mitad de arriba</strong> del vidrio, cierra la
            tapa y toca "Escanear el frente".
          {/if}
        </p>
      </div>
    {:else}
      <p class="hint">
        Pon la hoja boca abajo en el vidrio del escáner, cierra la tapa y toca "{pages.length === 0
          ? "Escanear hoja"
          : "Escanear otra hoja"}". Para varias hojas, escanéalas una por una y al final guarda todo en un solo PDF.
      </p>
    {/if}

    {#if error}
      <div class="infobar" role="alert">
        <Icon name="warning" />
        <span>{error}</span>
      </div>
    {/if}

    <div class="pages">
      {#each pages as p, i (p.id)}
        <figure class="page">
          <button class="shot" title="Ver en grande" aria-label="Ver la hoja {i + 1} en grande" onclick={() => openBig(p.id)}>
            {#if urls[p.id]}
              <img src={urls[p.id]} alt="Hoja {i + 1}" style:transform={turnStyle(p.id, 210 / 272)} />
            {:else}
              <span class="label">Hoja {i + 1}</span>
            {/if}
            <span class="expand"><Icon name="arrows-out" size={22} /></span>
          </button>
          {#if backStep && waitingBack === p.id}
            <div class="waiting">
              <span>Falta la vuelta</span>
              <button class="btn small" disabled={scanning} onclick={() => (waitingBack = null)}>Dejar sin vuelta</button>
            </div>
          {/if}
          <div class="caption">
            <span>Hoja {i + 1}</span>
            <button class="btn small" disabled={scanning || saving || busy || pendingRotation} onclick={() => remove(p.id)}>
              <Icon name="trash" size={22} />
              Quitar
            </button>
          </div>
          {#if pages.length > 1}
            <div class="order">
              <button class="btn small" disabled={i === 0 || scanning || saving || busy || pendingRotation} onclick={() => move(p.id, -1)}>
                <Icon name="arrow-left" size={22} />
                Antes
              </button>
              <button class="btn small" disabled={i === pages.length - 1 || scanning || saving || busy || pendingRotation} onclick={() => move(p.id, 1)}>
                Después
                <Icon name="arrow-right" size={22} />
              </button>
            </div>
          {/if}
        </figure>
      {/each}
      <button class="btn add" disabled={scanning || saving || busy} onclick={scan}>
        <Icon name="scan" size={40} />
        {#if scanning}
          <span class="progress" role="progressbar" aria-label="Escaneando" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(progress * 100)}>
            <span class="fill" style:width="{progress * 100}%"></span>
          </span>
          <span>Escaneando…</span>
          <span class="label">{remaining > 2 ? `Faltan unos ${remaining} segundos` : "Ya casi termina"}</span>
        {:else if kind === "card"}
          {backStep ? "Escanear la vuelta" : "Escanear el frente"}
        {:else}
          {pages.length === 0 ? "Escanear hoja" : "Escanear otra hoja"}
        {/if}
      </button>
    </div>

    <div class="foot">
      {#if confirmCancel}
        <span class="warn">Se van a tirar {sheetsText(pages.length)} escaneadas.</span>
        <button class="btn" onclick={() => (confirmCancel = false)}>No, seguir</button>
        <button class="btn btn-danger" onclick={cancel}>
          <Icon name="trash" />
          Sí, tirarlas
        </button>
      {:else}
        <button class="btn" disabled={scanning || saving} onclick={cancel}>
          <Icon name="x" />
          Cancelar
        </button>
        <button class="btn btn-primary" disabled={pages.length === 0 || scanning || saving || pendingRotation} onclick={save}>
          <Icon name="floppy-disk" />
          {saving ? "Guardando…" : pages.length === 0 ? "Guardar PDF" : `Guardar PDF (${sheetsText(pages.length)})`}
        </button>
      {/if}
    </div>
  </div>
</div>

{#if big && bigIndex >= 0}
  <div class="overlay">
    <div class="dialog bigview" role="dialog" aria-modal="true" aria-labelledby="big-title">
      <div class="big-head">
        <h2 id="big-title">Hoja {bigIndex + 1} de {pages.length}</h2>
        <div class="nav">
          <button class="btn" disabled={bigIndex <= 0 || busy || cropping} onclick={() => openBig(pages[bigIndex - 1].id)}>
            <Icon name="caret-left" />
            Anterior
          </button>
          <button class="btn" disabled={bigIndex >= pages.length - 1 || busy || cropping} onclick={() => openBig(pages[bigIndex + 1].id)}>
            Siguiente
            <Icon name="caret-right" />
          </button>
        </div>
      </div>
      <div class="big-body" bind:contentRect={bodyRect}>
        <div
          class="crop-area"
          bind:offsetWidth={areaW}
          bind:offsetHeight={areaH}
          style:transform={turnStyle(big, bigScale)}
          class:cropping
          onpointerdown={cropStart}
          onpointermove={cropMove}
          onpointerup={cropEnd}
          onpointercancel={cropEnd}
          role="presentation"
        >
          {#if urls[big]}
            <img bind:this={bigImg} src={urls[big]} alt="Hoja {bigIndex + 1}" draggable="false" />
          {/if}
          {#if cropping && crop && crop.w > 0 && crop.h > 0}
            <span
              class="crop-box"
              style:left="{crop.x * 100}%"
              style:top="{crop.y * 100}%"
              style:width="{crop.w * 100}%"
              style:height="{crop.h * 100}%"
            ></span>
          {/if}
        </div>
      </div>
      {#if error}
        <div class="infobar" role="alert">
          <Icon name="warning" />
          <span>{error}</span>
        </div>
      {/if}
      <div class="big-foot">
        {#if cropping}
          <span class="label grow">Arrastra sobre la hoja para marcar la parte que se queda.</span>
          <button class="btn" disabled={busy} onclick={() => ((cropping = false), (crop = null))}>
            <Icon name="x" />
            No recortar
          </button>
          <button class="btn btn-primary" disabled={busy || !crop || crop.w < 0.05 || crop.h < 0.05} onclick={applyCrop}>
            <Icon name="crop" />
            Recortar
          </button>
        {:else}
          <button class="btn" disabled={busy} onclick={() => big && rotate(big, 3)}>
            <Icon name="arrow-counter-clockwise" />
            Girar a la izquierda
          </button>
          <button class="btn" disabled={busy} onclick={() => big && rotate(big, 1)}>
            <Icon name="arrow-clockwise" />
            Girar a la derecha
          </button>
          <button class="btn" disabled={busy || pendingRotation} onclick={() => ((cropping = true), (crop = null))}>
            <Icon name="crop" />
            Recortar
          </button>
          <span class="grow"></span>
          <button class="btn btn-primary" disabled={busy} onclick={() => (big = null)}>
            <Icon name="check" />
            Listo
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .scan {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    width: min(1000px, 100%);
    max-height: calc(100vh - 2 * var(--space-5));
  }
  .head,
  .foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .foot {
    justify-content: flex-end;
  }
  .head > :global(.picker) {
    flex: 1 1 320px;
  }
  .head h2 {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin: 0;
  }
  .head h2 :global(.icon),
  .foot .btn:not(.btn-primary):not(.btn-danger) :global(.icon),
  .page .btn :global(.icon) {
    color: var(--color-accent);
  }
  .hint {
    margin: 0;
    color: var(--color-muted-foreground);
  }
  .segmented {
    display: flex;
  }
  .seg {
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
  .pages {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4);
    min-height: 0;
    padding: var(--space-4);
    overflow-y: auto;
    border-radius: var(--radius-control);
    background: var(--color-muted);
  }
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    width: 210px;
    margin: 0;
  }
  .shot {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 210px;
    height: 272px;
    padding: 0;
    border: none;
    background: #ffffff;
    box-shadow: var(--shadow-card);
    cursor: zoom-in;
  }
  .shot img {
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
  .expand {
    position: absolute;
    top: var(--space-1);
    right: var(--space-1);
    display: inline-flex;
    padding: var(--space-1);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-accent);
  }
  .order {
    display: flex;
    gap: var(--space-1);
  }
  .order .btn {
    flex: 1;
    min-width: 0;
    gap: 4px;
    padding: 0 var(--space-1);
    font-size: var(--text-label);
  }
  .progress {
    position: relative;
    display: block;
    width: 80%;
    height: 10px;
    overflow: hidden;
    border-radius: 5px;
    background: var(--color-divider);
  }
  .progress .fill {
    position: absolute;
    inset: 0 auto 0 0;
    background: var(--color-accent);
    transition: width 0.25s linear;
  }
  .bigview {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    width: min(1000px, 100%);
    height: calc(100vh - 2 * var(--space-5));
  }
  .big-head,
  .big-foot {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }
  .big-head h2 {
    margin: 0;
  }
  .nav {
    display: flex;
    gap: var(--space-2);
  }
  .big-foot .btn:not(.btn-primary) :global(.icon),
  .nav .btn :global(.icon) {
    color: var(--color-accent);
  }
  .grow {
    flex: 1;
  }
  .big-body {
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: center;
    min-height: 0;
    padding: var(--space-3);
    border-radius: var(--radius-control);
    background: var(--color-muted);
  }
  .crop-area {
    position: relative;
    display: inline-flex;
    overflow: hidden;
    max-width: 100%;
    max-height: 100%;
    touch-action: none;
  }
  .crop-area img {
    display: block;
    max-width: 100%;
    max-height: calc(100vh - 2 * var(--space-5) - 220px);
    background: #ffffff;
    box-shadow: var(--shadow-card);
    user-select: none;
  }
  .crop-area.cropping {
    cursor: crosshair;
  }
  .crop-box {
    position: absolute;
    border: 2px solid var(--color-accent);
    box-shadow: 0 0 0 9999px rgba(0, 0, 0, 0.45);
    pointer-events: none;
  }
  .caption {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-1);
  }
  .small {
    padding: 0 var(--space-2);
  }
  .add {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    width: 210px;
    height: 272px;
    border-style: dashed;
    text-align: center;
    white-space: normal;
  }
  .add :global(.icon) {
    color: var(--color-accent);
  }
  .card-hint {
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }
  /* Dibujo del vidrio: dónde va cada cara. */
  .glass {
    display: flex;
    flex: none;
    flex-direction: column;
    width: 72px;
    height: 92px;
    overflow: hidden;
    border: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
  }
  .half {
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: center;
    color: var(--color-muted-foreground);
    font-size: var(--text-label);
  }
  .half + .half {
    border-top: 1px dashed var(--color-border);
  }
  .half.on {
    background: var(--color-accent);
    color: var(--color-on-primary);
    font-weight: var(--weight-semibold);
  }
  .waiting {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-1);
    color: var(--color-accent);
    font-weight: var(--weight-semibold);
  }
  .warn {
    flex: 1;
    font-weight: var(--weight-semibold);
  }

  /* Pantallas chicas (D55) */
  @media screen and (max-height: 740px) {
    /* Todas las opciones de arriba en un solo renglón */
    .scan {
      width: min(1200px, 100%);
    }
    .head > :global(.picker) {
      flex-basis: 260px;
    }
  }
</style>
