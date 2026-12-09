// Las cantidades viajan en milésimas (enteros). Aquí solo se formatean.
/** Cantidad en milésimas para mostrarla: piezas sin decimales, kilos con 3. */
export function formatQty(qtyMilli: number, unit: string): string {
  if (unit === "kg") {
    return `${(qtyMilli / 1000).toLocaleString("es-MX", { minimumFractionDigits: 3 })} kg`;
  }
  return (qtyMilli / 1000).toLocaleString("es-MX", { maximumFractionDigits: 3 });
}

/**
 * Cantidad escrita en un campo ("12", "1.5") → milésimas, o null si no es
 * válida. Las piezas no llevan decimales; los kilos, hasta 3.
 */
export function parseQtyField(text: string, unit: string): number | null {
  const clean = text.replace(/[,\s]/g, "");
  const pattern = unit === "kg" ? /^\d{1,5}(\.\d{0,3})?$/ : /^\d{1,5}$/;
  if (!pattern.test(clean)) return null;
  const [whole, frac = ""] = clean.split(".");
  return parseInt(whole, 10) * 1000 + parseInt((frac + "000").slice(0, 3), 10);
}

/** Milésimas → texto para un campo (12000 → "12", 1500 → "1.5"). */
export function qtyToField(qtyMilli: number): string {
  const whole = Math.floor(qtyMilli / 1000);
  const frac = String(qtyMilli % 1000).padStart(3, "0").replace(/0+$/, "");
  return frac ? `${whole}.${frac}` : String(whole);
}
