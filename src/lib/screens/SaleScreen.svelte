<script lang="ts">
  // Pantalla de venta (etapa 1.1: venta en curso).
  // Toda la lógica (qué se agrega, cantidades, total) vive en Rust; aquí solo
  // se captura lo que hace el usuario y se dibuja la venta que regresa Rust.
  import { onMount, tick } from "svelte";
  import Icon from "../components/Icon.svelte";
  import {
    getCurrentSale,
    saleAddBarcode,
    saleAddProduct,
    saleChangeQty,
    saleRemoveLine,
    saleUndoRemove,
    searchProducts,
    type Product,
    type SaleView,
  } from "../api";
  import { formatCents } from "../utils/money";
  import { formatQty } from "../utils/quantity";

  const emptySale: SaleView = {
    lines: [],
    totalCents: 0,
    itemCountMilli: 0,
    lastLineId: null,
    canUndoRemove: false,
  };

  let input: HTMLInputElement;
  let list = $state<HTMLElement>();
  let code = $state("");
  let sale = $state<SaleView>(emptySale);
  let results = $state<Product[]>([]);
  /** Aviso ámbar: código no registrado o un error. */
  let notice = $state<string | null>(null);
  /** Nombre del último producto quitado, para ofrecer "Deshacer". */
  let removedName = $state<string | null>(null);

  // Si lo escrito lleva letras, es una búsqueda por nombre; si son solo
  // números, es un código de barras (lo que manda el lector) y se espera Enter.
  let isNameSearch = $derived(/\p{L}/u.test(code) && code.trim().length >= 2);

  let items = $derived(sale.itemCountMilli / 1000);
  let itemsLabel = $derived(
    `${items.toLocaleString("es-MX", { maximumFractionDigits: 3 })} ${items === 1 ? "artículo" : "artículos"}`,
  );

  // El campo de escaneo está siempre activo: si pierde el foco, lo recupera.
  function keepFocus() {
    setTimeout(() => input?.focus(), 0);
  }

  /** Aplica la venta que regresó Rust y lleva la vista al renglón tocado. */
  async function show(view: SaleView) {
    sale = view;
    if (!view.canUndoRemove) removedName = null;
    await tick();
    list?.querySelector(".line.recent")?.scrollIntoView({ block: "nearest" });
  }

  /** Ejecuta una acción sobre la venta y muestra el error en el aviso si falla. */
  async function run(action: () => Promise<SaleView>) {
    try {
      notice = null;
      await show(await action());
    } catch (e) {
      notice = String(e);
    }
  }

  function clearInput() {
    code = "";
    results = [];
  }

  // Búsqueda mientras se escribe. `searchSeq` descarta respuestas viejas.
  let searchSeq = 0;
  $effect(() => {
    const query = code;
    if (!isNameSearch) {
      results = [];
      return;
    }
    const seq = ++searchSeq;
    const timer = setTimeout(async () => {
      try {
        const found = await searchProducts(query);
        if (seq === searchSeq) results = found;
      } catch (e) {
        if (seq === searchSeq) notice = String(e);
      }
    }, 150);
    return () => clearTimeout(timer);
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const text = code.trim();
    if (!text) return;

    if (!isNameSearch) {
      clearInput();
      try {
        const result = await saleAddBarcode(text);
        await show(result.sale);
        notice = result.found ? null : `El código ${text} no está registrado.`;
      } catch (e) {
        notice = String(e);
      }
      return;
    }

    // Búsqueda por nombre: con Enter se agrega solo si hay un único resultado.
    const found = await searchProducts(text).catch(() => results);
    if (found.length === 1) {
      await addFromSearch(found[0]);
    } else {
      results = found;
      notice = found.length === 0 ? `No se encontró ningún producto con "${text}".` : null;
    }
  }

  async function addFromSearch(product: Product) {
    clearInput();
    await run(() => saleAddProduct(product.id));
    input.focus();
  }

  async function remove(lineId: number, name: string) {
    await run(() => saleRemoveLine(lineId));
    removedName = name;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      clearInput();
      notice = null;
    }
  }

  onMount(async () => {
    input.focus();
    // La venta vive en Rust: al regresar a esta pestaña sigue igual.
    await run(getCurrentSale);
  });
</script>

