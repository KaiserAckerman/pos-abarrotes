// Vista previa e impresión de los archivos de la carpeta de impresiones
// (D37). Todo se hace aquí, en el navegador interno del programa:
// - Fotos: el navegador las dibuja tal cual.
// - PDF: pdf.js (incluido en el programa, sin internet) dibuja cada hoja.
// - Imprimir: se arma una hoja por imagen o página, ajustada a la hoja, y
//   se abre el diálogo de impresión de Windows (impresora, copias, color).
import { printFileBytes, printFilePdf, type PrintFile } from "./api";

type PdfJs = typeof import("pdfjs-dist");
type PdfDocument = import("pdfjs-dist").PDFDocumentProxy;

let pdfjsPromise: Promise<PdfJs> | null = null;

/** Carga pdf.js solo la primera vez que hace falta. */
function pdfjs(): Promise<PdfJs> {
  pdfjsPromise ??= Promise.all([
    import("pdfjs-dist"),
    import("pdfjs-dist/build/pdf.worker.min.mjs?url"),
  ]).then(([lib, worker]) => {
    lib.GlobalWorkerOptions.workerSrc = worker.default;
    return lib;
  });
  return pdfjsPromise;
}

interface OpenPdf {
  pdf: PdfDocument;
  /** Libera el PDF (y su trabajador) al terminar. */
  close: () => void;
}

async function openPdf(bytes: ArrayBuffer): Promise<OpenPdf> {
  const lib = await pdfjs();
  const task = lib.getDocument({
    data: new Uint8Array(bytes),
    // Archivos de apoyo servidos por el programa (vite.config.ts).
    standardFontDataUrl: "/pdfjs/standard_fonts/",
    cMapUrl: "/pdfjs/cmaps/",
    wasmUrl: "/pdfjs/wasm/",
    iccUrl: "/pdfjs/iccs/",
  });
  const pdf = await task.promise;
  return { pdf, close: () => void task.destroy() };
}

/** ¿Este tipo de archivo se puede ver e imprimir desde el programa? */
export function canPrint(f: PrintFile): boolean {
  if (f.kind === "pdf") return true;
  // Word y Excel se convierten a PDF en la computadora (D47).
  if (isOffice(f)) return true;
  if (f.kind !== "image") return false;
  // El navegador interno no abre fotos HEIC (las de iPhone sin convertir).
  return !/\.(heic|heif)$/i.test(f.name);
}

function mimeOf(name: string): string {
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  const map: Record<string, string> = {
    jpg: "image/jpeg",
    jpeg: "image/jpeg",
    png: "image/png",
    webp: "image/webp",
    gif: "image/gif",
    bmp: "image/bmp",
    pdf: "application/pdf",
  };
  return map[ext] ?? "application/octet-stream";
}

/** Word o Excel: se imprimen como el PDF que sale al convertirlos. */
export function isOffice(f: PrintFile): boolean {
  return f.kind === "word" || f.kind === "excel";
}

async function fileBlob(f: PrintFile): Promise<Blob> {
  if (isOffice(f)) return new Blob([await printFilePdf(f.name)], { type: "application/pdf" });
  const bytes = await printFileBytes(f.name);
  return new Blob([bytes], { type: mimeOf(f.name) });
}

function canvasBlob(canvas: HTMLCanvasElement | OffscreenCanvas, type = "image/png", quality?: number): Promise<Blob> {
  if (canvas instanceof OffscreenCanvas) return canvas.convertToBlob({ type, quality });
  return new Promise((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("No se pudo preparar la imagen."))), type, quality),
  );
}

// --- Miniaturas ---

export interface Thumb {
  /** Imagen chiquita (blob:), o null si no se pudo hacer. */
  url: string | null;
  /** Hojas del PDF (1 para fotos). */
  pages: number;
}

const THUMB_WIDTH = 240;
const thumbs = new Map<string, Promise<Thumb>>();

