<script lang="ts">
  // Pantalla de venta: venta en curso (1.1) y cobro en efectivo (1.2).
  // Toda la lógica (qué se agrega, cantidades, total, cobro) vive en Rust;
  // aquí solo se captura lo que hace el usuario y se dibuja lo que regresa.
  import { onMount, tick } from "svelte";
  import Icon from "../components/Icon.svelte";
  import CashDialog from "../components/CashDialog.svelte";
  import CardDialog from "../components/CardDialog.svelte";
  import TodaySales from "../components/TodaySales.svelte";
  import WeightDialog from "../components/WeightDialog.svelte";
  import {
    getCurrentSale,
    getQuickProducts,
    mpConfig,
    saleCardCheck,
    saleCancel,
    saleAddBarcode,
    saleAddProduct,
    saleChangeQty,
    saleRemoveLine,
    saleUndoRemove,
    searchProducts,
    type CardCharge,
    type CashResult,
    type Product,
    type ProductDetail,
    type Receipt,
    type SaleLine,
    type SaleView,
  } from "../api";
  import { formatCents } from "../utils/money";
  import { formatQty } from "../utils/quantity";
  import { setVolume, sound } from "../utils/sound";

  let {
    soundVolume = 70,
    onSaleDone,
    onRegister,
  }: {
    soundVolume?: number;
    onSaleDone?: () => void;
    /** "Dar de alta" un código no registrado: abre Productos con ese código. */
    onRegister?: (barcode: string) => void;
  } = $props();
  $effect(() => setVolume(soundVolume));

  const emptySale: SaleView = {
    lines: [],
    totalCents: 0,
    itemCountMilli: 0,
    lastLineId: null,
    canUndoRemove: false,
    recovered: false,
    checkStockLineIds: [],
  };

  let input = $state<HTMLInputElement>();
  let list = $state<HTMLElement>();
  let code = $state("");
  let sale = $state<SaleView>(emptySale);
  let results = $state<Product[]>([]);
  /** Aviso ámbar: código no registrado o un error. */
  let notice = $state<string | null>(null);
  /** Código no registrado del último escaneo, para ofrecer darlo de alta. */
  let unknownCode = $state<string | null>(null);
  /** Botones rápidos: productos sin código marcados en Productos. */
  let quick = $state<ProductDetail[]>([]);
  /** Nombre del último producto quitado, para ofrecer "Deshacer". */
  let removedName = $state<string | null>(null);
  /** Diálogos: cobro en efectivo y confirmar cancelación. */
  let paying = $state(false);
  /** Cobro con tarjeta (fase 3): diálogo abierto, terminal conectada y un cobro a retomar. */
  let payingCard = $state(false);
  let cardEnabled = $state(false);
  let hasTerminal = $state(false);
  let cardResume = $state<CardCharge | null>(null);
  let confirmingCancel = $state(false);
  /** "Ventas de hoy" abierto (etapa 1.4): el escaneo no agrega nada mientras. */
  let showingSales = $state(false);
  /** Renglón de un producto por kilo al que se le está poniendo el peso (1.9). */
  let weighing = $state<SaleLine | null>(null);
  let dialogOpen = $derived(paying || payingCard || confirmingCancel || showingSales || weighing !== null);
  /** Última venta terminada (su cambio se queda a la vista hasta la siguiente). */
  let lastReceipt = $state<Receipt | null>(null);
  /** Aviso grande de "Venta terminada" durante un momento. */
  let doneFlash = $state(false);

  // Si lo escrito lleva letras, es una búsqueda por nombre; si son solo
  // números, es un código de barras (lo que manda el lector) y se espera Enter.
  let isNameSearch = $derived(/\p{L}/u.test(code) && code.trim().length >= 2);

  let items = $derived(sale.itemCountMilli / 1000);
  let itemsLabel = $derived(
    `${items.toLocaleString("es-MX", { maximumFractionDigits: 3 })} ${items === 1 ? "artículo" : "artículos"}`,
  );

  // El campo de escaneo está siempre activo: si pierde el foco, lo recupera.
  // Con un diálogo abierto no, para que un escaneo no agregue productos
  // mientras se cobra.
  function keepFocus() {
    setTimeout(() => {
      if (!dialogOpen) input?.focus();
    }, 0);
  }

  /** Aplica la venta que regresó Rust y lleva la vista al renglón tocado. */
  async function show(view: SaleView) {
    sale = view;
    if (!view.canUndoRemove) removedName = null;
    await tick();
    list?.querySelector(".line.recent")?.scrollIntoView({ block: "nearest" });
  }

  /** Ejecuta una acción sobre la venta y muestra el error en el aviso si falla. */
  async function run(action: () => Promise<SaleView>): Promise<SaleView | null> {
    try {
      notice = null;
      unknownCode = null;
      const view = await action();
      await show(view);
      return view;
    } catch (e) {
      notice = String(e);
      return null;
    }
  }

  /** Si lo que se acaba de agregar se vende por kilo, pide el peso. */
  function askWeight(view: SaleView | null) {
    const line = view?.lines.find((l) => l.lineId === view.lastLineId);
    if (line?.unit === "kg") {
      clearInput();
      weighing = line;
    }
  }

  async function weighed(view: SaleView) {
    weighing = null;
    await show(view);
    keepFocus();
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
    if (!text || dialogOpen) return;

    if (!isNameSearch) {
      clearInput();
      try {
        const result = await saleAddBarcode(text);
        await show(result.sale);
        notice = result.found ? null : `El código ${text} no está registrado.`;
        unknownCode = result.found ? null : text;
        if (result.found) sound.ok();
        else sound.bad();
        if (result.found) askWeight(result.sale);
      } catch (e) {
        notice = String(e);
        sound.bad();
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
      if (found.length === 0) sound.bad();
    }
  }

  async function addQuick(product: ProductDetail) {
    if (dialogOpen) return;
    clearInput();
    const view = await run(() => saleAddProduct(product.id));
    if (!notice) sound.ok();
    askWeight(view);
    input?.focus();
  }

  async function addFromSearch(product: Product) {
    clearInput();
    const view = await run(() => saleAddProduct(product.id));
    if (!notice) sound.ok();
    askWeight(view);
    input?.focus();
  }

  function openCash() {
    clearInput();
    notice = null;
    paying = true;
  }

  function openCard() {
    clearInput();
    notice = null;
    cardResume = null;
    payingCard = true;
  }

  function closeDialogs() {
    clearInput();
    paying = false;
    payingCard = false;
    cardResume = null;
    confirmingCancel = false;
    weighing = null;
    keepFocus();
  }

  let flashTimer: ReturnType<typeof setTimeout> | undefined;
  async function paid(result: CashResult) {
    sound.done();
    lastReceipt = result.receipt;
    removedName = null;
    await show(result.sale);
    closeDialogs();
    doneFlash = true;
    clearTimeout(flashTimer);
    flashTimer = setTimeout(() => (doneFlash = false), 1600);
    onSaleDone?.();
  }

  function openSales() {
    clearInput();
    notice = null;
    showingSales = true;
  }

  async function closeSales() {
    showingSales = false;
    await tick();
    input?.focus();
  }

  async function cancelSale() {
    await run(saleCancel);
    removedName = null;
    closeDialogs();
  }

  async function remove(lineId: number, name: string) {
    await run(() => saleRemoveLine(lineId));
    removedName = name;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !dialogOpen) {
      clearInput();
      notice = null;
    }
  }

  onMount(async () => {
    input?.focus();
    // La venta vive en Rust (y en la base): al regresar a esta pestaña o al
    // abrir el programa después de un apagón sigue igual.
    await run(getCurrentSale);
    try {
      quick = await getQuickProducts();
    } catch (e) {
      notice = String(e);
    }
    // Mercado Pago (D50): si el programa se cerró con un cobro en la
    // terminal, se retoma aquí (la venta no se puede cambiar mientras).
    try {
      const mp = await mpConfig();
      cardEnabled = mp.enabled;
      hasTerminal = mp.terminalId !== null && mp.hasToken;
      const pending = await saleCardCheck();
      if (pending.state === "approved" && pending.receipt && pending.sale) {
        await paid({ receipt: pending.receipt, sale: pending.sale });
      } else if (pending.state === "waiting") {
        cardResume = pending;
        payingCard = true;
      }
    } catch (e) {
      notice = String(e);
    }
  });
