// Funciones tipadas para llamar a los comandos de Rust (src-tauri/src/commands.rs).
import { invoke } from "@tauri-apps/api/core";

export interface AppStatus {
  version: string;
  dbPath: string;
  schemaVersion: number;
  productCount: number;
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

export function findProductByBarcode(barcode: string): Promise<Product | null> {
  return invoke<Product | null>("find_product_by_barcode", { barcode });
}
