<script lang="ts">
  // Cobro en efectivo en dos pasos (04-guia-ui-ux.md, prototipo v2):
  // 1) ¿Con cuánto te pagaron? (billetes, "Exacto" o teclado numérico)
  // 2) Entrega de cambio, en grande, y "Terminar venta".
  // Rust revisa que alcance, calcula el cambio y guarda la venta; aquí solo
  // se captura el dinero recibido y se muestra.
  import Icon from "./Icon.svelte";
  import { salePayCash, type CashResult } from "../api";
  import { centsToInput, formatCents, parseCents } from "../utils/money";

  let {
    totalCents,
    onClose,
    onPaid,
  }: {
    totalCents: number;
    onClose: () => void;
    onPaid: (result: CashResult) => void;
  } = $props();

  const bills = [2000, 5000, 10000, 20000, 50000];
  /** Hasta $99,999.99: más dígitos se ignoran. */
  const MAX_PESO_DIGITS = 5;

  let step = $state<"amount" | "change">("amount");
  let typed = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);

  let received = $derived(parseCents(typed));
  let enough = $derived(received >= totalCents);
  // Solo para mostrarlo; el cambio que vale es el que calcula Rust al guardar.
  let change = $derived(received - totalCents);

  function press(key: string) {
    error = null;
    if (key === "back") {
      typed = typed.slice(0, -1);
      return;
    }
    const [pesos, cents] = typed.split(".");
    if (key === ".") {
      if (cents === undefined) typed = (typed || "0") + ".";
      return;
    }
    if (cents !== undefined) {
      if (cents.length < 2) typed += key;
      return;
    }
    if (pesos === "0") typed = key;
    else if (pesos.length < MAX_PESO_DIGITS) typed += key;
  }

  function setAmount(cents: number) {
    error = null;
    typed = centsToInput(cents);
  }

  async function finish() {
    if (busy) return;
    busy = true;
    error = null;
    try {
      onPaid(await salePayCash(received));
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    // Solo Escape: el teclado de la PC no captura dinero aquí para que un
    // escaneo accidental (números + Enter) no cobre una venta.
    if (event.key === "Escape" && !busy) {
      event.preventDefault();
      if (step === "change") step = "amount";
      else onClose();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="overlay">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="cash-title">
    {#if step === "amount"}
      <h2 id="cash-title"><Icon name="money" />Cobro en efectivo</h2>
      <p class="question">
        Total <strong class="num">{formatCents(totalCents)}</strong>. ¿Con cuánto te pagaron?
      </p>
      <div class="display num" aria-live="polite">{formatCents(received)}</div>

      <div class="bills">
        {#each bills as bill (bill)}
          <button class="btn" onclick={() => setAmount(bill)}>${bill / 100}</button>
        {/each}
        <button class="btn exact" onclick={() => setAmount(totalCents)}>Exacto</button>
      </div>

      <div class="pad">
        {#each ["1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "0"] as key (key)}
          <button onclick={() => press(key)}>{key}</button>
        {/each}
        <button class="erase" onclick={() => press("back")}><Icon name="backspace" />Borrar</button>
      </div>

      <div class="error" role="alert">
        {#if error}{error}{:else if typed && !enough}Falta {formatCents(totalCents - received)}{/if}
      </div>
      <div class="actions">
        <button class="btn" onclick={onClose}><Icon name="arrow-left" />Regresar</button>
        <button class="btn btn-primary" disabled={!enough} onclick={() => (step = "change")}>Ver cambio</button>
      </div>
    {:else}
      <h2 id="cash-title"><Icon name="money" />Cambio</h2>
      <div class="big">
        <div class="give">Entrega de cambio</div>
        <div class="change num">{formatCents(change)}</div>
        <div class="detail num">Recibido {formatCents(received)}, total {formatCents(totalCents)}</div>
      </div>
      <div class="error" role="alert">{error ?? ""}</div>
      <div class="actions">
        <button class="btn" disabled={busy} onclick={() => (step = "amount")}>
          <Icon name="arrow-left" />Corregir
        </button>
        <button class="btn btn-primary finish" disabled={busy} onclick={finish}>
          <Icon name="check" />Terminar venta
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 10;
    display: grid;
    place-items: center;
    padding: var(--space-3);
    background: rgba(0, 0, 0, 0.4);
  }
  .dialog {
    width: min(700px, 100%);
    max-height: 98vh;
    overflow-y: auto;
    padding: var(--space-4) var(--space-5);
    border-radius: var(--radius-card);
    background: var(--color-card);
    box-shadow: var(--shadow-dialog);
  }
  h2 {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: 0;
    font-size: var(--text-dialog);
    font-weight: var(--weight-semibold);
  }
  h2 :global(.icon) {
    color: var(--color-accent);
  }
  .question {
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
  .bills {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: var(--space-3);
    margin-bottom: var(--space-3);
  }
  .bills .btn {
    padding: 0;
    font-size: var(--text-item);
  }
  .bills .exact {
    font-size: 19px;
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
  .big {
    padding: var(--space-2) 0;
    text-align: center;
  }
  .give {
    font-size: var(--text-title);
  }
  .change {
    color: var(--color-primary-ink);
    font-size: var(--text-change);
    font-weight: var(--weight-semibold);
    line-height: 1.05;
    white-space: nowrap;
  }
  .detail {
    color: var(--color-muted-foreground);
  }
  .actions {
    display: flex;
    gap: var(--space-3);
    margin-top: var(--space-3);
  }
  .actions .btn {
    flex: 1;
  }
  .actions .finish {
    min-height: var(--control-pay-height);
    font-size: var(--text-pay);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
