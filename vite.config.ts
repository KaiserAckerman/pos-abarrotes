import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * Archivos de apoyo de pdf.js (fuentes estándar, mapas de caracteres y
 * decodificadores) para la vista previa e impresión de PDF (D37). Se sirven
 * desde el propio programa en `/pdfjs/...`, nunca desde internet (D16).
 */
function pdfjsAssets(): Plugin {
  const root = fileURLToPath(new URL("./node_modules/pdfjs-dist", import.meta.url));
  const folders = ["standard_fonts", "cmaps", "wasm", "iccs"];
  return {
    name: "pdfjs-assets",
    configureServer(server) {
      server.middlewares.use("/pdfjs", (req, res, next) => {
        const path = decodeURIComponent((req.url ?? "").split("?")[0]).replace(/^\/+/, "");
        const [folder, ...rest] = path.split("/");
        if (!folders.includes(folder) || rest.some((p) => p === ".." || p === "")) return next();
        try {
          res.end(readFileSync(join(root, folder, ...rest)));
        } catch {
          next();
        }
      });
    },
    generateBundle() {
      for (const folder of folders) {
        for (const file of readdirSync(join(root, folder))) {
          const full = join(root, folder, file);
          if (!statSync(full).isFile()) continue;
          this.emitFile({ type: "asset", fileName: `pdfjs/${folder}/${file}`, source: readFileSync(full) });
        }
      }
    },
  };
}

// Configuración recomendada por Tauri: puerto fijo y sin limpiar la terminal,
// para que se vean los mensajes de Rust y de Vite al mismo tiempo.
export default defineConfig({
  plugins: [svelte(), pdfjsAssets()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    // WebView2 en Windows 10 es Chromium reciente (se actualiza solo).
    // pdf.js necesita funciones de Chromium nuevo.
    target: "chrome120",
  },
});
