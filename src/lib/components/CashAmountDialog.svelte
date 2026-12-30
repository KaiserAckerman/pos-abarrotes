<script lang="ts">
  // Fondo de caja y entradas/salidas de efectivo (etapa 1.5, D28). Las dos
  // cosas son opcionales: si el dueño no deja fondo ni saca dinero durante
  // el día, no hace falta usarlas. Rust revisa la cantidad y la guarda.
  import Icon from "./Icon.svelte";
  import MoneyPad from "./MoneyPad.svelte";
  import { cashAddMovement, cashSetOpening, type CashOverview } from "../api";
  import { centsToInput, formatCents, parseCents } from "../utils/money";

  let {
    mode,
    initialCents = 0,
    everyDayInitial = false,
    onClose,
    onSaved,
  }: {
    /** `opening`: fondo de hoy; `in`: meter dinero; `out`: sacar dinero. */
    mode: "opening" | "in" | "out";
    initialCents?: number;
    /** El fondo de hoy es igual al de cada día. */
    everyDayInitial?: boolean;
    onClose: () => void;
    onSaved: (overview: CashOverview) => void;
  } = $props();

  // Sugerencias para no tener que escribir; la nota es opcional.
  const suggestions: Record<"in" | "out", string[]> = {
    out: ["Pago a proveedor", "Gasto de la tienda", "Retiro de dinero"],
    in: ["Cambio para la caja"],
  };

  // svelte-ignore state_referenced_locally
  let typed = $state(initialCents > 0 ? centsToInput(initialCents) : "");
  // svelte-ignore state_referenced_locally
  let everyDay = $state(everyDayInitial);
  let note = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  let amount = $derived(parseCents(typed));
  let canSave = $derived(mode === "opening" ? typed !== "" : amount > 0);

  const titles = { opening: "Fondo de caja", in: "Meter dinero a la caja", out: "Sacar dinero de la caja" };
  const icons = { opening: "coins", in: "arrow-circle-down", out: "arrow-circle-up" } as const;

  let saveLabel = $derived(
    mode === "opening"
      ? `Guardar fondo de ${formatCents(amount)}`
      : mode === "in"
        ? `Meter ${formatCents(amount)}`
        : `Sacar ${formatCents(amount)}`,
  );

  async function save() {
    if (busy || !canSave) return;
    busy = true;
    error = null;
    try {
      onSaved(mode === "opening" ? await cashSetOpening(amount, everyDay) : await cashAddMovement(mode, amount, note));
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !busy) {
      event.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="overlay">
  <div class="dialog amount" role="dialog" aria-modal="true" aria-labelledby="amount-title">
    <h2 id="amount-title"><Icon name={icons[mode]} />{titles[mode]}</h2>
    {#if mode === "opening"}
      <p class="hint">
        Dinero que se deja en la caja para dar cambio. Se suma a lo que debe haber al hacer el corte. Si no
        dejas fondo, déjalo en $0.00.
      </p>
    {:else if mode === "out"}
      <p class="hint">Dinero que sacas de la caja durante el día. Se resta de lo que debe haber al hacer el corte.</p>
    {:else}
      <p class="hint">Dinero que metes a la caja que no viene de una venta. Se suma a lo que debe haber.</p>
    {/if}

    <MoneyPad bind:typed onInput={() => (error = null)} />

    {#if mode === "opening"}
      <button class="btn toggle" class:on={everyDay} aria-pressed={everyDay} onclick={() => (everyDay = !everyDay)}>
        <Icon name={everyDay ? "check-circle" : "x-circle"} />
        {everyDay ? "Usar este fondo todos los días" : "Solo para hoy"}
      </button>
    {:else}
      <div class="notes">
        <span class="label">¿Para qué? (opcional)</span>
        <div class="chips">
          {#each suggestions[mode] as s (s)}
            <button class="btn chip" class:on={note === s} onclick={() => (note = note === s ? "" : s)}>{s}</button>
          {/each}
        </div>
        <input class="note" type="text" maxlength="120" placeholder="O escribe una nota" bind:value={note} />
      </div>
    {/if}

    <div class="error" role="alert">{error ?? ""}</div>
    <div class="dialog-actions">
      <button class="btn" disabled={busy} onclick={onClose}><Icon name="arrow-left" />Regresar</button>
      <button class="btn btn-primary" disabled={busy || !canSave} onclick={save}>
        <Icon name="check" />{saveLabel}
      </button>
    </div>
  </div>
</div>

<style>
  .amount {
    max-height: 98vh;
    overflow-y: auto;
  }
  .amount h2 :global(.icon) {
    color: var(--color-accent);
  }
  .hint {
    margin: var(--space-2) 0 0;
    color: var(--color-muted-foreground);
  }
  .toggle {
    width: 100%;
    margin-top: var(--space-3);
    justify-content: flex-start;
  }
  .toggle.on {
    border-color: var(--color-primary);
    background: var(--color-primary-soft);
    color: var(--color-primary-ink);
  }
  .notes {
    margin-top: var(--space-3);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: var(--space-1) 0 var(--space-2);
  }
  .chip.on {
    border-color: var(--color-accent);
    background: var(--color-accent-soft);
  }
  .note {
    width: 100%;
    min-height: var(--control-medium-height);
    padding: 0 var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    font: inherit;
  }
  .error {
    min-height: 28px;
    margin-top: var(--space-2);
    color: var(--color-destructive);
    font-weight: var(--weight-semibold);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
