<script lang="ts">
  // Pantalla de venta (esqueleto). Por ahora solo demuestra que la interfaz
  // habla con Rust y con la base de datos: el lector manda el código y se
  // busca el producto. La venta completa se arma en la fase 1.
  import { onMount } from "svelte";
  import Icon from "../components/Icon.svelte";
  import { findProductByBarcode, type Product } from "../api";
  import { formatCents } from "../utils/money";

  let input: HTMLInputElement;
  let code = $state("");
  let found = $state<Product | null>(null);
  let message = $state<string | null>(null);

  // El campo de escaneo está siempre activo: si pierde el foco, lo recupera.
  function keepFocus() {
    setTimeout(() => input?.focus(), 0);
  }

  async function lookup(event: SubmitEvent) {
    event.preventDefault();
    const barcode = code.trim();
    code = "";
    if (!barcode) return;
    try {
      found = await findProductByBarcode(barcode);
      message = found ? null : `El código ${barcode} no está registrado.`;
    } catch (e) {
      found = null;
      message = String(e);
    }
  }

  onMount(() => input.focus());
</script>

<div class="sale">
  <section class="card items">
    <form class="scan" onsubmit={lookup}>
      <Icon name="barcode" />
      <label class="label" for="scan">Código de barras</label>
      <input
        id="scan"
        bind:this={input}
        bind:value={code}
        onblur={keepFocus}
        autocomplete="off"
        placeholder="Escanear un producto"
      />
    </form>

    {#if found}
      <div class="row">
        <span class="name">{found.name}</span>
        <span class="price">{formatCents(found.priceCents)}</span>
      </div>
    {:else if message}
      <div class="infobar" role="status">
        <Icon name="warning" />
        <span>{message}</span>
      </div>
    {:else}
      <p class="label empty">La venta está vacía.</p>
    {/if}
  </section>

  <aside class="card pay">
    <span class="label">Total</span>
    <span class="total">{formatCents(0)}</span>
    <button class="btn btn-primary" disabled>Efectivo</button>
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
  }
  .items {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }
  .scan {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    color: var(--color-accent);
  }
  .scan input {
    flex: 1;
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-border);
    border-radius: var(--radius-control);
    font: inherit;
    color: var(--color-foreground);
  }
  .scan input:focus {
    outline: none;
    border-bottom-color: var(--color-accent);
  }
  .row {
    display: flex;
    justify-content: space-between;
    padding: var(--space-3) 0;
    border-bottom: 1px solid var(--color-divider);
    font-size: var(--text-item);
  }
  .name {
    font-weight: var(--weight-semibold);
  }
  .empty {
    margin: auto;
  }
  .pay {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }
  .total {
    font-size: var(--text-total);
    font-weight: var(--weight-bold);
    line-height: 1;
  }
  .pay .btn {
    margin-top: auto;
    min-height: var(--control-pay-height);
  }
  .pay .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
