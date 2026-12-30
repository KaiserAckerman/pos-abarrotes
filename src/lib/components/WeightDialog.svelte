<script lang="ts">
  // Peso de un producto por kilo (etapa 1.9). Se abre solo al agregar un
  // producto por kilo a la venta, o tocando su peso en el ticket. Se teclea
  // en kilos con hasta 3 decimales ("0.750") o se toca un atajo (1/4, 1/2…).
  // Rust revisa el peso y calcula el importe.
  import Icon from "./Icon.svelte";
  import { saleSetQty, type SaleLine, type SaleView } from "../api";
  import { formatCents } from "../utils/money";
  import { formatQty, qtyToField } from "../utils/quantity";

  let {
    line,
    onClose,
    onSaved,
  }: {
    line: SaleLine;
    onClose: () => void;
    onSaved: (view: SaleView) => void;
  } = $props();

  /** Hasta 999 kg, igual que el tope de Rust. */
  const MAX_KILO_DIGITS = 3;
  const shortcuts = [
    { label: "1/4 kg", typed: "0.250" },
    { label: "1/2 kg", typed: "0.5" },
    { label: "3/4 kg", typed: "0.750" },
    { label: "1 kg", typed: "1" },
  ];

  // Empieza con el peso que ya tiene, para corregirlo.
  // svelte-ignore state_referenced_locally
  let typed = $state(qtyToField(line.qtyMilli));
  /** El primer número tecleado reemplaza el peso anterior en lugar de sumarse. */
  let fresh = $state(true);
  let busy = $state(false);
  let error = $state<string | null>(null);

  /** Texto tecleado → gramos (milésimas de kilo), sin flotantes. */
  function toMilli(text: string): number {
    const [kilos, grams = ""] = text.split(".");
    return parseInt(kilos || "0", 10) * 1000 + parseInt((grams + "000").slice(0, 3), 10);
  }

  let qtyMilli = $derived(toMilli(typed));

  function press(key: string) {
    error = null;
    if (fresh && key !== "back") typed = "";
    fresh = false;
    if (key === "back") {
      typed = typed.slice(0, -1);
      return;
    }
    const [kilos, grams] = typed.split(".");
    if (key === ".") {
      if (grams === undefined) typed = (typed || "0") + ".";
      return;
    }
    if (grams !== undefined) {
      if (grams.length < 3) typed += key;
      return;
    }
    if (kilos === "0") typed = key;
    else if (kilos.length < MAX_KILO_DIGITS) typed += key;
  }

  function shortcut(value: string) {
    error = null;
    fresh = false;
    typed = value;
  }

  async function save() {
    if (busy) return;
    if (qtyMilli <= 0) {
      error = "Escribe cuánto pesó, por ejemplo 0.250 para un cuarto de kilo.";
      return;
    }
    busy = true;
    error = null;
    try {
      onSaved(await saleSetQty(line.lineId, qtyMilli));
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }

  // Solo Escape: no se aceptan números del teclado porque el lector de
  // códigos "teclea" números y Enter, y un escaneo por error pondría un peso.
  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !busy) {
      event.preventDefault();
      onClose();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="overlay">
  <div class="dialog weight" role="dialog" aria-modal="true" aria-labelledby="weight-title">
    <h2 id="weight-title"><Icon name="scales" />¿Cuánto pesó?</h2>
    <p class="what">
      <strong>{line.name}</strong>
      <span class="label">{formatCents(line.unitPriceCents)} el kilo</span>
    </p>

    <div class="display num" aria-live="polite">{formatQty(qtyMilli, "kg")}</div>

    <div class="shortcuts">
      {#each shortcuts as s (s.label)}
        <button class="btn" class:on={!fresh && typed === s.typed} onclick={() => shortcut(s.typed)}>{s.label}</button>
      {/each}
    </div>

    <div class="pad">
      {#each ["1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "0"] as key (key)}
        <button onclick={() => press(key)}>{key}</button>
      {/each}
      <button class="erase" onclick={() => press("back")}><Icon name="backspace" />Borrar</button>
    </div>

    <div class="error" role="alert">{error ?? ""}</div>
    <div class="dialog-actions">
      <button class="btn" disabled={busy} onclick={onClose}><Icon name="arrow-left" />Regresar</button>
      <button class="btn btn-primary" disabled={busy || qtyMilli <= 0} onclick={save}>
        <Icon name="check" />Poner {formatQty(qtyMilli, "kg")}
      </button>
    </div>
  </div>
</div>

<style>
  .weight {
    max-height: 98vh;
    overflow-y: auto;
  }
  .weight h2 :global(.icon) {
    color: var(--color-accent);
  }
  .what {
    display: flex;
    flex-direction: column;
    margin: var(--space-2) 0 0;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .display {
    margin: var(--space-2) 0;
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-accent);
    border-radius: var(--radius-control);
    font-size: var(--text-display);
    font-weight: var(--weight-semibold);
    text-align: right;
    white-space: nowrap;
  }
  .shortcuts {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: var(--space-2);
    margin-bottom: var(--space-3);
  }
  .shortcuts .on {
    border-color: var(--color-accent);
    background: var(--color-accent-soft);
  }
  .pad {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-3);
  }
  .pad button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    min-height: var(--control-min-height);
    border: 1px solid #e5e5e5;
    border-radius: var(--radius-control);
    background: var(--color-muted);
    color: var(--color-foreground);
    font-size: var(--text-key);
  }
  .pad button:hover {
    background: #f0f0f0;
  }
  .pad .erase {
    font-size: var(--text-base);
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
