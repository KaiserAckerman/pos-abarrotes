<script lang="ts">
  // Crear una etiqueta o cambiarle el nombre (D56). Rust revisa si ya hay una
  // igual o parecida; aquí se ofrece usar esa para no terminar con dos.
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { tagSave, type Tag } from "../api";

  let {
    tag = null,
    onDone,
    onCancel,
  }: {
    /** Etiqueta a la que se le cambia el nombre; null para crear una. */
    tag?: Tag | null;
    /** La etiqueta guardada, o la que ya existía si se eligió usar esa. */
    onDone: (tag: Tag) => void;
    onCancel?: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let name = $state(tag?.name ?? "");
  let input: HTMLInputElement;
  let busy = $state(false);
  let error = $state<string | null>(null);
  /** Una etiqueta igual o parecida que ya existe. */
  let found = $state<{ tag: Tag; same: boolean } | null>(null);

  async function save(force = false) {
    if (busy) return;
    busy = true;
    error = null;
    found = null;
    try {
      const saved = await tagSave(tag?.id ?? null, name, force);
      if (saved.result === "saved") {
        name = "";
        onDone(saved.tag);
      } else {
        found = saved;
      }
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function use(existing: Tag) {
    name = "";
    found = null;
    onDone(existing);
  }

  // No es un <form> porque también va dentro del formulario de producto:
  // Enter guarda la etiqueta, no el producto.
  function onKey(event: KeyboardEvent) {
    if (event.key !== "Enter") return;
    event.preventDefault();
    save();
  }

  onMount(() => input.focus());
</script>

<div class="tag-form">
  <div class="line">
    <input
      bind:this={input}
      bind:value={name}
      oninput={() => ((found = null), (error = null))}
      onkeydown={onKey}
      maxlength="30"
      autocomplete="off"
      spellcheck="false"
      aria-label="Nombre de la etiqueta"
      placeholder="Ejemplo: Refrescos"
    />
    <button type="button" class="btn" disabled={busy || !name.trim()} onclick={() => save()}>
      <Icon name={tag ? "floppy-disk" : "plus"} />
      {tag ? "Guardar nombre" : "Crear etiqueta"}
    </button>
    {#if onCancel}
      <button type="button" class="btn" onclick={onCancel}>
        <Icon name="x" />
        {tag ? "Dejarlo igual" : "No crear"}
      </button>
    {/if}
  </div>
  {#if error}
    <div class="infobar" role="alert"><Icon name="warning" /><span>{error}</span></div>
  {:else if found}
    <div class="infobar" role="alert">
      <Icon name="warning" />
      <span>
        {#if found.same}
          Ya existe la etiqueta <strong>{found.tag.name}</strong>.{tag ? " Escribe otro nombre." : ""}
        {:else}
          Ya existe una muy parecida: <strong>{found.tag.name}</strong>.
        {/if}
      </span>
      {#if !tag}
        <button type="button" class="btn small" onclick={() => found && use(found.tag)}>Usar {found.tag.name}</button>
      {/if}
      {#if !found.same}
        <button type="button" class="btn small" onclick={() => save(true)}>
          {tag ? "Guardar" : "Crear"} "{name.trim()}" de todos modos
        </button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .tag-form {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    width: 100%;
  }
  .line {
    display: flex;
    gap: var(--space-3);
  }
  input {
    flex: 1;
    min-width: 0;
    max-width: 520px;
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    font: inherit;
    font-size: var(--text-item);
    color: var(--color-foreground);
    background: var(--color-card);
  }
  input::placeholder {
    color: var(--color-muted-foreground);
  }
  input:focus {
    outline: none;
    border-bottom-color: var(--color-accent);
  }
  .line .btn {
    flex: none;
  }
  .line .btn :global(.icon) {
    color: var(--color-accent);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .infobar span {
    flex: 1;
  }
  .small {
    flex: none;
    min-height: var(--control-small-height);
    padding: 0 var(--space-4);
    font-size: var(--text-label);
  }
</style>
