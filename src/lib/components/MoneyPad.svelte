<script lang="ts">
  // Teclado numérico grande para capturar dinero (fondo, entradas y salidas,
  // efectivo contado en el corte). Misma lógica que el de cobro en efectivo:
  // se trabaja con el texto tecleado ("850.5") y se convierte a centavos sin
  // flotantes con `parseCents`.
  import Icon from "./Icon.svelte";
  import { formatCents, parseCents } from "../utils/money";

  /** Hasta $99,999.99: más dígitos se ignoran. */
  const MAX_PESO_DIGITS = 5;

  let { typed = $bindable(""), onInput }: { typed?: string; onInput?: () => void } = $props();

  function press(key: string) {
    onInput?.();
    if (key === "back") {
      typed = typed.slice(0, -1);
      return;
    }
    const [pesos, cents] = typed.split(".");
    if (key === ".") {
      if (cents === undefined) typed = (typed || "0") + ".";
      return;
    }
    if (cents !== undefined) {
      if (cents.length < 2) typed += key;
      return;
    }
    if (pesos === "0") typed = key;
    else if (pesos.length < MAX_PESO_DIGITS) typed += key;
  }
</script>

<div class="display num" aria-live="polite">{formatCents(parseCents(typed))}</div>
<div class="pad">
  {#each ["1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "0"] as key (key)}
    <button onclick={() => press(key)}>{key}</button>
  {/each}
  <button class="erase" onclick={() => press("back")}><Icon name="backspace" />Borrar</button>
</div>

<style>
  .num {
    font-variant-numeric: tabular-nums;
  }
  .display {
    margin: var(--space-2) 0;
    padding: var(--space-1) var(--space-4);
    border: 1px solid var(--color-border);
    border-bottom: 2px solid var(--color-accent);
    border-radius: var(--radius-control);
    font-size: var(--text-display);
    font-weight: var(--weight-semibold);
    text-align: right;
    white-space: nowrap;
  }
  .pad {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-3);
  }
  .pad button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
    min-height: var(--control-min-height);
    border: 1px solid #e5e5e5;
    border-radius: var(--radius-control);
    background: var(--color-muted);
    color: var(--color-foreground);
    font-size: var(--text-key);
  }
  .pad button:hover {
    background: #f0f0f0;
  }
  .pad .erase {
    font-size: var(--text-base);
  }
</style>
