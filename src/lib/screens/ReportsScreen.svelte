<script lang="ts">
  // Pestaña Reportes (fase 4, D43): cuánto se vendió en un periodo, cómo se
  // compara con el periodo anterior, y en qué días y horas se vende más.
  // Solo lee: aquí no se cambia nada.
  import Icon from "../components/Icon.svelte";
  import BarChart, { type Bar } from "../components/BarChart.svelte";
  import ProductsReport from "../components/ProductsReport.svelte";
  import TagsReport from "../components/TagsReport.svelte";
  import ClosingsReport from "../components/ClosingsReport.svelte";
  import {
    reportClosings,
    reportExport,
    reportPeriod,
    reportProducts,
    type Closing,
    type PeriodReport,
    type ProductsReport as Products,
  } from "../api";
  import { formatCents } from "../utils/money";

  let { onManageTags }: { onManageTags: () => void } = $props();

  type View = "sales" | "products" | "tags" | "closings";
  type PeriodId = "today" | "yesterday" | "week" | "month" | "lastMonth" | "last30" | "custom";

  const periods: { id: PeriodId; label: string }[] = [
    { id: "today", label: "Hoy" },
    { id: "yesterday", label: "Ayer" },
    { id: "week", label: "Esta semana" },
    { id: "month", label: "Este mes" },
    { id: "lastMonth", label: "Mes pasado" },
    { id: "last30", label: "Últimos 30 días" },
    { id: "custom", label: "Otras fechas" },
  ];

  const weekdays = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
  const weekdaysShort = ["Do", "Lu", "Ma", "Mi", "Ju", "Vi", "Sá"];
  const months = [
    "enero", "febrero", "marzo", "abril", "mayo", "junio",
    "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre",
  ];

  /** Fecha de la PC → "AAAA-MM-DD". */
  function iso(d: Date): string {
    const m = String(d.getMonth() + 1).padStart(2, "0");
    const day = String(d.getDate()).padStart(2, "0");
    return `${d.getFullYear()}-${m}-${day}`;
  }
  function parse(s: string): Date {
    const [y, m, d] = s.split("-").map(Number);
    return new Date(y, m - 1, d);
  }
  function addDays(d: Date, n: number): Date {
    return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
  }

  /** "2026-12-09" → "9 de diciembre" (con año si no es el de hoy). */
  function longDate(s: string): string {
    const d = parse(s);
    const year = d.getFullYear() !== new Date().getFullYear() ? ` de ${d.getFullYear()}` : "";
    return `${d.getDate()} de ${months[d.getMonth()]}${year}`;
  }
  function rangeText(from: string, to: string): string {
    if (from === to) return `${weekdays[parse(from).getDay()]} ${longDate(from)}`;
    return `del ${longDate(from)} al ${longDate(to)}`;
  }

  function rangeOf(id: PeriodId): [string, string] {
    const today = new Date();
    const t = new Date(today.getFullYear(), today.getMonth(), today.getDate());
    switch (id) {
      case "today":
        return [iso(t), iso(t)];
      case "yesterday":
        return [iso(addDays(t, -1)), iso(addDays(t, -1))];
      case "week": {
        // La semana empieza el lunes.
        const back = (t.getDay() + 6) % 7;
        return [iso(addDays(t, -back)), iso(t)];
      }
      case "month":
        return [iso(new Date(t.getFullYear(), t.getMonth(), 1)), iso(t)];
      case "lastMonth":
        return [
          iso(new Date(t.getFullYear(), t.getMonth() - 1, 1)),
          iso(new Date(t.getFullYear(), t.getMonth(), 0)),
        ];
      case "last30":
        return [iso(addDays(t, -29)), iso(t)];
      case "custom":
        return [customFrom, customTo];
    }
  }

  let period = $state<PeriodId>("month");
  let customFrom = $state(iso(addDays(new Date(), -6)));
  let customTo = $state(iso(new Date()));
  let report = $state<PeriodReport | null>(null);
  let error = $state<string | null>(null);
  let loading = $state(false);
  let asTable = $state(false);
  /** Qué se ve: el resumen de ventas o los productos. */
  let view = $state<View>("sales");
  let products = $state<Products | null>(null);
  let closings = $state<Closing[] | null>(null);

  // "Descargar en Excel"
  let exporting = $state(false);
  let exported = $state<string | null>(null);
  let exportError = $state<string | null>(null);

  async function exportExcel() {
    const [from, to] = rangeOf(period);
    exporting = true;
    exported = null;
    exportError = null;
    try {
      const path = await reportExport(from, to);
      exported = path.split(/[\\/]/).pop() ?? path;
    } catch (e) {
      exportError = String(e);
    } finally {
      exporting = false;
    }
  }

  async function load(which: View) {
    const [from, to] = rangeOf(period);
    if (!from || !to) return;
    loading = true;
    error = null;
    try {
      report = await reportPeriod(from, to);
      products = which === "products" ? await reportProducts(from, to) : null;
      closings = which === "closings" ? await reportClosings(from, to) : null;
    } catch (e) {
      error = String(e);
      report = null;
      products = null;
      closings = null;
    } finally {
      loading = false;
    }
  }

  // Se vuelve a pedir cada vez que cambia el periodo, las fechas o la vista.
  $effect(() => {
    void period;
    void customFrom;
    void customTo;
    exported = null;
    exportError = null;
    load(view);
  });

  /** Nombre del periodo con el que se compara. */
  function previousName(id: PeriodId, days: number): string {
    if (id === "today") return "Ayer";
    if (id === "yesterday") return "Antier";
    return days === 1 ? "El día anterior" : `Los ${days} días anteriores`;
  }

  /** Cómo le fue contra el periodo anterior, en palabras. */
  let comparison = $derived.by(() => {
    if (!report) return null;
    const now = report.summary.totalCents;
    const before = report.previous.totalCents;
    // Solo se compara si el periodo anterior tuvo ventas en casi tantos días
    // como este: si no (por ejemplo, el programa apenas se empezó a usar),
    // el porcentaje engaña.
    if (before === 0 || report.previous.daysWithSales < report.summary.daysWithSales * 0.8) return null;
    const pct = Math.round(((now - before) / before) * 100);
    if (pct === 0) return { tone: "same", text: "Casi lo mismo que antes" };
    return pct > 0
      ? { tone: "up", text: `${pct}% más que antes` }
      : { tone: "down", text: `${-pct}% menos que antes` };
  });

  let dayBars = $derived<Bar[]>(
    (report?.days ?? []).map((d) => ({
      key: d.date,
      label: report && report.days.length <= 14 ? `${weekdaysShort[d.weekday]} ${parse(d.date).getDate()}` : String(parse(d.date).getDate()),
      title: `${weekdays[d.weekday]} ${longDate(d.date)}`,
      cents: d.totalCents,
      count: d.saleCount,
    })),
  );

  /** Horas con ventas, de la primera a la última (o de 8 a 20 si no hay). */
  let hourBars = $derived.by<Bar[]>(() => {
    const hours = report?.hours ?? [];
    const sold = hours.filter((h) => h.saleCount > 0).map((h) => h.hour);
    const first = sold.length ? Math.min(...sold) : 8;
    const last = sold.length ? Math.max(...sold) : 20;
    return hours
      .filter((h) => h.hour >= first && h.hour <= last)
      .map((h) => ({
        key: String(h.hour),
        label: String(h.hour),
        title: `De ${h.hour}:00 a ${h.hour}:59`,
        cents: h.totalCents,
        count: h.saleCount,
      }));
  });

  let oneDay = $derived(report ? report.from === report.to : false);
  let dayCount = $derived(report?.days.length ?? 0);
