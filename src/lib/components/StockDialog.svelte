<script lang="ts">
  // Diálogo de inventario (etapa 1.4): "Llegó mercancía" y "Corregir existencia".
  // Aquí solo se captura y se muestra el antes y el después; Rust revisa,
  // calcula la diferencia y guarda el movimiento (D27).
  import { onMount, tick } from "svelte";
  import Icon from "./Icon.svelte";
  import { stockCorrect, stockReceive, type ProductDetail } from "../api";
  import { formatQty, parseQtyField } from "../utils/quantity";

  let {
    product,
    mode,
    onDone,
    onClose,
  }: {
    product: ProductDetail;
    mode: "receive" | "correct";
    onDone: (updated: ProductDetail, message: string) => void;
    onClose: () => void;
  } = $props();

  /** Motivos de corrección: botones grandes en lugar de escribir. */
  const reasons = ["Conté y no cuadraba", "Se echó a perder o caducó", "Se rompió o se perdió", "Otro motivo"];

  let qtyText = $state("");
  let reason = $state<string | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  let qtyInput: HTMLInputElement;

  /** "12 piezas" o "1.500 kg". */
  function amount(milli: number): string {
    return product.unit === "kg" ? formatQty(milli, "kg") : `${formatQty(milli, "piece")} ${milli === 1000 ? "pieza" : "piezas"}`;
  }

  let qty = $derived(qtyText.trim() ? parseQtyField(qtyText, product.unit) : null);
  /** Cómo quedaría la existencia. */
  let after = $derived(qty === null ? null : mode === "receive" ? product.stockMilli + qty : qty);
  let delta = $derived(after === null ? 0 : after - product.stockMilli);

  let actionLabel = $derived.by(() => {
    if (qty === null) return mode === "receive" ? "Sumar a la existencia" : "Corregir existencia";
    return mode === "receive" ? `Sumar ${amount(qty)}` : `Sí, dejar en ${amount(qty)}`;
  });

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    error = null;
    if (qty === null) {
      error =
        product.unit === "kg"
          ? "Escribe la cantidad en kilos, por ejemplo 2.5."
          : "Escribe la cantidad en piezas enteras, por ejemplo 12.";
      qtyInput.focus();
      return;
    }
    if (mode === "receive" && qty === 0) {
      error = "Escribe cuántos llegaron.";
      return;
    }
    if (mode === "correct" && !reason) {
      error = "Elige el motivo de la corrección.";
      return;
    }
    busy = true;
    try {
      if (mode === "receive") {
        const updated = await stockReceive(product.id, qty);
        onDone(updated, `Se sumaron ${amount(qty)}. Ahora hay ${amount(updated.stockMilli)}.`);
      } else {
        const updated = await stockCorrect(product.id, qty, reason!);
        onDone(updated, `Se corrigió la existencia. Ahora hay ${amount(updated.stockMilli)}.`);
      }
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !busy) {
      event.stopPropagation();
      onClose();
    }
  }

  onMount(async () => {
    await tick();
    qtyInput.focus();
  });
</script>

<svelte:window onkeydown={onKeydown} />

<div class="overlay">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="stock-title">
  <form class="stock" onsubmit={save}>
    <h2 id="stock-title">
      <Icon name={mode === "receive" ? "truck" : "list-checks"} />
      {mode === "receive" ? "Llegó mercancía" : "Corregir existencia"}
    </h2>
    <p class="product">
      <strong>{product.name}</strong><br />
      <span class="label">Hay ahora: {amount(product.stockMilli)}</span>
    </p>

    <label class="field">
      <span class="label">
        {mode === "receive" ? "¿Cuántos llegaron?" : "¿Cuántos hay de verdad?"}
        ({product.unit === "kg" ? "kilos" : "piezas"})
      </span>
      <input bind:this={qtyInput} bind:value={qtyText} inputmode="decimal" autocomplete="off" placeholder="0" />
    </label>

    {#if mode === "correct"}
      <fieldset class="field">
        <legend class="label">¿Por qué no cuadra?</legend>
        <div class="choices">
          {#each reasons as r (r)}
            <button type="button" class="choice" class:selected={reason === r} aria-pressed={reason === r} onclick={() => (reason = r)}>
              {#if reason === r}<Icon name="check" />{/if}
              <span>{r}</span>
            </button>
          {/each}
        </div>
      </fieldset>
    {/if}

    {#if after !== null && qty !== null && !(mode === "receive" && qty === 0)}
      <p class="preview" class:down={delta < 0}>
        Antes: {amount(product.stockMilli)}. Después: <strong>{amount(after)}</strong>
        {#if mode === "correct" && delta !== 0}
          ({delta > 0 ? `${amount(delta)} más` : `${amount(-delta)} menos`})
        {/if}
      </p>
    {/if}

    {#if error}
      <div class="infobar" role="alert">
        <Icon name="warning" />
        <span>{error}</span>
      </div>
    {/if}

    <div class="dialog-actions">
      <button type="button" class="btn" onclick={onClose}><Icon name="arrow-left" />No, regresar</button>
      <button type="submit" class="btn btn-primary" disabled={busy}><Icon name="check" />{actionLabel}</button>
    </div>
  </form>
  </div>
</div>

<style>
  .stock {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .stock h2 :global(.icon) {
    color: var(--color-accent);
  }
  .product {
    margin: 0;
    font-size: var(--text-item);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin: 0;
    padding: 0;
    border: none;
  }
  legend {
    padding: 0;
    margin-bottom: var(--space-1);
  }
  input {
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    font: inherit;
    font-size: var(--text-title);
    color: var(--color-foreground);
    background: var(--color-card);
  }
  input:focus {
    outline: none;
    border-bottom-color: var(--color-accent);
  }
  .choices {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-2);
  }
  .choice {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--control-min-height);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-foreground);
    text-align: left;
  }
  .choice:hover {
    background: var(--color-muted);
  }
  .choice.selected {
    border: 2px solid var(--color-accent);
    background: var(--color-accent-soft);
    font-weight: var(--weight-semibold);
  }
  .choice :global(.icon) {
    color: var(--color-accent);
  }
  .preview {
    margin: 0;
    font-size: var(--text-item);
  }
  .preview.down strong {
    color: var(--color-warning-icon);
  }
  .dialog-actions .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
