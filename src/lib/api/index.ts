// Funciones tipadas para llamar a los comandos de Rust (src-tauri/src/commands.rs).
import { Channel, invoke } from "@tauri-apps/api/core";

export interface AppStatus {
  version: string;
  dbPath: string;
  schemaVersion: number;
  productCount: number;
  /** Productos del catálogo de prueba que siguen cargados. */
  demoProductCount: number;
  features: Record<string, boolean>;
  /** Ventas de la caja abierta (la del día). */
  day: DaySummary;
  /** Volumen de los sonidos, de 0 a 100. */
  soundVolume: number;
  /** Modo de prueba (D43): está abierta una base aparte con ventas inventadas. */
  testMode: boolean;
}

/** Resumen de la caja abierta (Configuración). El detalle y el corte están en la pantalla Caja. */
export interface DaySummary {
  /** Cuándo se abrió la caja (ISO 8601 UTC); null si aún no hay ventas. */
  openedAt: string | null;
  saleCount: number;
  totalCents: number;
  cashCents: number;
  /** Cobrado con tarjeta (terminal y manual). */
  cardCents: number;
  /** Ventas cobradas que luego se cancelaron (no suman). */
  cancelledCount: number;
}

export interface Product {
  id: number;
  barcode: string | null;
  name: string;
  priceCents: number;
  unit: "piece" | "kg" | "service";
  stockMilli: number;
  trackStock: boolean;
}

/** La base no abrió al arrancar: qué pasó y dónde están los archivos. */
export interface StartupInfo {
  detail: string;
  /** Los datos son de una versión más nueva del programa: se busca e instala la nueva. */
  tooNew: boolean;
  dataDir: string;
  logDir: string;
}

/** null si todo abrió bien. Se pregunta antes de dibujar cualquier pantalla. */
export function getStartupProblem(): Promise<StartupInfo | null> {
  return invoke<StartupInfo | null>("startup_problem");
}

export function getAppStatus(): Promise<AppStatus> {
  return invoke<AppStatus>("app_status");
}

/** "Abrir al encender la computadora" (lo lleva Windows, no la base). */
export interface AutostartStatus {
  /** false en modo desarrollo. */
  available: boolean;
  enabled: boolean;
}

export function autostartStatus(): Promise<AutostartStatus> {
  return invoke<AutostartStatus>("autostart_status");
}

export function autostartSet(on: boolean): Promise<AutostartStatus> {
  return invoke<AutostartStatus>("autostart_set", { on });
}

/** Un renglón de la venta en curso. */
export interface SaleLine {
  lineId: number;
  productId: number;
  name: string;
  unit: Product["unit"];
  unitPriceCents: number;
  qtyMilli: number;
  lineTotalCents: number;
}

/** La venta en curso; el total lo calcula Rust. */
export interface SaleView {
  lines: SaleLine[];
  totalCents: number;
  itemCountMilli: number;
  lastLineId: number | null;
  canUndoRemove: boolean;
  /** La venta se recuperó al abrir el programa (había quedado a medias). */
  recovered: boolean;
  /** Renglones con más de lo que hay registrado: "Revisar inventario". */
  checkStockLineIds: number[];
}

export interface ScanResult {
  found: boolean;
  sale: SaleView;
}

export function getCurrentSale(): Promise<SaleView> {
  return invoke<SaleView>("current_sale");
}

export function saleAddBarcode(barcode: string): Promise<ScanResult> {
  return invoke<ScanResult>("sale_add_barcode", { barcode });
}

export function saleAddProduct(productId: number): Promise<SaleView> {
  return invoke<SaleView>("sale_add_product", { productId });
}

export function saleChangeQty(lineId: number, delta: number): Promise<SaleView> {
  return invoke<SaleView>("sale_change_qty", { lineId, delta });
}

/** Cantidad exacta del renglón en milésimas (el peso, para productos por kilo). */
export function saleSetQty(lineId: number, qtyMilli: number): Promise<SaleView> {
  return invoke<SaleView>("sale_set_qty", { lineId, qtyMilli });
}

export function saleRemoveLine(lineId: number): Promise<SaleView> {
  return invoke<SaleView>("sale_remove_line", { lineId });
}

