// Funciones tipadas para llamar a los comandos de Rust (src-tauri/src/commands.rs).
import { invoke } from "@tauri-apps/api/core";

export interface AppStatus {
  version: string;
  dbPath: string;
  schemaVersion: number;
  productCount: number;
  /** Productos del catálogo de prueba que siguen cargados. */
  demoProductCount: number;
  features: Record<string, boolean>;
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

export function getAppStatus(): Promise<AppStatus> {
  return invoke<AppStatus>("app_status");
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

export function saleRemoveLine(lineId: number): Promise<SaleView> {
  return invoke<SaleView>("sale_remove_line", { lineId });
}

export function saleUndoRemove(): Promise<SaleView> {
  return invoke<SaleView>("sale_undo_remove");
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
