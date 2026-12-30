<script lang="ts">
  // Pantalla Caja (etapa 1.5, D28): cuánto debe haber en la caja de hoy,
  // fondo y entradas/salidas de efectivo (opcionales), botón "Hacer corte de
  // caja" y los cortes anteriores. Las cuentas las hace Rust.
  import { onMount } from "svelte";
  import Icon from "../components/Icon.svelte";
  import CashAmountDialog from "../components/CashAmountDialog.svelte";
  import CashCountDialog from "../components/CashCountDialog.svelte";
  import { cashCancelMovement, cashOverview, type CashMovement, type CashOverview } from "../api";
  import { formatCents } from "../utils/money";

  let { onChange }: { onChange?: () => void } = $props();

  let data = $state<CashOverview | null>(null);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);
  let amountMode = $state<"opening" | "in" | "out" | null>(null);
  let counting = $state(false);
  let cancelling = $state<CashMovement | null>(null);
  let busy = $state(false);

  /** "2026-12-09T15:04:05Z" → "9 de diciembre, 9:04 a. m." en la hora de la PC. */
  function dateTime(iso: string): string {
    return new Date(iso).toLocaleString("es-MX", { day: "numeric", month: "long", hour: "numeric", minute: "2-digit" });
  }

  function time(iso: string): string {
    return new Date(iso).toLocaleTimeString("es-MX", { hour: "numeric", minute: "2-digit" });
  }

  function day(iso: string): string {
    return new Date(iso).toLocaleDateString("es-MX", { weekday: "long", day: "numeric", month: "long" });
  }

  function sales(n: number): string {
    return n === 1 ? "1 venta" : `${n} ventas`;
  }

  function differenceText(cents: number): string {
    if (cents === 0) return "Cuadró";
    return cents > 0 ? `Sobraron ${formatCents(cents)}` : `Faltaron ${formatCents(-cents)}`;
  }

  async function load() {
    try {
      data = await cashOverview();
      error = null;
    } catch (e) {
      error = String(e);
    }
  }

  function saved(next: CashOverview, text: string) {
    data = next;
    amountMode = null;
    message = text;
    onChange?.();
  }

  async function cancelMovement() {
    if (!cancelling || busy) return;
    busy = true;
    try {
      data = await cashCancelMovement(cancelling.id);
      message = "Se canceló el movimiento. Ya no cuenta en la caja.";
      error = null;
      onChange?.();
    } catch (e) {
      error = String(e);
    }
    cancelling = null;
    busy = false;
  }

  onMount(load);
</script>

