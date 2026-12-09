// El dinero viaja siempre en centavos (enteros). Aquí solo se formatea para mostrarlo.
const formatter = new Intl.NumberFormat("es-MX", {
  style: "currency",
  currency: "MXN",
  minimumFractionDigits: 2,
});

/** 1550 → "$15.50" */
export function formatCents(cents: number): string {
  return formatter.format(cents / 100);
}

/**
 * Lo tecleado en el teclado numérico ("85", "85.5") → centavos (8550).
 * Se hace con texto, sin flotantes, para no perder centavos.
 */
export function parseCents(text: string): number {
  if (!text) return 0;
  const [pesos, cents = ""] = text.split(".");
  return parseInt(pesos || "0", 10) * 100 + parseInt((cents + "00").slice(0, 2), 10);
}

/** Centavos → texto para el teclado numérico (8550 → "85.50", 2000 → "20"). */
export function centsToInput(cents: number): string {
  const pesos = Math.floor(cents / 100);
  const rest = cents % 100;
  return rest ? `${pesos}.${String(rest).padStart(2, "0")}` : String(pesos);
}

/**
 * Precio escrito en un campo ("23", "23.5", "$1,250.00") → centavos, o null
 * si no es un importe válido. Sin flotantes.
 */
export function parseMoneyField(text: string): number | null {
  const clean = text.replace(/[$,\s]/g, "");
  if (!/^\d{1,5}(\.\d{0,2})?$/.test(clean)) return null;
  return parseCents(clean.endsWith(".") ? clean.slice(0, -1) : clean);
}
