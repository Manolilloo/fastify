// El latido: la pantalla empuja con los bajos de la canción. La lógica dice cuánto en cada momento y aquí se deja escrito por
// adelantado, medio minuto cada vez; moverse lo hace la gráfica sola, sin que la app trabaje en cada golpe.
import { untrack } from "svelte";
import { app, call, position } from "./api.svelte";
import { phone } from "./device";
import { words } from "./lyrics.svelte";
import { calm } from "./motion";
import { ui } from "./nav.svelte";
import { prefs } from "./prefs.svelte";

/** Lo que manda la lógica: cada letra es un número de 0 a 63 (docs/API.md). */
type Raw = { bass: string; bands: string; lift: string };
type Pulse = { id: number; bass: Float32Array; /** Seis seguidos, veinte veces por segundo. */ bands: Float32Array; high: [number, number][] };
const line = (s: string) => Float32Array.from({ length: s.length }, (_, i) => (s.charCodeAt(i) - 48) / 63);

/** Los ratos en que se viene arriba: entra alto, sale bajo, y un bache corto no lo corta. */
function highs(lift: Float32Array) {
  const out: [number, number][] = [];
  let from = -1;
  for (let s = 0; s <= lift.length; s++) {
    const v = lift[s] ?? 0;
    if (from < 0 && v > 0.64) from = s;
    else if (from >= 0 && v < 0.44) {
      const last = out[out.length - 1];
      if (last && from * 1000 - last[1] < 5000) last[1] = s * 1000;
      else out.push([from * 1000, s * 1000]);
      from = -1;
    }
  }
  return out.filter(([a, b]) => b - a >= 6000);
}
export const unpack = (id: number, r: Raw): Pulse => ({ id, bass: line(r.bass), bands: line(r.bands), high: highs(line(r.lift)) });

let data = $state.raw<Pulse | null>(null);
/** Los de la canción que suena, o nada si aún no se saben. */
export const pulse = () => (data && data.id === app.player?.song?.id ? data : null);

const FORCE = { no: 0, suave: 0.55, normal: 1, fuerte: 1.7 };
export const force = () => FORCE[prefs.beat] * (prefs.motion === "expresivo" ? 1.25 : 1);
/** Solo late donde hay luz que mover: en Cristal y en Noche. */
export const beating = () => prefs.beat !== "no" && prefs.mood !== "cartel";
/** Las ondas de detrás de la portada: en el ordenador, y donde late. En un móvil serían demasiado. */
export const waving = () => prefs.waves && !phone && !prefs.saver && !calm() && prefs.mood !== "cartel";
/** Cuánto se estiran: lo mismo que el latido, sin llegar a quitarlas. */
export const wide = () => (prefs.beat === "no" ? 1 : Math.max(0.75, Math.min(1.3, force())));
/** Si algo puede moverse con la música ahora mismo. */
export const moving = () => !prefs.saver && !calm() && !!app.player?.clock.rate && !ui.mini && !hidden;
let hidden = $state(document.hidden);
document.addEventListener("visibilitychange", () => (hidden = document.hidden));
/** Por dónde va lo que se oye, contando lo que tarda el altavoz. */
export const heard = () => position() - words.delay;

/** Cada cuánto viene un valor. En el móvil todo lo que late da el paso a la vez, justo con ellos: la pantalla se rehace tres veces menos. */
export const STEP = 25;
/** Cuánto se escribe de una vez. En el móvil menos: son más pasos, y prepararlos no debe notarse. */
const SPAN = phone ? 14_000 : 34_000;
type Draw = (p: Pulse, from: number, to: number) => Keyframe[];
type Part = { el: Element; draw: Draw; on: () => boolean; run: Animation | null; prop: string };

/** Lo que hace `el` según empujen los bajos, de 0 a 1. */
export const beat = (prop: string, look: (k: number) => string): Draw => (p, from, to) => {
  const v = p.bass, a = Math.ceil(from / STEP), b = Math.min(v.length - 1, Math.floor(to / STEP)), easing = phone ? "step-end" : "linear";
  if (b <= a) return [];
  const put = (t: number, k: number): Keyframe => ({ offset: Math.max(0, Math.min(1, (t - from) / (to - from))), [prop]: look(k), easing });
  const out = [put(from, v[Math.max(0, a - 1)])];
  let last = a - 1;
  for (let i = a; i <= b; i++) {
    // Lo que ya va en línea recta no hace falta escribirlo.
    const flat = phone ? v[i] === v[last] : Math.abs(v[i] * 2 - (v[i - 1] ?? 0) - (v[i + 1] ?? 0)) < 0.02;
    if (flat && i - last < 4 && i < b) continue;
    out.push(put(i * STEP, v[i]));
    last = i;
  }
  out.push(put(to, v[b]));
  return out;
};

