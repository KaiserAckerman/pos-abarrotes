<script lang="ts">
  // "Acomodar e imprimir" (fase 2.3, D38). Recibe los archivos elegidos en
  // Impresiones, los convierte en imágenes (una por foto o página de PDF) y
  // deja escoger cuántas van por hoja (1, 2, 4, 6 o 9), si se ven completas
  // o llenan su espacio, y el orden, giro y cuáles se quitan. Las hojas se
  // ven antes de imprimir. Al final abre el diálogo de impresión (impresora,
  // copias, color), con todas las hojas de una vez.
  import { onMount, tick } from "svelte";
  import Icon from "./Icon.svelte";
  import type { PrintFile } from "../api";
  import {
    PER_SHEET,
    gridOf,
    imagesReady,
    prepareItems,
    releaseItems,
    turnedUrl,
    turnsFor,
    type PerSheet,
    type PrintItem,
    type PrintProgress,
  } from "../printing";

  let { files, onClose }: { files: PrintFile[]; onClose: () => void } = $props();

  type Fit = "contain" | "cover";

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
  let picked = $state<string | null>(null);
  let printArea = $state<HTMLDivElement | null>(null);
  let sending = $state(false);

  let grid = $derived(gridOf(perSheet));
  let sheets = $derived.by(() => {
    const out: PrintItem[][] = [];
    for (let i = 0; i < items.length; i += perSheet) out.push(items.slice(i, i + perSheet));
    return out;
  });
  let pickedIndex = $derived(picked ? items.findIndex((it) => it.key === picked) : -1);
  let pickedItem = $derived(pickedIndex >= 0 ? items[pickedIndex] : null);

  onMount(() => {
    (async () => {
      try {
        all = await prepareItems(files, (p) => (progress = p));
        items = [...all];
        progress = null;
      } catch {
        error = 'No se pudieron preparar los archivos. Prueba con "Abrir".';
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
  }

  function remove() {
    if (pickedIndex < 0) return;
    const next = items.filter((_, i) => i !== pickedIndex);
    picked = next[Math.min(pickedIndex, next.length - 1)]?.key ?? null;
    items = next;
  }

  async function print() {
    if (items.length === 0) return;
    sending = true;
    try {
      // Espera a que estén listas todas las imágenes giradas.
      await Promise.all(items.map((it) => turnedUrl(it, turnsFor(it, perSheet, manual[it.key] ?? 0))));
      await tick();
      if (printArea) {
        // La hoja de impresión va directo en <body>: al imprimir se esconde
        // todo lo demás (app.css).
        document.body.appendChild(printArea);
        await imagesReady(printArea);
      }
      window.print();
    } finally {
      sending = false;
    }
  }

  function sheetsText(n: number): string {
    return n === 1 ? "1 hoja" : `${n} hojas`;
  }

  const fits: { id: Fit; label: string }[] = [
    { id: "contain", label: "Completas" },
    { id: "cover", label: "Llenar el espacio" },
  ];
</script>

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
          <span class="label">Cómo se ven</span>
          <div class="segmented">
            {#each fits as f (f.id)}
              <button class="seg" class:on={fit === f.id} aria-pressed={fit === f.id} onclick={() => (fit = f.id)}>
                {f.label}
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
            <span class="label">Toca una foto de las hojas para moverla, girarla o quitarla.</span>
          {/if}
        </span>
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

      <div class="preview">
        {#if items.length === 0}
          <p class="label">Quitaste todas. Regresa para elegir otros archivos.</p>
        {/if}
        {#each sheets as sheet, s (s)}
          <div class="sheet-box">
            <div
              class="sheet print-grid"
              style:grid-template-columns="repeat({grid.cols}, minmax(0, 1fr))"
              style:grid-template-rows="repeat({grid.rows}, minmax(0, 1fr))"
            >
              {#each sheet as it (it.key)}
                <div class="print-cell cell" class:picked={picked === it.key}>
                  {#if shownUrl[it.key]}
                    <img src={shownUrl[it.key]} alt="" style:object-fit={fit} />
                  {/if}
                  <button
                    class="hit"
                    aria-pressed={picked === it.key}
                    aria-label={it.label}
                    onclick={() => (picked = picked === it.key ? null : it.key)}
                  ></button>
                </div>
              {/each}
            </div>
            <span class="label">Hoja {s + 1}</span>
          </div>
        {/each}
      </div>
    {/if}

    <div class="foot">
      <span class="count">{sheetsText(sheets.length)}</span>
      <button class="btn btn-primary" disabled={progress !== null || items.length === 0 || sending} onclick={print}>
        <Icon name="printer" />
        {sending ? "Abriendo…" : `Imprimir ${sheetsText(sheets.length)}`}
      </button>
    </div>
  </div>
</div>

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
            {#if shownUrl[it.key]}<img src={shownUrl[it.key]} alt="" style:object-fit={fit} />{/if}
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
</style>
