<script lang="ts">
  // Cobro con tarjeta (fase 3, D50).
  // - Con terminal conectada: "Cobrar en la terminal" manda el total a la
  //   terminal Point y se pregunta cada 2 segundos cómo va. Rust cierra la
  //   venta solo cuando Mercado Pago dice que se pagó.
  // - "Tarjeta (manual)": se cobró directo en la terminal (sin internet) y
  //   aquí solo se marca la venta como pagada con tarjeta.
  // Mientras la terminal espera no se puede cerrar el diálogo: hay que
  // esperar el resultado o cancelar el cobro.
  import { onDestroy, onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import {
    saleCardAbandon,
    saleCardCancel,
    saleCardCheck,
    saleCardSimulate,
    saleCardStart,
    salePayCardManual,
    type CardCharge,
    type CashResult,
  } from "../api";
  import { formatCents } from "../utils/money";

  let {
    totalCents,
    hasTerminal,
    resume = null,
    onClose,
    onPaid,
  }: {
    totalCents: number;
    /** Hay terminal elegida en Configuración. Sin ella solo hay "Tarjeta (manual)". */
    hasTerminal: boolean;
    /** Un cobro que ya estaba en la terminal (por ejemplo, tras cerrar el programa). */
    resume?: CardCharge | null;
    onClose: () => void;
    onPaid: (result: CashResult) => void;
  } = $props();

  const POLL_MS = 2000;
  /** Después de cuánto se ofrece "Dejar de esperar" aunque haya conexión. */
  const GIVE_UP_AFTER_MS = 60_000;

  let step = $state<"choose" | "manual" | "waiting" | "ended">("choose");
  let charge = $state<CardCharge | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let waitingSince = $state(0);
  let now = $state(Date.now());
  let confirmingAbandon = $state(false);

  let amount = $derived(charge && charge.amountCents > 0 ? charge.amountCents : totalCents);
  let canGiveUp = $derived(
    step === "waiting" && (charge?.offline || charge?.cancelRequested || now - waitingSince > GIVE_UP_AFTER_MS),
  );

  let timer: ReturnType<typeof setInterval> | undefined;
  let checking = false;

  function show(c: CardCharge) {
    charge = c;
    if (c.state === "approved" && c.receipt && c.sale) {
      stop();
      onPaid({ receipt: c.receipt, sale: c.sale });
    } else if (c.state === "waiting") {
      if (step !== "waiting") waitingSince = Date.now();
      step = "waiting";
      startPolling();
    } else if (c.state === "ended") {
      stop();
      step = "ended";
    } else {
      // "none": no hay cobro (por ejemplo, ya se había cancelado).
      stop();
      step = "choose";
    }
  }

  function startPolling() {
    if (timer) return;
    timer = setInterval(async () => {
      now = Date.now();
      if (checking) return;
      checking = true;
      try {
        show(await saleCardCheck());
        error = null;
      } catch (e) {
        error = String(e);
      } finally {
        checking = false;
      }
    }, POLL_MS);
  }

  function stop() {
    clearInterval(timer);
    timer = undefined;
  }

  async function act(action: () => Promise<CardCharge>) {
    if (busy) return;
    busy = true;
    error = null;
    try {
      show(await action());
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  const sendToTerminal = () => act(saleCardStart);
  const cancelCharge = () => act(saleCardCancel);

  async function abandon() {
    confirmingAbandon = false;
    await act(saleCardAbandon);
  }

  async function simulate(status: "processed" | "failed" | "canceled" | "expired") {
    error = null;
    try {
      await saleCardSimulate(status);
    } catch (e) {
      error = String(e);
    }
  }

  async function payManual() {
    if (busy) return;
    busy = true;
    error = null;
    try {
      onPaid(await salePayCardManual());
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key !== "Escape" || busy) return;
    event.preventDefault();
    if (confirmingAbandon) confirmingAbandon = false;
    else if (step === "manual") step = "choose";
    else if (step !== "waiting") onClose();
  }

  onMount(() => {
    if (resume && resume.state !== "none") show(resume);
    else if (!hasTerminal) step = "manual";
  });
  onDestroy(stop);
</script>

<svelte:window onkeydown={onKeydown} />

<div class="overlay">
  <div class="dialog card-dialog" role="dialog" aria-modal="true" aria-labelledby="card-title">
    {#if step === "choose"}
      <h2 id="card-title"><Icon name="credit-card" />Cobro con tarjeta</h2>
      <p class="amount num">{formatCents(amount)}</p>
      <button class="btn btn-primary send" disabled={busy} onclick={sendToTerminal}>
        <Icon name="credit-card" />
        {busy ? "Mandando a la terminal…" : `Cobrar ${formatCents(amount)} en la terminal`}
      </button>
      <p class="hint">
        Si no hay internet, cobra directo en la terminal y luego toca "Tarjeta (manual)".
      </p>
      <div class="error" role="alert">{error ?? ""}</div>
      <div class="dialog-actions">
        <button class="btn" disabled={busy} onclick={onClose}><Icon name="arrow-left" />Regresar</button>
        <button class="btn" disabled={busy} onclick={() => ((step = "manual"), (error = null))}>Tarjeta (manual)</button>
      </div>
    {:else if step === "manual"}
      <h2 id="card-title"><Icon name="credit-card" />Tarjeta (manual)</h2>
      <p class="amount num">{formatCents(amount)}</p>
      <p>
        Cobra <strong class="num">{formatCents(amount)}</strong> directo en la terminal. Cuando salga
        aprobado, toca "Ya se cobró".
      </p>
      {#if !hasTerminal}
        <p class="hint">La terminal no está conectada al programa. Se puede conectar en Configuración, Mercado Pago.</p>
      {/if}
      <div class="error" role="alert">{error ?? ""}</div>
      <div class="dialog-actions">
        <button class="btn" disabled={busy} onclick={() => (hasTerminal ? (step = "choose") : onClose())}>
          <Icon name="arrow-left" />Regresar
        </button>
        <button class="btn btn-primary finish" disabled={busy} onclick={payManual}>
          <Icon name="check" />Ya se cobró: terminar venta
        </button>
      </div>
    {:else if step === "waiting"}
      <h2 id="card-title"><Icon name="credit-card" />Esperando el pago</h2>
      <p class="amount num">{formatCents(amount)}</p>
      <p class="status" aria-live="polite">{charge?.message}</p>
      {#if charge?.offline}
        <div class="infobar">
          <Icon name="warning" />
          No hay respuesta de Mercado Pago. Se sigue intentando; revisa el internet de la computadora.
        </div>
      {/if}
      {#if charge?.canSimulate}
        <div class="simulate">
          <span class="label">Terminal de prueba: simular lo que hace el cliente</span>
          <div class="simulate-buttons">
            <button class="btn" onclick={() => simulate("processed")}>Pagó</button>
            <button class="btn" onclick={() => simulate("failed")}>Tarjeta rechazada</button>
            <button class="btn" onclick={() => simulate("expired")}>No pagó (venció)</button>
          </div>
        </div>
      {/if}
      <div class="error" role="alert">{error ?? ""}</div>
      <div class="dialog-actions">
        <button class="btn btn-danger" disabled={busy || charge?.cancelRequested} onclick={cancelCharge}>
          <Icon name="x-circle" />{charge?.cancelRequested ? "Cancelando…" : "Cancelar cobro"}
        </button>
        {#if canGiveUp}
          <button class="btn" disabled={busy} onclick={() => (confirmingAbandon = true)}>Dejar de esperar</button>
        {/if}
      </div>
    {:else}
      <h2 id="card-title" class="ended"><Icon name="warning" />No se cobró</h2>
      <p class="status">{charge?.message}</p>
      <div class="error" role="alert">{error ?? ""}</div>
      <div class="dialog-actions">
        <button class="btn" disabled={busy} onclick={onClose}><Icon name="arrow-left" />Regresar</button>
        <button class="btn btn-primary" disabled={busy} onclick={sendToTerminal}>
          <Icon name="arrows-clockwise" />Intentar otra vez
        </button>
      </div>
    {/if}
  </div>
</div>

{#if confirmingAbandon}
  <div class="overlay top">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="abandon-title">
      <h2 id="abandon-title"><Icon name="warning" />Dejar de esperar</h2>
      <p>
        Haz esto solo si la terminal ya no muestra el cobro (cancélalo en la terminal primero). Si el
        cliente llegara a pagar después, ese pago no quedaría en ninguna venta.
      </p>
      <div class="dialog-actions">
        <button class="btn" onclick={() => (confirmingAbandon = false)}><Icon name="arrow-left" />Seguir esperando</button>
        <button class="btn btn-danger-filled" onclick={abandon}>Dejar de esperar</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .card-dialog h2 :global(.icon) {
    color: var(--color-accent);
  }
  .card-dialog h2.ended :global(.icon) {
    color: var(--color-warning-icon);
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .amount {
    margin: var(--space-3) 0;
    font-size: var(--text-amount);
    font-weight: var(--weight-semibold);
    line-height: 1.05;
    text-align: center;
  }
  .send {
    width: 100%;
    min-height: var(--control-pay-height);
    font-size: var(--text-pay);
  }
  .hint {
    color: var(--color-muted-foreground);
  }
  .status {
    font-size: var(--text-title);
    text-align: center;
  }
  .simulate {
    display: grid;
    gap: var(--space-2);
    margin-top: var(--space-3);
    padding: var(--space-3);
    border: 1px dashed var(--color-border);
    border-radius: var(--radius-control);
  }
  .simulate-buttons {
    display: flex;
    gap: var(--space-3);
  }
  .simulate-buttons .btn {
    flex: 1;
    padding: 0 var(--space-2);
  }
  .error {
    min-height: 28px;
    margin-top: var(--space-2);
    color: var(--color-destructive);
    font-weight: var(--weight-semibold);
  }
  .finish {
    min-height: var(--control-pay-height);
  }
  .top {
    z-index: 11;
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
