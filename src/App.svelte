<script lang="ts">
  import { onMount } from "svelte";
  import Icon, { type IconName } from "./lib/components/Icon.svelte";
  import { backupOverview, getAppStatus, getStartupProblem, type AppStatus, type StartupInfo } from "./lib/api";
  import SaleScreen from "./lib/screens/SaleScreen.svelte";
    import SettingsScreen from "./lib/screens/SettingsScreen.svelte";
  import ProductsScreen from "./lib/screens/ProductsScreen.svelte";
  import CashScreen from "./lib/screens/CashScreen.svelte";
  import PrintingScreen from "./lib/screens/PrintingScreen.svelte";
  import WhatsAppScreen from "./lib/screens/WhatsAppScreen.svelte";
  import ReportsScreen from "./lib/screens/ReportsScreen.svelte";
  import { listen } from "@tauri-apps/api/event";
  import { PRINT_FILE_ARRIVED } from "./lib/api";
  import UpdateOverlay from "./lib/components/UpdateOverlay.svelte";
  import { toggleWhatsappBar, whatsappBar } from "./lib/whatsappBar.svelte";
  import { checkForUpdates, installUpdate, startAutomaticUpdates, updates } from "./lib/updates.svelte";

  type ScreenId = "sale" | "products" | "cash" | "printing" | "whatsapp" | "reports" | "settings";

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
    // Impresiones y WhatsApp siempre están (D36).
    { id: "printing", label: "Impresiones", icon: "printer" },
    { id: "whatsapp", label: "WhatsApp", icon: "whatsapp-logo" },
    { id: "reports", label: "Reportes", icon: "chart-bar" },
    { id: "settings", label: "Configuración", icon: "gear" },
  ];

  // El programa siempre abre en Vender (04-guia-ui-ux.md).
  let current = $state<ScreenId>("sale");
  let status = $state<AppStatus | null>(null);
  let loadError = $state<string | null>(null);
  /** La base no abrió al arrancar: en lugar de las pantallas se explica qué hacer. */
  let startup = $state<"checking" | "ok" | StartupInfo>("checking");
  /** Código no registrado que se manda de Vender a Productos para darlo de alta. */
  let registerBarcode = $state("");
  /** Productos abre directo en Etiquetas (botón de Reportes). */
  let openTags = $state(false);

  /** Archivos que llegaron de WhatsApp mientras se veía otra pestaña. */
  let newPrints = $state(0);

  function go(screen: ScreenId) {
    registerBarcode = "";
    openTags = false;
    current = screen;
    if (screen === "printing") newPrints = 0;
    if (screen === "settings") refreshStatus();
  }

  // Las pestañas de módulos apagados no aparecen (D10).
  let tabs = $derived(allTabs.filter((t) => !t.feature || status?.features[t.feature]));

  /** Versión a la que se acaba de actualizar (para el aviso "Se actualizó…"). */
  let updatedTo = $state<string | null>(null);
  const SEEN_VERSION_KEY = "pos.lastSeenVersion";

  /**
   * Si la versión cambió desde la última vez que se abrió, avisa una vez.
   * Las versiones que no guardaban la última versión vista (0.1.1 y
   * anteriores) se reconocen por el respaldo "antes-de-actualizar" de los
   * últimos 30 minutos.
   */
  async function noticeIfUpdated(version: string) {
    const seen = localStorage.getItem(SEEN_VERSION_KEY);
    localStorage.setItem(SEEN_VERSION_KEY, version);
    if (seen) {
      if (seen !== version) updatedTo = version;
      return;
    }
    try {
      const justUpdated = (await backupOverview()).backups.some(
        (b) => b.label === "antes-de-actualizar" && Date.now() - new Date(b.takenAt).getTime() < 30 * 60 * 1000,
      );
      if (justUpdated) updatedTo = version;
    } catch {
      // Sin aviso: no es importante.
    }
  }

  async function refreshStatus() {
    try {
      const first = status === null;
      status = await getAppStatus();
      if (first) noticeIfUpdated(status.version);
      loadError = null;
    } catch (e) {
      loadError = String(e);
    }
  }

  /**
   * Los datos son de una versión más nueva del programa (por ejemplo, se
   * instaló un instalador viejo encima): se busca la versión más reciente y
   * se instala sola.
   */
  let rescue = $state<"searching" | "none" | "failed" | null>(null);

  async function installNewest() {
    rescue = "searching";
    try {
      const result = await checkForUpdates();
      if (!result.available) {
        rescue = "none";
        return;
      }
      await installUpdate(true, true);
      // Si regresa es porque algo falló.
      rescue = "failed";
    } catch {
      rescue = "failed";
    }
  }

  onMount(async () => {
    try {
      const problem = await getStartupProblem();
      startup = problem ?? "ok";
    } catch {
      startup = "ok";
    }
    if (typeof startup === "object" && startup.tooNew) installNewest();
    if (startup !== "ok") return;
    refreshStatus();
    // Aviso en la pestaña Impresiones cuando llega un archivo de WhatsApp.
    listen(PRINT_FILE_ARRIVED, () => {
      if (current !== "printing") newPrints += 1;
    });
    // Actualizaciones (D32): al abrir se instalan solas si no hay venta en
    // curso; con el programa abierto solo se avisa en Configuración.
    startAutomaticUpdates();
  });
</script>