export function saleUndoRemove(): Promise<SaleView> {
  return invoke<SaleView>("sale_undo_remove");
}

export function saleCancel(): Promise<SaleView> {
  return invoke<SaleView>("sale_cancel");
}

/** Lo que regresa Rust al terminar una venta. */
export type PaymentMethod = "cash" | "card_mp" | "card_manual";

export interface Receipt {
  saleId: number;
  folio: string;
  totalCents: number;
  method: PaymentMethod;
  /** En tarjeta, igual al total. */
  cashReceivedCents: number;
  /** En tarjeta, 0. */
  changeCents: number;
}

export interface CashResult {
  receipt: Receipt;
  /** La venta en curso, ya vacía. */
  sale: SaleView;
}

/** "Terminar venta" en efectivo. Rust revisa que alcance y calcula el cambio. */
export function salePayCash(cashReceivedCents: number): Promise<CashResult> {
  return invoke<CashResult>("sale_pay_cash", { cashReceivedCents });
}

export function searchProducts(query: string): Promise<Product[]> {
  return invoke<Product[]>("search_products", { query });
}

export function loadDemoCatalog(): Promise<number> {
  return invoke<number>("load_demo_catalog");
}

export function removeDemoCatalog(): Promise<number> {
  return invoke<number>("remove_demo_catalog");
}

// ---- Productos (etapa 1.3) ----

export interface Category {
  id: number;
  name: string;
  color: string;
}

/** Un producto con todos sus datos (pantalla Productos y botones rápidos). */
export interface ProductDetail {
  id: number;
  barcode: string | null;
  name: string;
  categoryId: number | null;
  categoryName: string | null;
  categoryColor: string | null;
  priceCents: number;
  costCents: number | null;
  unit: Product["unit"];
  stockMilli: number;
  minStockMilli: number | null;
  trackStock: boolean;
  quickButton: boolean;
  /** Se vendió más de lo que había registrado. */
  checkStock: boolean;
  /** Etiquetas que lleva, por nombre. */
  tags: Tag[];
}

/** Lo que se captura en el formulario. Rust revisa y limpia todo. */
export interface ProductInput {
  barcode: string | null;
  name: string;
  categoryId: number | null;
  priceCents: number;
  costCents: number | null;
  unit: Product["unit"];
  minStockMilli: number | null;
  quickButton: boolean;
  /** Solo al dar de alta. */
  initialStockMilli: number | null;
  /** Etiquetas con las que se queda. */
  tagIds: number[];
}

export interface ProductList {
  products: ProductDetail[];
  /** Cuántos coinciden en total (la lista se corta en 100). */
  total: number;
  /** Cuántos de todo el catálogo están en su mínimo o abajo. */
  lowCount: number;
  /** Cuántos de todo el catálogo quedaron abajo de cero. */
  checkStockCount: number;
}

/** Todos, "Se están acabando" o "Revisar inventario". */
export type ListFilter = "all" | "low" | "checkStock";

export function catalogList(query: string, filter: ListFilter = "all"): Promise<ProductList> {
  return invoke<ProductList>("catalog_list", { query, filter });
}

export function catalogFindBarcode(barcode: string): Promise<ProductDetail | null> {
  return invoke<ProductDetail | null>("catalog_find_barcode", { barcode });
}

export function catalogCategories(): Promise<Category[]> {
  return invoke<Category[]>("catalog_categories");
}

export function catalogCreate(product: ProductInput): Promise<ProductDetail> {
  return invoke<ProductDetail>("catalog_create", { product });
}

export function catalogUpdate(id: number, product: ProductInput): Promise<ProductDetail> {
  return invoke<ProductDetail>("catalog_update", { id, product });
}

export function catalogDeactivate(id: number): Promise<void> {
  return invoke<void>("catalog_deactivate", { id });
}

// ---- Etiquetas (D56) ----

export interface Tag {
  id: number;
  name: string;
}

export interface TagSummary extends Tag {
  /** Productos del catálogo que la llevan. */
  productCount: number;
}

/** `exists`: no se guardó, ya hay una igual (`same`) o muy parecida. */
export type SaveTag = { result: "saved"; tag: Tag } | { result: "exists"; tag: Tag; same: boolean };

