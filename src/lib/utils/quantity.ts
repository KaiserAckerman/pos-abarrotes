// Las cantidades viajan en milésimas (enteros). Aquí solo se formatean.
/** Cantidad en milésimas para mostrarla: piezas sin decimales, kilos con 3. */
export function formatQty(qtyMilli: number, unit: string): string {
  if (unit === "kg") {
    return `${(qtyMilli / 1000).toLocaleString("es-MX", { minimumFractionDigits: 3 })} kg`;
  }
  return (qtyMilli / 1000).toLocaleString("es-MX", { maximumFractionDigits: 3 });
}