/** Miniatura de una foto o de la primera hoja de un PDF (se guarda en memoria). */
export function thumbnail(f: PrintFile): Promise<Thumb> {
  const key = `${f.name}|${f.bytes}|${f.receivedAt}`;
  let t = thumbs.get(key);
  if (!t) {
    t = makeThumb(f).catch(() => ({ url: null, pages: 0 }));
    thumbs.set(key, t);
  }
  return t;
}

async function makeThumb(f: PrintFile): Promise<Thumb> {
  // Word y Excel no llevan miniatura aquí: la hace `officeThumb`, que
  // primero los convierte (en segundo plano, uno por uno).
  if (!canPrint(f) || isOffice(f)) return { url: null, pages: 0 };
  return thumbOf(f, await fileBlob(f));
}

async function thumbOf(f: PrintFile, blob: Blob): Promise<Thumb> {
  if (f.kind === "image") {
    const bitmap = await createImageBitmap(blob, { resizeWidth: THUMB_WIDTH, resizeQuality: "medium" });
    const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
    canvas.getContext("2d")!.drawImage(bitmap, 0, 0);
    bitmap.close();
    return { url: URL.createObjectURL(await canvasBlob(canvas, "image/jpeg", 0.85)), pages: 1 };
  }
  const { pdf, close } = await openPdf(await blob.arrayBuffer());
  try {
    const page = await pdf.getPage(1);
    const base = page.getViewport({ scale: 1 });
    const canvas = await renderPage(page, THUMB_WIDTH / base.width);
    return { url: URL.createObjectURL(await canvasBlob(canvas, "image/jpeg", 0.85)), pages: pdf.numPages };
  } finally {
    close();
  }
}

/**
 * Convierte un Word o Excel a PDF (la computadora lo guarda para no volver
 * a convertirlo) y hace su miniatura. Se llama en segundo plano en cuanto
 * el archivo aparece en "Por imprimir", para que al tocar "Ver" o
 * "Imprimir" ya esté listo (D47).
 */
export function officeThumb(f: PrintFile): Promise<Thumb> {
  const key = `${f.name}|${f.bytes}|${f.receivedAt}|pdf`;
  let t = thumbs.get(key);
  if (!t) {
    t = fileBlob(f)
      .then((blob) => thumbOf({ ...f, kind: "pdf" }, blob))
      .catch(() => ({ url: null, pages: 0 }));
    thumbs.set(key, t);
  }
  return t;
}

async function renderPage(page: import("pdfjs-dist").PDFPageProxy, scale: number): Promise<HTMLCanvasElement> {
  const viewport = page.getViewport({ scale });
  const canvas = document.createElement("canvas");
  canvas.width = Math.ceil(viewport.width);
  canvas.height = Math.ceil(viewport.height);
  const ctx = canvas.getContext("2d")!;
  // Fondo blanco: algunas hojas son transparentes.
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  await page.render({ canvas, canvasContext: ctx, viewport }).promise;
  return canvas;
}

// --- Ver en grande ---

/**
 * Imágenes para ver un archivo en grande: la foto, o cada hoja del PDF.
 * Quien las pide las libera con `release` al cerrar.
 */
export async function bigView(f: PrintFile, width = 1100): Promise<string[]> {
  const blob = await fileBlob(f);
  if (f.kind === "image") return [URL.createObjectURL(blob)];
  const { pdf, close } = await openPdf(await blob.arrayBuffer());
  try {
    const urls: string[] = [];
    for (let n = 1; n <= pdf.numPages; n++) {
      const page = await pdf.getPage(n);
      const canvas = await renderPage(page, width / page.getViewport({ scale: 1 }).width);
      urls.push(URL.createObjectURL(await canvasBlob(canvas, "image/jpeg", 0.9)));
      page.cleanup();
    }
    return urls;
  } finally {
    close();
  }
}

export function release(urls: string[]) {
  urls.forEach((u) => URL.revokeObjectURL(u));
}