export interface TagProduct {
  id: number;
  name: string;
  barcode: string | null;
  categoryName: string | null;
  tagged: boolean;
}

export function tagList(): Promise<TagSummary[]> {
  return invoke<TagSummary[]>("tag_list");
}

/** Crea una etiqueta (`id` null) o le cambia el nombre. `force` acepta una parecida a otra. */
export function tagSave(id: number | null, name: string, force: boolean): Promise<SaveTag> {
  return invoke<SaveTag>("tag_save", { id, name, force });
}

export function tagRemove(id: number): Promise<void> {
  return invoke<void>("tag_remove", { id });
}

/** Todos los productos que coinciden, y si llevan la etiqueta. */
export function tagProducts(tagId: number, query: string): Promise<TagProduct[]> {
  return invoke<TagProduct[]>("tag_products", { tagId, query });
}

export function tagSetProducts(tagId: number, add: number[], remove: number[]): Promise<void> {
  return invoke<void>("tag_set_products", { tagId, add, remove });
}

export function getQuickProducts(): Promise<ProductDetail[]> {
  return invoke<ProductDetail[]>("quick_products");
}

// ---- Inventario (etapa 1.4) ----

/** Un movimiento de inventario de un producto. */
export interface Movement {
  id: number;
  /** ISO 8601 UTC. */
  createdAt: string;
  qtyMilli: number;
  reason: "sale" | "sale_cancel" | "purchase" | "adjustment" | "initial";
  note: string | null;
  folio: string | null;
}

/** "Llegó mercancía": suma a la existencia. */
export function stockReceive(productId: number, qtyMilli: number): Promise<ProductDetail> {
  return invoke<ProductDetail>("stock_receive", { productId, qtyMilli });
}

/** "Corregir existencia": la deja en lo que se contó, con motivo. */
export function stockCorrect(productId: number, countedMilli: number, reason: string): Promise<ProductDetail> {
  return invoke<ProductDetail>("stock_correct", { productId, countedMilli, reason });
}

export function stockHistory(productId: number): Promise<Movement[]> {
  return invoke<Movement[]>("stock_history", { productId });
}

/** Un renglón de "Ventas de hoy". */
export interface SaleSummary {
  id: number;
  folio: string;
  status: "completed" | "cancelled";
  totalCents: number;
  itemCountMilli: number;
  completedAt: string | null;
  method: PaymentMethod | null;
}

export interface SaleItemView {
  name: string;
  unit: Product["unit"];
  unitPriceCents: number;
  qtyMilli: number;
  lineTotalCents: number;
}

export interface SaleDetail {
  id: number;
  folio: string;
  status: "completed" | "cancelled";
  totalCents: number;
  completedAt: string | null;
  cancelledAt: string | null;
  cancelReason: string | null;
  cashReceivedCents: number | null;
  changeCents: number | null;
  method: PaymentMethod | null;
  /** Tarjeta con la que se pagó en la terminal. */
  card: CardInfo | null;
  /** Solo las ventas de la caja abierta (antes del corte) se pueden cancelar. */
  inOpenSession: boolean;
  items: SaleItemView[];
}

export interface CardInfo {
  /** visa, master, amex… */
  brand: string | null;
  /** credit_card, debit_card… */
  kind: string | null;
  lastDigits: string | null;
  /** Número de operación en Mercado Pago. */
  paymentId: string | null;
  orderId: string | null;
}

export function salesToday(): Promise<SaleSummary[]> {
  return invoke<SaleSummary[]>("sales_today");
}

export function saleDetail(saleId: number): Promise<SaleDetail> {
  return invoke<SaleDetail>("sale_detail", { saleId });
}

/** Cancela una venta ya cobrada: no borra nada y regresa el inventario. */
export function saleCancelCompleted(saleId: number, reason: string): Promise<SaleDetail> {
  return invoke<SaleDetail>("sale_cancel_completed", { saleId, reason });
}

// ---- Caja y corte (etapa 1.5) ----

/** Una entrada o salida de efectivo de la caja. */
export interface CashMovement {
  id: number;
  kind: "in" | "out";
  amountCents: number;
  note: string | null;
  /** ISO 8601 UTC. */
  createdAt: string;
  /** Se canceló por error: ya no cuenta. */
  cancelled: boolean;
}

