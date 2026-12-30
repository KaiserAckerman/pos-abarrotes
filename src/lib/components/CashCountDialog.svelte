<script lang="ts">
  // Corte de caja (etapa 1.5, D28), en cuatro pasos:
  // 1) Contar: se ve cuánto debe haber y se captura lo que hay de verdad.
  // 2) Diferencia: cuadra, sobra o falta, y una nota opcional.
  // 3) Confirmar: después del corte ya no se cancelan las ventas de hoy.
  // 4) Listo: resumen del corte y aviso del respaldo.
  // Rust calcula lo esperado, cierra la caja y guarda el respaldo.
  import Icon from "./Icon.svelte";
  import MoneyPad from "./MoneyPad.svelte";
  import { cashClose, type CloseResult, type OpenCash } from "../api";
  import { formatCents, parseCents } from "../utils/money";

  let {
    open,
    onClose,
    onDone,
  }: {
    open: OpenCash;
    onClose: () => void;
    /** Se llama al terminar (botón "Listo"), con el corte ya hecho. */
    onDone: (result: CloseResult) => void;
  } = $props();

  let step = $state<"count" | "review" | "confirm" | "done">("count");
  let typed = $state("");
  let note = $state("");
  let busy = $state(false);
  let error = $state<string | null>(null);
  let result = $state<CloseResult | null>(null);

  let t = $derived(open.totals);
  let counted = $derived(parseCents(typed));
  // Solo para mostrarla; la que se guarda la calcula Rust.
  let difference = $derived(counted - t.expectedCashCents);

  function sales(n: number): string {
    return n === 1 ? "1 venta" : `${n} ventas`;
  }

  function differenceText(cents: number): string {
    if (cents === 0) return "La caja cuadra";
    return cents > 0 ? `Sobran ${formatCents(cents)}` : `Faltan ${formatCents(-cents)}`;
  }

  async function close() {
    if (busy) return;
    busy = true;
    error = null;
    try {
      result = await cashClose(counted, note);
      step = "done";
    } catch (e) {
      error = String(e);
      step = "review";
    }
    busy = false;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape" || busy) return;
    event.preventDefault();
    if (step === "done" && result) onDone(result);
    else if (step === "confirm") step = "review";
    else if (step === "review") step = "count";
    else onClose();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="overlay">
  <div class="dialog count" role="dialog" aria-modal="true" aria-labelledby="count-title">
    {#if step === "count"}
      <h2 id="count-title"><Icon name="cash-register" />Corte de caja</h2>
      <div class="columns">
        <div>
          <dl class="breakdown num">
            {#if t.openingCashCents > 0}
              <dt>Fondo de caja</dt>
              <dd>{formatCents(t.openingCashCents)}</dd>
            {/if}
            <dt>Ventas en efectivo{t.cardMpCents + t.cardManualCents === 0 ? ` (${sales(t.saleCount)})` : ""}</dt>
            <dd>{formatCents(t.cashSalesCents)}</dd>
            {#if t.cashInCents > 0}
              <dt>Dinero que se metió</dt>
              <dd>+ {formatCents(t.cashInCents)}</dd>
            {/if}
            {#if t.cashOutCents > 0}
              <dt>Dinero que se sacó</dt>
              <dd>− {formatCents(t.cashOutCents)}</dd>
            {/if}
            <dt class="expected">Debe haber en la caja</dt>
            <dd class="expected">{formatCents(t.expectedCashCents)}</dd>
            {#if t.cardMpCents + t.cardManualCents > 0}
              <dt class="card-sep">Con tarjeta (llega a Mercado Pago, no a la caja)</dt>
              <dd class="card-sep">{formatCents(t.cardMpCents + t.cardManualCents)}</dd>
              {#if t.cardManualCents > 0}
                <dt class="label">De eso, Tarjeta (manual)</dt>
                <dd class="label">{formatCents(t.cardManualCents)}</dd>
              {/if}
            {/if}
          </dl>
          {#if t.cancelledCount > 0}
            <p class="hint">
              {t.cancelledCount === 1 ? "1 venta cancelada no cuenta." : `${t.cancelledCount} ventas canceladas no cuentan.`}
            </p>
          {/if}
        </div>
        <div>
          <p class="question">Cuenta el efectivo de la caja. ¿Cuánto hay?</p>
          <MoneyPad bind:typed onInput={() => (error = null)} />
        </div>
      </div>
      <div class="dialog-actions">
        <button class="btn" onclick={onClose}><Icon name="arrow-left" />Regresar</button>
        <button class="btn btn-primary" disabled={typed === ""} onclick={() => (step = "review")}>
          Ver diferencia
        </button>
      </div>
    {:else if step === "review"}
      <h2 id="count-title"><Icon name="cash-register" />Corte de caja</h2>
      <dl class="breakdown num">
        <dt>Debe haber</dt>
        <dd>{formatCents(t.expectedCashCents)}</dd>
        <dt>Contaste</dt>
        <dd>{formatCents(counted)}</dd>
      </dl>
      <div class="difference num" class:even={difference === 0} class:over={difference > 0} class:short={difference < 0}>
        {differenceText(difference)}
      </div>
      <label class="label" for="count-note">Nota para este corte (opcional)</label>
      <input id="count-note" class="note" type="text" maxlength="120" bind:value={note} />
      <div class="error" role="alert">{error ?? ""}</div>
      <div class="dialog-actions">
        <button class="btn" onclick={() => (step = "count")}><Icon name="arrow-left" />Corregir lo contado</button>
        <button class="btn btn-primary" onclick={() => (step = "confirm")}>
          <Icon name="lock-simple" />Hacer corte
        </button>
      </div>
    {:else if step === "confirm"}
      <h2 id="count-title"><Icon name="lock-simple" />¿Hacer el corte de caja?</h2>
      <p>
        Se cierra la caja con <strong class="num">{formatCents(counted)}</strong> contados ({differenceText(difference).toLowerCase()}).
      </p>
      <p>
        Después ya no se podrán cancelar las ventas de esta caja ni cambiar el corte. La siguiente venta abre la caja
        del día siguiente.
      </p>
      <div class="dialog-actions">
        <button class="btn" disabled={busy} onclick={() => (step = "review")}>No, regresar</button>
        <button class="btn btn-primary" disabled={busy} onclick={close}>
          <Icon name="check" />Sí, hacer el corte
        </button>
      </div>
    {:else if result}
      <h2 id="count-title"><Icon name="check-circle" />Corte hecho</h2>
      <dl class="breakdown num">
        <dt>Ventas</dt>
        <dd>{sales(result.closing.totals.saleCount)}, {formatCents(result.closing.totals.totalCents)}</dd>
        <dt>Debía haber</dt>
        <dd>{formatCents(result.closing.totals.expectedCashCents)}</dd>
        <dt>Se contó</dt>
        <dd>{formatCents(result.closing.countedCashCents)}</dd>
      </dl>
      <div
        class="difference num"
        class:even={result.closing.differenceCents === 0}
        class:over={result.closing.differenceCents > 0}
        class:short={result.closing.differenceCents < 0}
      >
        {differenceText(result.closing.differenceCents)}
      </div>
      {#if result.backedUp}
        <p class="ok"><Icon name="floppy-disk" />Se guardó un respaldo de la información.</p>
      {:else}
        <div class="infobar" role="alert">
          <Icon name="warning" />
          <span>El corte quedó hecho, pero no se pudo guardar el respaldo. Avísale a quien te da soporte.</span>
        </div>
      {/if}
      <div class="dialog-actions">
        <button class="btn btn-primary" onclick={() => result && onDone(result)}><Icon name="check" />Listo</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .count {
    width: min(960px, 100%);
    max-height: 98vh;
    overflow-y: auto;
  }
  .count h2 :global(.icon) {
    color: var(--color-accent);
  }
  .columns {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--space-5);
    margin-top: var(--space-3);
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .breakdown {
    display: grid;
    grid-template-columns: 1fr max-content;
    gap: var(--space-2) var(--space-4);
    margin: var(--space-3) 0;
  }
  .breakdown dd {
    margin: 0;
    text-align: right;
  }
  .breakdown .expected {
    padding-top: var(--space-2);
    border-top: 1px solid var(--color-border);
    font-size: var(--text-title);
    font-weight: var(--weight-semibold);
  }
  .question {
    margin: 0;
    font-weight: var(--weight-semibold);
  }
  .hint {
    color: var(--color-muted-foreground);
  }
  .difference {
    margin: var(--space-3) 0;
    padding: var(--space-3);
    border-radius: var(--radius-control);
    font-size: var(--text-result);
    font-weight: var(--weight-semibold);
    text-align: center;
  }
  .difference.even {
    background: var(--color-primary-soft);
    color: var(--color-primary-ink);
  }
  .difference.over {
    background: var(--color-accent-soft);
    color: var(--color-accent);
  }
  .difference.short {
    background: var(--color-destructive-soft);
    color: var(--color-destructive);
  }
  .note {
    width: 100%;
    min-height: var(--control-medium-height);
    margin-top: var(--space-1);
    padding: 0 var(--space-3);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    font: inherit;
  }
  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--color-primary-ink);
  }
  .error {
    min-height: 28px;
    margin: var(--space-2) 0;
    color: var(--color-destructive);
    font-weight: var(--weight-semibold);
  }
  .dialog-actions {
    margin-top: var(--space-3);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .card-sep {
    margin-top: var(--space-3);
  }
</style>