// --- Imprimir ---

/** Resolución con la que se dibujan las hojas de PDF para imprimir. */
const PRINT_DPI = 220;

export interface PrintProgress {
  done: number;
  total: number;
}

/** Una foto o una página de PDF, lista para acomodar en las hojas. */
export interface PrintItem {
  /** Único: nombre del archivo y número de página. */
  key: string;
  /** Imagen sin girar, y su dirección blob: para mostrarla. */
  blob: Blob;
  url: string;
  width: number;
  height: number;
  /** "foto.jpg" o "tarea.pdf, hoja 2". */
  label: string;
}

/**
 * Convierte los archivos en imágenes para acomodar: una por foto y una por
 * página de PDF. `onProgress` dice cuántos archivos van.
 */
export async function prepareItems(files: PrintFile[], onProgress: (p: PrintProgress) => void): Promise<PrintItem[]> {
  const items: PrintItem[] = [];
  try {
    for (let i = 0; i < files.length; i++) {
      onProgress({ done: i, total: files.length });
      const f = files[i];
      const blob = await fileBlob(f);
      if (f.kind === "image") {
        const bitmap = await createImageBitmap(blob);
        items.push({ key: `${f.name}#1`, blob, url: URL.createObjectURL(blob), width: bitmap.width, height: bitmap.height, label: f.name });
        bitmap.close();
        continue;
      }
      const { pdf, close } = await openPdf(await blob.arrayBuffer());
      try {
        for (let n = 1; n <= pdf.numPages; n++) {
          const page = await pdf.getPage(n);
          const canvas = await renderPage(page, PRINT_DPI / 72);
          const out = await canvasBlob(canvas);
          items.push({
            key: `${f.name}#${n}`,
            blob: out,
            url: URL.createObjectURL(out),
            width: canvas.width,
            height: canvas.height,
            label: pdf.numPages > 1 ? `${f.name}, hoja ${n}` : f.name,
          });
          canvas.width = canvas.height = 0;
          page.cleanup();
        }
      } finally {
        close();
      }
    }
    onProgress({ done: files.length, total: files.length });
    return items;
  } catch (e) {
    release(items.map((it) => it.url));
    throw e;
  }
}

/** Fotos por hoja que se pueden elegir, y cómo se reparten (hoja vertical). */
export const PER_SHEET = [1, 2, 4, 6, 9] as const;
export type PerSheet = (typeof PER_SHEET)[number];

export function gridOf(perSheet: PerSheet): { cols: number; rows: number } {
  switch (perSheet) {
    case 1:
      return { cols: 1, rows: 1 };
    case 2:
      return { cols: 1, rows: 2 };
    case 4:
      return { cols: 2, rows: 2 };
    case 6:
      return { cols: 2, rows: 3 };
    case 9:
      return { cols: 3, rows: 3 };
  }
}

/** Proporción de la hoja carta (ancho / alto). */
const SHEET_RATIO = 8.5 / 11;

/** ¿El espacio de cada foto es más ancho que alto? */
export function cellIsWide(perSheet: PerSheet): boolean {
  const { cols, rows } = gridOf(perSheet);
  return SHEET_RATIO / cols > 1 / rows;
}

/**
 * Cuartos de vuelta para una foto: se gira sola si no tiene la misma forma
 * que su espacio (acostada en un espacio parado o al revés), más los que
 * se pidieron con "Girar".
 */
export function turnsFor(item: PrintItem, perSheet: PerSheet, manual: number): number {
  const auto = item.width > item.height !== cellIsWide(perSheet) && item.width !== item.height ? 1 : 0;
  return (auto + manual) % 4;
}

const turned = new Map<string, Promise<string>>();

