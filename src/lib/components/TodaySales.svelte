<script lang="ts">
  // "Ventas de hoy" (etapa 1.4): las ventas cobradas de la caja del día, con
  // sus productos, y "Cancelar esta venta" con confirmación y motivo.
  // Cancelar no borra nada: Rust la marca como cancelada y regresa el
  // inventario en una sola transacción (D27).
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import {
    saleCancelCompleted,
    saleDetail,
    salesToday,
    type CardInfo,
    type SaleDetail,
    type SaleSummary,
  } from "../api";
  import { formatCents } from "../utils/money";
  import { formatQty } from "../utils/quantity";

  let { onClose, onChanged }: { onClose: () => void; onChanged?: () => void } = $props();

  /** Motivos de cancelación: botones grandes en lugar de escribir. */
  const reasons = ["Me equivoqué al cobrar", "El cliente regresó los productos", "Otro motivo"];

  let sales = $state<SaleSummary[]>([]);
  let loaded = $state(false);
  let selected = $state<SaleDetail | null>(null);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);
  let confirming = $state(false);
  let reason = $state<string | null>(null);
  let busy = $state(false);

  function time(iso: string | null): string {
    return iso ? new Date(iso).toLocaleTimeString("es-MX", { hour: "numeric", minute: "2-digit" }) : "";
  }

  function items(milli: number): string {
    const n = milli / 1000;
    return `${n.toLocaleString("es-MX", { maximumFractionDigits: 3 })} ${n === 1 ? "artículo" : "artículos"}`;
  }

  async function load() {
    try {
      sales = await salesToday();
      error = null;
    } catch (e) {
      error = String(e);
    }
    loaded = true;
  }

  async function open(id: number) {
    message = null;
    error = null;
    try {
      selected = await saleDetail(id);
    } catch (e) {
      error = String(e);
    }
  }

  const brands: Record<string, string> = {
    visa: "Visa",
    debvisa: "Visa",
    master: "Mastercard",
    debmaster: "Mastercard",
    amex: "American Express",
    carnet: "Carnet",
    debcarnet: "Carnet",
  };

  /** "Tarjeta de débito Visa terminación 4242". */
  function cardText(card: CardInfo | null): string {
    if (!card) return "Tarjeta";
    const kind = card.kind === "credit_card" ? "de crédito" : card.kind === "debit_card" ? "de débito" : "";
    const brand = card.brand ? (brands[card.brand] ?? card.brand) : "";
    const end = card.lastDigits ? `terminación ${card.lastDigits}` : "";
    return ["Tarjeta", kind, brand, end].filter(Boolean).join(" ");
  }

  function askCancel() {
    reason = null;
    error = null;
    confirming = true;
  }

  async function cancel() {
    if (!selected || !reason || busy) return;
    busy = true;
    try {
      const done = await saleCancelCompleted(selected.id, reason);
      selected = done;
      confirming = false;
      message =
        done.method === "cash"
          ? `Se canceló la venta ${done.folio}. Los productos regresaron al inventario. Si hay que devolver dinero, son ${formatCents(done.totalCents)}.`
          : `Se canceló la venta ${done.folio}. Los productos regresaron al inventario. Se pagó con tarjeta: el dinero no se regresa solo; si hay que devolverlo, hazlo desde la app de Mercado Pago.`;
      await load();
      onChanged?.();
    } catch (e) {
      error = String(e);
      confirming = false;
    }
    busy = false;
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape" || busy) return;
    if (confirming) confirming = false;
    else onClose();
  }

  onMount(load);
</script>

<svelte:window onkeydown={onKeydown} />