<div class="sale">
  <section class="card items">
    <form class="scan" onsubmit={submit}>
      <label class="scan-label" for="scan">
        <Icon name={isNameSearch ? "magnifying-glass" : "barcode"} />
        <span class="label">Código o nombre</span>
      </label>
      <div class="field">
        <input
          id="scan"
          bind:this={input}
          bind:value={code}
          onblur={keepFocus}
          onkeydown={onKeydown}
          autocomplete="off"
          spellcheck="false"
          placeholder="Escanea el producto o escribe su nombre"
        />
        {#if code}
          <button type="button" class="clear" onclick={() => { clearInput(); notice = null; }}>
            <Icon name="x" size={24} />
            <span>Borrar</span>
          </button>
        {/if}
      </div>
    </form>

    {#if notice}
      <div class="infobar" role="alert">
        <Icon name="warning" />
        <span>{notice}</span>
      </div>
    {/if}

    {#if removedName && sale.canUndoRemove}
      <div class="undo" role="status">
        <Icon name="trash" />
        <span>Se quitó <strong>{removedName}</strong>.</span>
        <button class="btn" onclick={() => run(saleUndoRemove)}>
          <Icon name="arrow-counter-clockwise" />
          Deshacer
        </button>
      </div>
    {/if}

    {#if isNameSearch && results.length > 0}
      <div class="results" aria-label="Resultados de la búsqueda">
        <span class="label">Toca el producto para agregarlo</span>
        {#each results as product (product.id)}
          <button class="result" onclick={() => addFromSearch(product)}>
            <Icon name="plus" />
            <span class="result-name">{product.name}</span>
            <span class="result-price">{formatCents(product.priceCents)}</span>
          </button>
        {/each}
      </div>
    {:else if sale.lines.length === 0}
      <p class="empty">
        La venta está vacía.<br />
        <span class="label">Escanea un producto o escribe su nombre arriba.</span>
      </p>
    {:else}
      <div class="head label" aria-hidden="true">
        <span>Producto</span>
        <span class="center">Cantidad</span>
        <span class="right">Importe</span>
        <span></span>
      </div>
      <ul class="lines" bind:this={list}>
        {#each sale.lines as line (line.lineId)}
          <li class="line" class:recent={line.lineId === sale.lastLineId}>
            <div class="what">
              <span class="name">{line.name}</span>
              <span class="label">{formatCents(line.unitPriceCents)} cada uno</span>
            </div>
            <div class="stepper" role="group" aria-label="Cantidad de {line.name}">
              <button
                aria-label="Uno menos"
                disabled={line.qtyMilli <= 1000}
                onclick={() => run(() => saleChangeQty(line.lineId, -1))}
              >
                <Icon name="minus" />
              </button>
              <span class="qty">{formatQty(line.qtyMilli, line.unit)}</span>
              <button aria-label="Uno más" onclick={() => run(() => saleChangeQty(line.lineId, 1))}>
                <Icon name="plus" />
              </button>
            </div>
            <span class="amount">{formatCents(line.lineTotalCents)}</span>
            <button class="btn btn-danger remove" onclick={() => remove(line.lineId, line.name)}>
              <Icon name="trash" />
              Quitar
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <aside class="card pay">
    <span class="label">Total</span>
    <span class="total">{formatCents(sale.totalCents)}</span>
    <span class="label">{itemsLabel}</span>
    <div class="pay-actions">
      <button class="btn btn-primary" disabled>Efectivo</button>
      <span class="label soon">El cobro se agrega en la siguiente versión.</span>
    </div>
  </aside>
</div>

<style>
  .sale {
    display: grid;
    grid-template-columns: 1fr 380px;
    gap: var(--space-4);
    height: 100%;
  }
  .items,
  .pay {
    padding: var(--space-5);
    min-height: 0;
  }
  .items {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  /* Campo de escaneo y búsqueda */
  .scan {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .scan-label {
    display: flex;
    flex-direction: column;
    align-items: center;
    color: var(--color-accent);
    min-width: 72px;
  }
  .field {
    flex: 1;
    display: flex;
    gap: var(--space-3);
  }
  .field input {
    flex: 1;
    min-width: 0;
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    font: inherit;
    font-size: var(--text-item);
    color: var(--color-foreground);
  }
  .field input::placeholder {
    color: var(--color-muted-foreground);
  }
  .field input:focus {
    outline: none;
    border-bottom-color: var(--color-accent);
  }
  .clear {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-foreground);
  }
  .clear:hover {
    background: var(--color-muted);
  }

  /* Aviso para deshacer (neutro, no es un error) */
  .undo {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-muted);
  }
  .undo span {
    flex: 1;
  }
  .undo :global(.icon) {
    color: var(--color-muted-foreground);
  }
  .undo .btn :global(.icon) {
    color: var(--color-accent);
  }

  /* Resultados de búsqueda */
  .results {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    overflow-y: auto;
  }
  .result {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-foreground);
    text-align: left;
  }
  .result:hover {
    background: var(--color-accent-soft);
    border-color: var(--color-accent);
  }
  .result :global(.icon) {
    color: var(--color-accent);
  }
  .result-name {
    flex: 1;
    font-size: var(--text-item);
  }
  .result-price {
    font-weight: var(--weight-semibold);
  }

  .empty {
    margin: auto;
    text-align: center;
    font-size: var(--text-title);
  }

  /* Renglones de la venta */
  .head,
  .line {
    display: grid;
    /* producto · stepper (64 + 72 + 64 + bordes) · importe · Quitar */
    grid-template-columns: 1fr 204px 130px 140px;
    align-items: center;
    gap: var(--space-4);
  }
  .head {
    padding: 0 var(--space-3);
  }
  .right {
    text-align: right;
  }
  .center {
    text-align: center;
  }
  .lines {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    border-top: 1px solid var(--color-divider);
  }
  .line {
    padding: var(--space-3);
    border-bottom: 1px solid var(--color-divider);
  }
  .line.recent {
    background: var(--color-primary-soft);
  }
  .what {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name {
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
  }
  .amount {
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
    text-align: right;
  }

  /* Stepper − cantidad + en un solo control (guía Fluent 2) */
  .stepper {
    display: flex;
    align-items: stretch;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
  }
  .stepper button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--control-min-height);
    min-height: var(--control-min-height);
    border: none;
    background: none;
    color: var(--color-accent);
  }
  .stepper button:hover:not(:disabled) {
    background: var(--color-muted);
  }
  .stepper button:disabled {
    color: var(--color-border);
    cursor: not-allowed;
  }
  .qty {
    display: flex;
    align-items: center;
    justify-content: center;
    min-width: 72px;
    padding: 0 var(--space-2);
    border-left: 1px solid var(--color-divider);
    border-right: 1px solid var(--color-divider);
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
  }
  .remove {
    padding: 0 var(--space-4);
  }
  .stepper .qty {
    flex: 1;
  }

  /* Total y cobro */
  .pay {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .total {
    font-size: var(--text-total);
    font-weight: var(--weight-bold);
    line-height: 1.1;
  }
  .pay-actions {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-top: auto;
  }
  .pay .btn {
    min-height: var(--control-pay-height);
  }
  .pay .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .soon {
    text-align: center;
  }
</style>
