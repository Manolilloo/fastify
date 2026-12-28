import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig, type Plugin } from "vite";

/** Solo en la versión de móvil: con el dedo no se pasa por encima de nada, y el navegador deja el botón marcado tras tocarlo. Se cambia por una clase que nadie lleva: pesa lo mismo y no se cumple nunca. */
const touch: Plugin = {
  name: "movil",
  enforce: "pre",
  transform: (code, id) => (id.endsWith(".css") ? { code: code.replaceAll(":hover", ".con-raton"), map: null } : undefined),
  transformIndexHtml: (html) => html.replace('<html lang="es">', '<html lang="es" data-movil>').replace("<title>", '<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />\n    <title>'),
};

/** Y la de escritorio no carga con los estilos del móvil. */
const desk: Plugin = { name: "escritorio", enforce: "pre", transform: (_, id) => (id.endsWith("10-movil.css") ? { code: "", map: null } : undefined) };

/** `vite build --mode movil` hace la de Android en su propia carpeta: la de escritorio no cambia. */
export default defineConfig(({ mode }) => ({
  plugins: [mode === "movil" ? touch : desk, svelte()],
  build: { target: "chrome120", modulePreload: false, outDir: mode === "movil" ? "dist-movil" : "dist" },
}));