<div class="today">
  <section class="card list">
    <header class="top">
      <h1>Ventas de hoy</h1>
      <button class="btn" onclick={onClose}>
        <Icon name="arrow-left" />
        Regresar a Vender
      </button>
    </header>
    <p class="label">Las ventas de la caja del día, hasta hacer el corte. Toca una para ver sus productos.</p>

    {#if loaded && sales.length === 0}
      <p class="empty">Todavía no hay ventas en la caja de hoy.</p>
    {:else}
      <ul class="rows">
        {#each sales as s (s.id)}
          <li>
            <button class="row" class:selected={selected?.id === s.id} class:cancelled={s.status === "cancelled"} onclick={() => open(s.id)}>
              <span class="folio">Venta {s.folio}</span>
              <span class="label">{time(s.completedAt)}, {items(s.itemCountMilli)}{s.method && s.method !== "cash" ? ", tarjeta" : ""}</span>
              <span class="total">{formatCents(s.totalCents)}</span>
              {#if s.status === "cancelled"}<span class="tag">Cancelada</span>{/if}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="card detail">
    {#if message}
      <div class="ok" role="status">
        <Icon name="check-circle" />
        <span>{message}</span>
      </div>
    {/if}
    {#if error}
      <div class="infobar" role="alert">
        <Icon name="warning" />
        <span>{error}</span>
      </div>
    {/if}

    {#if selected}
      <header class="detail-top">
        <h2>Venta {selected.folio}</h2>
        <span class="label">Cobrada a las {time(selected.completedAt)}</span>
      </header>
      {#if selected.status === "cancelled"}
        <div class="cancelled-note">
          <Icon name="x-circle" />
          <span>Cancelada. Motivo: {selected.cancelReason}. Hora: {time(selected.cancelledAt)}</span>
        </div>
      {/if}
      <ul class="items">
        {#each selected.items as it, i (i)}
          <li>
            <span class="name">{it.name}</span>
            <span class="label">{formatQty(it.qtyMilli, it.unit)} × {formatCents(it.unitPriceCents)}</span>
            <span class="amount">{formatCents(it.lineTotalCents)}</span>
          </li>
        {/each}
      </ul>
      <dl>
        <dt>Total</dt>
        <dd class="big">{formatCents(selected.totalCents)}</dd>
        {#if selected.method === "card_mp"}
          <dt class="label">Pagó con</dt>
          <dd>{cardText(selected.card)}</dd>
          {#if selected.card?.paymentId}
            <dt class="label">Operación</dt>
            <dd class="op">{selected.card.paymentId}</dd>
          {/if}
        {:else if selected.method === "card_manual"}
          <dt class="label">Pagó con</dt>
          <dd>Tarjeta (manual)</dd>
        {:else if selected.cashReceivedCents !== null}
          <dt class="label">Pagó con</dt>
          <dd>{formatCents(selected.cashReceivedCents)}</dd>
          <dt class="label">Cambio</dt>
          <dd>{formatCents(selected.changeCents ?? 0)}</dd>
        {/if}
      </dl>
      {#if selected.status === "completed" && selected.inOpenSession}
        <button class="btn btn-danger cancel" onclick={askCancel}>
          <Icon name="x-circle" />
          Cancelar esta venta
        </button>
      {/if}
    {:else}
      <p class="empty">
        <Icon name="receipt" size={64} /><br />
        Toca una venta de la lista para ver sus productos.
      </p>
    {/if}
  </section>
</div>

{#if confirming && selected}
  <div class="overlay">
    <div class="dialog confirm" role="alertdialog" aria-modal="true" aria-labelledby="cancel-sold-title">
      <h2 id="cancel-sold-title"><Icon name="warning" />Cancelar la venta {selected.folio}</h2>
      <p>
        ¿Seguro que quieres cancelar la venta {selected.folio} de <strong>{formatCents(selected.totalCents)}</strong>?
        Los productos regresan al inventario y la venta deja de contar en la caja del día.
      </p>
      {#if selected.method && selected.method !== "cash"}
        <div class="infobar">
          <Icon name="warning" />
          <span>Se pagó con tarjeta. Cancelarla aquí no le regresa el dinero al cliente: eso se hace desde la app de Mercado Pago.</span>
        </div>
      {/if}
      <span class="label">¿Por qué se cancela?</span>
      <div class="choices">
        {#each reasons as r (r)}
          <button class="choice" class:selected={reason === r} aria-pressed={reason === r} onclick={() => (reason = r)}>
            {#if reason === r}<Icon name="check" />{/if}
            <span>{r}</span>
          </button>
        {/each}
      </div>
      <div class="dialog-actions">
        <button class="btn" onclick={() => (confirming = false)}><Icon name="arrow-left" />No, regresar</button>
        <button class="btn btn-danger-filled" disabled={!reason || busy} onclick={cancel}>
          <Icon name="x-circle" />Sí, cancelar la venta
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .today {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--space-4);
    height: 100%;
  }
  .list,
  .detail {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    min-height: 0;
    padding: var(--space-5);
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
  .list > .label {
    margin: 0;
  }
  .empty {
    margin: auto;
    text-align: center;
    font-size: var(--text-title);
    color: var(--color-muted-foreground);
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
    display: grid;
    grid-template-columns: 130px 1fr auto;
    grid-template-rows: auto auto;
    align-items: center;
    column-gap: var(--space-3);
    width: 100%;
    min-height: var(--control-min-height);
    padding: var(--space-2) var(--space-3);
    border: none;
    border-bottom: 1px solid var(--color-divider);
    border-left: 4px solid transparent;
    background: none;
    color: var(--color-foreground);
    text-align: left;
  }
  .row:hover {
    background: var(--color-muted);
  }
  .row.selected {
    border-left-color: var(--color-accent);
    background: var(--color-accent-soft);
  }
  .folio {
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
  }
  .total {
    grid-row: 1 / span 2;
    grid-column: 3;
    font-size: var(--text-item);
    font-weight: var(--weight-semibold);
  }
  .row .label {
    grid-column: 2;
    grid-row: 1;
  }
  .tag {
    grid-column: 1 / span 2;
    font-size: var(--text-label);
    font-weight: var(--weight-semibold);
    color: var(--color-destructive);
  }
  .row.cancelled .total {
    text-decoration: line-through;
    color: var(--color-muted-foreground);
  }
  .detail-top {
    display: flex;
    align-items: baseline;
    gap: var(--space-3);
  }
  h2 {
    margin: 0;
    font-size: var(--text-title);
  }
  .cancelled-note {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--color-destructive);
    border-radius: var(--radius-control);
    background: var(--color-destructive-soft);
  }
  .cancelled-note :global(.icon) {
    color: var(--color-destructive);
  }
  .items {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
    border-top: 1px solid var(--color-divider);
  }
  .items li {
    display: grid;
    grid-template-columns: 1fr auto;
    column-gap: var(--space-3);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--color-divider);
  }
  .items .name {
    font-weight: var(--weight-semibold);
  }
  .items .amount {
    grid-row: 1 / span 2;
    grid-column: 2;
    align-self: center;
    font-weight: var(--weight-semibold);
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--space-1) var(--space-4);
    align-items: baseline;
    margin: 0;
  }
  dd {
    margin: 0;
    text-align: right;
  }
  .op {
    font-size: var(--text-label);
    overflow-wrap: anywhere;
  }
  .big {
    font-size: var(--text-title);
    font-weight: var(--weight-semibold);
  }
  .cancel :global(.icon) {
    color: var(--color-destructive);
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
  .confirm {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .confirm p {
    margin: 0;
  }
  .choices {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }
  .choice {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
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
  .dialog-actions .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  /* Pantallas chicas (D55) */
  @media screen and (max-height: 740px) {
    /* "Venta 000123" en un solo renglón */
    .row {
      grid-template-columns: 150px 1fr auto;
    }
  }
</style>
