<script lang="ts">
  // "Escanear" (fase 2.6, D42): una hoja a la vez con el escáner de la
  // multifuncional. Las hojas se ven antes de guardar; "Guardar PDF" las junta
  // en un solo PDF que aparece en "Por imprimir". Arriba se elige el
  // escáner, con su estado (D46).
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import DevicePicker from "./DevicePicker.svelte";
  import {
    scanDiscard,
    scanPage,
    scanPageBytes,
    scanPages,
    scanSave,
    scannersList,
    type DeviceList,
    type ScanColor,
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

  async function scan() {
    error = null;
    scanning = true;
    try {
      await show(await scanPage(color, scanner));
    } catch (e) {
      error = String(e);
    } finally {
      scanning = false;
    }
  }

  async function remove(id: string) {
    error = null;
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
      <div class="segmented" role="group" aria-label="Color">
        <button class="seg" class:on={color === "color"} aria-pressed={color === "color"} disabled={scanning} onclick={() => (color = "color")}>
          A color
        </button>
        <button class="seg" class:on={color === "gray"} aria-pressed={color === "gray"} disabled={scanning} onclick={() => (color = "gray")}>
          Blanco y negro
        </button>
      </div>
    </div>

    <p class="hint">
      Pon la hoja boca abajo en el vidrio del escáner, cierra la tapa y toca "{pages.length === 0
        ? "Escanear hoja"
        : "Escanear otra hoja"}". Para varias hojas, escanéalas una por una y al final guarda todo en un solo PDF.
    </p>

    {#if error}
      <div class="infobar" role="alert">
        <Icon name="warning" />
        <span>{error}</span>
      </div>
    {/if}

    <div class="pages">
      {#each pages as p, i (p.id)}
        <figure class="page">
          {#if urls[p.id]}
            <img src={urls[p.id]} alt="Hoja {i + 1}" />
          {:else}
            <span class="label">Hoja {i + 1}</span>
          {/if}
          <figcaption>
            <span>Hoja {i + 1}</span>
            <button class="btn small" disabled={scanning || saving} onclick={() => remove(p.id)}>
              <Icon name="trash" size={22} />
              Quitar
            </button>
          </figcaption>
        </figure>
      {/each}
      <button class="btn add" disabled={scanning || saving} onclick={scan}>
        <Icon name="scan" size={40} />
        {#if scanning}
          Escaneando… puede tardar hasta un minuto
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
        <button class="btn btn-primary" disabled={pages.length === 0 || scanning || saving} onclick={save}>
          <Icon name="floppy-disk" />
          {saving ? "Guardando…" : pages.length === 0 ? "Guardar PDF" : `Guardar PDF (${sheetsText(pages.length)})`}
        </button>
      {/if}
    </div>
  </div>
</div>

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
    width: 190px;
    margin: 0;
  }
  .page img {
    width: 190px;
    height: 246px;
    object-fit: contain;
    background: #ffffff;
    box-shadow: var(--shadow-card);
  }
  figcaption {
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
    width: 190px;
    height: 246px;
    border-style: dashed;
    text-align: center;
    white-space: normal;
  }
  .add :global(.icon) {
    color: var(--color-accent);
  }
  .warn {
    flex: 1;
    font-weight: var(--weight-semibold);
  }
</style>