/** Cuentas de una caja. El esperado lo calcula Rust. */
export interface CashTotals {
  saleCount: number;
  totalCents: number;
  cancelledCount: number;
  openingCashCents: number;
  /** Efectivo de las ventas, ya sin el cambio. */
  cashSalesCents: number;
  /** Cobrado con la terminal conectada (llega a Mercado Pago, no a la caja). */
  cardMpCents: number;
  /** "Tarjeta (manual)": cobrado directo en la terminal. */
  cardManualCents: number;
  cashInCents: number;
  cashOutCents: number;
  /** Fondo + ventas en efectivo + entradas − salidas. */
  expectedCashCents: number;
}

export interface OpenCash {
  id: number;
  openedAt: string;
  totals: CashTotals;
  movements: CashMovement[];
}

/** Un corte ya hecho. */
export interface Closing {
  id: number;
  openedAt: string;
  closedAt: string;
  totals: CashTotals;
  countedCashCents: number;
  /** Contado − esperado: positiva sobra, negativa falta. */
  differenceCents: number;
  note: string | null;
}

export interface CashOverview {
  /** null si no hay caja abierta (no ha habido ventas desde el último corte). */
  open: OpenCash | null;
  /** Fondo con el que empieza cada caja nueva. */
  defaultFloatCents: number;
  recentClosings: Closing[];
}

export interface CloseResult {
  closing: Closing;
  /** Se guardó el respaldo de la base al cerrar la caja. */
  backedUp: boolean;
}

export function cashOverview(): Promise<CashOverview> {
  return invoke<CashOverview>("cash_overview");
}

/** Fondo de la caja de hoy; con `everyDay`, también el de los días siguientes. */
export function cashSetOpening(amountCents: number, everyDay: boolean): Promise<CashOverview> {
  return invoke<CashOverview>("cash_set_opening", { amountCents, everyDay });
}

export function cashAddMovement(kind: CashMovement["kind"], amountCents: number, note: string): Promise<CashOverview> {
  return invoke<CashOverview>("cash_add_movement", { kind, amountCents, note });
}

export function cashCancelMovement(movementId: number): Promise<CashOverview> {
  return invoke<CashOverview>("cash_cancel_movement", { movementId });
}

/** "Hacer corte" (ya confirmado): cierra la caja con lo contado. */
export function cashClose(countedCashCents: number, note: string): Promise<CloseResult> {
  return invoke<CloseResult>("cash_close", { countedCashCents, note });
}

/** Un renglón del archivo que no se puede cargar. */
export interface ImportProblem {
  /** Número de renglón como se ve en Excel. */
  line: number;
  message: string;
}

/** Un renglón bueno, para revisar que el archivo se leyó bien. */
export interface ImportSampleRow {
  line: number;
  name: string;
  barcode: string | null;
  category: string | null;
  priceCents: number;
  unit: Product["unit"];
  stockMilli: number | null;
  /** El producto ya existía y se actualiza. */
  updates: boolean;
}

/** Resultado de revisar o cargar un archivo de Excel o CSV (etapa 1.6). */
export interface ImportSummary {
  fileName: string;
  sheetName: string | null;
  /** Columnas reconocidas, en español. */
  columns: string[];
  rowCount: number;
  newCount: number;
  updatedCount: number;
  problemCount: number;
  /** Solo los primeros 100. */
  problems: ImportProblem[];
  newCategories: string[];
  /** Productos que ya existían y traían existencia: no se cambió. */
  stockIgnoredCount: number;
  sample: ImportSampleRow[];
}

/** Revisa el archivo sin guardar nada. */
export function catalogImportPreview(fileName: string, bytes: number[]): Promise<ImportSummary> {
  return invoke<ImportSummary>("catalog_import_preview", { fileName, bytes });
}

/** Respalda la base y carga los renglones buenos (ya confirmado). */
/** Guarda la plantilla vacía (CSV) en Descargas y regresa la ruta del archivo. */
export function catalogTemplate(): Promise<string> {
  return invoke<string>("catalog_template");
}