const parts = new Set<Part>();
let base: { at: number; from: number; rate: number } | null = null, timer = 0;
function start(x: Part) {
  const p = data;
  if (!p || !base || !x.on()) return;
  const now = performance.now(), from = Math.max(0, base.from + (now - base.at) * base.rate), to = from + SPAN, frames = x.draw(p, from, to);
  if (frames.length < 2) return;
  x.run = x.el.animate(frames, { duration: SPAN });
  x.run.playbackRate = base.rate;
}
/** Se para desde donde esté: un golpe a medias no desaparece de un fotograma a otro. */
function halt(x: Part, soft = true) {
  const r = x.run;
  if (!r) return;
  x.run = null;
  const was = soft && x.el.isConnected && r.playState === "running" ? getComputedStyle(x.el).getPropertyValue(x.prop) : "";
  r.cancel();
  if (was && was !== "none") x.el.animate([{ [x.prop]: was }, {}], { duration: 380, easing: "ease-out" });
}
function write() {
  clearTimeout(timer);
  for (const x of parts) { halt(x, false); start(x); }
  timer = window.setTimeout(write, (SPAN - (phone ? 2000 : 6000)) / (base?.rate || 1));
}

/** Para `{@attach}`: esa pieza se mueve con la canción mientras `on` lo diga. */
export const throb = (prop: string, draw: () => Draw, on: () => boolean = () => true) => (el: Element) => {
  const x: Part = { el, draw: (...a) => draw()(...a), on, run: null, prop };
  parts.add(x);
  $effect(() => { const go = on(); force(); prefs.flash; untrack(() => { halt(x, !go && !phone); if (go) start(x); }); });
  return () => { parts.delete(x); halt(x, false); };
};

/** Se llama una vez, desde App. Hasta que la canción no está entera en el disco no se sabe dónde caen: se vuelve a preguntar al rato. */
export function followPulse() {
  const id = $derived(app.player?.song?.id ?? 0), wants = $derived(!prefs.saver && !calm() && (beating() || waving()));
  $effect(() => {
    const song = id;
    let t = 0, tries = 0;
    const ask = async () => {
      const r = await call<Raw | null>("pulse", { song }).catch(() => null);
      if (song !== id) return;
      if (r) data = unpack(song, r);
      else if (tries++ < 60) t = window.setTimeout(ask, 2500);
    };
    if (song && wants && data?.id !== song) t = window.setTimeout(ask, 700);
    return () => clearTimeout(t);
  });
  $effect(() => {
    const c = app.player?.clock, go = moving() && !!pulse();
    words.delay;
    untrack(() => {
      if (!go || !c) { base = null; clearTimeout(timer); for (const x of parts) halt(x); return; }
      const now = performance.now(), p = heard();
      // El reloj se vuelve a dar a menudo: si no ha saltado, lo escrito vale.
      if (base && base.rate === c.rate && Math.abs(base.from + (now - base.at) * base.rate - p) < 35 && [...parts].some((x) => x.run)) return;
      base = { at: now, from: p, rate: c.rate };
      write();
    });
  });
  // El estribillo: una marca en la raíz, que solo cambia al entrar y al salir.
  $effect(() => {
    const p = pulse(), go = moving() && beating() && !!p?.bass.length, root = document.documentElement;
    app.player?.clock;
    root.toggleAttribute("data-late", go);
    let t = 0;
    const look = () => {
      const at = heard(), now = go ? p!.high.find(([a, b]) => at >= a - 120 && at < b) : undefined, next = go ? p!.high.find(([a]) => a - 120 > at) : undefined;
      root.toggleAttribute("data-alto", !!now);
      const wait = now ? now[1] - at : next ? next[0] - 100 - at : 0;
      if (wait > 0) t = window.setTimeout(look, wait + 30);
    };
    look();
    return () => clearTimeout(t);
  });
}