</script>

{#if showingSales}
  <TodaySales onClose={closeSales} onChanged={onSaleDone} />
{:else}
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
        {#if unknownCode && onRegister}
          <button class="btn register" onclick={() => unknownCode && onRegister?.(unknownCode)}>
            <Icon name="plus" />
            Dar de alta
          </button>
        {/if}
      </div>
    {/if}

    {#if sale.recovered}
      <div class="restored" role="status">
        <Icon name="info" />
        <span>Se recuperó la venta que había quedado a medias. Puedes seguir donde ibas.</span>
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
              <div class="under">
                <span class="label">{formatCents(line.unitPriceCents)} {line.unit === "kg" ? "el kilo" : "cada uno"}</span>
                {#if sale.checkStockLineIds.includes(line.lineId)}
                  <span class="check-stock"><Icon name="warning" size={24} />Revisar inventario</span>
                {/if}
              </div>
            </div>
            {#if line.unit === "kg"}
              <button class="btn weigh" aria-label="Cambiar el peso de {line.name}" onclick={() => (clearInput(), (weighing = line))}>
                <Icon name="scales" />
                <span class="num">{formatQty(line.qtyMilli, line.unit)}</span>
              </button>
            {:else}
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
            {/if}
            <span class="amount">{formatCents(line.lineTotalCents)}</span>
            <button class="btn btn-danger remove" onclick={() => remove(line.lineId, line.name)}>
              <Icon name="trash" />
              Quitar
            </button>
          </li>
        {/each}
      </ul>
    {/if}

    {#if quick.length > 0 && !(isNameSearch && results.length > 0)}
      <div class="quick" aria-label="Botones rápidos">
        <span class="label">Productos sin código</span>
        <div class="quick-buttons">
          {#each quick as q (q.id)}
            <button class="quick-btn" style:--cat={q.categoryColor ?? "var(--color-border)"} onclick={() => addQuick(q)}>
              <span class="quick-name">{q.name}</span>
              <span class="label">{q.priceCents === 0 ? "Sin precio" : formatCents(q.priceCents)}</span>
            </button>
          {/each}
        </div>
      </div>
    {/if}
  </section>

  <aside class="card pay">
    <button class="btn history" onclick={openSales}>
      <Icon name="receipt" />
      Ventas de hoy
    </button>
    {#if sale.lines.length === 0 && lastReceipt && lastReceipt.method !== "cash"}
      <span class="label">Venta anterior</span>
      <span class="total last-change">{formatCents(lastReceipt.totalCents)}</span>
      <span class="label">
        Venta {lastReceipt.folio}: pagada con tarjeta{lastReceipt.method === "card_manual" ? " (manual)" : ""}
      </span>
    {:else if sale.lines.length === 0 && lastReceipt}
      <span class="label">Cambio de la venta anterior</span>
      <span class="total last-change">{formatCents(lastReceipt.changeCents)}</span>
      <span class="label">
        Venta {lastReceipt.folio}: total {formatCents(lastReceipt.totalCents)}, recibido
        {formatCents(lastReceipt.cashReceivedCents)}
      </span>
    {:else}
      <span class="label">Total</span>
      <span class="total">{formatCents(sale.totalCents)}</span>
      <span class="label">{itemsLabel}</span>
    {/if}
    <div class="pay-actions">
      <button class="btn btn-primary" disabled={sale.lines.length === 0} onclick={openCash}>
        <Icon name="money" />
        Efectivo
      </button>
      {#if cardEnabled}
        <button class="btn card-btn" disabled={sale.lines.length === 0} onclick={openCard}>
          <Icon name="credit-card" />
          Tarjeta
        </button>
      {/if}
      <button
        class="btn btn-danger cancel"
        disabled={sale.lines.length === 0}
        onclick={() => ((confirmingCancel = true), clearInput())}
      >
        <Icon name="x-circle" />
        Cancelar venta
      </button>
    </div>
  </aside>
</div>
{/if}

{#if weighing}
  <WeightDialog line={weighing} onClose={closeDialogs} onSaved={weighed} />
{/if}

{#if paying}
  <CashDialog totalCents={sale.totalCents} onClose={closeDialogs} onPaid={paid} />
{/if}

{#if payingCard}
  <CardDialog totalCents={sale.totalCents} {hasTerminal} resume={cardResume} onClose={closeDialogs} onPaid={paid} />
{/if}

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape" && confirmingCancel) closeDialogs();
  }}
/>

{#if confirmingCancel}
  <div class="overlay">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="cancel-title">
      <h2 id="cancel-title"><Icon name="warning" />Cancelar venta</h2>
      <p>
        ¿Seguro que quieres cancelar esta venta de {formatCents(sale.totalCents)}? Se quitarán todos los
        productos.
      </p>
      <div class="dialog-actions">
        <button class="btn" onclick={closeDialogs}><Icon name="arrow-left" />No, regresar</button>
        <button class="btn btn-danger-filled" onclick={cancelSale}><Icon name="x-circle" />Sí, cancelar la venta</button>
      </div>
    </div>
  </div>
{/if}

{#if doneFlash}
  <div class="done" role="status">
    <Icon name="check-circle" size={64} />
    <div>Venta terminada</div>
    {#if lastReceipt}
      <div class="done-detail">Cambio: {formatCents(lastReceipt.changeCents)}</div>
    {/if}
  </div>
{/if}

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

  /* Aviso de código no registrado con botón para darlo de alta */
  .infobar span {
    flex: 1;
  }
  .register {
    min-height: var(--control-small-height);
    padding: 0 var(--space-4);
  }
  .register :global(svg) {
    color: var(--color-accent);
  }

  /* Botones rápidos (productos sin código), con la franja de su categoría */
  .quick {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding-top: var(--space-3);
    border-top: 1px solid var(--color-divider);
  }
  .quick-buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
    max-height: calc(2 * var(--control-min-height) + var(--space-3));
    overflow-y: auto;
  }
  .quick-btn {
    display: flex;
    flex-direction: column;
    justify-content: center;
    min-width: 150px;
    min-height: var(--control-min-height);
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--color-border);
    border-left: 6px solid var(--cat);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-foreground);
    text-align: left;
  }
  .quick-btn:hover {
    background: var(--color-muted);
  }
  .quick-name {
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
  /* Precio y aviso en el mismo renglón, para que la lista no brinque */
  .under {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--space-3);
  }
  /* Hay menos registrados que los que se venden: solo avisa (D54) */
  .check-stock {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    padding: 0 var(--space-2);
    border: 1px solid var(--color-warning-border);
    border-radius: var(--radius-control);
    background: var(--color-warning-bg);
    color: var(--color-warning-ink);
    font-size: var(--text-label);
  }
  .check-stock :global(.icon) {
    color: var(--color-warning-icon);
  }
  .amount {
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
    text-align: right;
  }

  /* Stepper − cantidad + en un solo control (guía Fluent 2) */
  .weigh {
    justify-content: center;
    font-variant-numeric: tabular-nums;
  }
  .weigh :global(.icon) {
    color: var(--color-accent);
  }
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
  .last-change {
    color: var(--color-primary-ink);
  }
  .pay .history {
    min-height: var(--control-min-height);
    align-self: flex-end;
    margin-bottom: var(--space-2);
  }
  .pay .history :global(.icon) {
    color: var(--color-accent);
  }
  .pay .card-btn :global(.icon) {
    color: var(--color-accent);
  }
  .pay-actions .cancel {
    min-height: var(--control-min-height);
    margin-top: var(--space-3);
  }

  /* Venta recuperada después de cerrar el programa (aviso neutro, azul) */
  .restored {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--color-accent);
    border-radius: var(--radius-control);
    background: var(--color-accent-soft);
  }
  .restored :global(.icon) {
    color: var(--color-accent);
  }

  /* "Venta terminada" en grande, un momento */
  .done {
    position: fixed;
    inset: 0;
    z-index: 20;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-3);
    background: rgba(255, 255, 255, 0.94);
    color: var(--color-primary-ink);
    font-size: 40px;
    font-weight: var(--weight-semibold);
    pointer-events: none;
  }
  .done-detail {
    color: var(--color-foreground);
    font-size: 28px;
    font-weight: var(--weight-regular);
  }

  /* Pantallas chicas (D55) */
  @media screen and (max-height: 740px) {
    .items {
      gap: var(--space-3);
    }
    .line {
      padding: 5px var(--space-3);
    }
    .quick {
      gap: var(--space-1);
      padding-top: var(--space-2);
    }
    /* Que los dos renglones de botones se vean completos */
    .quick-btn {
      min-width: 130px;
      padding: 1px var(--space-4);
      line-height: 1.25;
    }
  }
</style>
