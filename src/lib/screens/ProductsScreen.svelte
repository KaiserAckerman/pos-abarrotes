<script lang="ts">
  // Pantalla Productos (etapa 1.3): buscar, alta, edición y "Alta rápida".
  // Etapa 1.4: filtro "Se están acabando" (en su mínimo o abajo).
  // Filtro "Revisar inventario" (D54): se vendió más de lo que había registrado.
  // Etapa 1.6: "Cargar desde Excel" (ImportPanel).
  // "Etiquetas" (D56): grupos para ver ventas en Reportes (TagsPanel).
  // Con el lector: si el código ya existe se abre para editarlo; si no, se
  // abre el alta con el código ya puesto.
  import { onMount } from "svelte";
  import Icon from "../components/Icon.svelte";
  import ProductForm from "../components/ProductForm.svelte";
  import ImportPanel from "../components/ImportPanel.svelte";
  import TagsPanel from "../components/TagsPanel.svelte";
  import {
    catalogCategories,
    catalogFindBarcode,
    catalogList,
    type Category,
    type ListFilter,
    type ProductDetail,
    type ProductList,
  } from "../api";
  import { formatCents } from "../utils/money";
  import { formatQty } from "../utils/quantity";
  import { sound } from "../utils/sound";

  let {
    initialBarcode = "",
    openTags = false,
    onBackToSale,
  }: {
    /** Código no registrado que llegó desde Vender ("Dar de alta"). */
    initialBarcode?: string;
    /** Abre directo en Etiquetas (desde Reportes). */
    openTags?: boolean;
    onBackToSale: () => void;
  } = $props();

  let input = $state<HTMLInputElement>();
  let query = $state("");
  let list = $state<ProductList>({ products: [], total: 0, lowCount: 0, checkStockCount: 0 });
  /** Todos, los que se están acabando o los de "Revisar inventario". */
  let filter = $state<ListFilter>("all");
  let categories = $state<Category[]>([]);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);
  /** El alta llegó desde Vender: al guardar se ofrece regresar. */
  let fromSale = $state(false);

  /** Formulario abierto: producto a editar, o null para uno nuevo. */
  let editing = $state<{ product: ProductDetail | null; barcode: string } | null>(null);
  /** Pantalla de "Cargar desde Excel" abierta. */
  let importing = $state(false);
  /** Pantalla de Etiquetas abierta. */
  // svelte-ignore state_referenced_locally
  let tagging = $state(openTags);

  let isCode = $derived(/^\d+$/.test(query.trim()));

  async function refresh() {
    try {
      list = await catalogList(isCode ? "" : query, filter);
      error = null;
    } catch (e) {
      error = String(e);
    }
  }

  // La lista se filtra mientras se escribe un nombre. Un código de barras
  // (solo números) espera Enter, igual que en Vender.
  let seq = 0;
  $effect(() => {
    const text = query;
    const only = filter;
    if (/^\d+$/.test(text.trim())) return;
    const mine = ++seq;
    const timer = setTimeout(async () => {
      try {
        const found = await catalogList(text, only);
        if (mine === seq) list = found;
      } catch (e) {
        if (mine === seq) error = String(e);
      }
    }, 150);
    return () => clearTimeout(timer);
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const text = query.trim();
    if (!isCode || !text) return;
    message = null;
    try {
      const found = await catalogFindBarcode(text);
      query = "";
      if (found) {
        sound.ok();
        openForm(found);
      } else {
        openForm(null, text);
      }
    } catch (e) {
      error = String(e);
    }
  }

  function openForm(product: ProductDetail | null, barcode = "") {
    message = null;
    error = null;
    editing = { product, barcode };
  }

  async function closeForm(text: string | null = null) {
    editing = null;
    message = text;
    if (!text) fromSale = false;
    await refresh();
    input?.focus();
  }

  function saved(product: ProductDetail, isNew: boolean) {
    sound.done();
    closeForm(isNew ? `Se guardó el producto nuevo: ${product.name}.` : `Se guardaron los cambios de ${product.name}.`);
  }

  async function imported(text: string) {
    sound.done();
    importing = false;
    fromSale = false;
    try {
      categories = await catalogCategories();
    } catch (e) {
      error = String(e);
    }
    closeForm(text);
  }

  function removed(name: string) {
    fromSale = false;
    closeForm(`Se quitó ${name} del catálogo.`);
  }

  /** "12 piezas", "1.500 kg", o "Servicio". Ámbar si está en el mínimo o abajo. */
  function stockText(p: ProductDetail): string {
    if (!p.trackStock) return "Servicio";
    return p.unit === "kg" ? formatQty(p.stockMilli, "kg") : `${formatQty(p.stockMilli, p.unit)} pzas`;
  }
  function isLow(p: ProductDetail): boolean {
    return p.trackStock && p.minStockMilli !== null && p.stockMilli <= p.minStockMilli;
  }

  onMount(async () => {
    try {
      categories = await catalogCategories();
    } catch (e) {
      error = String(e);
    }
    if (initialBarcode) {
      fromSale = true;
      openForm(null, initialBarcode);
    } else {
      input?.focus();
    }
  });
</script>

<section class="card products">
  {#if importing}
    <ImportPanel onDone={imported} onClose={() => ((importing = false), closeForm())} />
  {:else if tagging}
    <TagsPanel onClose={() => ((tagging = false), closeForm())} />
  {:else if editing}
    <ProductForm
      product={editing.product}
      initialBarcode={editing.barcode}
      {categories}
      onSaved={saved}
      onRemoved={removed}
      onClose={() => closeForm()}
    />
  {:else}
    <header class="top">
      <h1>Productos</h1>
      <div class="top-actions">
        <button class="btn" onclick={() => ((message = null), (error = null), (tagging = true))}>
          <Icon name="tag" />
          Etiquetas
        </button>
        <button class="btn" onclick={() => ((message = null), (error = null), (importing = true))}>
          <Icon name="file-xls" />
          Cargar desde Excel
        </button>
        <button class="btn btn-primary" onclick={() => openForm(null)}>
          <Icon name="plus" />
          Nuevo producto
        </button>
      </div>
    </header>

    <form class="search" onsubmit={submit}>
      <label class="search-label" for="product-search">
        <Icon name={isCode ? "barcode" : "magnifying-glass"} />
      </label>
      <input
        id="product-search"
        bind:this={input}
        bind:value={query}
        autocomplete="off"
        spellcheck="false"
        placeholder="Escanea un producto o escribe su nombre"
      />
      {#if query}
        <button type="button" class="btn" onclick={() => ((query = ""), input?.focus())}>
          <Icon name="x" size={24} />
          Borrar
        </button>
      {/if}
    </form>
    <div class="tip-row">
      <p class="label tip">
        {#if filter === "checkStock"}
          <strong>Revisar inventario:</strong> se vendieron más de los que había registrados. Cuéntalos, toca "Editar"
          y luego "Corregir existencia".
        {:else if filter === "low"}
          <strong>Se están acabando:</strong> llegaron a la cantidad en la que pediste que se avisara.
        {:else}
          Escanea un código para editarlo. Si no está registrado, se abre el alta con el código ya puesto.
        {/if}
      </p>
      <div class="filters">
        {#if filter !== "all"}
          <button class="btn low-filter selected" onclick={() => (filter = "all")}>
            <Icon name="arrow-left" />
            Ver todos los productos
          </button>
        {:else}
          {#if list.checkStockCount > 0}
            <button class="btn low-filter" onclick={() => (filter = "checkStock")}>
              <Icon name="warning" />
              Revisar inventario ({list.checkStockCount})
            </button>
          {/if}
          {#if list.lowCount > 0}
            <button class="btn low-filter" onclick={() => (filter = "low")}>
              <Icon name="warning" />
              Se están acabando ({list.lowCount})
            </button>
          {/if}
        {/if}
      </div>
    </div>

    {#if message}
      <div class="ok" role="status">
        <Icon name="check-circle" />
        <span>{message}</span>
        {#if fromSale}
          <button class="btn" onclick={onBackToSale}>
            <Icon name="shopping-cart" />
            Regresar a Vender
          </button>
        {/if}
      </div>
    {/if}
    {#if error}
      <div class="infobar" role="alert">
        <Icon name="warning" />
        <span>{error}</span>
      </div>
    {/if}

    {#if isCode}
      <p class="empty">Presiona Enter para buscar el código {query.trim()}.</p>
    {:else if list.products.length === 0}
      <p class="empty">
        {#if filter === "checkStock"}
          No hay productos por revisar{query.trim() ? ` con "${query.trim()}"` : ""}.
        {:else if filter === "low"}
          No hay productos que se estén acabando{query.trim() ? ` con "${query.trim()}"` : ""}.
        {:else}
          {query.trim() ? `No hay productos con "${query.trim()}".` : "Todavía no hay productos."}<br />
          <span class="label">Toca "Nuevo producto" para agregar uno, o "Cargar desde Excel" para agregar muchos.</span>
        {/if}
      </p>
    {:else}
      <div class="head label" aria-hidden="true">
        <span>Producto</span>
        <span>Código</span>
        <span class="right">Precio</span>
        <span class="right">Existencia</span>
        <span></span>
      </div>
      <ul class="rows">
        {#each list.products as p (p.id)}
          <li class="row">
            <div class="what">
              <span class="name">{p.name}</span>
              <span class="label cat">
                {#if p.categoryColor}<span class="dot" style:background={p.categoryColor}></span>{/if}
                {p.categoryName ?? "Sin categoría"}{p.quickButton ? ", botón rápido" : ""}
                {#if p.tags.length > 0}
                  <span class="tags"><Icon name="tag" size={18} />{p.tags.map((t) => t.name).join(", ")}</span>
                {/if}
              </span>
            </div>
            <span class="code">{p.barcode ?? "Sin código"}</span>
            <span class="price right" class:zero={p.priceCents === 0}>
              {p.priceCents === 0 ? "Sin precio" : formatCents(p.priceCents)}
            </span>
            <span class="right" class:low={isLow(p) || p.checkStock}>{stockText(p)}</span>
            <button class="btn edit" onclick={() => openForm(p)}>
              <Icon name="pencil-simple" />
              Editar
            </button>
          </li>
        {/each}
      </ul>
      {#if list.total > list.products.length}
        <p class="label more">
          Se muestran {list.products.length} de {list.total} productos. Escribe parte del nombre para encontrar
          los demás.
        </p>
      {:else}
        <p class="label more">{list.total} {list.total === 1 ? "producto" : "productos"}</p>
      {/if}
    {/if}
  {/if}
</section>

<style>
  .products {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    height: 100%;
    min-height: 0;
    padding: var(--space-5);
  }
  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .top-actions {
    display: flex;
    gap: var(--space-3);
  }
  .top-actions .btn:not(.btn-primary) :global(.icon) {
    color: var(--color-accent);
  }
  h1 {
    margin: 0;
    font-size: var(--text-page);
  }
  .search {
    display: flex;
    align-items: center;
    gap: var(--space-3);
  }
  .search-label {
    color: var(--color-accent);
    display: flex;
  }
  .search input {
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
  .search input::placeholder {
    color: var(--color-muted-foreground);
  }
  .search input:focus {
    outline: none;
    border-bottom-color: var(--color-accent);
  }
  .tip-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .tip {
    margin: 0;
  }
  .filters {
    display: flex;
    flex: none;
    gap: var(--space-3);
  }
  .low-filter {
    flex: none;
  }
  .low-filter :global(.icon) {
    color: var(--color-warning-icon);
  }
  .low-filter.selected {
    border: 2px solid var(--color-accent);
    background: var(--color-accent-soft);
  }
  .low-filter.selected :global(.icon) {
    color: var(--color-accent);
  }
  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4);
    border: 1px solid var(--color-primary);
    border-radius: var(--radius-control);
    background: var(--color-primary-soft);
    color: var(--color-primary-ink);
  }
  .ok span {
    flex: 1;
  }
  .empty {
    margin: auto;
    text-align: center;
    font-size: var(--text-title);
  }

  .head,
  .row {
    display: grid;
    grid-template-columns: 1fr 210px 130px 150px 140px;
    align-items: center;
    gap: var(--space-4);
  }
  .head {
    padding: 0 var(--space-3);
  }
  .right {
    text-align: right;
  }
  .rows {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    border-top: 1px solid var(--color-divider);
  }
  .row {
    padding: var(--space-2) var(--space-3);
    border-bottom: 1px solid var(--color-divider);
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
  .cat {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
  .tags {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    margin-left: var(--space-2);
  }
  .dot {
    width: 12px;
    height: 12px;
    border-radius: 50%;
    flex: none;
  }
  .code {
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--color-muted-foreground);
  }
  .price {
    font-weight: var(--weight-semibold);
  }
  .zero,
  .low {
    color: var(--color-warning-icon);
    font-weight: var(--weight-semibold);
  }
  .edit :global(.icon) {
    color: var(--color-accent);
  }
  .more {
    margin: 0;
  }
</style>
