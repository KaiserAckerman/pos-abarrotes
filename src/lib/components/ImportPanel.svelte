<script lang="ts">
  // Cargar productos desde Excel o CSV (etapa 1.6, D29).
  // Paso 1: elegir el archivo. Paso 2: Rust lo revisa sin guardar nada y aquí
  // se muestra qué va a pasar. Solo al tocar "Cargar" se guarda (con respaldo).
  import Icon from "./Icon.svelte";
  import { catalogImport, catalogImportPreview, catalogTemplate, type ImportSummary } from "../api";
  import { formatCents } from "../utils/money";
  import { formatQty } from "../utils/quantity";

  let {
    onDone,
    onClose,
  }: {
    onDone: (message: string) => void;
    onClose: () => void;
  } = $props();

  let fileInput: HTMLInputElement;
  let file = $state<{ name: string; bytes: number[] } | null>(null);
  let summary = $state<ImportSummary | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  /** Dónde quedó la plantilla descargada. */
  let templatePath = $state<string | null>(null);

  async function downloadTemplate() {
    error = null;
    try {
      templatePath = await catalogTemplate();
    } catch (e) {
      error = String(e);
    }
  }

  let loadable = $derived(summary ? summary.newCount + summary.updatedCount : 0);

  function plural(n: number, one: string, many: string): string {
    return `${n.toLocaleString("es-MX")} ${n === 1 ? one : many}`;
  }

  async function picked() {
    const chosen = fileInput.files?.[0];
    fileInput.value = "";
    if (!chosen) return;
    error = null;
    summary = null;
    busy = true;
    try {
      const bytes = Array.from(new Uint8Array(await chosen.arrayBuffer()));
      file = { name: chosen.name, bytes };
      summary = await catalogImportPreview(chosen.name, bytes);
    } catch (e) {
      file = null;
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function load() {
    if (!file || busy) return;
    busy = true;
    error = null;
    try {
      const done = await catalogImport(file.name, file.bytes);
      const parts: string[] = [];
      if (done.newCount) parts.push(`se dieron de alta ${plural(done.newCount, "producto", "productos")}`);
      if (done.updatedCount) parts.push(`se actualizaron ${plural(done.updatedCount, "producto", "productos")}`);
      let text = `Listo: ${parts.join(" y ")}.`;
      if (done.problemCount) text += ` ${plural(done.problemCount, "renglón no se cargó", "renglones no se cargaron")}.`;
      onDone(text);
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  function chooseAnother() {
    summary = null;
    file = null;
    error = null;
    fileInput.click();
  }

  function stockText(unit: string, milli: number | null): string {
    if (unit === "service") return "Servicio";
    if (milli === null) return "";
    return unit === "kg" ? formatQty(milli, "kg") : `${formatQty(milli, unit)} pzas`;
  }
</script>

<input
  bind:this={fileInput}
  type="file"
  accept=".xlsx,.xls,.xlsm,.ods,.csv"
  class="hidden"
  onchange={picked}
/>

<header class="top">
  <h1>{summary ? "Revisa antes de cargar" : "Cargar productos desde Excel"}</h1>
  <button type="button" class="btn" onclick={onClose} disabled={busy}>
    <Icon name="arrow-left" />
    Regresar a Productos
  </button>
</header>

{#if error}
  <div class="infobar" role="alert">
    <Icon name="warning" />
    <span>{error}</span>
  </div>
{/if}

{#if !summary}
  <div class="intro">
    <p class="lead">
      Sirve para dar de alta muchos productos de una vez. Usa un archivo de Excel (.xlsx) o CSV con un renglón por
      producto y los nombres de las columnas en el primer renglón.
    </p>

    <dl class="columns">
      <dt>Obligatorias</dt>
      <dd><strong>Nombre</strong> y <strong>Precio</strong> (precio de venta, por pieza o por kilo).</dd>
      <dt>Opcionales</dt>
      <dd>
        <strong>Código</strong> de barras, <strong>Categoría</strong>, <strong>Costo</strong>,
        <strong>Existencia</strong>, <strong>Unidad</strong> (pieza, kilo o servicio) y <strong>Mínimo</strong>.
      </dd>
      <dt>Si ya existe</dt>
      <dd>
        Un producto con el mismo código (o el mismo nombre, si no tiene código) se actualiza con el nombre y el precio
        del archivo. Su existencia no cambia.
      </dd>
    </dl>

    <p class="label">Primero se revisa el archivo. Nada se guarda hasta que toques "Cargar".</p>

    <div class="pick-row">
      <button class="btn btn-primary pick" onclick={() => fileInput.click()} disabled={busy}>
        <Icon name="file-xls" />
        {busy ? "Revisando el archivo…" : "Elegir archivo"}
      </button>
      <button class="btn" onclick={downloadTemplate} disabled={busy}>
        <Icon name="download-simple" />
        Descargar plantilla
      </button>
    </div>
    {#if templatePath}
      <p class="template" role="status">
        <Icon name="check-circle" size={24} />
        <span>
          Se guardó la plantilla en <strong>{templatePath}</strong>. Ábrela con Excel, llena un renglón por producto,
          guárdala y luego elígela con "Elegir archivo".
        </span>
      </p>
    {/if}
  </div>
{:else}
  <div class="review">
    <p class="file label">
      <Icon name="file-xls" size={24} />
      {summary.fileName}{summary.sheetName ? `, hoja "${summary.sheetName}"` : ""}: {plural(summary.rowCount, "renglón", "renglones")}
      con datos.
    </p>

    <ul class="outcome">
      {#if summary.newCount}
        <li class="good">
          <Icon name="plus" />
          <span><strong>{plural(summary.newCount, "producto nuevo", "productos nuevos")}</strong> se dan de alta.</span>
        </li>
      {/if}
      {#if summary.updatedCount}
        <li class="good">
          <Icon name="pencil-simple" />
          <span>
            <strong>{plural(summary.updatedCount, "producto ya estaba", "productos ya estaban")}</strong>: se actualizan
            su nombre y precio{summary.stockIgnoredCount
              ? `. La existencia que trae el archivo no se usa en ${summary.stockIgnoredCount === 1 ? "ese" : "esos"}; para cambiarla está "Corregir existencia"`
              : ""}.
          </span>
        </li>
      {/if}
      {#if summary.newCategories.length}
        <li>
          <Icon name="info" />
          <span>
            {summary.newCategories.length === 1 ? "Se crea la categoría" : "Se crean las categorías"}
            <strong>{summary.newCategories.join(", ")}</strong>.
          </span>
        </li>
      {/if}
      {#if summary.problemCount}
        <li class="bad">
          <Icon name="warning" />
          <span>
            <strong>{plural(summary.problemCount, "renglón tiene", "renglones tienen")} problemas</strong> y no se
            {summary.problemCount === 1 ? "carga" : "cargan"}. Puedes corregirlos en Excel y volver a elegir el archivo,
            o cargar los demás ahora.
          </span>
        </li>
      {/if}
    </ul>

    {#if summary.problems.length}
      <ul class="problems">
        {#each summary.problems as p (p.line)}
          <li><span class="line">Renglón {p.line}</span>{p.message}</li>
        {/each}
        {#if summary.problemCount > summary.problems.length}
          <li class="label">Y {summary.problemCount - summary.problems.length} más.</li>
        {/if}
      </ul>
    {/if}

    {#if summary.sample.length}
      <h2 class="label">Así se leyeron los primeros productos:</h2>
      <table class="sample">
        <thead class="label">
          <tr><th>Producto</th><th>Código</th><th class="right">Precio</th><th class="right">Existencia</th></tr>
        </thead>
        <tbody>
          {#each summary.sample as r (r.line)}
            <tr>
              <td>
                {r.name}
                {#if r.updates}<span class="tag">ya estaba</span>{/if}
                <span class="label cat">{r.category ?? "Sin categoría"}</span>
              </td>
              <td class="code">{r.barcode ?? "Sin código"}</td>
              <td class="right">{formatCents(r.priceCents)}{r.unit === "kg" ? " / kg" : ""}</td>
              <td class="right">{stockText(r.unit, r.stockMilli)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  <div class="dialog-actions">
    <button class="btn" onclick={chooseAnother} disabled={busy}>
      <Icon name="file-xls" />
      Elegir otro archivo
    </button>
    <button class="btn btn-primary" onclick={load} disabled={busy || loadable === 0}>
      <Icon name="check" />
      {busy ? "Cargando…" : loadable === 0 ? "No hay productos para cargar" : `Cargar ${plural(loadable, "producto", "productos")}`}
    </button>
  </div>
{/if}

<style>
  .pick-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    align-items: center;
  }
  .template {
    display: flex;
    gap: var(--space-2);
    align-items: flex-start;
    margin: var(--space-3) 0 0;
    word-break: break-word;
  }
  .template :global(.icon) {
    color: var(--color-primary-ink);
  }
  .hidden {
    display: none;
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  h1 {
    margin: 0;
    font-size: var(--text-page);
  }
  .intro {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    max-width: 860px;
  }
  .lead {
    margin: 0;
    font-size: var(--text-item);
  }
  .columns {
    display: grid;
    grid-template-columns: 170px 1fr;
    gap: var(--space-3) var(--space-4);
    margin: 0;
    padding: var(--space-4);
    border: 1px solid var(--color-divider);
    border-radius: var(--radius-card);
  }
  .columns dt {
    font-weight: var(--weight-semibold);
    color: var(--color-muted-foreground);
  }
  .columns dd {
    margin: 0;
  }
  .label {
    margin: 0;
  }
  .pick {
    align-self: flex-start;
    min-width: 260px;
  }
  .review {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .file {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .outcome {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--text-item);
  }
  .outcome li {
    display: flex;
    align-items: flex-start;
    gap: var(--space-3);
  }
  .outcome li :global(.icon) {
    color: var(--color-accent);
  }
  .outcome .good :global(.icon) {
    color: var(--color-primary);
  }
  .outcome .bad :global(.icon) {
    color: var(--color-warning-icon);
  }
  .problems {
    flex: none;
    max-height: 220px;
    overflow-y: auto;
    margin: 0;
    padding: var(--space-2) var(--space-4);
    list-style: none;
    border: 1px solid var(--color-warning-border);
    border-radius: var(--radius-control);
    background: var(--color-warning-bg);
    color: var(--color-warning-ink);
  }
  .problems li {
    padding: var(--space-1) 0;
  }
  .line {
    display: inline-block;
    min-width: 130px;
    font-weight: var(--weight-semibold);
  }
  h2 {
    margin: var(--space-2) 0 0;
    font-weight: normal;
  }
  .sample {
    width: 100%;
    border-collapse: collapse;
  }
  .sample th {
    text-align: left;
    font-weight: normal;
    padding: 0 var(--space-3) var(--space-1);
  }
  .sample td {
    padding: var(--space-2) var(--space-3);
    border-top: 1px solid var(--color-divider);
    vertical-align: top;
  }
  .sample .right {
    text-align: right;
    white-space: nowrap;
  }
  .cat {
    display: block;
  }
  .code {
    color: var(--color-muted-foreground);
  }
  .tag {
    margin-left: var(--space-2);
    padding: 0 var(--space-2);
    border-radius: var(--radius-control);
    background: var(--color-accent-soft);
    color: var(--color-accent);
    font-size: var(--text-label);
  }
</style>