</script>

<section class="card reports">
  <div class="head">
    <h1>Reportes</h1>
    <div class="tools">
      {#if view === "sales" || view === "products"}
        <button class="btn small" onclick={() => (asTable = !asTable)} aria-pressed={asTable}>
          <Icon name={asTable ? "chart-bar" : "list-checks"} />
          {asTable ? "Ver como gráfica" : "Ver como tabla"}
        </button>
      {/if}
      <button class="btn small" onclick={exportExcel} disabled={exporting || !report}>
        <Icon name="file-xls" />
        {exporting ? "Guardando…" : "Descargar en Excel"}
      </button>
    </div>
  </div>
  {#if exported}
    <div class="ok" role="status">
      <Icon name="check-circle" />
      <span>Se guardó en Descargas como <strong>{exported}</strong> y se abrió.</span>
    </div>
  {/if}
  {#if exportError}
    <div class="infobar" role="alert">
      <Icon name="warning" />
      <span>{exportError}</span>
    </div>
  {/if}

  <div class="views" role="tablist" aria-label="Qué ver">
    <button class="view" class:selected={view === "sales"} role="tab" aria-selected={view === "sales"}
      onclick={() => (view = "sales")}>
      <Icon name="chart-bar" />
      Ventas
    </button>
    <button class="view" class:selected={view === "products"} role="tab" aria-selected={view === "products"}
      onclick={() => (view = "products")}>
      <Icon name="package" />
      Productos
    </button>
    <button class="view" class:selected={view === "tags"} role="tab" aria-selected={view === "tags"}
      onclick={() => (view = "tags")}>
      <Icon name="tag" />
      Etiquetas
    </button>
    <button class="view" class:selected={view === "closings"} role="tab" aria-selected={view === "closings"}
      onclick={() => (view = "closings")}>
      <Icon name="cash-register" />
      Cortes de caja
    </button>
  </div>

  <div class="periods" role="radiogroup" aria-label="Periodo">
    {#each periods as p (p.id)}
      <button
        class="btn period"
        class:selected={period === p.id}
        role="radio"
        aria-checked={period === p.id}
        onclick={() => (period = p.id)}
      >
        {p.label}
      </button>
    {/each}
  </div>

  {#if period === "custom"}
    <div class="custom">
      <label>
        <span class="label">Desde</span>
        <input type="date" bind:value={customFrom} max={customTo} />
      </label>
      <label>
        <span class="label">Hasta</span>
        <input type="date" bind:value={customTo} min={customFrom} />
      </label>
    </div>
  {/if}

  {#if error}
    <div class="infobar" role="alert">
      <Icon name="warning" />
      <span>{error}</span>
    </div>
  {:else if report}
    <p class="range" class:loading>{rangeText(report.from, report.to)}</p>

    {#if view === "closings"}
      {#if closings}
        <ClosingsReport {closings} />
      {:else}
        <p class="label">Cargando…</p>
      {/if}
    {:else if view === "tags"}
      <TagsReport from={report.from} to={report.to} onManage={onManageTags} />
    {:else if view === "products"}
      {#if products}
        <p class="hint">
          Total vendido: <strong class="num">{formatCents(report.summary.totalCents)}</strong>
          en {report.summary.saleCount} {report.summary.saleCount === 1 ? "venta" : "ventas"}.
        </p>
        <ProductsReport report={products} {asTable} />
      {:else}
        <p class="label">Cargando…</p>
      {/if}
    {:else}

    <div class="summary">
      <div class="big">
        <span class="label">Total vendido</span>
        <strong class="num total">{formatCents(report.summary.totalCents)}</strong>
        {#if comparison}
          <span class="compare {comparison.tone}">
            <Icon name={comparison.tone === "down" ? "arrow-circle-down" : "arrow-circle-up"} />
            {comparison.text}
          </span>
        {/if}
        <span class="label">
          {previousName(period, dayCount)} ({rangeText(report.previousFrom, report.previousTo)}):
          {formatCents(report.previous.totalCents)}
          {#if !comparison && report.previous.totalCents > 0}
            (no hubo ventas registradas en todos esos días, por eso no se compara)
          {/if}
        </span>
      </div>
      <dl class="facts">
        <dt>Ventas</dt>
        <dd class="num">{report.summary.saleCount}</dd>
        <dt>Promedio por venta</dt>
        <dd class="num">{formatCents(report.summary.averageCents)}</dd>
        {#if !oneDay}
          <dt>Promedio por día con ventas</dt>
          <dd class="num">
            {formatCents(report.summary.daysWithSales ? Math.round(report.summary.totalCents / report.summary.daysWithSales) : 0)}
          </dd>
        {/if}
        <dt>Cobrado en efectivo</dt>
        <dd class="num">{formatCents(report.summary.cashCents)}</dd>
        {#if report.summary.cardCents > 0}
          <dt>Cobrado con tarjeta</dt>
          <dd class="num">{formatCents(report.summary.cardCents)}</dd>
        {/if}
        <dt>Ventas canceladas</dt>
        <dd class="num">
          {report.summary.cancelledCount}
          {#if report.summary.cancelledCount > 0}
            <span class="label">({formatCents(report.summary.cancelledCents)}, no cuentan en el total)</span>
          {/if}
        </dd>
      </dl>
    </div>

    {#if !oneDay}
      <h2>Ventas por día</h2>
      <BarChart
        bars={dayBars}
        caption="Lo vendido cada día del periodo"
        showTable={asTable}
        labelEvery={dayCount > 45 ? 7 : dayCount > 20 ? 2 : 1}
      />
    {/if}

    <h2>Ventas por hora</h2>
    <p class="hint">
      {oneDay ? "Lo vendido en cada hora del día." : `Lo vendido en cada hora, sumando los ${dayCount} días del periodo.`}
      Sirve para ver a qué horas hay más gente.
    </p>
    <BarChart bars={hourBars} caption="Lo vendido en cada hora del día" showTable={asTable} />
    {/if}
  {:else}
    <p class="label">Cargando…</p>
  {/if}
</section>

<style>
  .reports {
    max-width: 1200px;
    max-height: 100%;
    overflow-y: auto;
    padding: var(--space-5);
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-4);
  }
  h1 {
    margin: 0;
    font-size: var(--text-page);
  }
  h2 {
    margin: var(--space-6) 0 var(--space-2);
    font-size: var(--text-title);
  }
  .hint {
    margin: 0 0 var(--space-3);
    color: var(--color-muted-foreground);
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .small {
    min-height: var(--control-small-height);
    padding: 0 var(--space-4);
    font-size: var(--text-label);
  }
  .btn :global(.icon) {
    color: var(--color-accent);
  }
  .tools {
    display: flex;
    gap: var(--space-2);
  }
  .small:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-3);
    color: var(--color-primary-ink);
  }
  .infobar {
    margin-top: var(--space-3);
  }
  .views {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-4);
    border-bottom: 1px solid var(--color-border);
  }
  .view {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--control-view-height);
    padding: 0 var(--space-5);
    border: 0;
    border-bottom: 3px solid transparent;
    background: none;
    font: inherit;
    color: var(--color-foreground);
    cursor: pointer;
  }
  .view :global(.icon) {
    color: var(--color-accent);
  }
  .view.selected {
    border-bottom-color: var(--color-accent);
    font-weight: var(--weight-semibold);
  }
  .periods {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: var(--space-4) 0 var(--space-3);
  }
  .period {
    min-height: var(--control-medium-height);
    padding: 0 var(--space-4);
  }
  .period.selected {
    border-color: var(--color-accent);
    background: var(--color-accent-soft);
    color: var(--color-accent);
    font-weight: var(--weight-semibold);
  }
  .custom {
    display: flex;
    gap: var(--space-4);
    margin-bottom: var(--space-3);
  }
  .custom label {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .custom input {
    min-height: var(--control-medium-height);
    padding: 0 var(--space-3);
    font: inherit;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
  }
  .range {
    margin: var(--space-2) 0 var(--space-4);
    font-size: var(--text-title);
    font-weight: var(--weight-semibold);
  }
  .range::first-letter {
    text-transform: uppercase;
  }
  .range.loading {
    color: var(--color-muted-foreground);
  }
  .summary {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: var(--space-6);
    align-items: start;
  }
  .big {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }
  .total {
    font-size: var(--text-report);
    line-height: 1.1;
    font-weight: var(--weight-semibold);
  }
  .compare {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-weight: var(--weight-semibold);
  }
  .compare.up {
    color: var(--color-primary-ink);
  }
  .compare.down {
    color: var(--color-destructive);
  }
  .compare.same {
    color: var(--color-muted-foreground);
  }
  .facts {
    display: grid;
    grid-template-columns: 1fr max-content;
    gap: var(--space-2) 0;
    margin: 0;
  }
  .facts dt {
    padding-right: var(--space-4);
  }
  .facts dt,
  .facts dd {
    padding-bottom: var(--space-2);
    border-bottom: 1px solid var(--color-divider);
  }
  .facts dd {
    margin: 0;
    text-align: right;
  }
  .facts dd .label {
    display: block;
  }
</style>
