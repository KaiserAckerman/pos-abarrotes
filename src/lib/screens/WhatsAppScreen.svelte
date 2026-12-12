<script lang="ts">
  // Pestaña WhatsApp (fase 2, D36). WhatsApp Web es otro navegador interno
  // que Rust pone encima de esta pantalla, justo en el recuadro `.slot`:
  // aquí solo se mide ese recuadro y se le dice a Rust dónde mostrarlo. Al
  // salir de la pestaña se esconde (sigue cargado, no se cierra).
  // Ese navegador no puede llamar a ningún comando del programa.
  import { onMount } from "svelte";
  import Icon from "../components/Icon.svelte";
  import { whatsappHide, whatsappReload, whatsappShow } from "../api";
  import { whatsappBar } from "../whatsappBar.svelte";

  let slot: HTMLDivElement;
  let error = $state<string | null>(null);
  let loading = $state(true);
  let frame = 0;
  /** Falso en cuanto se sale de la pestaña. */
  let active = true;

  /** Manda a Rust la posición y el tamaño del recuadro. */
  async function place() {
    if (!active) return;
    const r = slot.getBoundingClientRect();
    try {
      await whatsappShow(r.left, r.top, r.width, r.height);
      // Si se cambió de pestaña mientras se mostraba, se vuelve a esconder.
      if (!active) await whatsappHide();
      error = null;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  /** Junta varios cambios de tamaño seguidos en uno solo. */
  function schedule() {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(place);
  }

  onMount(() => {
    place();
    const observer = new ResizeObserver(schedule);
    observer.observe(slot);
    window.addEventListener("resize", schedule);
    return () => {
      active = false;
      cancelAnimationFrame(frame);
      observer.disconnect();
      window.removeEventListener("resize", schedule);
      whatsappHide().catch(() => {});
    };
  });

  async function reload() {
    try {
      await whatsappReload();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<section class="whatsapp">
  <!-- El botón para ocultar este renglón está en la barra de pestañas (App.svelte).
       Al ocultarlo, el recuadro crece y el ResizeObserver acomoda WhatsApp. -->
  {#if !whatsappBar.hidden}
    <header>
      <p class="hint">
        Lo que descargues aquí (documentos o fotos) aparece en <strong>Impresiones</strong>, listo para imprimir.
      </p>
      <button class="btn" onclick={reload}>
        <Icon name="arrows-clockwise" />
        Volver a cargar WhatsApp
      </button>
    </header>
  {/if}

  {#if error}
    <div class="infobar" role="alert">
      <Icon name="warning" />
      <span>{error}</span>
    </div>
  {/if}

  <!-- Aquí encima se dibuja WhatsApp. Lo de adentro solo se ve mientras carga. -->
  <div class="slot" bind:this={slot}>
    {#if loading}
      <p class="label">Abriendo WhatsApp…</p>
    {/if}
  </div>
</section>

<style>
  .whatsapp {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    height: 100%;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }
  .hint {
    margin: 0;
    color: var(--color-muted-foreground);
  }
  header .btn :global(.icon) {
    color: var(--color-accent);
  }
  .slot {
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: center;
    min-height: 0;
    border: 1px solid var(--color-border);
    border-radius: var(--radius-card);
    background: var(--color-card);
  }
</style>
