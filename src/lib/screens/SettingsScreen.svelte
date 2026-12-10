<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import BackupPanel from "../components/BackupPanel.svelte";
  import UpdatePanel from "../components/UpdatePanel.svelte";
  import { loadDemoCatalog, removeDemoCatalog, type AppStatus } from "../api";
  import { formatCents } from "../utils/money";

  /** "2026-12-09T15:04:05Z" → "9 de diciembre, 9:04 a. m." en la hora de la PC. */
  function formatOpened(iso: string): string {
    return new Date(iso).toLocaleString("es-MX", {
      day: "numeric",
      month: "long",
      hour: "numeric",
      minute: "2-digit",
    });
  }

  let { status, onChange }: { status: AppStatus | null; onChange: () => void } = $props();

  // Productos de prueba: para probar la venta sin el catálogo real.
  let confirmingRemove = $state(false);
  let demoMessage = $state<string | null>(null);
  let demoError = $state<string | null>(null);

  async function demoAction(action: () => Promise<number>, done: (n: number) => string) {
    demoError = null;
    try {
      demoMessage = done(await action());
      confirmingRemove = false;
      onChange();
    } catch (e) {
      demoMessage = null;
      demoError = String(e);
    }
  }

  const featureNames: Record<string, string> = {
    printing: "Impresiones",
    whatsapp: "WhatsApp Web",
    mercadopago: "Mercado Pago",
    reports: "Reportes",
  };

  /** Impresiones y WhatsApp siempre están (D36); los demás llegan después. */
  const alwaysOn = new Set(["printing", "whatsapp"]);
  const comingIn: Record<string, string> = {
    mercadopago: "Llega en la fase 3",
    reports: "Llega en la fase 4",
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

    <UpdatePanel currentVersion={status.version} />

    <BackupPanel />

    <h2>Caja del día</h2>
    <p class="hint">
      Todas las ventas se juntan en la caja del día hasta hacer el corte. El corte, el fondo y el dinero
      que se mete o se saca están en la pestaña Caja.
    </p>
    {#if status.day.openedAt}
      <dl>
        <dt class="label">Caja abierta desde</dt>
        <dd>{formatOpened(status.day.openedAt)}</dd>
        <dt class="label">Ventas terminadas</dt>
        <dd>{status.day.saleCount}</dd>
        <dt class="label">Total vendido</dt>
        <dd>{formatCents(status.day.totalCents)}</dd>
        <dt class="label">Cobrado en efectivo</dt>
        <dd>{formatCents(status.day.cashCents)}</dd>
        {#if status.day.cancelledCount > 0}
          <dt class="label">Ventas canceladas</dt>
          <dd>{status.day.cancelledCount} (no cuentan en el total)</dd>
        {/if}
      </dl>
    {:else}
      <p>Todavía no hay ventas en la caja de hoy. Se abre sola con la primera venta.</p>
    {/if}

    <h2>Productos de prueba</h2>
    <p class="hint">
      Productos inventados para practicar la venta sin el catálogo real. Sus precios no son reales.
      Hay que quitarlos antes de usar el programa en la tienda.
    </p>
    <p>
      {status.demoProductCount > 0
        ? `Hay ${status.demoProductCount} productos de prueba cargados.`
        : "No hay productos de prueba cargados."}
    </p>
    {#if demoMessage}
      <div class="ok" role="status">
        <Icon name="check-circle" />
        <span>{demoMessage}</span>
      </div>
    {/if}
    {#if demoError}
      <div class="infobar" role="alert">
        <Icon name="warning" />
        <span>{demoError}</span>
      </div>
    {/if}
    {#if confirmingRemove}
      <div class="confirm" role="alertdialog" aria-label="Confirmar">
        <p>¿Quitar los {status.demoProductCount} productos de prueba? Los productos reales no se tocan.</p>
        <div class="actions">
          <button
            class="btn btn-danger-filled"
            onclick={() => demoAction(removeDemoCatalog, (n) => `Se quitaron ${n} productos de prueba.`)}
          >
            <Icon name="trash" />
            Sí, quitar productos de prueba
          </button>
          <button class="btn" onclick={() => (confirmingRemove = false)}>No, dejarlos</button>
        </div>
      </div>
    {:else}
      <div class="actions">
        <button
          class="btn"
          onclick={() =>
            demoAction(loadDemoCatalog, (n) =>
              n > 0 ? `Se cargaron ${n} productos de prueba.` : "Los productos de prueba ya estaban cargados.",
            )}
        >
          <Icon name="flask" />
          Cargar productos de prueba
        </button>
        {#if status.demoProductCount > 0}
          <button class="btn btn-danger" onclick={() => ((confirmingRemove = true), (demoMessage = null))}>
            <Icon name="trash" />
            Quitar productos de prueba
          </button>
        {/if}
      </div>
    {/if}

    <h2>Módulos</h2>
    <p class="hint">Impresiones y WhatsApp siempre están. Estos módulos llegan más adelante:</p>
    <ul class="features">
      {#each Object.keys(status.features).filter((k) => !alwaysOn.has(k)) as key (key)}
        <li>
          <span>{featureNames[key] ?? key}</span>
          <span class="label">{comingIn[key] ?? "Todavía no está listo"}</span>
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
    max-height: 100%;
    overflow-y: auto;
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
  .hint {
    margin: 0 0 var(--space-2);
    font-size: var(--text-label);
    color: var(--color-muted-foreground);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-gap);
    margin-top: var(--space-3);
  }
  .actions .btn :global(.icon) {
    color: var(--color-accent);
  }
  .actions .btn-danger :global(.icon) {
    color: var(--color-destructive);
  }
  .actions .btn-danger-filled :global(.icon) {
    color: inherit;
  }
  .btn-danger-filled {
    background: var(--color-destructive);
    border-color: var(--color-destructive);
    color: var(--color-on-destructive);
  }
  .confirm {
    margin-top: var(--space-3);
    padding: var(--space-4);
    border: 1px solid var(--color-destructive);
    border-radius: var(--radius-control);
    background: var(--color-destructive-soft);
  }
  .confirm p {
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
  .features li {
    align-items: center;
    gap: var(--space-3);
  }
  .hint {
    margin: 0 0 var(--space-2);
    color: var(--color-muted-foreground);
  }
</style>
