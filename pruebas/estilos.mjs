// La del móvil retoca a propósito las demás, y no entra. Las otras valen para toda la app: dos piezas con el mismo nombre se estropean entre sí. Uso: node pruebas/estilos.mjs
import { readFileSync, readdirSync } from "node:fs";
const dir = new URL("../ui/src/styles/", import.meta.url), key = {}, bare = {};
let bad = 0;
for (const f of readdirSync(dir).filter((x) => x.endsWith(".css") && x !== "10-movil.css").sort()) {
  const css = readFileSync(new URL(f, dir), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  for (const [, k] of css.matchAll(/@keyframes\s+([\w-]+)/g)) (key[k] ??= new Set()).add(f), (key[k].n = (key[k].n ?? 0) + 1);
  // Una clase suelta (`.algo{`) se define en una sola hoja; lo demás va dentro de su pieza.
  for (const [, sel] of css.matchAll(/([^{};]+)\{/g)) for (const s of sel.split(",")) { const m = /^\.([\w-]+)$/.exec(s.trim()); if (m) (bare[m[1]] ??= new Set()).add(f); }
}
for (const [k, s] of Object.entries(key)) if (s.n > 1) { bad++; console.log(`animación repetida: ${k} (${[...s].join(", ")})`); }
for (const [k, s] of Object.entries(bare)) if (s.size > 1) { bad++; console.log(`clase repetida: .${k} (${[...s].join(", ")})`); }
console.log(bad ? `${bad} choques` : "sin choques");
process.exitCode = bad ? 1 : 0;