<section class="card cash">
  <h1>Caja</h1>

  {#if error}
    <div class="infobar" role="alert"><Icon name="warning" /><span>{error}</span></div>
  {/if}
  {#if message}
    <p class="ok" role="status"><Icon name="check-circle" />{message}</p>
  {/if}

  {#if data}
    {#if data.open}
      {@const t = data.open.totals}
      <p class="label">Caja abierta desde el {dateTime(data.open.openedAt)}</p>
      <div class="today">
        <dl class="breakdown num">
          <dt>
            Fondo de caja
            <button class="btn small" onclick={() => ((amountMode = "opening"), (message = null))}>
              <Icon name="pencil-simple" />Cambiar
            </button>
          </dt>
          <dd>{formatCents(t.openingCashCents)}</dd>
          <dt>Ventas en efectivo{t.cardMpCents + t.cardManualCents === 0 ? ` (${sales(t.saleCount)})` : ""}</dt>
          <dd>{formatCents(t.cashSalesCents)}</dd>
          <dt>Dinero que se metió</dt>
          <dd>+ {formatCents(t.cashInCents)}</dd>
          <dt>Dinero que se sacó</dt>
          <dd>− {formatCents(t.cashOutCents)}</dd>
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
        <div class="side">
          <button class="btn btn-primary close" onclick={() => ((counting = true), (message = null))}>
            <Icon name="cash-register" />Hacer corte de caja
          </button>
          <p class="hint">El corte se hace una vez al día, antes de cerrar la tienda.</p>
          <div class="moves">
            <button class="btn" onclick={() => ((amountMode = "in"), (message = null))}>
              <Icon name="arrow-circle-down" />Meter dinero
            </button>
            <button class="btn" onclick={() => ((amountMode = "out"), (message = null))}>
              <Icon name="arrow-circle-up" />Sacar dinero
            </button>
          </div>
        </div>
      </div>
      {#if t.cancelledCount > 0}
        <p class="hint">
          {t.cancelledCount === 1 ? "1 venta cancelada no cuenta." : `${t.cancelledCount} ventas canceladas no cuentan.`}
        </p>
      {/if}

      {#if data.open.movements.length > 0}
        <h2>Dinero que entró y salió hoy</h2>
        <ul class="list">
          {#each data.open.movements as m (m.id)}
            <li class:cancelled={m.cancelled}>
              <span class="when">{time(m.createdAt)}</span>
              <span class="what">
                {m.kind === "in" ? "Se metió" : "Se sacó"}{m.note ? `: ${m.note}` : ""}
                {#if m.cancelled}<span class="label">(cancelado)</span>{/if}
              </span>
              <span class="amount num">{m.kind === "in" ? "+" : "−"} {formatCents(m.amountCents)}</span>
              {#if !m.cancelled}
                <button class="btn btn-danger small" onclick={() => ((cancelling = m), (message = null))}>
                  <Icon name="x" />Cancelar
                </button>
              {:else}
                <span></span>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {:else}
      <p>No hay caja abierta. Se abre sola con la primera venta.</p>
      <p class="hint">
        {data.defaultFloatCents > 0
          ? `Cada caja nueva empieza con ${formatCents(data.defaultFloatCents)} de fondo.`
          : "Las cajas empiezan sin fondo."}
        Si quieres dejar fondo hoy antes de vender, ponlo aquí.
      </p>
      <div class="moves">
        <button class="btn" onclick={() => ((amountMode = "opening"), (message = null))}>
          <Icon name="coins" />Poner fondo de hoy
        </button>
      </div>
    {/if}

    <h2>Cortes anteriores</h2>
    <p class="hint">Aquí salen los últimos 10. Los de cualquier fecha están en Reportes, en "Cortes de caja".</p>
    {#if data.recentClosings.length === 0}
      <p class="hint">Todavía no se ha hecho ningún corte.</p>
    {:else}
      <ul class="list closings">
        {#each data.recentClosings as c (c.id)}
          <li>
            <span class="what">
              <strong>{day(c.closedAt)}</strong>
              <span class="label">{sales(c.totals.saleCount)}, {formatCents(c.totals.totalCents)}{c.note ? `. ${c.note}` : ""}</span>
            </span>
            <span class="num">Debía haber {formatCents(c.totals.expectedCashCents)}</span>
            <span class="num">Se contó {formatCents(c.countedCashCents)}</span>
            <span class="num diff" class:short={c.differenceCents < 0} class:over={c.differenceCents > 0}>
              {differenceText(c.differenceCents)}
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  {:else if !error}
    <p class="label">Cargando…</p>
  {/if}
</section>

{#if amountMode && data}
  <CashAmountDialog
    mode={amountMode}
    initialCents={amountMode === "opening" ? (data.open?.totals.openingCashCents ?? data.defaultFloatCents) : 0}
    everyDayInitial={amountMode === "opening" &&
      (data.open?.totals.openingCashCents ?? data.defaultFloatCents) === data.defaultFloatCents &&
      data.defaultFloatCents > 0}
    onClose={() => (amountMode = null)}
    onSaved={(next) =>
      saved(
        next,
        amountMode === "opening" ? "Se guardó el fondo de caja." : amountMode === "in" ? "Se anotó el dinero que se metió." : "Se anotó el dinero que se sacó.",
      )}
  />
{/if}

{#if counting && data?.open}
  <CashCountDialog
    open={data.open}
    onClose={() => (counting = false)}
    onDone={() => {
      counting = false;
      message = "Corte hecho. La siguiente venta abre la caja de mañana.";
      load();
      onChange?.();
    }}
  />
{/if}

{#if cancelling}
  <div class="overlay">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="cancel-move-title">
      <h2 id="cancel-move-title"><Icon name="warning" />¿Cancelar este movimiento?</h2>
      <p>
        {cancelling.kind === "in" ? "Se metió" : "Se sacó"}
        <strong class="num">{formatCents(cancelling.amountCents)}</strong>{cancelling.note ? ` (${cancelling.note})` : ""}. Ya no
        contará en la caja, pero queda anotado como cancelado.
      </p>
      <div class="dialog-actions">
        <button class="btn" disabled={busy} onclick={() => (cancelling = null)}>No, dejarlo</button>
        <button class="btn btn-danger-filled" disabled={busy} onclick={cancelMovement}>
          <Icon name="x" />Sí, cancelar movimiento
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .cash {
    max-width: 1200px;
    max-height: 100%;
    overflow-y: auto;
    padding: var(--space-5);
  }
  h1 {
    margin: 0 0 var(--space-2);
    font-size: var(--text-page);
  }
  h2 {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-title);
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--color-primary-ink);
  }
  .hint {
    color: var(--color-muted-foreground);
  }
  .today {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
    gap: var(--space-6);
    align-items: start;
  }
  .breakdown {
    display: grid;
    grid-template-columns: 1fr max-content;
    gap: var(--space-3) var(--space-4);
    align-items: center;
    margin: var(--space-3) 0;
  }
  .breakdown dt {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .breakdown dd {
    margin: 0;
    text-align: right;
  }
  .breakdown .expected {
    padding-top: var(--space-3);
    border-top: 1px solid var(--color-border);
    font-size: var(--text-key);
    font-weight: var(--weight-semibold);
  }
  .side {
    margin-top: var(--space-3);
  }
  .close {
    width: 100%;
    min-height: var(--control-pay-height);
    font-size: var(--text-pay);
  }
  .moves {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-gap);
  }
  .moves .btn {
    flex: 1;
  }
  .btn :global(.icon) {
    color: var(--color-accent);
  }
  .btn-primary :global(.icon),
  .btn-danger-filled :global(.icon) {
    color: inherit;
  }
  .btn-danger :global(.icon) {
    color: var(--color-destructive);
  }
  .small {
    min-height: var(--control-tiny-height);
    padding: 0 var(--space-3);
    font-size: var(--text-label);
  }
  .list {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .list li {
    display: grid;
    grid-template-columns: 110px 1fr max-content max-content;
    gap: var(--space-4);
    align-items: center;
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--color-divider);
  }
  .list li.cancelled .what,
  .list li.cancelled .amount {
    color: var(--color-muted-foreground);
    text-decoration: line-through;
  }
  .closings li {
    grid-template-columns: 1fr max-content max-content 200px;
  }
  .closings .what {
    display: flex;
    flex-direction: column;
  }
  .closings .what strong::first-letter {
    text-transform: uppercase;
  }
  .diff {
    text-align: right;
    font-weight: var(--weight-semibold);
    color: var(--color-primary-ink);
  }
  .diff.short {
    color: var(--color-destructive);
  }
  .diff.over {
    color: var(--color-accent);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .card-sep {
    margin-top: var(--space-3);
  }
</style>
