// El fondo en el móvil: las mismas manchas de la portada que en el ordenador, pero cada una es una pieza que la gráfica gira y pasea sola.
// Se pintan una vez por portada. Moverse no le cuesta nada a la app, y por eso no se para al tocar la pantalla.
import type { Melt } from "../lib/soft.svelte";

/** Lo que gasta es rehacer la pantalla, haya una mancha o cuatro. Todas dan el paso a la vez, 20 por segundo: tan despacio y tan difuminadas se ve seguido. */
/** Para que coincidan, `lap` (segundos por vuelta) y `path` (por paseo, en 16 tramos) por STEPS tienen que dar pasos enteros. */
const STEPS = 20;
type Spot = { size: number; x: number; y: number; dx: number; dy: number; from: number; turn: number; lap: number; path: number; a: number };
const FLAT: Spot = { size: 1, x: 0.5, y: 0.5, dx: 0, dy: 0, from: 0, turn: 1, lap: 78, path: 0, a: 1 };
const SPOTS: Spot[] = [
  { size: 0.74, x: 0.86, y: 0.27, dx: 0.22, dy: 0.16, from: 137, turn: -1, lap: 54, path: 48, a: 0.9 },
  { size: 0.6, x: 0.1, y: 0.8, dx: 0.24, dy: 0.14, from: 252, turn: -1, lap: 66, path: 64, a: 0.8 },
  { size: 0.54, x: 0.2, y: 0.22, dx: 0.3, dy: 0.18, from: 60, turn: 1, lap: 48, path: 32, a: 0.55 },
];

/** El compás común: todo empieza en un múltiplo exacto de un paso, y así la pantalla se rehace una sola vez para todo. */
const beat = (t: number) => Math.round((t * STEPS) / 1000) * (1000 / STEPS);
const at = () => Number(document.timeline.currentTime ?? 0);
let all: Spots | null = null, hushed = false;
/** Mientras el modo cine se abre o se arrastra, el fondo espera: no se nota y ese medio segundo va más suelto. */
export const hush = (on: boolean) => { if (on !== hushed) { hushed = on; all?.set(); } };

export class Spots {
  private layers: { els: HTMLElement[]; moves: Animation[] }[] = [];
  private on = false;
  constructor(private host: HTMLElement) { all = this; }

  /** Cambia de portada fundiendo la de antes en `seconds`. `mix`: cuánto se notan las manchas sueltas. */
  show(m: Melt, seconds: number, mix: number, live = false) {
    const w = Math.min(screen.width, screen.height), h = Math.max(screen.width, screen.height), all = Math.hypot(w, h) * 1.02, first = !this.layers.length;
    const layer = { els: [] as HTMLElement[], moves: [] as Animation[] };
    for (const s of mix ? [FLAT, ...(live ? SPOTS.slice(0, 2) : SPOTS)] : [FLAT]) {
      const c = document.createElement("canvas"), from = s === FLAT ? m.flat : m.spot, size = all * s.size, a = s === FLAT ? 1 : s.a * mix;
      [c.width, c.height] = [from.width, from.height];
      c.getContext("2d")!.drawImage(from, 0, 0);
      c.style.cssText = `width:${size}px;height:${size}px;left:${s.x * w - size / 2}px;top:${s.y * h - size / 2}px;opacity:${a}`;
      this.host.append(c);
      layer.els.push(c);
      const step = (sec: number) => `steps(${Math.round(sec * STEPS)})`;
      layer.moves.push(c.animate({ rotate: [`${s.from}deg`, `${s.from + 360 * s.turn}deg`] }, { duration: s.lap * 1000, iterations: Infinity, easing: step(s.lap) }));
      if (s.path) {
        const N = 16, way = Array.from({ length: N + 1 }, (_, i) => { const k = (i / N) * Math.PI * 2; return { translate: `${(Math.cos(k) * s.dx * w).toFixed(1)}px ${(Math.sin(k) * s.dy * h).toFixed(1)}px`, easing: step(s.path / N) }; });
        layer.moves.push(c.animate(way, { duration: s.path * 1000, iterations: Infinity }));
      }
      // Con el videoclip se funde sin parar: a pasos, como lo demás. Un cambio de canción es un momento y va entero.
      if (!first) c.animate([{ opacity: 0 }, { opacity: a }], { duration: seconds * 1000, easing: live ? step(seconds) : "ease-in-out", fill: "backwards" }).startTime = beat(at());
    }
    // Sigue por donde iba la de antes: solo cambian los colores.
    const old = this.layers.at(-1);
    layer.moves.forEach((x, i) => { x.pause(); x.currentTime = old?.moves[i]?.currentTime ?? 9000; });
    this.layers.push(layer);
    this.set();
    const gone = this.layers.slice(0, -1);
    // Sin mover, una capa ya fundida tapa del todo a las de antes: se quitan de golpe y no se nota.
    setTimeout(() => { for (const g of gone) this.drop(g); }, first ? 0 : seconds * 1000 + 60);
  }
  private drop(g: (typeof this.layers)[number]) { this.layers = this.layers.filter((x) => x !== g); for (const a of g.moves) a.cancel(); for (const e of g.els) e.remove(); }
  run(on: boolean) { this.on = on; this.set(); }
  set() { const go = this.on && !hushed; for (const l of this.layers) for (const a of l.moves) if (go !== (a.playState === "running")) if (go) a.startTime = beat(at() - Number(a.currentTime ?? 0)); else a.pause(); }
}
