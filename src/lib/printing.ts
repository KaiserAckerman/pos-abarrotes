// Vista previa e impresión de los archivos de la carpeta de impresiones
// (D37). Todo se hace aquí, en el navegador interno del programa:
// - Fotos: el navegador las dibuja tal cual.
// - PDF: pdf.js (incluido en el programa, sin internet) dibuja cada hoja.
// - Imprimir: se arma una hoja por imagen o página, ajustada a la hoja, y
//   se abre el diálogo de impresión de Windows (impresora, copias, color).
import { printFileBytes, type PrintFile } from "./api";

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

async function fileBlob(f: PrintFile): Promise<Blob> {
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
  if (!canPrint(f)) return { url: null, pages: 0 };
  const blob = await fileBlob(f);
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

/**
 * Prepara las hojas a imprimir: una por foto y una por página de PDF, cada
 * una girada si es más ancha que alta (para que llene la hoja vertical).
 * `onProgress` dice cuántos archivos van.
 */
export async function preparePages(files: PrintFile[], onProgress: (p: PrintProgress) => void): Promise<string[]> {
  const urls: string[] = [];
  try {
    for (let i = 0; i < files.length; i++) {
      onProgress({ done: i, total: files.length });
      const f = files[i];
      const blob = await fileBlob(f);
      if (f.kind === "image") {
        const bitmap = await createImageBitmap(blob);
        if (bitmap.width > bitmap.height) {
          urls.push(URL.createObjectURL(await rotated(bitmap)));
        } else {
          urls.push(URL.createObjectURL(blob));
        }
        bitmap.close();
        continue;
      }
      const { pdf, close } = await openPdf(await blob.arrayBuffer());
      try {
        for (let n = 1; n <= pdf.numPages; n++) {
          const page = await pdf.getPage(n);
          const canvas = await renderPage(page, PRINT_DPI / 72);
          const out = canvas.width > canvas.height ? await rotated(canvas) : await canvasBlob(canvas);
          urls.push(URL.createObjectURL(out));
          canvas.width = canvas.height = 0;
          page.cleanup();
        }
      } finally {
        close();
      }
    }
    onProgress({ done: files.length, total: files.length });
    return urls;
  } catch (e) {
    release(urls);
    throw e;
  }
}

/** La imagen girada un cuarto de vuelta (a la derecha). */
async function rotated(source: ImageBitmap | HTMLCanvasElement): Promise<Blob> {
  const canvas = new OffscreenCanvas(source.height, source.width);
  const ctx = canvas.getContext("2d")!;
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.translate(canvas.width, 0);
  ctx.rotate(Math.PI / 2);
  ctx.drawImage(source, 0, 0);
  return canvas.convertToBlob({ type: "image/png" });
}

/** Espera a que todas las imágenes de la hoja de impresión estén listas. */
export async function imagesReady(root: HTMLElement) {
  const images = Array.from(root.querySelectorAll("img"));
  await Promise.all(images.map((img) => img.decode().catch(() => {})));
}
