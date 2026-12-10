<script lang="ts">
  // Pantalla de avance mientras se instala una actualización (D31, D32). Tapa
  // todo para que nadie empiece una venta a medio actualizar.
  import Icon from "./Icon.svelte";
  import type { UpdateProgress } from "../api";
  import { updates } from "../updates.svelte";

  function percent(p: UpdateProgress | null): number | null {
    if (!p || p.stage !== "download" || !p.total) return null;
    return Math.min(100, Math.round((p.downloaded / p.total) * 100));
  }
</script>

{#if updates.installing}
  {@const inst = updates.installing}
  {@const pct = percent(inst.progress)}
  <div class="overlay">
    <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="updating-title" aria-live="polite">
      <h2 id="updating-title"><Icon name="arrows-clockwise" />Actualizando el programa a la versión {inst.version}</h2>
      {#if inst.automatic}
        <p>Hay una versión nueva y se está instalando sola. Tarda unos minutos.</p>
      {/if}
      {#if !inst.progress}
        <p>Preparando…</p>
      {:else if inst.progress.stage === "backup"}
        <p>Guardando un respaldo…</p>
      {:else if inst.progress.stage === "download"}
        <p>Descargando la versión nueva{pct !== null ? `: ${pct} %` : "…"}</p>
        <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={pct ?? undefined}>
          <div class="fill" style:width="{pct ?? 5}%"></div>
        </div>
      {:else}
        <p>Listo. El programa se va a cerrar y se volverá a abrir solo en unos segundos.</p>
      {/if}
      <p class="hint">No cierres el programa ni apagues la computadora.</p>
    </div>
  </div>
{/if}

<style>
  .dialog h2 :global(.icon) {
    color: var(--color-accent);
  }
  p {
    margin: var(--space-3) 0;
  }
  .hint {
    font-size: var(--text-label);
    color: var(--color-muted-foreground);
  }
  .bar {
    height: 16px;
    border-radius: var(--radius-control);
    background: var(--color-muted);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--color-primary);
    transition: width 0.2s;
  }
</style>
