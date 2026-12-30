<script lang="ts">
  // Productos → Etiquetas (D56): crear, cambiar nombre y quitar etiquetas, y
  // elegir de una vez qué productos lleva cada una.
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import TagNameForm from "./TagNameForm.svelte";
  import TagProducts from "./TagProducts.svelte";
  import { tagList, tagRemove, type Tag, type TagSummary } from "../api";

  let { onClose }: { onClose: () => void } = $props();

  let tags = $state<TagSummary[] | null>(null);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);
  let renaming = $state<number | null>(null);
  let removing = $state<TagSummary | null>(null);
  let picking = $state<Tag | null>(null);
  let busy = $state(false);

  async function refresh() {
    try {
      tags = await tagList();
    } catch (e) {
      error = String(e);
    }
  }

  function pick(tag: Tag) {
    message = null;
    error = null;
    renaming = null;
    picking = tag;
  }

  async function picked(text: string | null) {
    picking = null;
    message = text;
    await refresh();
  }

  async function renamed(tag: Tag) {
    renaming = null;
    message = `La etiqueta ahora se llama ${tag.name}.`;
    await refresh();
  }

  async function remove() {
    if (!removing || busy) return;
    busy = true;
    error = null;
    try {
      await tagRemove(removing.id);
      message = `Se quitó la etiqueta ${removing.name}.`;
    } catch (e) {
      error = String(e);
    }
    removing = null;
    busy = false;
    await refresh();
  }

  const productsText = (n: number) => (n === 0 ? "Sin productos" : n === 1 ? "1 producto" : `${n} productos`);

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !busy) removing = null;
  }

  onMount(refresh);
</script>

<svelte:window onkeydown={onKeydown} />

{#if picking}
  <TagProducts tag={picking} onDone={picked} onClose={() => picked(null)} />
{:else}
  <header class="top">
    <h1>Etiquetas</h1>
    <button class="btn" onclick={onClose}>
      <Icon name="arrow-left" />
      Regresar a Productos
    </button>
  </header>
  <p class="label tip">
    Sirven para ver en Reportes cuánto se vende de un grupo, como Refrescos o Coca-Cola. Un producto puede llevar varias.
  </p>

  <TagNameForm onDone={pick} />

  {#if message}
    <div class="ok" role="status"><Icon name="check-circle" /><span>{message}</span></div>
  {/if}
  {#if error}
    <div class="infobar" role="alert"><Icon name="warning" /><span>{error}</span></div>
  {/if}

  {#if tags && tags.length === 0}
    <p class="empty">
      Todavía no hay etiquetas.<br />
      <span class="label">Escribe un nombre arriba y toca "Crear etiqueta". Luego eliges qué productos la llevan.</span>
    </p>
  {:else if tags}
    <ul class="rows">
      {#each tags as t (t.id)}
        <li class="row">
          {#if renaming === t.id}
            <TagNameForm tag={t} onDone={renamed} onCancel={() => (renaming = null)} />
          {:else}
            <span class="tag-icon"><Icon name="tag" /></span>
            <div class="what">
              <span class="name">{t.name}</span>
              <span class="label">{productsText(t.productCount)}</span>
            </div>
            <button class="btn" onclick={() => pick(t)}>
              <Icon name="list-checks" />
              Elegir productos
            </button>
            <button class="btn" onclick={() => ((renaming = t.id), (message = null))}>
              <Icon name="pencil-simple" />
              Cambiar nombre
            </button>
            <button class="btn btn-danger" onclick={() => ((removing = t), (message = null))}>
              <Icon name="trash" />
              Quitar
            </button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
{/if}

{#if removing}
  <div class="overlay">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="remove-tag-title">
      <h2 id="remove-tag-title"><Icon name="warning" />Quitar etiqueta</h2>
      <p>
        ¿Quitar la etiqueta <strong>{removing.name}</strong>?
        {#if removing.productCount > 0}
          La {removing.productCount === 1 ? "lleva 1 producto" : `llevan ${removing.productCount} productos`}.
        {/if}
      </p>
      <p class="label">Los productos y las ventas no cambian. Solo dejarás de verla en Reportes.</p>
      <div class="dialog-actions">
        <button class="btn" onclick={() => (removing = null)}><Icon name="arrow-left" />No, dejarla</button>
        <button class="btn btn-danger-filled" disabled={busy} onclick={remove}><Icon name="trash" />Sí, quitar etiqueta</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  h1 {
    margin: 0;
    font-size: var(--text-page);
  }
  .tip {
    margin: 0;
  }
  .top .btn :global(.icon),
  .row > .btn:not(.btn-danger) :global(.icon),
  .tag-icon {
    color: var(--color-accent);
  }
  .tag-icon {
    display: flex;
  }
  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--color-primary);
    border-radius: var(--radius-control);
    background: var(--color-primary-soft);
    color: var(--color-primary-ink);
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
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--color-divider);
  }
  .what {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name {
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
    overflow-wrap: anywhere;
  }
</style>
