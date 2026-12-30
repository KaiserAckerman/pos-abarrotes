<script lang="ts">
  // "Elegir productos" de una etiqueta (D56): se busca "coca", se marcan
  // todos los que salen y se guardan de una vez. Con el lector, cada código
  // escaneado marca su producto.
  import { onMount } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import Icon from "./Icon.svelte";
  import { tagProducts, tagSetProducts, type Tag, type TagProduct } from "../api";
  import { sound } from "../utils/sound";

  let {
    tag,
    onDone,
    onClose,
  }: { tag: Tag; onDone: (message: string) => void; onClose: () => void } = $props();

  let input: HTMLInputElement;
  let query = $state("");
  let products = $state<TagProduct[] | null>(null);
  let onlyTagged = $state(false);
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);
  let busy = $state(false);
  /** Cuántos la llevaban al abrir. */
  let initialCount = $state(0);
  /** Lo que se cambió y todavía no se guarda: id → la llevará o no. Sigue
      aquí aunque se busque otra cosa. */
  const changes = new SvelteMap<number, boolean>();

  let adding = $derived([...changes.values()].filter((v) => v).length);
  let removing = $derived(changes.size - adding);
  let count = $derived(initialCount + adding - removing);
  const marked = (p: TagProduct) => changes.get(p.id) ?? p.tagged;
  let shown = $derived((products ?? []).filter((p) => !onlyTagged || p.tagged || changes.get(p.id)));
  let allMarked = $derived(shown.length > 0 && shown.every(marked));

  function mark(p: TagProduct, on: boolean) {
    if (on === p.tagged) changes.delete(p.id);
    else changes.set(p.id, on);
  }

  /** Se está buscando: "Marcar los que salen" espera, para no marcar la
      lista de antes. */
  let searching = $state(true);
  let seq = 0;
  $effect(() => {
    const text = query;
    const mine = ++seq;
    searching = true;
    const timer = setTimeout(async () => {
      try {
        const found = await tagProducts(tag.id, text);
        if (mine === seq) products = found;
      } catch (e) {
        if (mine === seq) error = String(e);
      }
      if (mine === seq) searching = false;
    }, 150);
    return () => clearTimeout(timer);
  });

  /** El lector manda el código y Enter: marca el producto y sigue con otro. */
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const code = query.trim();
    if (!/^\d+$/.test(code)) return;
    note = null;
    try {
      const found = (await tagProducts(tag.id, code)).find((p) => p.barcode === code);
      if (found) {
        mark(found, true);
        sound.ok();
        note = `Se marcó ${found.name}.`;
      } else {
        note = `El código ${code} no está registrado.`;
      }
      query = "";
    } catch (e) {
      error = String(e);
    }
  }

  async function save() {
    if (busy || changes.size === 0) return;
    busy = true;
    error = null;
    const ids = (on: boolean) => [...changes].filter(([, v]) => v === on).map(([id]) => id);
    try {
      await tagSetProducts(tag.id, ids(true), ids(false));
      sound.done();
      onDone(`${tag.name}: ${count === 1 ? "1 producto lleva" : `${count} productos llevan`} esta etiqueta.`);
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  onMount(async () => {
    input.focus();
    try {
      initialCount = (await tagProducts(tag.id, "")).filter((p) => p.tagged).length;
    } catch (e) {
      error = String(e);
    }
  });
</script>

<header class="top">
  <h1>Productos con la etiqueta {tag.name}</h1>
  <button class="btn" onclick={onClose}>
    <Icon name="arrow-left" />
    {changes.size > 0 ? "Regresar sin guardar" : "Regresar"}
  </button>
</header>

<form class="search" onsubmit={submit}>
  <label class="search-label" for="tag-search"><Icon name="magnifying-glass" /></label>
  <input
    id="tag-search"
    bind:this={input}
    bind:value={query}
    autocomplete="off"
    spellcheck="false"
    placeholder="Escribe parte del nombre, o escanea los productos"
  />
  {#if query}
    <button type="button" class="btn" onclick={() => ((query = ""), input.focus())}>
      <Icon name="x" size={24} />
      Borrar
    </button>
  {/if}
</form>

<div class="bar">
  <button class="btn medium" disabled={searching || shown.length === 0} onclick={() => { const on = !allMarked; shown.forEach((p) => mark(p, on)); }}>
    <Icon name={allMarked ? "x" : "list-checks"} />
    {allMarked ? "Desmarcar" : "Marcar"}
    {shown.length === 1 ? "el que sale" : `los ${shown.length} que salen`}
  </button>
  <button class="btn medium" class:selected={onlyTagged} aria-pressed={onlyTagged} onclick={() => (onlyTagged = !onlyTagged)}>
    {#if onlyTagged}<Icon name="check" />{/if}
    Ver solo los que la llevan
  </button>
  {#if note}<span class="label" role="status">{note}</span>{/if}
</div>

{#if error}
  <div class="infobar" role="alert"><Icon name="warning" /><span>{error}</span></div>
{/if}

{#if products && shown.length === 0}
  <p class="empty">
    {onlyTagged ? "Ningún producto la lleva" : "No hay productos"}{query.trim() ? ` con "${query.trim()}"` : ""}.
  </p>
{:else}
  <ul class="rows">
    {#each shown as p (p.id)}
      <li>
        <button class="row" class:selected={marked(p)} role="checkbox" aria-checked={marked(p)} onclick={() => mark(p, !marked(p))}>
          <span class="box">{#if marked(p)}<Icon name="check" size={24} />{/if}</span>
          <span class="name">{p.name}</span>
          <span class="label">{p.categoryName ?? "Sin categoría"}</span>
          <span class="label code">{p.barcode ?? "Sin código"}</span>
        </button>
      </li>
    {/each}
  </ul>
{/if}

<footer class="actions">
  <span class="label">
    {count === 1 ? "1 producto la lleva" : `${count} productos la llevan`}{#if changes.size > 0}{" "}(con lo que marcaste{adding ? `: ${adding} ${adding === 1 ? "nuevo" : "nuevos"}` : ""}{removing ? `${adding ? "," : ":"} ${removing} se ${removing === 1 ? "quita" : "quitan"}` : ""}){/if}
  </span>
  <button class="btn btn-primary" disabled={busy || changes.size === 0} onclick={save}>
    <Icon name="floppy-disk" />
    Guardar cambios
  </button>
</footer>

<style>
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .top .btn {
    flex: none;
  }
  h1 {
    margin: 0;
    font-size: var(--text-page);
    overflow-wrap: anywhere;
  }
  .search,
  .bar {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .search-label,
  .top .btn :global(.icon),
  .bar .btn :global(.icon) {
    color: var(--color-accent);
  }
  .search-label {
    display: flex;
  }
  .search input {
    flex: 1;
    min-width: 0;
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    font: inherit;
    font-size: var(--text-item);
    color: var(--color-foreground);
  }
  .search input::placeholder {
    color: var(--color-muted-foreground);
  }
  .search input:focus {
    outline: none;
    border-bottom-color: var(--color-accent);
  }
  .medium {
    min-height: var(--control-medium-height);
    padding: 0 var(--space-4);
  }
  .medium.selected {
    border-color: var(--color-accent);
    background: var(--color-accent-soft);
    color: var(--color-accent);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .empty {
    margin: auto;
    text-align: center;
    font-size: var(--text-title);
  }
  .rows {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    border-top: 1px solid var(--color-divider);
  }
  .row {
    display: grid;
    grid-template-columns: 32px minmax(0, 1fr) 180px 200px;
    align-items: center;
    gap: var(--space-4);
    width: 100%;
    min-height: var(--control-medium-height);
    padding: var(--space-1) var(--space-3);
    border: 0;
    border-bottom: 1px solid var(--color-divider);
    background: none;
    color: var(--color-foreground);
    text-align: left;
  }
  .row:hover {
    background: var(--color-muted);
  }
  .row:focus-visible {
    outline-offset: -2px;
  }
  .row.selected {
    background: var(--color-accent-soft);
  }
  .box {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-accent);
  }
  .selected .box {
    border-color: var(--color-accent);
  }
  .name {
    font-size: var(--text-item);
  }
  .selected .name {
    font-weight: var(--weight-semibold);
  }
  .code {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
    padding-top: var(--space-3);
    border-top: 1px solid var(--color-divider);
  }
  .actions .btn {
    min-width: 280px;
  }
</style>
