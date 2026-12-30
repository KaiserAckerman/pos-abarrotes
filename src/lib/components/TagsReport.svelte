<script lang="ts">
  // Reportes → Etiquetas (D56): cuánto se vendió de cada grupo en el periodo
  // y, al tocar uno, qué productos se vendieron. Solo muestra lo que calcula
  // Rust (`report_tags`, `report_tag_products`).
  import Icon from "./Icon.svelte";
  import { reportTagProducts, reportTags, type ProductRow, type TagRow, type TagsReport } from "../api";
  import { formatCents } from "../utils/money";
  import { formatQty } from "../utils/quantity";

  let { from, to, onManage }: { from: string; to: string; onManage: () => void } = $props();

  let report = $state<TagsReport | null>(null);
  let error = $state<string | null>(null);
  /** Etiqueta abierta. Se queda al cambiar de periodo, para comparar. */
  let selected = $state<number | null>(null);
  let products = $state<ProductRow[] | null>(null);

  let current = $derived(report?.tags.find((t) => t.id === selected) ?? null);
  let maxTotal = $derived(Math.max(1, ...(report?.tags ?? []).map((t) => t.totalCents)));

  let seq = 0;
  $effect(() => {
    const range = [from, to] as const;
    const tag = selected;
    const mine = ++seq;
    products = null;
    (async () => {
      try {
        const [tags, sold] = await Promise.all([
          reportTags(...range),
          tag === null ? null : reportTagProducts(...range, tag),
        ]);
        if (mine !== seq) return;
        report = tags;
        products = sold;
        error = null;
      } catch (e) {
        if (mine === seq) error = String(e);
      }
    })();
  });

  function count(milli: number, unit: ProductRow["unit"]): string {
    if (unit === "kg") return formatQty(milli, "kg");
    const n = formatQty(milli, unit);
    if (unit === "service") return `${n} ${milli === 1000 ? "servicio" : "servicios"}`;
    return `${n} ${milli === 1000 ? "pieza" : "piezas"}`;
  }
  /** "48 piezas", o "48 piezas y 2.500 kg" si hay de los dos. */
  function quantity(t: TagRow): string {
    const parts = [
      t.pieceMilli ? count(t.pieceMilli, "piece") : "",
      t.kgMilli ? count(t.kgMilli, "kg") : "",
      t.serviceMilli ? count(t.serviceMilli, "service") : "",
    ].filter(Boolean);
    return parts.join(" y ") || "Sin ventas";
  }
  function share(cents: number): string {
    if (!report || report.totalCents === 0) return "0%";
    const pct = (cents / report.totalCents) * 100;
    return pct > 0 && pct < 1 ? "menos de 1%" : `${Math.round(pct)}%`;
  }
</script>

{#if error}
  <div class="infobar" role="alert"><Icon name="warning" /><span>{error}</span></div>
{:else if !report}
  <p class="label">Cargando…</p>
{:else if report.tags.length === 0}
  <p>Todavía no hay etiquetas. Crea una, como Refrescos, y elige qué productos la llevan para ver aquí cuánto se vende.</p>
  <button class="btn" onclick={onManage}><Icon name="tag" />Ir a crear etiquetas</button>
{:else if current}
  <button class="btn back" onclick={() => (selected = null)}>
    <Icon name="arrow-left" />
    Ver todas las etiquetas
  </button>
  <div class="total">
    <div>
      <span class="label">Vendido de {current.name}</span>
      <strong class="big">{formatCents(current.totalCents)}</strong>
    </div>
    <p>
      {#if current.saleCount === 0}
        No se vendió nada con esta etiqueta en estas fechas.
      {:else}
        <strong>{quantity(current)}</strong> en {current.saleCount === 1 ? "1 venta" : `${current.saleCount} ventas`}.<br />
        Es {share(current.totalCents)} de todo lo vendido ({formatCents(report.totalCents)}).
      {/if}
    </p>
  </div>
  {#if products && products.length > 0}
    <h2>Qué se vendió</h2>
    <ul>
      {#each products as p (p.productId)}
        <li class="product">
          <strong class="name">{p.name}</strong>
          <span class="num">{count(p.qtyMilli, p.unit)}</span>
          <span class="num money">{formatCents(p.totalCents)}</span>
          <span class="num gain" class:none={p.profitCents === null}>
            {p.profitCents === null ? "Sin costo" : `Deja ${formatCents(p.profitCents)}`}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
{:else}
  <p class="hint">Toca una etiqueta para ver qué productos se vendieron.</p>
  <ul>
    {#each report.tags as t (t.id)}
      <li>
        <button class="tag" onclick={() => (selected = t.id)}>
          <strong class="name">{t.name}</strong>
          <span class="track" aria-hidden="true"><span class="bar" style:width={`${(t.totalCents / maxTotal) * 100}%`}></span></span>
          <span class="num">{quantity(t)}</span>
          <span class="num money">{formatCents(t.totalCents)}</span>
          <Icon name="caret-right" size={24} />
        </button>
      </li>
    {/each}
  </ul>
  <p class="hint foot">
    {#if report.untaggedCents > 0}
      Se vendieron {formatCents(report.untaggedCents)} de productos que no llevan ninguna etiqueta.
    {/if}
    Un producto con dos etiquetas cuenta en las dos, así que no se suman entre sí. También cuentan las ventas de antes
    de poner la etiqueta.
  </p>
{/if}

<style>
  h2 {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-title);
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .btn :global(.icon),
  .tag :global(.icon) {
    color: var(--color-accent);
  }
  .hint {
    margin: 0 0 var(--space-3);
    color: var(--color-muted-foreground);
  }
  .foot {
    margin: var(--space-4) 0 0;
  }
  .back {
    min-height: var(--control-medium-height);
    padding: 0 var(--space-4);
  }
  .total {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-6);
    align-items: center;
    margin-top: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-card);
  }
  .total div {
    display: flex;
    flex-direction: column;
  }
  .total p {
    margin: 0;
  }
  .big {
    font-size: var(--text-report);
    line-height: 1.1;
    font-weight: var(--weight-semibold);
  }
  .tag,
  .product {
    display: grid;
    align-items: center;
    gap: var(--space-3);
    border-bottom: 1px solid var(--color-divider);
  }
  .tag {
    grid-template-columns: 240px minmax(0, 1fr) 230px 140px 24px;
    width: 100%;
    min-height: var(--control-min-height);
    padding: var(--space-2) var(--space-2);
    border-width: 0 0 1px;
    background: none;
    color: var(--color-foreground);
    text-align: left;
  }
  .tag:hover {
    background: var(--color-muted);
  }
  .product {
    grid-template-columns: minmax(0, 1fr) 160px 140px 160px;
    padding: var(--space-3) var(--space-2);
  }
  .name {
    overflow-wrap: anywhere;
    font-weight: var(--weight-semibold);
  }
  .num {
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
  .track {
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
</style>