export function catalogImport(fileName: string, bytes: number[]): Promise<ImportSummary> {
  return invoke<ImportSummary>("catalog_import", { fileName, bytes });
}

// --- Respaldos (etapa 1.7, D30) ---

/** Un respaldo guardado en esta PC, en la nube o en las dos. */
export interface BackupFile {
  name: string;
  /** Motivo: "diario", "corte", "manual", "antes-de-migrar", "antes-de-cargar-catalogo", "antes-de-restaurar". */
  label: string;
  /** Hora de la PC ("2026-12-09T21:30:05"); los anteriores a la 1.7 traen "Z" (UTC). */
  takenAt: string;
  sizeBytes: number;
  local: boolean;
  synced: boolean;
}

export interface BackupOverview {
  localDir: string;
  /** Carpeta en la nube elegida, sin la subcarpeta. */
  syncRoot: string | null;
  /** Donde se copian: "<carpeta en la nube>\Respaldos POS". */
  syncDir: string | null;
  /** false si hay carpeta en la nube pero ahorita no se encuentra. */
  syncReachable: boolean;
  backups: BackupFile[];
  /** Carpetas de Google Drive u OneDrive encontradas en la PC. */
  suggestions: string[];
  keepDaily: number;
}

export interface BackupNowResult {
  name: string;
  /** null si no hay carpeta en la nube; false si no se pudo copiar. */
  copied: boolean | null;
  overview: BackupOverview;
}

export function backupOverview(): Promise<BackupOverview> {
  return invoke<BackupOverview>("backup_overview");
}

/** "Hacer respaldo ahora". */
export function backupNow(): Promise<BackupNowResult> {
  return invoke<BackupNowResult>("backup_now");
}

/** Elige la carpeta en la nube; vacía deja de copiar. */
export function backupSetSyncDir(path: string): Promise<BackupOverview> {
  return invoke<BackupOverview>("backup_set_sync_dir", { path });
}

/** Restaura un respaldo (ya confirmado dos veces). */
export function backupRestore(name: string): Promise<BackupFile | null> {
  return invoke<BackupFile | null>("backup_restore", { name });
}

/** Versión nueva publicada (etapa 1.8, D31). */
export interface UpdateInfo {
  version: string;
  /** Notas de la versión (de CHANGELOG.md). */
  notes: string | null;
  /** Cuándo se publicó (ISO 8601). */
  date: string | null;
}

export interface UpdateCheck {
  currentVersion: string;
  /** null si ya se tiene la versión más nueva. */
  available: UpdateInfo | null;
}

/** Avance de la instalación de una actualización. */
export type UpdateProgress =
  | { stage: "backup" }
  | { stage: "download"; downloaded: number; total: number | null }
  | { stage: "install" };

/** Busca si hay una versión nueva del programa (necesita internet). */
export function updateCheck(): Promise<UpdateCheck> {
  return invoke<UpdateCheck>("update_check");
}

/**
 * Instala la versión encontrada por `updateCheck` (ya confirmado): respaldo,
 * descarga con firma revisada e instalador. En Windows el programa se cierra
 * y se vuelve a abrir solo, así que normalmente esta promesa no regresa.
 */
export function updateInstall(onProgress: (p: UpdateProgress) => void): Promise<void> {
  const channel = new Channel<UpdateProgress>();
  channel.onmessage = onProgress;
  return invoke<void>("update_install", { onProgress: channel });
}

/**
 * Instala la versión nueva cuando el programa no abrió porque sus datos son
 * de una versión más nueva (sin respaldo: la base no se abrió ni se toca).
 */
export function startupUpdateInstall(onProgress: (p: UpdateProgress) => void): Promise<void> {
  const channel = new Channel<UpdateProgress>();
  channel.onmessage = onProgress;
  return invoke<void>("startup_update_install", { onProgress: channel });
}

// --- Impresiones y WhatsApp Web (fase 2, D35) ---

/** Evento que manda Rust cuando llega un archivo desde WhatsApp (trae su nombre). */
export const PRINT_FILE_ARRIVED = "print-file-arrived";

export type PrintFileKind = "pdf" | "image" | "word" | "excel" | "other";

