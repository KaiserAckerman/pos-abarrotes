<script lang="ts" module>
  /** Un aparato de la lista (impresora o escáner) ya traducido para mostrarlo. */
  export interface DeviceOption {
    id: string;
    name: string;
    /** "ok" lista, "warn" funciona con algo pendiente, "bad" no contesta. */
    tone: "ok" | "warn" | "bad";
    /** "Lista", "Sin conexión", "Sin papel"… */
    status: string;
    /** "Predeterminada", por ejemplo. */
    note?: string;
  }
</script>

<script lang="ts">
  // Elegir impresora o escáner (D46). Un botón con el aparato elegido y su
  // estado; al tocarlo se abre la lista con todos los que tiene Windows y
  // "Buscar otra vez". El estado lleva ícono y texto, no solo color.
  import Icon, { type IconName } from "./Icon.svelte";

  let {
    label,
    options,
    chosen,
    loading = false,
    disabled = false,
    up = false,
    emptyText,
    onChoose,
    onRefresh,
  }: {
    label: string;
    options: DeviceOption[];
    chosen: string | null;
    loading?: boolean;
    disabled?: boolean;
    /** La lista se abre hacia arriba (cuando el botón está abajo). */
    up?: boolean;
    emptyText: string;
    onChoose: (id: string) => void;
    onRefresh: () => void;
  } = $props();

  let open = $state(false);
  let box = $state<HTMLDivElement | null>(null);
  let current = $derived(options.find((o) => o.id === chosen) ?? null);

  const toneIcon: Record<DeviceOption["tone"], IconName> = {
    ok: "check-circle",
    warn: "warning",
    bad: "x-circle",
  };

  function choose(id: string) {
    onChoose(id);
    open = false;
  }

  function outside(e: PointerEvent) {
    if (open && box && !box.contains(e.target as Node)) open = false;
  }

  function key(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
      e.stopPropagation();
      open = false;
    }
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={key} />

<div class="picker" bind:this={box}>
  <button
    class="btn current"
    aria-haspopup="listbox"
    aria-expanded={open}
    disabled={disabled}
    onclick={() => (open = !open)}
  >
    <span class="text">
      <span class="label">{label}</span>
      <span class="name">
        {#if loading && !current}
          Buscando…
        {:else if current}
          {current.name}
        {:else}
          {emptyText}
        {/if}
      </span>
    </span>
    {#if current}
      <span class="status {current.tone}">
        <Icon name={toneIcon[current.tone]} size={20} />
        {current.status}
      </span>
    {/if}
    <Icon name="caret-down" size={22} />
  </button>

  {#if open}
    <div class="list" class:up role="listbox" aria-label={label}>
      {#if options.length === 0}
        <p class="empty">{loading ? "Buscando…" : emptyText}</p>
      {/if}
      {#each options as o (o.id)}
        <button class="row" class:on={o.id === chosen} role="option" aria-selected={o.id === chosen} onclick={() => choose(o.id)}>
          <span class="mark">{#if o.id === chosen}<Icon name="check" size={22} />{/if}</span>
          <span class="text">
            <span class="name">{o.name}</span>
            {#if o.note}<span class="label">{o.note}</span>{/if}
          </span>
          <span class="status {o.tone}">
            <Icon name={toneIcon[o.tone]} size={20} />
            {o.status}
          </span>
        </button>
      {/each}
      <button class="btn refresh" disabled={loading} onclick={onRefresh}>
        <Icon name="arrows-clockwise" />
        {loading ? "Buscando…" : "Buscar otra vez"}
      </button>
    </div>
  {/if}
</div>

<style>
  .picker {
    position: relative;
    min-width: 0;
  }
  .current {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    width: 100%;
    max-width: 520px;
    padding: var(--space-1) var(--space-3);
    text-align: left;
  }
  .current > :global(.icon:last-child) {
    color: var(--color-muted-foreground);
  }
  .text {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    line-height: 1.25;
  }
  .text .label {
    font-size: var(--text-label);
    color: var(--color-muted-foreground);
    font-weight: var(--weight-regular);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: var(--weight-semibold);
  }
  .status {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--space-1);
    padding: 2px var(--space-2);
    border-radius: var(--radius-control);
    font-size: var(--text-label);
    font-weight: var(--weight-semibold);
    white-space: nowrap;
  }
  .status.ok {
    background: var(--color-primary-soft);
    color: var(--color-primary-ink);
  }
  .status.warn {
    background: var(--color-warning-bg);
    color: var(--color-warning-ink);
  }
  .status.warn :global(.icon) {
    color: var(--color-warning-icon);
  }
  .status.bad {
    background: var(--color-destructive-soft);
    color: var(--color-destructive);
  }
  .list {
    position: absolute;
    z-index: 20;
    top: calc(100% + var(--space-1));
    left: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    width: max(100%, 420px);
    max-height: 420px;
    padding: var(--space-2);
    overflow-y: auto;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-dialog);
  }
  .list.up {
    top: auto;
    bottom: calc(100% + var(--space-1));
  }
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--control-min-height);
    padding: var(--space-1) var(--space-2);
    border: 1px solid transparent;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--color-foreground);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .row:hover {
    background: var(--color-muted);
  }
  .row.on {
    border-color: var(--color-accent);
    background: var(--color-accent-soft);
  }
  .mark {
    display: inline-flex;
    width: 22px;
    flex: none;
    color: var(--color-accent);
  }
  .empty {
    margin: 0;
    padding: var(--space-2);
    color: var(--color-muted-foreground);
  }
  .refresh {
    margin-top: var(--space-1);
  }
  .refresh :global(.icon) {
    color: var(--color-accent);
  }
</style>
