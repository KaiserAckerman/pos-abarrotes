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
