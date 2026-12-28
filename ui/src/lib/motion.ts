// Movimiento: un solo reloj. En pausa y sin nada moviéndose no se pide ni un fotograma.
import { untrack } from "svelte";
import { app, position } from "./api.svelte";
import { prefs } from "./prefs.svelte";

type Frame = (ms: number) => void;
const alive = new Set<Spring>(), frames = new Set<Frame>();
let raf = 0, timer = 0, last = 0, gap = 200;

function step(t: number) {
  raf = 0;
  const dt = Math.min(0.032, (t - last) / 1000 || 0.016);
  last = t;
  for (const m of [...alive]) if (!m.step(dt)) alive.delete(m);
  const p = position();
  for (const f of frames) f(p);
  wake();
}
/** Con algo moviéndose, a cada fotograma. Si solo avanza la canción, cada `gap` ms: no hace falta más. */
export function wake() {
  const run = !!app.player?.clock.rate && !document.hidden;
  if (raf || (!run && !alive.size)) return;
  if (alive.size) {
    clearTimeout(timer);
    timer = 0;
    raf = requestAnimationFrame(step);
  } else timer ||= window.setTimeout(() => { timer = 0; raf ||= requestAnimationFrame(step); }, gap);
}
/** Hay algo desplazándose ahora mismo. */
export const busy = () => alive.size + held > 0;
let held = 0;
/** Algo se mueve sin pasar por este reloj. Devuelve cómo avisar de que ha acabado. */
export function hold() { let on = true; held++; return () => { if (on) held--; on = false; }; }
document.addEventListener("visibilitychange", wake);
/** Pinta ahora, aunque esté en pausa. */
export const paint = () => { raf ||= requestAnimationFrame(step); };
export const onframe = (f: Frame) => { frames.add(f); paint(); return () => { frames.delete(f); }; };
export const pace = (ms: number) => { gap = ms; clearTimeout(timer); timer = 0; wake(); };

/** Muelle con respuesta (en segundos) y amortiguación: se redirige a mitad conservando la velocidad. */
export class Spring {
  goal: number;
  vel = 0;
  constructor(public v: number, private out: (v: number) => void, private o: { resp?: number; damp?: number; eps?: number } = {}) { this.goal = v; }
  step(dt: number) {
    const w = (2 * Math.PI) / (this.o.resp ?? 0.42), d = this.o.damp ?? 1, h = dt / 4, eps = this.o.eps ?? 0.0008;
    for (let i = 0; i < 4; i++) {
      this.vel += (-w * w * (this.v - this.goal) - 2 * d * w * this.vel) * h;
      this.v += this.vel * h;
    }
    const end = Math.abs(this.v - this.goal) < eps && Math.abs(this.vel) < eps * 12;
    if (end) [this.v, this.vel] = [this.goal, 0];
    this.out(this.v);
    return !end;
  }
  stop() { alive.delete(this); }
  to(x: number, o: { vel?: number; now?: boolean } = {}) {
    this.goal = x;
    if (o.vel != null) this.vel = o.vel;
    if (o.now || calm()) {
      [this.v, this.vel] = [x, 0];
      alive.delete(this);
      this.out(x);
    } else if (this.v === x && !this.vel) this.out(x);
    else {
      if (!alive.size) last = performance.now();
      alive.add(this);
      wake();
    }
  }
}
export const calm = () => prefs.motion === "sutil";
export const EASE = "cubic-bezier(.16,1,.3,1)";
/** La misma llegada suave, para lo que anima Svelte. */
export const EASING = (x: number) => 1 - (1 - x) ** 4;
/** Entrada corta; con movimiento sutil, solo se funde. */
export function enter(el: Element, from: Keyframe = { opacity: 0, transform: "translateY(10px)" }, ms = 240, delay = 0) {
  return el.animate([calm() ? { opacity: 0 } : from, { opacity: 1, transform: "none" }], { duration: calm() ? 90 : ms, delay: calm() ? 0 : delay, easing: EASE, fill: "backwards" });
}
/** Para `{@attach}`: lo que llega con la pantalla ya abierta entra, no aparece de golpe. */
export const rise = (el: HTMLElement) => untrack(() => { enter(el, { opacity: 0, transform: "translateY(.75rem)" }, 380); });
/** Lo que se va deja una copia quieta, clavada donde estaba, que se funde: nada desaparece de golpe al cambiar el sitio de todo. */
export function ghost(el: HTMLElement | null | undefined, ms = 200) {
  if (!el?.offsetWidth || calm()) return;
  const q = el.getBoundingClientRect(), g = el.cloneNode(true) as HTMLElement;
  g.inert = true;
  g.classList.add("copia");
  Object.assign(g.style, { display: getComputedStyle(el).display, position: "fixed", left: `${q.left}px`, top: `${q.top}px`, width: `${q.width}px`, height: `${q.height}px`, right: "auto", bottom: "auto", translate: "none" });
  el.after(g);
  g.animate([{ opacity: getComputedStyle(el).opacity }, { opacity: 0 }], { duration: ms, easing: "ease-out", fill: "forwards" }).finished.finally(() => g.remove());
}
export const smooth = (): ScrollBehavior => (calm() ? "auto" : "smooth");

/* ---- gestos de los botones de la barra: cada uno se mueve como lo que hace ---- */
const drawing = (e: Event) => (calm() ? null : (e.currentTarget as Element).querySelector("svg"));
/** Siguiente y anterior: la flecha sale por un lado y entra por el otro. */
export const pass = (e: Event, d: 1 | -1) => drawing(e)?.animate([{ translate: "0", opacity: 1 }, { translate: `${d * 0.625}rem`, opacity: 0, offset: 0.4 }, { translate: `${d * -0.625}rem`, opacity: 0, offset: 0.41 }, { translate: "0", opacity: 1 }], { duration: 340, easing: "cubic-bezier(.4,0,.2,1)" });
/** Repetir: media vuelta, que deja el dibujo igual. */
export const spin = (e: Event) => drawing(e)?.animate([{ rotate: "0deg" }, { rotate: "180deg" }], { duration: 460, easing: EASE });
/** El dado: rueda una vuelta entera y se posa. */
export const roll = (e: Event) => drawing(e)?.animate([{ rotate: "0deg", translate: "0 0" }, { rotate: "250deg", translate: "0 -.3rem", offset: 0.45 }, { rotate: "360deg", translate: "0 0" }], { duration: 620, easing: "cubic-bezier(.3,.1,.2,1)" });
/** Aleatorio: los dos caminos se vuelven a trazar. */
export function trace(e: Event) {
  drawing(e)?.querySelectorAll("path").forEach((p) => { const l = p.getTotalLength(); p.animate([{ strokeDasharray: `0 ${l}` }, { strokeDasharray: `${l} 0` }], { duration: 480, easing: EASE }); });
}

/** Avisa si `el` pierde el arrastre sin soltarlo. Con el dedo, el navegador se lo da primero a lo que hay debajo y ese aviso también sube hasta aquí: no cuenta. */
export function onlost(el: HTMLElement, end: (e: PointerEvent) => void) {
  const off = () => el.removeEventListener("lostpointercapture", f);
  const f = (e: PointerEvent) => { if (e.target === el) { off(); end(e); } };
  el.addEventListener("lostpointercapture", f);
  return off;
}
