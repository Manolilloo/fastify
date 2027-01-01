// La pantalla de música: un número de 0 a 1 mueve la portada, el fondo y las pantallas. Se abre pulsando o arrastrando la barra.
import { lyric, words } from "./lyrics.svelte";
import { enter, ghost, onlost, pace, Spring } from "./motion";
import { ui } from "./nav.svelte";
import { prefs } from "./prefs.svelte";
import { side } from "./side.svelte";
import { untrack } from "svelte";
import { phone } from "./device";
import { hush } from "../movil/fondo";
import { Trip } from "../movil/viaje";

type Box = { x: number; y: number; w: number; h: number; r: number };
const root = document.documentElement;
let el: HTMLElement | undefined, small: Element, big: Element, card: HTMLElement, joined = true;
const from: Box = { x: 0, y: 0, w: 0, h: 0, r: 0 };
let shown = false;
/** Dónde está la portada ahora mismo, también mientras viaja. Solo en el ordenador. */
export const at: Box = { x: 0, y: 0, w: 0, h: 0, r: 0 };
const draw = () => {
  if (!el) return;
  const p = open.v, x = from.x + (gx.v - from.x) * p, y = from.y + (gy.v - from.y) * p, w = from.w + (gw.v - from.w) * p, h = from.h + (gh.v - from.h) * p, r = from.r + (gr.v - from.r) * p, k = w / 640;
  Object.assign(at, { x, y, w, h, r });
  el.style.transform = `translate3d(${x}px,${y}px,0) scale(${k})`;
  el.style.height = `${(h / k).toFixed(1)}px`;
  el.style.borderRadius = `${r / k}px`;
  // La tarjeta (borde, texto y mandos) va pegada a la portada todo el camino. Ya en su sitio manda el estilo, y el texto sale nítido. Va con «translate», que se aplica antes que «scale»: así el encogido de la pausa no acorta el viaje.
  const kk = w / (gw.goal || 1), hh = h / kk, dx = x + w / 2 - gx.goal - gw.goal / 2, dy = y + h / 2 - gy.goal - hh / 2, there = Math.abs(kk - 1) < 0.001 && Math.abs(hh - gh.goal) + Math.abs(dx) + Math.abs(dy) + Math.abs(r - gr.goal) < 0.4;
  Object.assign(card.style, !joined || there ? { translate: "", transform: "", height: "", borderRadius: "" } : { translate: `${dx}px ${dy}px`, transform: `scale(${kk})`, height: `${hh.toFixed(1)}px`, borderRadius: `${r / kk}px` });
};
const [gx, gy, gw, gh, gr] = [0.05, 0.05, 0.05, 0.05, 0.05].map((eps) => new Spring(0, draw, { resp: 0.5, eps }));
/** `mode`: qué se ve de la letra. Es lo que eligió el usuario, salvo que la canción no tenga letra o no tenga tiempos. */
export const stage = $state({ /** En el móvil, mientras se abre, se cierra o se arrastra. */ moving: false, seen: false, mode: "nada" as "nada" | "una" | "toda" });
/** Reparte `--p` solo a quien lo usa. Puesto en la raíz, cada fotograma recalcularía el estilo de la app entera. */
export const spread = () => { if (phone) return trip.place(); const p = open.v.toFixed(4); for (const e of document.querySelectorAll<HTMLElement>("#velo,#cabeza,#vista,#panel,#musica,#musica .letra,#musica .dicho,#viajera .foto,#ficha,#lado,#barra,#pestanas")) e.style.setProperty("--p", p); };
const trip = new Trip(() => (el ? { cover: el, card } : undefined), (v, still) => {
  hush(!still);
  if (stage.moving === still) stage.moving = !still;
  root.toggleAttribute("data-tapada", still && v > 0.98);
  const see = !still || v > 0.004;
  if (see !== shown) stage.seen = shown = see;
});
export const open: { readonly v: number; to: Spring["to"] } = phone ? trip : new Spring(0, (v) => {
  draw();
  spread();
  // Tapadas del todo, las pantallas de detrás no se pintan ni guardan sus portadas.
  root.toggleAttribute("data-tapada", v > 0.98);
  if (v > 0.004 !== shown) { shown = v > 0.004; stage.seen = shown; }
}, { resp: 0.5 });
const read = (e: Element): Box => { const q = e.getBoundingClientRect(); return { x: q.left, y: q.top, w: q.width, h: q.height, r: round(getComputedStyle(e).borderTopLeftRadius, q.width) }; };
const round = (r: string, w: number) => ((parseFloat(r) || 0) * (r.endsWith("%") ? w / 100 : 1));
/** Vuelve a medir los dos huecos. `now`: sin moverse, al cambiar el tamaño de la ventana. */
export function measure(now = false) {
  if (!el) return;
  Object.assign(from, read(small));
  const g = read(big);
  if (phone) return trip.boxes({ ...from }, g, now);
  // En una ventana estrecha la tarjeta es solo el texto, al lado de la portada: ahí va por su cuenta.
  joined = Math.abs(card.offsetWidth - g.w) < 3;
  gx.to(g.x, { now }); gy.to(g.y, { now }); gw.to(g.w, { now }); gh.to(g.h, { now }); gr.to(g.r, { now });
  draw();
}
export function setStage(traveller: HTMLElement, slot: Element, place: Element, face: HTMLElement) {
  [el, small, big, card] = [traveller, slot, place, face];
  el.style.width = "640px";
  if (phone) el.style.height = "640px";
  const o = new ResizeObserver(() => measure(true));
  o.observe(document.body);
  // Al volver de la ventana pequeña el hueco reaparece sin que la ventana cambie de tamaño.
  o.observe(slot);
  measure(true);
  return () => { el = undefined; o.disconnect(); };
}
let speed: number | undefined;
export function followMusic() {
  $effect(() => {
    const has = lyric.verses.length > 0, want = !has ? "nada" : prefs.lyrics === "una" && !lyric.timed ? "toda" : prefs.lyrics;
    // Mientras se busca la letra de la siguiente no se cambia nada: casi siempre llega enseguida.
    const t = setTimeout(() => (stage.mode = want), words.busy ? 1500 : 0);
    return () => clearTimeout(t);
  });
  // Al cambiar de vista, o al abrir el panel, el sitio de todo cambia de una vez: lo que se va se funde donde estaba y lo que llega entra.
  const parts = () => ["#musica .letra:not(.copia)", "#musica .dicho:not(.copia)", "#musica .titular:not(.copia)"].map((s) => document.querySelector<HTMLElement>(s));
  $effect.pre(() => {
    const mode = stage.mode, art = mode === "nada" ? prefs.art : "carta";
    untrack(() => { if (stage.seen && root.dataset.letra && (root.dataset.letra !== mode || root.dataset.arte !== art)) parts().forEach((e) => ghost(e)); });
    root.dataset.letra = mode;
    root.dataset.arte = art;
  });
  let beside = side.cine;
  $effect.pre(() => {
    const on = side.cine;
    if (on === beside) return;
    beside = on;
    untrack(() => { if (!stage.seen || !ui.music) return; for (const e of parts()) if (e?.offsetWidth) { ghost(e, 160); enter(e, { opacity: 0 }, 420, 60); } });
  });
  $effect(() => { open.to(ui.music ? 1 : 0, { vel: speed }); speed = undefined; });
  // Palabra a palabra hacen falta 60 por segundo; verso a verso, 20; para la barra sola, 5.
  $effect(() => {
    const read = lyric.timed && (ui.mini || (ui.music && stage.mode !== "nada"));
    pace(!read ? 200 : ui.mini || prefs.saver || !lyric.fill ? 50 : phone ? 32 : 10);
  });
}
/** La barra es el asa: un toque la abre; al arrastrar va pegada al ratón y al soltar conserva la velocidad. */
export function dragBar(bar: HTMLElement, o: {
  /** Es la zona que lo cierra: un toque no hace nada. */
  close?: boolean;
  /** Llevada de lado: cuánto, si ya se ha soltado y a qué velocidad. */
  slide?: (dx: number, end: boolean, vel: number) => void;
} = {}) {
  const press = (e: PointerEvent) => {
    if (e.button || (e.target as Element).closest("button:not(#abre),input,[data-noarrastra]")) return;
    const tap = !o.close && !(e.target as Element).closest("#abre");
    const x0 = e.clientX, y0 = e.clientY, h = innerHeight * 0.72, v0 = open.v;
    let moved = false, across = false, past = [[e.timeStamp, y0]], wide = [[e.timeStamp, x0]];
    const go = (e: PointerEvent) => {
      const d = y0 - e.clientY, dx = e.clientX - x0;
      if (!moved && Math.abs(d) < 7 && (!o.slide || Math.abs(dx) < 7)) return;
      if (!moved) across = !!o.slide && Math.abs(dx) > Math.abs(d);
      // Se agarra al empezar a arrastrar y no antes: así un toque en el nombre sigue siendo un clic suyo.
      if (!moved) bar.setPointerCapture(e.pointerId);
      moved = true;
      if (across) { wide = [...wide.slice(-4), [e.timeStamp, e.clientX]]; return o.slide!(dx, false, 0); }
      root.dataset.arrastra = "1";
      past = [...past.slice(-4), [e.timeStamp, e.clientY]];
      const v = v0 + d / h;
      open.to(v < 0 ? v * 0.25 : v > 1 ? 1 + (v - 1) * 0.25 : v, { now: true });
    };
    let over = false;
    const end = (e: PointerEvent) => {
      if (over) return;
      over = true;
      off();
      bar.removeEventListener("pointermove", go);
      delete root.dataset.arrastra;
      if (!moved) { if (tap && e.type === "pointerup") ui.music = !ui.music; return; }
      const pace = (l: number[][]) => ((l[l.length - 1][1] - l[0][1]) / Math.max(1, l[l.length - 1][0] - l[0][0])) * 1000;
      // Soltar encima del nombre no cuenta como pulsarlo.
      const no = (c: Event) => c.stopPropagation();
      addEventListener("click", no, { capture: true, once: true });
      setTimeout(() => removeEventListener("click", no, true));
      if (across) return o.slide!(e.type === "pointerup" ? e.clientX - x0 : 0, true, e.type === "pointerup" ? pace(wide) : 0);
      const vel = -pace(past) / h, up = open.v + vel * 0.18 > 0.5;
      if (up === ui.music) open.to(up ? 1 : 0, { vel });
      else { speed = vel; ui.music = up; }
    };
    bar.addEventListener("pointermove", go);
    bar.addEventListener("pointerup", end, { once: true });
    bar.addEventListener("pointercancel", end, { once: true });
    // Si se pierde el ratón sin soltarlo, no se queda a medias.
    const off = onlost(bar, end);
  };
  bar.addEventListener("pointerdown", press);
  return () => bar.removeEventListener("pointerdown", press);
}
