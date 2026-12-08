<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import type { AppStatus } from "../api";

  let { status }: { status: AppStatus | null } = $props();

  const featureNames: Record<string, string> = {
    printing: "Impresiones",
    whatsapp: "WhatsApp Web",
    mercadopago: "Mercado Pago",
    reports: "Reportes",
  };
</script>

<section class="card settings">
  <h1>Configuración</h1>

  {#if status}
    <div class="ok">
      <Icon name="check-circle" />
      <span>La base de datos está lista.</span>
    </div>
    <dl>
      <dt class="label">Versión del programa</dt>
      <dd>{status.version}</dd>
      <dt class="label">Versión de la base de datos</dt>
      <dd>{status.schemaVersion}</dd>
      <dt class="label">Productos registrados</dt>
      <dd>{status.productCount}</dd>
      <dt class="label">Archivo de la base de datos</dt>
      <dd class="path">{status.dbPath}</dd>
    </dl>

    <h2>Módulos</h2>
    <ul>
      {#each Object.entries(status.features) as [key, on] (key)}
        <li>
          <span>{featureNames[key] ?? key}</span>
          <span class="label">{on ? "Encendido" : "Apagado"}</span>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="label">Cargando…</p>
  {/if}
</section>

<style>
  .settings {
    max-width: 900px;
    padding: var(--space-5);
  }
  h1 {
    margin: 0 0 var(--space-4);
    font-size: var(--text-page);
  }
  h2 {
    margin: var(--space-5) 0 var(--space-2);
    font-size: var(--text-title);
  }
  .ok {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    color: var(--color-primary-ink);
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--space-2) var(--space-5);
    align-items: baseline;
  }
  dd {
    margin: 0;
  }
  .path {
    word-break: break-all;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    justify-content: space-between;
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--color-divider);
  }
</style>
