// El viaje del modo cine en el móvil. El muelle se calcula entero al soltar y lo reproduce la gráfica: aunque la app esté ocupada, no da tirones.
// Con el dedo puesto se coloca cada pieza a mano, sin variables que obliguen a recalcular el estilo de lo que llevan dentro.
import { calm, hold } from "../lib/motion";

export type Box = { x: number; y: number; w: number; h: number; r: number };
/** Lo que mide por dentro la portada que viaja. */
const SIZE = 640, STEP = 1 / 60;
const clamp = (v: number) => Math.max(0, Math.min(1, v));
const mix = (a: Box, b: Box, k: number): Box => ({ x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k, w: a.w + (b.w - a.w) * k, h: a.h + (b.h - a.h) * k, r: a.r + (b.r - a.r) * k });
const same = (a: Box, b: Box) => Math.abs(a.x - b.x) + Math.abs(a.y - b.y) + Math.abs(a.w - b.w) + Math.abs(a.r - b.r) < 0.5;
const NONE: Box = { x: 0, y: 0, w: SIZE, h: SIZE, r: 0 };

export class Trip {
  /** De dónde sale (la barra), dónde está su sitio y hacia dónde iba si ha cambiado a mitad. */
  private small = NONE;
  private big = NONE;
  private was = NONE;
  private p = 0;
  goal = 0;
  private run: { p: number[]; k: number[]; end: () => void; clock: Animation } | null = null;
  constructor(private el: () => { cover: HTMLElement; card: HTMLElement } | undefined, private tell: (v: number, still: boolean) => void) {}

  /** Cómo está ahora mismo, también a mitad de camino. */
  private at() {
    if (!this.run) return { p: this.p, box: this.big, vel: 0 };
    const { p, k, clock } = this.run, i = Math.min(p.length - 1.001, Number(clock.currentTime ?? 0) / 1000 / STEP), a = Math.max(0, Math.floor(i)), f = i - a;
    return { p: p[a] + (p[a + 1] - p[a]) * f, box: mix(this.was, this.big, k[a] + (k[a + 1] - k[a]) * f), vel: (p[a + 1] - p[a]) / STEP };
  }
  get v() { return this.at().p; }

  /** Cada pieza en el punto `p` del viaje, solo con lo que la gráfica mueve sola: sitio, tamaño y opacidad. */
  private look(p: number, box: Box) {
    const w = this.small.w + (box.w - this.small.w) * p, x = this.small.x + (box.x - this.small.x) * p, y = this.small.y + (box.y - this.small.y) * p, r = this.small.r + (box.r - this.small.r) * p, g = this.big;
    const gone = String(clamp(1 - p * 2.6));
    return {
      cover: { transform: `translate3d(${x.toFixed(2)}px,${y.toFixed(2)}px,0) scale(${(w / SIZE).toFixed(5)})` },
      card: { transform: `translate3d(${(x + w / 2 - g.x - g.w / 2).toFixed(2)}px,${(y + w / 2 - g.y - g.w / 2).toFixed(2)}px,0) scale(${(w / (g.w || 1)).toFixed(5)})`, opacity: String(clamp(p * 2 - 0.75)) },
      gone: { opacity: gone },
      tabs: { opacity: gone, transform: `translate3d(0,${(clamp(p) * 60).toFixed(2)}%,0)` },
      music: { opacity: String(clamp(p * 1.9 - 0.72)) },
      round: { borderRadius: `${((r * SIZE) / (w || 1)).toFixed(1)}px` },
    };
  }
  private parts() {
    const e = this.el(), q = (s: string) => [...document.querySelectorAll<HTMLElement>(s)];
    return e ? ([["cover", [e.cover]], ["card", [e.card]], ["gone", q("#vista,#cabeza,#barra")], ["tabs", q("#pestanas")], ["music", q("#musica")], ["round", [e.cover]]] as const) : [];
  }
  /** Deja todo puesto en su sitio, sin moverse. */
  place(p = this.p, box = this.big) {
    const l = this.look(p, box);
    for (const [k, es] of this.parts()) for (const e of es) Object.assign(e.style, l[k]);
  }
  private stop() { const r = this.run; this.run = null; r?.end(); }

  to(x: number, o: { vel?: number; now?: boolean } = {}) {
    const n = this.at(), box = n.box;
    this.goal = x;
    if (o.now || calm()) { this.stop(); this.p = x; this.place(); this.tell(x, x === 0 || x === 1); return; }
    this.fly(n.p, o.vel ?? n.vel, box);
  }
  /** Los dos sitios, medidos de nuevo. */
  boxes(small: Box, big: Box, now = false) {
    if (same(small, this.small) && same(big, this.big)) return;
    const n = this.at();
    Object.assign(this, { small, big });
    if (now || calm() || (!this.run && n.p < 0.01)) { this.stop(); this.p = this.goal; return this.place(); }
    this.fly(n.p, n.vel, n.box);
  }
  private fly(from: number, vel: number, box: Box) {
    this.stop();
    const moves = !same(box, this.big);
    if (!moves && !vel && Math.abs(from - this.goal) < 0.001) { this.p = this.goal; this.place(); return this.tell(this.goal, true); }
    const P = [from], K = [moves ? 0 : 1], w = (2 * Math.PI) / 0.46;
    let [p, v, k, kv] = [from, vel, K[0], 0];
    // Muelles sin rebote: el del viaje conserva la velocidad del dedo; el otro lleva la portada a su sitio nuevo.
    for (let i = 0; i < 90; i++) {
      for (let j = 0; j < 4; j++) {
        const h = STEP / 4;
        v += (-w * w * (p - this.goal) - 2 * w * v) * h; p += v * h;
        kv += (-w * w * (k - 1) - 2 * w * kv) * h; k += kv * h;
      }
      P.push(p); K.push(k);
      if (Math.abs(p - this.goal) < 0.0008 && Math.abs(v) < 0.01 && Math.abs(k - 1) < 0.0008) break;
    }
    P.push(this.goal); K.push(1);
    this.was = box;
    this.p = this.goal;
    const looks = P.map((x, i) => this.look(x, mix(box, this.big, K[i]))), time = { duration: (P.length - 1) * STEP * 1000, easing: "linear" };
    // Lo de debajo queda ya en su sitio final: al acabar, la animación se quita y no hay salto.
    this.place();
    const all: Animation[] = [];
    // Las esquinas son lo único que la gráfica no mueve sola: animadas, la página se rehacía en cada cuadro. Van en unos pocos escalones, que con la portada en marcha no se ven.
    const corner = (e: HTMLElement, i: number) => { e.style.borderRadius = looks[i].round.borderRadius; }, later: number[] = [];
    for (const [part, es] of this.parts()) for (const e of es) {
      if (part !== "round") { all.push(e.animate(looks.map((l) => l[part]) as Keyframe[], time)); continue; }
      const size = (i: number) => parseFloat(looks[i].round.borderRadius);
      corner(e, 0);
      for (let i = 1, last = 0; i < looks.length; i++) if (Math.abs(size(i) - size(last)) > 14 || (i === looks.length - 1 && size(i) !== size(last))) { last = i; later.push(window.setTimeout(() => corner(e, i), i * STEP * 1000)); }
    }
    const free = hold();
    const run = { p: P, k: K, clock: all[0], end: () => { later.forEach(clearTimeout); for (const a of all) a.cancel(); free(); } };
    this.run = run;
    this.tell(from, false);
    all[0]?.finished.then(() => { if (this.run !== run) return; this.stop(); this.place(); this.tell(this.goal, true); }, () => {});
  }
}
