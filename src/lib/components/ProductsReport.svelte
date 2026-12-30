<script lang="ts">
  // Reportes → Productos: qué se vende más (por dinero o por cantidad),
  // cuánto deja cada categoría y la ganancia aproximada. Solo muestra lo que
  // calcula Rust (`report_products`).
  import Icon from "./Icon.svelte";
  import type { ProductRow, ProductsReport } from "../api";
  import { formatCents } from "../utils/money";
  import { formatQty } from "../utils/quantity";

  let { report, asTable = false }: { report: ProductsReport; asTable?: boolean } = $props();

  const TOP = 10;
  let sortBy = $state<"money" | "qty">("money");
  let showAll = $state(false);

  let sorted = $derived(
    [...report.products].sort((a, b) =>
      sortBy === "money" ? b.totalCents - a.totalCents : b.qtyMilli - a.qtyMilli || b.totalCents - a.totalCents,
    ),
  );
  let shown = $derived(showAll ? sorted : sorted.slice(0, TOP));
  let maxValue = $derived(Math.max(1, ...sorted.map((p) => (sortBy === "money" ? p.totalCents : p.qtyMilli))));
  let categoryTotal = $derived(report.categories.reduce((s, c) => s + c.totalCents, 0));
  let maxCategory = $derived(Math.max(1, ...report.categories.map((c) => c.totalCents)));

  function qtyText(p: ProductRow): string {
    if (p.unit === "kg") return formatQty(p.qtyMilli, "kg");
    const n = formatQty(p.qtyMilli, p.unit);
    if (p.unit === "service") return `${n} ${p.qtyMilli === 1000 ? "vez" : "veces"}`;
    return `${n} ${p.qtyMilli === 1000 ? "pieza" : "piezas"}`;
  }
  const value = (p: ProductRow) => (sortBy === "money" ? p.totalCents : p.qtyMilli);
  const pct = (part: number, whole: number) => (whole > 0 ? Math.round((part / whole) * 100) : 0);
</script>

{#if report.products.length === 0}
  <p class="label">No se vendió ningún producto en este periodo.</p>
{:else}
  <div class="profit">
    <div>
      <span class="label">Ganancia aproximada</span>
      <strong class="num big">{formatCents(report.profit.profitCents)}</strong>
    </div>
    <p class="hint">
      De {formatCents(report.profit.withCostCents)} vendidos en productos con costo, el costo fue
      {formatCents(report.profit.costCents)}.
      {#if report.profit.withoutCostCents > 0}
        Otros {formatCents(report.profit.withoutCostCents)} se vendieron de productos sin costo capturado y no entran
        en la ganancia. Puedes ponerles costo en Productos.
      {/if}
      Se calcula con el costo que tiene hoy cada producto.
    </p>
  </div>

  <div class="head">
    <h2>Lo que más se vende</h2>
    <div class="sort" role="radiogroup" aria-label="Ordenar por">
      <button class="btn small" class:selected={sortBy === "money"} role="radio" aria-checked={sortBy === "money"}
        onclick={() => (sortBy = "money")}>Por dinero</button>
      <button class="btn small" class:selected={sortBy === "qty"} role="radio" aria-checked={sortBy === "qty"}
        onclick={() => (sortBy = "qty")}>Por cantidad</button>
    </div>
  </div>

  <ol class="products" class:table={asTable}>
    {#each shown as p, i (p.productId ?? `varios-${p.name}`)}
      <li>
        <span class="rank num">{i + 1}</span>
        <span class="what">
          <strong>{p.name}</strong>
          <span class="label">
            {#if p.color}<span class="dot" style:background={p.color}></span>{/if}
            {p.category ?? (p.productId === null ? "Artículo varios" : "Sin categoría")}
            {#if !asTable}en {p.saleCount === 1 ? "1 venta" : `${p.saleCount} ventas`}{/if}
          </span>
          {#if !asTable}
            <span class="track" aria-hidden="true"><span class="bar" style:width={`${(value(p) / maxValue) * 100}%`}></span></span>
          {/if}
        </span>
        <span class="num qty">{qtyText(p)}</span>
        <span class="num money">{formatCents(p.totalCents)}</span>
        <span class="num gain" class:none={p.profitCents === null}>
          {p.profitCents === null ? "Sin costo" : `Deja ${formatCents(p.profitCents)}`}
        </span>
      </li>
    {/each}
  </ol>
  {#if sorted.length > TOP}
    <button class="btn small more" onclick={() => (showAll = !showAll)}>
      <Icon name={showAll ? "minus" : "plus"} />
      {showAll ? `Ver solo los ${TOP} primeros` : `Ver todos (${sorted.length})`}
    </button>
  {/if}

  <h2>Por categoría</h2>
  <ul class="categories">
    {#each report.categories as c (c.name ?? "otros")}
      <li>
        <span class="what">
          <span class="dot" style:background={c.color ?? "var(--color-muted-foreground)"}></span>
          {c.name ?? "Sin categoría o varios"}
        </span>
        {#if !asTable}
          <span class="track" aria-hidden="true">
            <span class="bar" style:width={`${(c.totalCents / maxCategory) * 100}%`} style:background={c.color ?? "var(--color-muted-foreground)"}></span>
          </span>
        {:else}
          <span></span>
        {/if}
        <span class="num money">{formatCents(c.totalCents)}</span>
        <span class="num label share">{pct(c.totalCents, categoryTotal)}%</span>
      </li>
    {/each}
  </ul>
{/if}

<style>
  h2 {
    margin: var(--space-6) 0 var(--space-2);
    font-size: var(--text-title);
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .hint {
    margin: 0;
    color: var(--color-muted-foreground);
  }
  .profit {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-5);
    align-items: center;
    margin-top: var(--space-4);
    padding: var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-card);
  }
  .profit div {
    display: flex;
    flex-direction: column;
  }
  .big {
    font-size: var(--text-result);
    font-weight: var(--weight-semibold);
    color: var(--color-primary-ink);
  }
  .head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: var(--space-4);
  }
  .sort {
    display: flex;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }
  .small {
    min-height: var(--control-small-height);
    padding: 0 var(--space-4);
    font-size: var(--text-label);
  }
  .small.selected {
    border-color: var(--color-accent);
    background: var(--color-accent-soft);
    color: var(--color-accent);
    font-weight: var(--weight-semibold);
  }
  .more {
    margin-top: var(--space-3);
  }
  .more :global(.icon) {
    color: var(--color-accent);
  }
  ol,
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .products li {
    display: grid;
    grid-template-columns: 40px minmax(0, 1fr) 150px 130px 150px;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-3) 0;
    border-bottom: 1px solid var(--color-divider);
  }
  .products.table li {
    padding: var(--space-2) 0;
  }
  .rank {
    color: var(--color-muted-foreground);
    text-align: right;
  }
  .what {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
  }
  .what strong {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .what .label {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .dot {
    display: inline-block;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    flex: none;
  }
  .track {
    display: block;
    height: 8px;
    border-radius: 4px;
    background: var(--color-divider);
  }
  .bar {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: var(--color-accent);
  }
  .qty,
  .money,
  .gain {
    text-align: right;
  }
  .money {
    font-weight: var(--weight-semibold);
  }
  .gain {
    color: var(--color-primary-ink);
    font-size: var(--text-label);
  }
  .gain.none {
    color: var(--color-muted-foreground);
  }
  .categories li {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr) 140px 60px;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--color-divider);
  }
  .categories .what {
    flex-direction: row;
    align-items: center;
    gap: var(--space-2);
  }
  .share {
    text-align: right;
  }
</style>