{#if typeof startup === "object"}
  <main class="problem" role="alert">
    <div class="card problem-card">
      <h1><Icon name="warning-octagon" size={40} />El programa no pudo abrir sus datos</h1>
      <p class="problem-detail">{startup.detail}</p>
      <p>
        Las ventas y los productos guardados <strong>no se borraron</strong>. Mientras se arregla, anota las ventas en
        papel.
      </p>
      {#if startup.tooNew}
        {#if rescue === "searching"}
          <p class="rescue"><Icon name="arrows-clockwise" />Buscando la versión más reciente para instalarla…</p>
        {:else}
          <p class="rescue">
            <Icon name="warning" />
            {rescue === "none"
              ? "No se encontró una versión más nueva para instalar."
              : "No se pudo instalar la versión más reciente. Revisa que haya internet."}
          </p>
          <button class="btn btn-primary" onclick={installNewest}>
            <Icon name="arrows-clockwise" />
            Buscar e instalar la versión más reciente
          </button>
          <p>Si sigue igual, llama a quien te da soporte y léele este mensaje.</p>
        {/if}
      {:else}
        <ol>
          <li>Cierra el programa y vuelve a abrirlo.</li>
          <li>Si sigue igual, llama a quien te da soporte y léele este mensaje.</li>
        </ol>
      {/if}
      <dl class="paths">
        <dt>Datos</dt>
        <dd>{startup.dataDir}</dd>
        <dt>Registro de errores</dt>
        <dd>{startup.logDir}</dd>
      </dl>
    </div>
  </main>
{:else if startup === "ok"}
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
        {#if tab.id === "printing" && newPrints > 0}
          <span class="badge">{newPrints === 1 ? "1 nuevo" : `${newPrints} nuevos`}</span>
        {/if}
      </button>
    {/each}
    {#if current === "whatsapp"}
      <!-- Oculta o muestra el renglón de arriba de WhatsApp sin quitarle espacio. -->
      <button
        class="tab bar-toggle"
        title={whatsappBar.hidden ? "Mostrar el aviso de arriba" : "Ocultar el aviso de arriba"}
        aria-label={whatsappBar.hidden ? "Mostrar el aviso de arriba" : "Ocultar el aviso de arriba"}
        aria-expanded={!whatsappBar.hidden}
        onclick={toggleWhatsappBar}
      >
        <Icon name={whatsappBar.hidden ? "caret-down" : "caret-up"} />
      </button>
    {/if}
  </nav>

  {#if status?.testMode}
    <div class="test-mode notice" role="status">
      <Icon name="flask" />
      <span>
        <strong>Modo de prueba.</strong> Las ventas que ves son inventadas y lo que hagas aquí no toca los
        datos reales de la tienda.
      </span>
      <button class="btn" onclick={() => go("settings")}>Salir en Configuración</button>
    </div>
  {/if}

  {#if updatedTo}
    <div class="updated notice" role="status">
      <Icon name="check-circle" />
      <span>Se actualizó el programa a la versión {updatedTo}. Todo lo guardado sigue igual.</span>
      <button class="btn" onclick={() => (updatedTo = null)}>Entendido</button>
    </div>
  {/if}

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
      <ProductsScreen initialBarcode={registerBarcode} {openTags} onBackToSale={() => go("sale")} />
    {:else if current === "cash"}
      <CashScreen onChange={refreshStatus} />
    {:else if current === "printing"}
      <PrintingScreen onWhatsapp={() => go("whatsapp")} />
    {:else if current === "whatsapp"}
      <WhatsAppScreen />
    {:else if current === "reports"}
      <ReportsScreen onManageTags={() => (go("products"), (openTags = true))} />
    {:else if current === "settings"}
      <SettingsScreen {status} onChange={refreshStatus} />
    {/if}
  </main>
</div>

<UpdateOverlay />
{/if}

<style>
  .problem {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    padding: var(--space-6);
  }
  .problem-card {
    max-width: 760px;
    padding: var(--space-6);
  }
  .problem h1 {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: 0 0 var(--space-4);
    font-size: var(--text-title);
  }
  .problem h1 :global(.icon) {
    color: var(--color-destructive);
  }
  .rescue {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-weight: var(--weight-semibold);
  }
  .rescue :global(.icon) {
    color: var(--color-accent);
  }
  .problem-detail {
    font-weight: var(--weight-semibold);
  }
  .problem ol {
    padding-left: var(--space-5);
  }
  .paths {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: var(--space-1) var(--space-3);
    margin: var(--space-4) 0 0;
    color: var(--color-muted-foreground);
    font-size: var(--text-label);
  }
  .paths dd {
    margin: 0;
    word-break: break-all;
  }
  .test-mode {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) var(--space-4);
    border: 1px solid var(--color-warning-border);
    border-radius: var(--radius-control);
    background: var(--color-warning-bg);
    color: var(--color-warning-ink);
  }
  .test-mode :global(.icon) {
    color: var(--color-warning-icon);
  }
  .test-mode span {
    flex: 1;
  }
  .test-mode .btn {
    min-height: var(--control-small-height);
  }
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
  .bar-toggle {
    justify-content: center;
    width: var(--control-min-height);
    margin-left: auto;
    padding: 0;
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
  .updated {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--color-border);
    border-radius: var(--radius-control);
    background: var(--color-card);
    color: var(--color-primary-ink);
  }
  .updated span {
    flex: 1;
    color: var(--color-foreground);
  }
  .content {
    flex: 1;
    min-height: 0;
    padding: var(--space-4);
  }
</style>
