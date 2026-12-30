<script lang="ts">
  // Reportes → Cortes: los cortes de caja del periodo, de cualquier fecha
  // (la pantalla Caja solo muestra los últimos 10). Tocar uno muestra sus
  // cuentas completas.
  import type { Closing } from "../api";
  import { formatCents } from "../utils/money";

  let { closings }: { closings: Closing[] } = $props();

  let open = $state<number | null>(null);

  function day(iso: string): string {
    return new Date(iso).toLocaleDateString("es-MX", { weekday: "long", day: "numeric", month: "long", year: "numeric" });
  }
  function hour(iso: string): string {
    return new Date(iso).toLocaleTimeString("es-MX", { hour: "numeric", minute: "2-digit" });
  }
  const sales = (n: number) => (n === 1 ? "1 venta" : `${n} ventas`);
  function differenceText(cents: number): string {
    if (cents === 0) return "Cuadró";
    return cents > 0 ? `Sobraron ${formatCents(cents)}` : `Faltaron ${formatCents(-cents)}`;
  }

  let short = $derived(closings.filter((c) => c.differenceCents < 0));
  let over = $derived(closings.filter((c) => c.differenceCents > 0));
  let net = $derived(closings.reduce((s, c) => s + c.differenceCents, 0));
</script>

{#if closings.length === 0}
  <p class="label">No se hizo ningún corte en este periodo.</p>
{:else}
  <p class="summary">
    {closings.length === 1 ? "1 corte" : `${closings.length} cortes`}.
    {#if short.length === 0 && over.length === 0}
      Todos cuadraron.
    {:else}
      {closings.length - short.length - over.length} cuadraron{#if short.length},
        en {short.length} faltó dinero{/if}{#if over.length}, en {over.length} sobró{/if}.
      En total {net === 0 ? "queda en cero" : net > 0 ? `sobraron ${formatCents(net)}` : `faltaron ${formatCents(-net)}`}.
    {/if}
  </p>

  <ul class="list">
    {#each closings as c (c.id)}
      <li>
        <button class="row" aria-expanded={open === c.id} onclick={() => (open = open === c.id ? null : c.id)}>
          <span class="what">
            <strong>{day(c.closedAt)}</strong>
            <span class="label">{sales(c.totals.saleCount)}, {formatCents(c.totals.totalCents)}{c.note ? `. ${c.note}` : ""}</span>
          </span>
          <span class="num">Debía haber {formatCents(c.totals.expectedCashCents)}</span>
          <span class="num">Se contó {formatCents(c.countedCashCents)}</span>
          <span class="num diff" class:short={c.differenceCents < 0} class:over={c.differenceCents > 0}>
            {differenceText(c.differenceCents)}
          </span>
        </button>
        {#if open === c.id}
          <dl class="detail">
            <dt>Caja abierta</dt>
            <dd>{day(c.openedAt)}, {hour(c.openedAt)}</dd>
            <dt>Corte hecho</dt>
            <dd>{hour(c.closedAt)}</dd>
            <dt>Fondo</dt>
            <dd class="num">{formatCents(c.totals.openingCashCents)}</dd>
            <dt>Efectivo de las ventas</dt>
            <dd class="num">{formatCents(c.totals.cashSalesCents)}</dd>
            <dt>Dinero que se metió</dt>
            <dd class="num">{formatCents(c.totals.cashInCents)}</dd>
            <dt>Dinero que se sacó</dt>
            <dd class="num">{formatCents(c.totals.cashOutCents)}</dd>
            {#if c.totals.cardMpCents + c.totals.cardManualCents > 0}
              <dt>Con tarjeta (no entra a la caja)</dt>
              <dd class="num">{formatCents(c.totals.cardMpCents + c.totals.cardManualCents)}</dd>
            {/if}
            {#if c.totals.cancelledCount > 0}
              <dt>Ventas canceladas</dt>
              <dd class="num">{c.totals.cancelledCount}</dd>
            {/if}
          </dl>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .summary {
    margin: var(--space-3) 0;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .list {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .list li {
    border-bottom: 1px solid var(--color-divider);
  }
  .row {
    display: grid;
    grid-template-columns: 1fr max-content max-content 200px;
    gap: var(--space-4);
    align-items: center;
    width: 100%;
    min-height: var(--control-min-height);
    padding: var(--space-2) var(--space-2);
    border: 0;
    background: none;
    font: inherit;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .row:hover {
    background: var(--color-muted);
  }
  .what {
    display: flex;
    flex-direction: column;
  }
  .what strong::first-letter {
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
  .detail {
    display: grid;
    grid-template-columns: max-content max-content;
    gap: var(--space-1) var(--space-5);
    margin: 0 0 var(--space-3) var(--space-4);
    font-size: var(--text-label);
  }
  .detail dd {
    margin: 0;
    text-align: right;
  }
</style>
