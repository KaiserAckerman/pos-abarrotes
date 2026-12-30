<script lang="ts" module>
  export interface Bar {
    key: string;
    /** Texto bajo la barra (corto). */
    label: string;
    /** Texto completo para el aviso y la tabla. */
    title: string;
    cents: number;
    count: number;
  }
</script>

<script lang="ts">
  // Gráfica de barras sencilla (una sola serie, un solo color) hecha con
  // HTML y CSS: sin bibliotecas ni CDN. Al pasar el mouse o tocar una barra
  // dice su valor. Se puede ver como tabla, para leer los números exactos.
  import { formatCents } from "../utils/money";

  let {
    bars,
    caption,
    showTable = false,
    labelEvery = 1,
  }: { bars: Bar[]; caption: string; showTable?: boolean; labelEvery?: number } = $props();

  let max = $derived(Math.max(0, ...bars.map((b) => b.cents)));
  let best = $derived(max > 0 ? bars.find((b) => b.cents === max)?.key : undefined);
  let hovered = $state<string | null>(null);
  let shown = $derived(bars.find((b) => b.key === hovered) ?? bars.find((b) => b.key === best));

  /** Marcas del eje: 0, la mitad y el máximo redondeado hacia arriba. */
  let top = $derived.by(() => {
    if (max <= 0) return 100;
    const pesos = max / 100;
    const step = Math.pow(10, Math.floor(Math.log10(pesos)));
    return Math.ceil(pesos / step) * step * 100;
  });

  const sales = (n: number) => (n === 1 ? "1 venta" : `${n} ventas`);
</script>

{#if showTable}
  <table class="table">
    <caption class="label">{caption}</caption>
    <thead>
      <tr><th scope="col">Cuándo</th><th scope="col">Vendido</th><th scope="col">Ventas</th></tr>
    </thead>
    <tbody>
      {#each bars as b (b.key)}
        <tr class:best={b.key === best}>
          <th scope="row">{b.title}</th>
          <td class="num">{formatCents(b.cents)}</td>
          <td class="num">{b.count}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{:else}
  <figure class="chart" aria-label={caption}>
    <p class="readout" aria-live="polite">
      {#if shown && shown.cents > 0}
        <strong>{shown.title}:</strong>
        <span class="num">{formatCents(shown.cents)}</span>
        <span class="label">({sales(shown.count)})</span>
        {#if shown.key === best && hovered === null}<span class="label">es el más alto</span>{/if}
      {:else if shown}
        <strong>{shown.title}:</strong> <span class="label">sin ventas</span>
      {:else}
        <span class="label">Sin ventas en este periodo.</span>
      {/if}
    </p>
    <div class="plot">
      <div class="axis label" aria-hidden="true">
        <span>{formatCents(top).replace(".00", "")}</span>
        <span>{formatCents(top / 2).replace(".00", "")}</span>
        <span>$0</span>
      </div>
      <div class="area" role="group" aria-label={caption} onpointerleave={() => (hovered = null)}>
        <div class="grid" aria-hidden="true"><span></span><span></span><span></span></div>
        {#each bars as b, i (b.key)}
          <button
            type="button"
            class="slot"
            class:active={b.key === hovered}
            aria-label={`${b.title}: ${formatCents(b.cents)}, ${sales(b.count)}`}
            onpointerenter={() => (hovered = b.key)}
            onfocus={() => (hovered = b.key)}
            onclick={() => (hovered = b.key)}
          >
            <span class="bar" style:height={`${(b.cents / top) * 100}%`}></span>
            <span class="tick label" class:hide={i % labelEvery !== 0}>{b.label}</span>
          </button>
        {/each}
      </div>
    </div>
  </figure>
{/if}

<style>
  .chart {
    margin: 0;
  }
  .readout {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-2);
    min-height: 32px;
    margin: 0 0 var(--space-2);
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .plot {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-2);
    height: 260px;
  }
  .axis {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    align-items: flex-end;
    /* deja libre el renglón de las etiquetas de abajo */
    padding-bottom: 28px;
    margin-top: -10px;
    font-variant-numeric: tabular-nums;
  }
  .area {
    position: relative;
    display: flex;
    align-items: stretch;
    gap: 2px;
    min-width: 0;
  }
  .grid {
    position: absolute;
    inset: 0 0 28px 0;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    pointer-events: none;
  }
  .grid span {
    border-top: 1px solid var(--color-divider);
  }
  .grid span:last-child {
    border-top-color: var(--color-border);
  }
  .slot {
    position: relative;
    flex: 1 1 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
    padding: 0 0 28px;
    border: 0;
    background: none;
    cursor: pointer;
  }
  .slot:hover,
  .slot.active {
    background: var(--color-accent-soft);
  }
  .slot:focus-visible {
    outline: 2px solid var(--color-ring);
  }
  .bar {
    display: block;
    width: min(100%, 48px);
    border-radius: 4px 4px 0 0;
    background: var(--color-accent);
  }
  .tick {
    position: absolute;
    bottom: 0;
    height: 28px;
    line-height: 28px;
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .tick.hide {
    visibility: hidden;
  }
  .table {
    width: 100%;
    border-collapse: collapse;
  }
  .table caption {
    text-align: left;
    padding-bottom: var(--space-2);
  }
  .table th,
  .table td {
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--color-divider);
    text-align: left;
  }
  .table td {
    text-align: right;
  }
  .table thead th:not(:first-child) {
    text-align: right;
  }
  .table tr.best th,
  .table tr.best td {
    font-weight: var(--weight-semibold);
  }

  /* Pantallas chicas (D55) */
  @media screen and (max-height: 740px) {
    .plot {
      height: 200px;
    }
  }
</style>
