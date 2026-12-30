<script lang="ts">
  // Formulario de alta y edición de un producto (etapa 1.3).
  // Aquí solo se captura; Rust revisa los datos, los limpia y los guarda.
  // Cambiar el precio y quitar el producto piden confirmación (D15, D26).
  // Al editar, la existencia cambia con "Llegó mercancía" o "Corregir
  // existencia" y se ven los últimos movimientos (etapa 1.4, D27).
  import { onMount, tick, untrack } from "svelte";
  import Icon from "./Icon.svelte";
  import StockDialog from "./StockDialog.svelte";
  import TagNameForm from "./TagNameForm.svelte";
  import {
    catalogCreate,
    catalogDeactivate,
    catalogUpdate,
    stockHistory,
    tagList,
    type Category,
    type Movement,
    type ProductDetail,
    type ProductInput,
    type Tag,
  } from "../api";
  import { centsToInput, formatCents, parseMoneyField } from "../utils/money";
  import { formatQty, parseQtyField, qtyToField } from "../utils/quantity";

  let {
    product = null,
    initialBarcode = "",
    categories,
    onSaved,
    onRemoved,
    onClose,
  }: {
    /** null para un producto nuevo. */
    product?: ProductDetail | null;
    /** Código que llegó del lector ("Alta rápida"). */
    initialBarcode?: string;
    categories: Category[];
    onSaved: (saved: ProductDetail, isNew: boolean) => void;
    onRemoved: (name: string) => void;
    onClose: () => void;
  } = $props();

  // El formulario parte de los datos con los que se abrió (se crea de nuevo
  // cada vez que se abre), así que se toma una copia una sola vez.
  const start = untrack(() => ({ product, initialBarcode }));
  const isNew = !start.product;
  const units: { id: ProductInput["unit"]; label: string; hint: string }[] = [
    { id: "piece", label: "Por pieza", hint: "Se cobra por unidad" },
    { id: "kg", label: "Por kilo", hint: "Se cobra por peso" },
    { id: "service", label: "Servicio", hint: "Sin existencia (copias, impresiones)" },
  ];

  let barcode = $state(start.product?.barcode ?? start.initialBarcode);
  let name = $state(start.product?.name ?? "");
  let price = $state(start.product ? centsToInput(start.product.priceCents) : "");
  let cost = $state(start.product?.costCents != null ? centsToInput(start.product.costCents) : "");
  let unit = $state<ProductInput["unit"]>(start.product?.unit ?? "piece");
  let categoryId = $state<number | null>(start.product?.categoryId ?? null);
  let initialStock = $state("");
  let minStock = $state(start.product?.minStockMilli != null ? qtyToField(start.product.minStockMilli) : "");
  let quickButton = $state(start.product?.quickButton ?? false);

  /** Etiquetas (D56): todas las que hay y las que lleva este producto. */
  let tags = $state<Tag[]>(start.product?.tags ?? []);
  let tagIds = $state<number[]>((start.product?.tags ?? []).map((t) => t.id));
  let creatingTag = $state(false);

  async function loadTags() {
    try {
      tags = await tagList();
    } catch (e) {
      error = String(e);
    }
  }

  function toggleTag(id: number) {
    tagIds = tagIds.includes(id) ? tagIds.filter((t) => t !== id) : [...tagIds, id];
  }

  /** Se creó una etiqueta aquí mismo (o se eligió una que ya existía). */
  async function tagReady(tag: Tag) {
    creatingTag = false;
    if (!tagIds.includes(tag.id)) tagIds = [...tagIds, tag.id];
    await loadTags();
  }

  let error = $state<string | null>(null);
  let busy = $state(false);
  /** Confirmaciones: cambio de precio y quitar producto. */
  let confirmPrice = $state<{ input: ProductInput; newCents: number } | null>(null);
  let confirmRemove = $state(false);

  /** Existencia al día (cambia con los movimientos sin cerrar el formulario). */
  let current = $state<ProductDetail | null>(start.product);
  let movements = $state<Movement[]>([]);
  let stockMode = $state<"receive" | "correct" | null>(null);
  let stockMessage = $state<string | null>(null);
  /** El producto en el mínimo o abajo. */
  let isLow = $derived(
    !!current && current.trackStock && current.minStockMilli !== null && current.stockMilli <= current.minStockMilli,
  );

  async function loadMovements() {
    if (!current) return;
    try {
      movements = await stockHistory(current.id);
    } catch (e) {
      error = String(e);
    }
  }

  function stockDone(updated: ProductDetail, message: string) {
    current = updated;
    stockMode = null;
    stockMessage = message;
    loadMovements();
  }

  /** "12 piezas" o "1.500 kg". */
  function amount(milli: number, u: string): string {
    return u === "kg" ? formatQty(milli, "kg") : `${formatQty(milli, "piece")} ${Math.abs(milli) === 1000 ? "pieza" : "piezas"}`;
  }

  /** Qué fue cada movimiento, en palabras. */
  function movementText(m: Movement): string {
    switch (m.reason) {
      case "sale":
        return m.folio ? `Venta ${m.folio}` : "Venta";
      case "sale_cancel":
        return m.folio ? `Se canceló la venta ${m.folio}` : "Venta cancelada";
      case "purchase":
        return "Llegó mercancía";
      case "adjustment":
        return m.note ? `Corrección: ${m.note}` : "Corrección";
      case "initial":
        return "Existencia al dar de alta";
    }
  }

  function movementDate(iso: string): string {
    return new Date(iso).toLocaleString("es-MX", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });
  }

  let barcodeInput: HTMLInputElement;
  let nameInput: HTMLInputElement;
  let tracksStock = $derived(unit !== "service");
  let qtyUnit = $derived(unit === "kg" ? "kg" : "piezas");

  /** Revisa lo que se puede revisar aquí y arma lo que se manda a Rust. */
  function buildInput(): ProductInput | null {
    if (!name.trim()) {
      error = "Escribe el nombre del producto.";
      nameInput.focus();
      return null;
    }
    const priceCents = parseMoneyField(price);
    if (priceCents === null) {
      error = "Revisa el precio. Escribe solo números, por ejemplo 23.50.";
      return null;
    }
    let costCents: number | null = null;
    if (cost.trim()) {
      costCents = parseMoneyField(cost);
      if (costCents === null) {
        error = "Revisa el costo. Escribe solo números o déjalo vacío.";
        return null;
      }
    }
    let initialStockMilli: number | null = null;
    if (isNew && tracksStock && initialStock.trim()) {
      initialStockMilli = parseQtyField(initialStock, unit);
      if (initialStockMilli === null) {
        error = unit === "kg" ? "Revisa la existencia, por ejemplo 2.5." : "Revisa la existencia: solo piezas enteras.";
        return null;
      }
    }
    let minStockMilli: number | null = null;
    if (tracksStock && minStock.trim()) {
      minStockMilli = parseQtyField(minStock, unit);
      if (minStockMilli === null) {
        error = "Revisa el mínimo, o déjalo vacío.";
        return null;
      }
    }
    return {
      barcode: barcode.trim() || null,
      name,
      categoryId,
      priceCents,
      costCents,
      unit,
      minStockMilli,
      quickButton,
      initialStockMilli,
      tagIds,
    };
  }

  async function save(event?: SubmitEvent) {
    event?.preventDefault();
    if (busy) return;
    error = null;
    const input = buildInput();
    if (!input) return;
    // Cambiar el precio de un producto que ya existe se confirma.
    if (product && input.priceCents !== product.priceCents) {
      confirmPrice = { input, newCents: input.priceCents };
      return;
    }
    await store(input);
  }

  async function store(input: ProductInput) {
    busy = true;
    error = null;
    try {
      const saved = product ? await catalogUpdate(product.id, input) : await catalogCreate(input);
      onSaved(saved, isNew);
    } catch (e) {
      error = String(e);
      confirmPrice = null;
      busy = false;
    }
  }

  async function remove() {
    if (!product || busy) return;
    busy = true;
    try {
      await catalogDeactivate(product.id);
      onRemoved(product.name);
    } catch (e) {
      error = String(e);
      confirmRemove = false;
      busy = false;
    }
  }

  // El lector manda el código y Enter: en el campo de código, Enter pasa al
  // nombre en lugar de guardar.
  function onBarcodeKey(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      nameInput.focus();
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape" || busy || stockMode) return;
    if (confirmPrice) confirmPrice = null;
    else if (confirmRemove) confirmRemove = false;
  }

  onMount(async () => {
    await tick();
    // Producto nuevo sin código: primero el código (se puede escanear).
    // Con código ya puesto (Alta rápida) o al editar: el nombre.
    if (isNew && !barcode) barcodeInput.focus();
    else nameInput.focus();
    loadMovements();
    loadTags();
  });
