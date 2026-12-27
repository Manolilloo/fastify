// Cristal acanalado: cada estría es una lente que repite un trozo de la imagen. Se pinta una vez en un lienzo.
// No lee píxeles, así que vale con portadas de internet.
import { prefs } from "./prefs.svelte";

/** Las últimas portadas ya descodificadas, sin guardarlas todas. */
const photos = new Map<string, Promise<HTMLImageElement | null>>();
function photo(src: string) {
  let p = photos.get(src);
  if (!p) {
    p = new Promise((r) => {
      const i = new Image();
      i.onload = () => r(i);
      i.onerror = () => { photos.delete(src); r(null); };
      i.src = src;
    });
    photos.set(src, p);
    if (photos.size > 14) photos.delete(photos.keys().next().value!);
  }
  return p;
}
export type Glass = { src: string | null; ribs: number; relief: number; blur: number; scale?: number; cap?: number };
const turns = new WeakMap<HTMLCanvasElement, number>();
export async function paintGlass(cv: HTMLCanvasElement, { src, ribs, relief, blur, scale = 1, cap = 1 }: Glass) {
  const w = Math.max(2, Math.ceil(cv.clientWidth * scale)), h = Math.max(2, Math.ceil(cv.clientHeight * scale)), turn = (turns.get(cv) ?? 0) + 1;
  turns.set(cv, turn);
  ribs *= scale;
  const img = src ? await photo(src) : null;
  if (turns.get(cv) !== turn) return false;
  const t = document.createElement("canvas");
  [t.width, t.height] = [w, h];
  const y = t.getContext("2d")!;
  if (img) {
    const e = Math.max(w / img.width, h / img.height) * 1.05, iw = img.width * e, ih = img.height * e;
    if (blur) y.filter = `blur(${blur * scale}px)`;
    y.drawImage(img, (w - iw) / 2, (h - ih) / 2, iw, ih);
    y.filter = "none";
  } else {
    const g = y.createLinearGradient(0, 0, w, h);
    for (const [p, l] of [[0, 0.5], [0.35, 0.26], [0.62, 0.42], [1, 0.2]]) g.addColorStop(p, `oklch(${l} .03 ${255 + p * 30})`);
    y.fillStyle = g;
    y.fillRect(0, 0, w, h);
  }
  // Lo muy claro se limita aquí: el texto blanco se lee igual sobre una portada blanca que sobre una negra.
  if (cap) {
    const grey = (v: number, a = 1) => `rgb(${v} ${v} ${v}/${a})`;
    y.globalCompositeOperation = "multiply";
    y.fillStyle = grey(Math.round(255 - 70 * cap));
    y.fillRect(0, 0, w, h);
    y.globalCompositeOperation = "darken";
    y.fillStyle = grey(Math.round(255 - 105 * cap), 0.85);
    y.fillRect(0, 0, w, h);
  }
  [cv.width, cv.height] = [w, h];
  const x = cv.getContext("2d")!, n = 6, lens = ribs * (0.25 + 2.6 * relief), a1 = 0.35 + 0.65 * relief, s = ribs / n;
  for (let a = 0; a < w; a += ribs) {
    for (let k = 0; k < n; k++) {
      const u = ((k + 0.5) / n) * 2 - 1, sx = Math.max(0, Math.min(w - s - 1, a + (k + 0.5) * s - Math.sin(u * 1.35) * lens * 0.5 - s / 2));
      x.drawImage(t, sx, 0, s, h, a + k * s, 0, s + 0.6, h);
    }
    const g = x.createLinearGradient(a, 0, a + ribs, 0);
    g.addColorStop(0, `rgb(0 0 0/${0.3 * a1})`);
    g.addColorStop(0.1, `rgb(255 255 255/${0.22 * a1})`);
    g.addColorStop(0.32, "rgb(255 255 255/.03)");
    g.addColorStop(0.75, `rgb(0 0 0/${0.08 * a1})`);
    g.addColorStop(1, `rgb(0 0 0/${0.32 * a1})`);
    x.fillStyle = g;
    x.fillRect(a, 0, ribs + 0.5, h);
  }
  return true;
}
/** Para una hoja o una cabecera: se repinta si cambia la portada, el tamaño o el relieve elegido. */
export const glass = (src: () => string | null) => (cv: HTMLCanvasElement) => {
  let t = 0, w = 0, h = 0;
  const paint = () => {
    const s = src(), r = prefs.relief;
    [w, h] = [cv.clientWidth, cv.clientHeight];
    if (w) paintGlass(cv, { src: s, ribs: Math.max(17, Math.min(40, w / 14)), relief: r * (s ? 0.6 : 1.4), blur: s ? r * 2.5 : 0, cap: s ? 0.35 : 0 });
  };
  $effect(() => { src(); prefs.relief; clearTimeout(t); t = window.setTimeout(paint, 30); });
  const o = new ResizeObserver(() => { if (cv.clientWidth !== w || cv.clientHeight !== h) { clearTimeout(t); t = window.setTimeout(paint, 140); } });
  o.observe(cv);
  return () => { clearTimeout(t); o.disconnect(); };
};
