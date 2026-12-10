<script lang="ts">
  import { onMount } from "svelte";
  import Icon, { type IconName } from "./lib/components/Icon.svelte";
  import { getAppStatus, type AppStatus } from "./lib/api";
  import SaleScreen from "./lib/screens/SaleScreen.svelte";
  import PlaceholderScreen from "./lib/screens/PlaceholderScreen.svelte";
  import SettingsScreen from "./lib/screens/SettingsScreen.svelte";
  import ProductsScreen from "./lib/screens/ProductsScreen.svelte";
  import CashScreen from "./lib/screens/CashScreen.svelte";
  import UpdateOverlay from "./lib/components/UpdateOverlay.svelte";
  import { startAutomaticUpdates, updates } from "./lib/updates.svelte";

  type ScreenId = "sale" | "products" | "cash" | "printing" | "reports" | "settings";

  interface Tab {
    id: ScreenId;
    label: string;
    icon: IconName;
    /** Si el módulo es opcional, el nombre de su feature flag en `settings`. */
    feature?: string;
  }

  const allTabs: Tab[] = [
    { id: "sale", label: "Vender", icon: "shopping-cart" },
    { id: "products", label: "Productos", icon: "package" },
    { id: "cash", label: "Caja", icon: "cash-register" },
    { id: "printing", label: "Impresiones", icon: "printer", feature: "printing" },
    { id: "reports", label: "Reportes", icon: "chart-bar", feature: "reports" },
    { id: "settings", label: "Configuración", icon: "gear" },
  ];

  // El programa siempre abre en Vender (04-guia-ui-ux.md).
  let current = $state<ScreenId>("sale");
  let status = $state<AppStatus | null>(null);
  let loadError = $state<string | null>(null);
  /** Código no registrado que se manda de Vender a Productos para darlo de alta. */
  let registerBarcode = $state("");

  function go(screen: ScreenId) {
    registerBarcode = "";
    current = screen;
    if (screen === "settings") refreshStatus();
  }

  // Las pestañas de módulos apagados no aparecen (D10).
  let tabs = $derived(allTabs.filter((t) => !t.feature || status?.features[t.feature]));

  async function refreshStatus() {
    try {
      status = await getAppStatus();
      loadError = null;
    } catch (e) {
      loadError = String(e);
    }
  }

  onMount(() => {
    refreshStatus();
    // Actualizaciones (D32): al abrir se instalan solas si no hay venta en
    // curso; con el programa abierto solo se avisa en Configuración.
    startAutomaticUpdates();
  });
</script>

<div class="shell">
  <nav class="tabs" aria-label="Pantallas">
    {#each tabs as tab (tab.id)}
      <button
        class="tab"
        class:active={current === tab.id}
        aria-current={current === tab.id ? "page" : undefined}
        onclick={() => go(tab.id)}
      >
        <Icon name={tab.icon} />
        <span>{tab.label}</span>
        {#if tab.id === "settings" && updates.last?.available}
          <span class="badge">Versión nueva</span>
        {/if}
      </button>
    {/each}
  </nav>

  {#if loadError}
    <div class="infobar notice" role="alert">
      <Icon name="warning" />
      <span>No se pudo abrir la base de datos. {loadError}</span>
    </div>
  {/if}

  <main class="content">
    {#if current === "sale"}
      <SaleScreen
        soundVolume={status?.soundVolume ?? 70}
        onSaleDone={refreshStatus}
        onRegister={(code) => {
          current = "products";
          registerBarcode = code;
        }}
      />
    {:else if current === "products"}
      <ProductsScreen initialBarcode={registerBarcode} onBackToSale={() => go("sale")} />
    {:else if current === "cash"}
      <CashScreen onChange={refreshStatus} />
    {:else if current === "printing"}
      <PlaceholderScreen title="Impresiones" icon="printer" phase="la fase 2" />
    {:else if current === "reports"}
      <PlaceholderScreen title="Reportes" icon="chart-bar" phase="la fase 4" />
    {:else if current === "settings"}
      <SettingsScreen {status} onChange={refreshStatus} />
    {/if}
  </main>
</div>

<UpdateOverlay />

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .tabs {
    display: flex;
    gap: var(--space-2);
    padding: 0 var(--space-4);
    background: var(--color-card);
    border-bottom: 1px solid var(--color-divider);
  }
  .tab {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--control-min-height);
    padding: 0 var(--space-4);
    border: none;
    border-bottom: 3px solid transparent;
    background: none;
    color: var(--color-foreground);
  }
  .tab :global(.icon) {
    color: var(--color-accent);
  }
  .tab:hover {
    background: var(--color-muted);
  }
  .tab.active {
    border-bottom-color: var(--color-accent);
    font-weight: var(--weight-semibold);
  }
  .badge {
    padding: 2px var(--space-2);
    border-radius: var(--radius-control);
    background: var(--color-primary);
    color: var(--color-on-primary);
    font-size: var(--text-label);
    font-weight: var(--weight-semibold);
  }
  .notice {
    margin: var(--space-4) var(--space-4) 0;
  }
  .content {
    flex: 1;
    min-height: 0;
    padding: var(--space-4);
  }
</style>
