<script lang="ts">
  // Configuración, Mercado Pago (fase 3, D50). Cada computadora tiene su
  // propia cuenta y su propia terminal: la credencial (Access Token) se
  // guarda solo en esta computadora y nunca regresa a la pantalla.
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import {
    mpConfig,
    mpForget,
    mpSaveToken,
    mpSetEnabled,
    mpTerminalStandalone,
    mpTerminals,
    mpUseTerminal,
    type MpConfig,
    type MpTerminal,
  } from "../api";

  let { onChange }: { onChange: () => void } = $props();

  let config = $state<MpConfig | null>(null);
  let token = $state("");
  let terminals = $state<MpTerminal[] | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let message = $state<string | null>(null);
  let confirming = $state<"forget" | "standalone" | null>(null);

  async function run(action: () => Promise<MpConfig>, done?: string) {
    if (busy) return;
    busy = true;
    error = null;
    message = null;
    try {
      config = await action();
      if (done) message = done;
      onChange();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
      confirming = null;
    }
  }

  async function saveToken() {
    await run(() => mpSaveToken(token), "La credencial funciona y quedó guardada en esta computadora.");
    if (!error) token = "";
  }

  async function findTerminals() {
    if (busy) return;
    busy = true;
    error = null;
    message = null;
    try {
      terminals = await mpTerminals();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function useTerminal(id: string) {
    await run(() => mpUseTerminal(id), "Listo. En Vender ya aparece el botón Tarjeta.");
    if (!error) terminals = null;
  }

  function mode(t: MpTerminal): string {
    if (t.operatingMode === "PDV") return "Conectada a un programa";
    if (t.operatingMode === "STANDALONE") return "Cobra sola";
    return "Sin configurar";
  }

  onMount(async () => {
    try {
      config = await mpConfig();
    } catch (e) {
      error = String(e);
    }
  });
</script>

<h2 class="title">Mercado Pago (cobro con tarjeta)</h2>
<p class="hint">
  Cada computadora usa su propia cuenta y su propia terminal. La credencial se guarda solo en esta computadora,
  no en los respaldos.
</p>

{#if config}
  <div class="row">
    <span>
      Botón Tarjeta en Vender:
      <strong>{config.enabled ? "se muestra" : "no se muestra"}</strong>
    </span>
    <button class="btn" disabled={busy} onclick={() => run(() => mpSetEnabled(!config!.enabled))}>
      {config.enabled ? "Ocultar" : "Mostrar"}
    </button>
  </div>
  <p class="hint">Sin terminal conectada, Tarjeta solo ofrece "Tarjeta (manual)": se cobra en la terminal y aquí se marca.</p>

  <h3>1. Credencial de la cuenta</h3>
  {#if config.hasToken}
    <div class="row">
      <span><Icon name="check-circle" />Conectada a la cuenta <strong>{config.account ?? "de Mercado Pago"}</strong></span>
      <button class="btn btn-danger" disabled={busy} onclick={() => (confirming = "forget")}>Quitar credencial</button>
    </div>
  {:else}
    <p class="hint">
      En Mercado Pago Developers, entra con la cuenta dueña de la terminal, abre tu aplicación, luego
      "Credenciales de producción" (o "de prueba" para probar) y copia el Access Token.
    </p>
    <div class="row">
      <input
        type="password"
        autocomplete="off"
        spellcheck="false"
        placeholder="APP_USR-…"
        aria-label="Access Token de Mercado Pago"
        bind:value={token}
      />
      <button class="btn btn-primary" disabled={busy || token.trim().length === 0} onclick={saveToken}>
        <Icon name="floppy-disk" />{busy ? "Revisando…" : "Guardar credencial"}
      </button>
    </div>
  {/if}

  <h3>2. Terminal</h3>
  {#if config.terminalId}
    <div class="row">
      <span>
        <Icon name="credit-card" />
        {config.testTerminal ? "Terminal de prueba (sin aparato)" : config.terminalId}
      </span>
      <div class="buttons">
        <button class="btn" disabled={busy || !config.hasToken} onclick={findTerminals}>Cambiar terminal</button>
        <button class="btn" disabled={busy} onclick={() => (confirming = "standalone")}>Desconectar terminal</button>
      </div>
    </div>
  {:else if !config.hasToken}
    <p class="hint">Primero guarda la credencial.</p>
  {:else}
    <div class="buttons">
      <button class="btn btn-primary" disabled={busy} onclick={findTerminals}>
        <Icon name="magnifying-glass" />Buscar terminales de la cuenta
      </button>
      <button class="btn" disabled={busy} onclick={() => useTerminal(config!.testTerminalId)}>
        <Icon name="flask" />Probar sin terminal
      </button>
    </div>
    <p class="hint">"Probar sin terminal" usa la terminal virtual de Mercado Pago. Solo funciona con credenciales de prueba.</p>
  {/if}

  {#if terminals}
    {#if terminals.length === 0}
      <p>Esta cuenta no tiene terminales. Liga la terminal a la cuenta desde la app de Mercado Pago y vuelve a buscar.</p>
    {:else}
      <ul class="terminals">
        {#each terminals as t (t.id)}
          <li>
            <span>
              <strong>{t.id}</strong>
              <span class="label">{mode(t)}</span>
            </span>
            <button class="btn btn-primary" disabled={busy || t.id === config.terminalId} onclick={() => useTerminal(t.id)}>
              {t.id === config.terminalId ? "Es la de ahora" : "Usar esta"}
            </button>
          </li>
        {/each}
      </ul>
      <p class="hint">Al elegirla, la terminal se conecta a este programa: desde entonces cobra solo lo que se mande desde Vender.</p>
    {/if}
  {/if}

  {#if message}<p class="ok" role="status"><Icon name="check-circle" />{message}</p>{/if}
  {#if error}<div class="infobar" role="alert"><Icon name="warning" /><span>{error}</span></div>{/if}
{:else if error}
  <div class="infobar" role="alert"><Icon name="warning" /><span>{error}</span></div>
{/if}

{#if confirming}
  <div class="overlay">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="mp-confirm-title">
      {#if confirming === "forget"}
        <h2 id="mp-confirm-title"><Icon name="warning" />Quitar credencial</h2>
        <p>Esta computadora deja de cobrar en la terminal. Las ventas que ya se cobraron no cambian.</p>
      {:else}
        <h2 id="mp-confirm-title"><Icon name="warning" />Desconectar terminal</h2>
        <p>
          La terminal vuelve a cobrar sola, sin este programa (necesita internet). En Vender seguirá "Tarjeta
          (manual)".
        </p>
      {/if}
      <div class="dialog-actions">
        <button class="btn" onclick={() => (confirming = null)}><Icon name="arrow-left" />No, regresar</button>
        <button
          class="btn btn-danger-filled"
          disabled={busy}
          onclick={() => (confirming === "forget" ? run(mpForget) : run(mpTerminalStandalone))}
        >
          {confirming === "forget" ? "Sí, quitar" : "Sí, desconectar"}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .title {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-title);
  }
  h3 {
    margin: var(--space-4) 0 var(--space-2);
    font-size: var(--text-base);
    font-weight: var(--weight-semibold);
  }
  .hint {
    margin: var(--space-2) 0;
    font-size: var(--text-label);
    color: var(--color-muted-foreground);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .row > span {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
  .row :global(.icon) {
    color: var(--color-accent);
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-3);
  }
  input {
    flex: 1;
    min-width: 280px;
    min-height: var(--control-min-height);
    padding: 0 var(--space-3);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-accent);
    border-radius: var(--radius-control);
    font: inherit;
  }
  .terminals {
    display: grid;
    gap: var(--space-2);
    margin: var(--space-3) 0 0;
    padding: 0;
    list-style: none;
  }
  .terminals li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--color-divider);
    border-radius: var(--radius-control);
  }
  .terminals li > span {
    display: grid;
    overflow-wrap: anywhere;
  }
  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--color-primary-ink);
  }
  .infobar {
    margin-top: var(--space-3);
  }
  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