/** De qué chat llegó un archivo (D38). Cualquiera de los dos puede faltar. */
export interface PrintSender {
  /** Contacto como está guardado, o nombre del grupo. */
  name: string | null;
  /** Número con formato, como "+52 998 123 4567". */
  phone: string | null;
}

export interface PrintFile {
  name: string;
  kind: PrintFileKind;
  bytes: number;
  /** Cuándo llegó (ISO 8601 UTC). */
  receivedAt: string;
  /** De qué chat llegó, si se supo. */
  sender: PrintSender | null;
  /** Por imprimir, impreso o quitado (D41). */
  status: PrintStatus;
  /** Cuándo se marcó como impreso o quitado (ISO 8601 UTC). */
  statusAt: string | null;
}

export type PrintStatus = "pending" | "printed" | "dismissed";

export interface PrintFolder {
  path: string;
  files: PrintFile[];
}

/**
 * Muestra la pestaña WhatsApp en ese lugar de la pantalla (píxeles desde la
 * esquina de arriba a la izquierda). La primera vez crea su navegador.
 */
export function whatsappShow(x: number, y: number, width: number, height: number): Promise<void> {
  return invoke<void>("whatsapp_show", { x, y, width, height });
}

/** Esconde WhatsApp al cambiar de pestaña (sigue cargado). */
export function whatsappHide(): Promise<void> {
  return invoke<void>("whatsapp_hide");
}

/** Vuelve a abrir la página de WhatsApp, por si se trabó. */
export function whatsappReload(): Promise<void> {
  return invoke<void>("whatsapp_reload");
}

/** Archivos de la carpeta de impresiones, los más nuevos primero. */
export function printFiles(): Promise<PrintFolder> {
  return invoke<PrintFolder>("print_files");
}

/** Marca archivos como impresos, quitados o de vuelta en "Por imprimir" (D41). */
export function printMark(names: string[], status: PrintStatus): Promise<void> {
  return invoke<void>("print_mark", { names, status });
}

/** Contenido de un archivo de la carpeta de impresiones (vista previa e impresión). */
export function printFileBytes(name: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("print_file_bytes", { name });
}

/** Un documento de Word o Excel convertido a PDF (con Word, Excel o
 * LibreOffice de la computadora, D47). La primera vez tarda. */
export function printFilePdf(name: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("print_file_pdf", { name });
}

/** Abre un archivo de la carpeta de impresiones con su programa. */
export function printFileOpen(name: string): Promise<void> {
  return invoke<void>("print_file_open", { name });
}

/** Abre la carpeta de impresiones en el Explorador. */
export function printFolderOpen(): Promise<void> {
  return invoke<void>("print_folder_open");
}

// --- Escáner (fase 2.6, D42) ---

export type ScanColor = "color" | "gray";

/** Una hoja escaneada que espera a guardarse. */
export interface ScannedPage {
  id: string;
  width: number;
  height: number;
}

/** Hojas del escaneo en curso (por si se cerró a medias). */
export function scanPages(): Promise<ScannedPage[]> {
  return invoke<ScannedPage[]>("scan_pages");
}

/** Escanea una hoja más (tarda) y regresa todas las del escaneo. `device`
 * es el escáner elegido en la lista (se recuerda para la próxima). Con
 * `onto` (credencial de dos lados, D51) escanea la vuelta y la junta con esa
 * hoja, que tiene el frente. */
export function scanPage(color: ScanColor, device: string | null, onto: string | null = null): Promise<ScannedPage[]> {
  return invoke<ScannedPage[]>("scan_page", { color, device, onto });
}

// --- Escáneres e impresoras para elegir (D46) ---

/** Lista para elegir. `supported` es falso fuera de Windows: no hay lista
 * y se usa el cuadro de impresión de siempre. */
export interface DeviceList<T> {
  supported: boolean;
  devices: T[];
  /** El que se usará si no se elige otro (el de la última vez o el predeterminado). */
  chosen: string | null;
}

export interface ScannerInfo {
  id: string;
  name: string;
  /** Windows lo tiene activado. */
  ready: boolean;
}

export type PrinterState = "ready" | "printing" | "offline" | "paperOut" | "paperJam" | "needsAttention" | "paused";

export interface PrinterInfo {
  name: string;
  isDefault: boolean;
  state: PrinterState;
}

