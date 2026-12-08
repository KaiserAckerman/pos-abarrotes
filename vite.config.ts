import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Configuración recomendada por Tauri: puerto fijo y sin limpiar la terminal,
// para que se vean los mensajes de Rust y de Vite al mismo tiempo.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    // WebView2 en Windows 10 es Chromium reciente.
    target: "chrome105",
  },
});