</script>

<svelte:window onkeydown={onKeydown} />

<form class="form" onsubmit={save}>
  <header class="top">
    <h1>{isNew ? "Nuevo producto" : "Editar producto"}</h1>
    <button type="button" class="btn" onclick={onClose}>
      <Icon name="arrow-left" />
      Regresar sin guardar
    </button>
  </header>

  {#if error}
    <div class="infobar" role="alert">
      <Icon name="warning" />
      <span>{error}</span>
    </div>
  {/if}

  <div class="fields">
    <label class="field">
      <span class="label">Código de barras</span>
      <input
        bind:this={barcodeInput}
        bind:value={barcode}
        onkeydown={onBarcodeKey}
        autocomplete="off"
        spellcheck="false"
        placeholder="Escanéalo con el lector"
      />
      <span class="hint">Si el producto no tiene código, déjalo vacío.</span>
    </label>

    <label class="field">
      <span class="label">Nombre</span>
      <input bind:this={nameInput} bind:value={name} autocomplete="off" maxlength="80" placeholder="Ejemplo: Galletas de avena 300 g" />
    </label>

    <label class="field">
      <span class="label">Precio de venta</span>
      <div class="money">
        <span>$</span>
        <input bind:value={price} inputmode="decimal" autocomplete="off" placeholder="0.00" />
      </div>
      {#if product}
        <span class="hint">Precio actual: {formatCents(product.priceCents)}</span>
      {/if}
    </label>

    <label class="field">
      <span class="label">Costo (opcional)</span>
      <div class="money">
        <span>$</span>
        <input bind:value={cost} inputmode="decimal" autocomplete="off" placeholder="Lo que te cuesta a ti" />
      </div>
    </label>

    {#if tracksStock}
      {#if isNew}
        <label class="field">
          <span class="label">Existencia inicial ({qtyUnit}, opcional)</span>
          <input bind:value={initialStock} inputmode="decimal" autocomplete="off" placeholder="¿Cuántos hay ahora?" />
        </label>
      {:else if current}
        <div class="field wide">
          <span class="label">Existencia (baja sola con cada venta)</span>
          <div class="stock-row">
            <span class="readonly" class:low={isLow || current.checkStock}>
              {amount(current.stockMilli, current.unit)}
              {#if current.checkStock}<span class="low-tag"><Icon name="warning" size={24} />Revisar inventario</span>{:else if isLow}<span class="low-tag"><Icon name="warning" size={24} />Se está acabando</span>{/if}
            </span>
            <button type="button" class="btn" onclick={() => ((stockMode = "receive"), (stockMessage = null))}>
              <Icon name="truck" />
              Llegó mercancía
            </button>
            <button type="button" class="btn" onclick={() => ((stockMode = "correct"), (stockMessage = null))}>
              <Icon name="list-checks" />
              Corregir existencia
            </button>
          </div>
          {#if stockMessage}
            <div class="ok" role="status"><Icon name="check-circle" /><span>{stockMessage}</span></div>
          {/if}
        </div>
      {/if}
      <label class="field">
        <span class="label">Avisar cuando queden ({qtyUnit}, opcional)</span>
        <input bind:value={minStock} inputmode="decimal" autocomplete="off" placeholder="Ejemplo: 3" />
      </label>
    {/if}

    {#if tracksStock && current && current.trackStock}
      <div class="field wide stock-box">
        <span class="label history-title"><Icon name="clock-counter-clockwise" size={24} />Movimientos recientes</span>
        {#if movements.length === 0}
          <span class="hint">Todavía no hay movimientos.</span>
        {:else}
          <ul class="history">
            {#each movements as m (m.id)}
              <li>
                <span class="when label">{movementDate(m.createdAt)}</span>
                <span class="what">{movementText(m)}</span>
                <span class="qty" class:minus={m.qtyMilli < 0}>
                  {m.qtyMilli > 0 ? "+" : "−"}{amount(Math.abs(m.qtyMilli), current.unit)}
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}

    <fieldset class="field wide">
      <legend class="label">Cómo se vende</legend>
      <div class="choices">
        {#each units as u (u.id)}
          <button type="button" class="choice" class:selected={unit === u.id} aria-pressed={unit === u.id} onclick={() => (unit = u.id)}>
            {#if unit === u.id}<Icon name="check" />{/if}
            <span class="choice-text">
              <span>{u.label}</span>
              <span class="label">{u.hint}</span>
            </span>
          </button>
        {/each}
      </div>
    </fieldset>

    <fieldset class="field wide">
      <legend class="label">Categoría</legend>
      <div class="choices">
        {#each categories as c (c.id)}
          <button
            type="button"
            class="choice"
            class:selected={categoryId === c.id}
            aria-pressed={categoryId === c.id}
            onclick={() => (categoryId = c.id)}
          >
            <span class="dot" style:background={c.color}></span>
            <span>{c.name}</span>
          </button>
        {/each}
        <button type="button" class="choice" class:selected={categoryId === null} aria-pressed={categoryId === null} onclick={() => (categoryId = null)}>
          <span>Sin categoría</span>
        </button>
      </div>
    </fieldset>

    <fieldset class="field wide">
      <legend class="label">Etiquetas (opcional, puede llevar varias)</legend>
      <div class="choices">
        {#each tags as t (t.id)}
          {@const on = tagIds.includes(t.id)}
          <button type="button" class="choice" class:selected={on} aria-pressed={on} onclick={() => toggleTag(t.id)}>
            {#if on}<Icon name="check" />{/if}
            <span>{t.name}</span>
          </button>
        {/each}
        {#if creatingTag}
          <TagNameForm onDone={tagReady} onCancel={() => (creatingTag = false)} />
        {:else}
          <button type="button" class="choice" onclick={() => (creatingTag = true)}>
            <Icon name="plus" />
            <span>Nueva etiqueta</span>
          </button>
        {/if}
      </div>
      <span class="hint">Sirven para ver en Reportes cuánto se vende de cada grupo.</span>
    </fieldset>

    <div class="field wide">
      <button type="button" class="choice toggle" class:selected={quickButton} aria-pressed={quickButton} onclick={() => (quickButton = !quickButton)}>
        <span class="box">{#if quickButton}<Icon name="check" size={24} />{/if}</span>
        <span class="choice-text">
          <span>Mostrar como botón rápido en Vender</span>
          <span class="label">Para productos sin código, como dulces sueltos o copias.</span>
        </span>
      </button>
    </div>
  </div>

  <footer class="actions">
    <button type="submit" class="btn btn-primary save" disabled={busy}>
      <Icon name="floppy-disk" />
      {isNew ? "Guardar producto nuevo" : "Guardar cambios"}
    </button>
    {#if product}
      <button type="button" class="btn btn-danger" disabled={busy} onclick={() => (confirmRemove = true)}>
        <Icon name="trash" />
        Quitar producto
      </button>
    {/if}
  </footer>
</form>

{#if stockMode && current}
  <StockDialog product={current} mode={stockMode} onDone={stockDone} onClose={() => (stockMode = null)} />
{/if}

{#if confirmPrice && product}
  <div class="overlay">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="price-title">
      <h2 id="price-title"><Icon name="warning" />Cambiar precio</h2>
      <p>
        <strong>{confirmPrice.input.name.trim()}</strong><br />
        Antes: {formatCents(product.priceCents)}. Ahora: <strong>{formatCents(confirmPrice.newCents)}</strong>.
      </p>
      <p class="label">Las ventas que ya se hicieron no cambian.</p>
      <div class="dialog-actions">
        <button class="btn" onclick={() => (confirmPrice = null)}><Icon name="arrow-left" />No, regresar</button>
        <button class="btn btn-primary" disabled={busy} onclick={() => confirmPrice && store(confirmPrice.input)}>
          <Icon name="check" />Sí, cambiar a {formatCents(confirmPrice.newCents)}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if confirmRemove && product}
  <div class="overlay">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="remove-title">
      <h2 id="remove-title"><Icon name="warning" />Quitar producto</h2>
      <p>¿Quitar <strong>{product.name}</strong> del catálogo? Ya no aparecerá al buscar ni al escanear.</p>
      <p class="label">Las ventas pasadas no cambian.</p>
      <div class="dialog-actions">
        <button class="btn" onclick={() => (confirmRemove = false)}><Icon name="arrow-left" />No, dejarlo</button>
        <button class="btn btn-danger-filled" disabled={busy} onclick={remove}><Icon name="trash" />Sí, quitar producto</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    height: 100%;
    min-height: 0;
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
  .fields {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-4) var(--space-5);
    align-content: start;
    padding: 2px var(--space-4) 2px 2px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    min-width: 0;
    margin: 0;
    padding: 0;
    border: none;
  }
  .field.wide {
    grid-column: 1 / -1;
  }
  legend {
    padding: 0;
    margin-bottom: var(--space-1);
  }
  .hint {
    font-size: var(--text-label);
    color: var(--color-muted-foreground);
  }
  input {
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    font: inherit;
    font-size: var(--text-item);
    color: var(--color-foreground);
    background: var(--color-card);
    min-width: 0;
  }
  input::placeholder {
    color: var(--color-muted-foreground);
  }
  input:focus {
    outline: none;
    border-bottom-color: var(--color-accent);
  }
  .money {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
  }
  .money input {
    flex: 1;
  }
  .readonly {
    display: flex;
    align-items: center;
    min-height: var(--control-min-height);
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
  }

  /* Opciones como botones grandes (nada de listas desplegables) */
  .choices {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }
  .choice {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--control-min-height);
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-foreground);
    text-align: left;
  }
  .choice:hover {
    background: var(--color-muted);
  }
  .choice.selected {
    border: 2px solid var(--color-accent);
    background: var(--color-accent-soft);
    font-weight: var(--weight-semibold);
  }
  .choice :global(.icon) {
    color: var(--color-accent);
  }
  .choice-text {
    display: flex;
    flex-direction: column;
  }
  .choice-text .label {
    font-weight: var(--weight-regular);
  }
  .dot {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    flex: none;
  }
  .toggle {
    align-self: flex-start;
  }
  .box {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
    flex: none;
  }
  .toggle.selected .box {
    border-color: var(--color-accent);
  }

  .readonly.low {
    color: var(--color-warning-icon);
  }
  .low-tag {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    margin-left: var(--space-3);
    font-size: var(--text-label);
  }
  .stock-box {
    gap: var(--space-2);
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--color-divider);
    border-radius: var(--radius-control);
  }
  .stock-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-3);
  }
  .stock-row .readonly {
    min-width: 200px;
  }
  .stock-row .btn :global(.icon) {
    color: var(--color-accent);
  }
  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--color-primary);
    border-radius: var(--radius-control);
    background: var(--color-primary-soft);
    color: var(--color-primary-ink);
  }
  .history-title {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
  .history {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .history li {
    display: grid;
    grid-template-columns: 190px 1fr auto;
    gap: var(--space-3);
    align-items: baseline;
    padding: var(--space-1) 0;
    border-bottom: 1px solid var(--color-divider);
  }
  .history .qty {
    font-weight: var(--weight-semibold);
    color: var(--color-primary-ink);
  }
  .history .qty.minus {
    color: var(--color-foreground);
  }

  .actions {
    display: flex;
    gap: var(--space-3);
    padding-top: var(--space-3);
    border-top: 1px solid var(--color-divider);
  }
  .actions .save {
    flex: 1;
  }
  .actions .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