export function scannersList(): Promise<DeviceList<ScannerInfo>> {
  return invoke<DeviceList<ScannerInfo>>("scanners_list");
}

export function printersList(): Promise<DeviceList<PrinterInfo>> {
  return invoke<DeviceList<PrinterInfo>>("printers_list");
}

/** Imprime lo que está en pantalla para imprimir (las hojas de "Acomodar e
 * imprimir") sin abrir el cuadro de impresión. Solo en Windows. */
export function printDirect(printer: string, copies: number, grayscale: boolean): Promise<void> {
  return invoke<void>("print_direct", { printer, copies, grayscale });
}

/** Imagen JPEG de una hoja escaneada. */
export function scanPageBytes(id: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>("scan_page_bytes", { id });
}

/** Mueve una hoja antes (delta negativo) o después en el PDF. */
export function scanMove(id: string, delta: number): Promise<ScannedPage[]> {
  return invoke<ScannedPage[]>("scan_move", { id, delta });
}

/** Recorte en fracciones (0 a 1) del ancho y alto de la hoja. */
export interface ScanCrop {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Gira (cuartos de vuelta a la derecha) o recorta una hoja escaneada. */
export function scanEdit(id: string, turns: number, crop: ScanCrop | null): Promise<ScannedPage[]> {
  return invoke<ScannedPage[]>("scan_edit", { id, turns, crop });
}

/** Quita una hoja, o todas si no se dice cuál. */
export function scanDiscard(id: string | null): Promise<ScannedPage[]> {
  return invoke<ScannedPage[]>("scan_discard", { id });
}

/** Junta las hojas en un PDF en Impresiones y regresa su nombre. */
export function scanSave(): Promise<string> {
  return invoke<string>("scan_save");
}

// ---- Reportes (fase 4, D43) ----

export interface ReportSummary {
  totalCents: number;
  saleCount: number;
  averageCents: number;
  cancelledCount: number;
  cancelledCents: number;
  cashCents: number;
  /** Con tarjeta; llega con Mercado Pago (fase 3). */
  cardCents: number;
  daysWithSales: number;
}

export interface DayTotal {
  /** "AAAA-MM-DD" */
  date: string;
  /** 0 = domingo … 6 = sábado */
  weekday: number;
  totalCents: number;
  saleCount: number;
}

export interface HourTotal {
  hour: number;
  totalCents: number;
  saleCount: number;
}

export interface PeriodReport {
  from: string;
  to: string;
  summary: ReportSummary;
  previousFrom: string;
  previousTo: string;
  previous: { totalCents: number; saleCount: number; daysWithSales: number };
  days: DayTotal[];
  hours: HourTotal[];
}

/** Reporte de un periodo (fechas "AAAA-MM-DD" de la PC, las dos incluidas). */
export function reportPeriod(from: string, to: string): Promise<PeriodReport> {
  return invoke<PeriodReport>("report_period", { from, to });
}

/** Entra o sale del modo de prueba (cambia de base sin cerrar el programa). */
export function setTestMode(on: boolean): Promise<void> {
  return invoke<void>("test_mode_set", { on });
}

export interface ProductRow {
  /** null para "artículo varios". */
  productId: number | null;
  name: string;
  category: string | null;
  color: string | null;
  unit: "piece" | "kg" | "service";
  qtyMilli: number;
  totalCents: number;
  saleCount: number;
  /** Ganancia aproximada con el costo de hoy; null si no tiene costo. */
  profitCents: number | null;
}

export interface CategoryRow {
  name: string | null;
  color: string | null;
  totalCents: number;
}

export interface ProductsReport {
  /** De más a menos vendido en dinero. */
  products: ProductRow[];
  categories: CategoryRow[];
  profit: { withCostCents: number; costCents: number; profitCents: number; withoutCostCents: number };
}

/** Productos más vendidos, por categoría y ganancia aproximada de un periodo. */
export function reportProducts(from: string, to: string): Promise<ProductsReport> {
  return invoke<ProductsReport>("report_products", { from, to });
}

export interface TagRow extends Tag {
  totalCents: number;
  pieceMilli: number;
  kgMilli: number;
  serviceMilli: number;
  saleCount: number;
}

export interface TagsReport {
  /** Todas las etiquetas, de más a menos vendido. */
  tags: TagRow[];
  totalCents: number;
  /** Lo vendido de productos sin ninguna etiqueta. */
  untaggedCents: number;
}

/** Cuánto se vendió de cada etiqueta en un periodo. */
export function reportTags(from: string, to: string): Promise<TagsReport> {
  return invoke<TagsReport>("report_tags", { from, to });
}

/** Qué productos de una etiqueta se vendieron en un periodo. */
export function reportTagProducts(from: string, to: string, tagId: number): Promise<ProductRow[]> {
  return invoke<ProductRow[]>("report_tag_products", { from, to, tagId });
}

/** Cortes de caja hechos en el periodo (cualquier fecha), del más nuevo al más viejo. */
export function reportClosings(from: string, to: string): Promise<Closing[]> {
  return invoke<Closing[]>("report_closings", { from, to });
}

/** "Descargar en Excel": guarda el reporte en Descargas y lo abre. Regresa la ruta. */
export function reportExport(from: string, to: string): Promise<string> {
  return invoke<string>("report_export", { from, to });
}

// ---- Mercado Pago Point (fase 3, D50) ----

export interface MpConfig {
  /** El botón "Tarjeta" aparece en Vender. */
  enabled: boolean;
  /** Hay credencial guardada en esta computadora. */
  hasToken: boolean;
  account: string | null;
  terminalId: string | null;
  testTerminal: boolean;
  testTerminalId: string;
}

export interface MpTerminal {
  id: string;
  /** PDV (conectada al programa), STANDALONE (cobra sola) o UNDEFINED. */
  operatingMode: string | null;
  storeId: string | null;
  externalPosId: string | null;
}

export interface CardCharge {
  state: "none" | "waiting" | "approved" | "ended";
  message: string;
  amountCents: number;
  /** La última pregunta a Mercado Pago no tuvo respuesta. */
  offline: boolean;
  cancelRequested: boolean;
  /** Terminal de prueba: se puede simular el pago. */
  canSimulate: boolean;
  receipt: Receipt | null;
  /** La venta en curso ya vacía (al aprobarse). */
  sale: SaleView | null;
}

export function mpConfig(): Promise<MpConfig> {
  return invoke<MpConfig>("mp_config");
}
/** Revisa la credencial con Mercado Pago y la guarda en esta computadora. */
export function mpSaveToken(token: string): Promise<MpConfig> {
  return invoke<MpConfig>("mp_save_token", { token });
}
export function mpForget(): Promise<MpConfig> {
  return invoke<MpConfig>("mp_forget");
}
export function mpTerminals(): Promise<MpTerminal[]> {
  return invoke<MpTerminal[]>("mp_terminals");
}
export function mpUseTerminal(terminalId: string): Promise<MpConfig> {
  return invoke<MpConfig>("mp_use_terminal", { terminalId });
}
export function mpTerminalStandalone(): Promise<MpConfig> {
  return invoke<MpConfig>("mp_terminal_standalone");
}
export function mpSetEnabled(on: boolean): Promise<MpConfig> {
  return invoke<MpConfig>("mp_set_enabled", { on });
}
/** "Tarjeta": manda el total a la terminal. */
export function saleCardStart(): Promise<CardCharge> {
  return invoke<CardCharge>("sale_card_start");
}
/** Cómo va el cobro (cada 2 segundos). Si se aprobó, la venta ya quedó cerrada. */
export function saleCardCheck(): Promise<CardCharge> {
  return invoke<CardCharge>("sale_card_check");
}
export function saleCardCancel(): Promise<CardCharge> {
  return invoke<CardCharge>("sale_card_cancel");
}
export function saleCardAbandon(): Promise<CardCharge> {
  return invoke<CardCharge>("sale_card_abandon");
}
export function saleCardSimulate(status: "processed" | "failed" | "canceled" | "expired"): Promise<void> {
  return invoke<void>("sale_card_simulate", { status });
}
/** "Tarjeta (manual)": se cobró directo en la terminal. */
export function salePayCardManual(): Promise<CashResult> {
  return invoke<CashResult>("sale_pay_card_manual");
}
