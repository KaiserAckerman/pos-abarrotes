// Cómo se muestran impresoras y escáneres en la lista para elegir (D46).
import type { DeviceOption } from "./components/DevicePicker.svelte";
import type { PrinterInfo, PrinterState, ScannerInfo } from "./api";

const printerStates: Record<PrinterState, Pick<DeviceOption, "tone" | "status">> = {
  ready: { tone: "ok", status: "Lista" },
  printing: { tone: "ok", status: "Imprimiendo" },
  paused: { tone: "warn", status: "En pausa" },
  paperOut: { tone: "warn", status: "Sin papel" },
  needsAttention: { tone: "warn", status: "Revisar impresora" },
  paperJam: { tone: "bad", status: "Papel atorado" },
  offline: { tone: "bad", status: "No responde" },
};

export function printerOption(p: PrinterInfo): DeviceOption {
  return {
    id: p.name,
    name: p.name,
    ...printerStates[p.state],
    note: p.isDefault ? "Predeterminada de Windows" : undefined,
  };
}

export function scannerOption(s: ScannerInfo): DeviceOption {
  return s.ready
    ? { id: s.id, name: s.name, tone: "ok", status: "Listo" }
    : { id: s.id, name: s.name, tone: "bad", status: "Desactivado" };
}

/** Qué decir debajo del botón cuando la impresora elegida tiene algo. */
export function printerWarning(p: PrinterInfo | undefined): string | null {
  switch (p?.state) {
    case "offline":
      return "La impresora no responde. Revisa que esté prendida y conectada, o elige otra.";
    case "paperOut":
      return "La impresora dice que no tiene papel.";
    case "paperJam":
      return "La impresora dice que hay papel atorado.";
    case "needsAttention":
      return "La impresora necesita que alguien la revise (tinta, tapa o papel).";
    case "paused":
      return "La impresora está en pausa en Windows.";
    default:
      return null;
  }
}