/** La imagen girada esos cuartos de vuelta a la derecha (se guarda). */
export function turnedUrl(item: PrintItem, turns: number): Promise<string> {
  if (turns % 4 === 0) return Promise.resolve(item.url);
  const key = `${item.url}|${turns % 4}`;
  let p = turned.get(key);
  if (!p) {
    p = (async () => {
      const bitmap = await createImageBitmap(item.blob);
      const quarter = turns % 2 === 1;
      const canvas = new OffscreenCanvas(quarter ? bitmap.height : bitmap.width, quarter ? bitmap.width : bitmap.height);
      const ctx = canvas.getContext("2d")!;
      ctx.fillStyle = "#ffffff";
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.translate(canvas.width / 2, canvas.height / 2);
      ctx.rotate((Math.PI / 2) * (turns % 4));
      ctx.drawImage(bitmap, -bitmap.width / 2, -bitmap.height / 2);
      bitmap.close();
      return URL.createObjectURL(await canvas.convertToBlob({ type: "image/png" }));
    })();
    turned.set(key, p);
  }
  return p;
}

/** Libera las imágenes de un acomodo (las originales y las giradas). */
export async function releaseItems(items: PrintItem[]) {
  const urls = new Set(items.map((it) => it.url));
  for (const [key, p] of turned) {
    if (urls.has(key.split("|")[0])) {
      turned.delete(key);
      p.then((u) => URL.revokeObjectURL(u)).catch(() => {});
    }
  }
  release([...urls]);
}

/** Espera a que todas las imágenes de la hoja de impresión estén listas. */
export async function imagesReady(root: HTMLElement) {
  const images = Array.from(root.querySelectorAll("img"));
  await Promise.all(images.map((img) => img.decode().catch(() => {})));
}

/** Cómo se ve una foto en su espacio (D39). */
export type Fit = "contain" | "cover";
/** Cómo se imprime: a color o en blanco y negro (D39). */
export type Ink = "color" | "gray";

/** Tamaño más grande que se puede pedir (2.5 = más del doble de "llenar"). */
export const MAX_SIZE = 2.5;

/**
 * Estilo de una foto dentro de su espacio. El espacio es un contenedor
 * (`container-type: size`), así que la cuenta sale igual en la vista previa,
 * en la hoja en grande y en la impresión.
 *
 * - `size` 0 = completa (cabe toda), 1 = llena el espacio (se corta lo que
 *   sobra); entre 0 y 1 queda en medio, y arriba de 1 se acerca más.
 * - `panX` y `panY` van de -1 a 1: qué tanto se recorre la foto hacia un
 *   lado de lo que sobra (0 = centrada).
 */
export function placeStyle(
  item: PrintItem,
  turns: number,
  size: number,
  panX: number,
  panY: number,
  ink: Ink,
): string {
  const quarter = turns % 2 === 1;
  const ratio = quarter ? item.height / item.width : item.width / item.height;
  const r = ratio.toFixed(5);
  const s = Math.min(Math.max(size, 0), MAX_SIZE);
  const mix = (inside: string, outside: string) =>
    s <= 1 ? `(${(1 - s).toFixed(4)} * ${inside} + ${s.toFixed(4)} * ${outside})` : `(${s.toFixed(4)} * ${outside})`;
  const w = mix(`min(100cqw, 100cqh * ${r})`, `max(100cqw, 100cqh * ${r})`);
  const h = mix(`min(100cqh, 100cqw / ${r})`, `max(100cqh, 100cqw / ${r})`);
  const px = Math.min(Math.max(panX, -1), 1).toFixed(4);
  const py = Math.min(Math.max(panY, -1), 1).toFixed(4);
  return [
    `width: calc(${w})`,
    `height: calc(${h})`,
    `left: calc((100cqw - ${w}) / 2 + ${px} * max(0px, (${w} - 100cqw) / 2))`,
    `top: calc((100cqh - ${h}) / 2 + ${py} * max(0px, (${h} - 100cqh) / 2))`,
    ink === "gray" ? "filter: grayscale(1)" : "",
  ]
    .filter(Boolean)
    .join("; ");
}
