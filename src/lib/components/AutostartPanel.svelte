<script lang="ts">
  // "Abrir al encender la computadora" en Configuración (D54). El estado lo
  // lleva Windows: aquí solo se pregunta y se cambia.
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { autostartSet, autostartStatus, type AutostartStatus } from "../api";

  let status = $state<AutostartStatus | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function run(action: () => Promise<AutostartStatus>) {
    busy = true;
    error = null;
    try {
      status = await action();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  onMount(() => run(autostartStatus));
</script>

<h2 id="autostart-title">Abrir al encender la computadora</h2>
<p class="hint" id="autostart-hint">
  El programa se abre solo cuando se enciende la computadora y se entra a Windows. Se elige en cada computadora.
</p>
{#if error}
  <div class="infobar" role="alert">
    <Icon name="warning" />
    <span>{error}</span>
  </div>
{/if}
{#if status && !status.available}
  <p>Esto se elige en el programa instalado. Ahora está abierto en modo de desarrollo.</p>
{:else if status}
  {@const on = status.enabled}
  <button
    class="switch"
    role="switch"
    aria-checked={on}
    aria-labelledby="autostart-title"
    aria-describedby="autostart-hint"
    disabled={busy}
    onclick={() => run(() => autostartSet(!on))}
  >
    <span class="track" class:on><span class="knob"></span></span>
    <span>{on ? "Encendido" : "Apagado"}</span>
  </button>
{/if}

<style>
  h2 {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-title);
  }
  .hint {
    margin: 0 0 var(--space-2);
    font-size: var(--text-label);
    color: var(--color-muted-foreground);
  }
  .switch {
    display: inline-flex;
    align-items: center;
    gap: var(--space-3);
    min-height: var(--control-min-height);
    padding: 0 var(--space-4) 0 0;
    border: none;
    background: none;
    color: var(--color-foreground);
    font: inherit;
    font-weight: var(--weight-semibold);
  }
  .track {
    display: flex;
    align-items: center;
    width: 72px;
    height: 40px;
    padding: 0 6px;
    border: 2px solid var(--color-muted-foreground);
    border-radius: 20px;
    background: var(--color-card);
  }
  .knob {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: var(--color-muted-foreground);
  }
  .track.on {
    justify-content: flex-end;
    border-color: var(--color-accent);
    background: var(--color-accent);
  }
  .track.on .knob {
    background: var(--color-card);
  }
</style>
