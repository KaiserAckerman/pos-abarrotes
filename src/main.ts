import { mount } from "svelte";
// Noto Sans va empaquetada dentro de la app (respaldo de Segoe UI). Nunca desde internet (D16).
import "@fontsource/noto-sans/latin-400.css";
import "@fontsource/noto-sans/latin-600.css";
import "./app.css";
import App from "./App.svelte";

const app = mount(App, { target: document.getElementById("app")! });

export default app;
