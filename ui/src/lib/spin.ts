// Un plato que gira: arranca poco a poco, frena poco a poco y se deja llevar con la mano. Lo mueve la gráfica; aquí solo se sabe por dónde va.
import { phone } from "./device";

/** Lo que tarda en coger su velocidad y en pararse. */
const UP = 900, DOWN = 1500;
export class Spin {
  private a = 0;
  private t = 0;
  private v = 0;
  private mode: "still" | "up" | "down" = "still";
  private moves: Animation[] = [];
  /** `lap`: milisegundos por vuelta. */
  constructor(private el: HTMLElement, readonly lap: number) {}
  private get full() { return 360 / this.lap; }
  /** Grados y velocidad de ahora mismo. */
  private now() {
    const x = performance.now() - this.t, { a, v, full } = this;
    if (this.mode === "up") return x < UP ? { a: a + v * x + ((full - v) * x * x) / (2 * UP), v: v + ((full - v) * x) / UP } : { a: a + ((v + full) * UP) / 2 + full * (x - UP), v: full };
    if (this.mode === "down") return x < DOWN ? { a: a + v * (x - (x * x) / (2 * DOWN)), v: v * (1 - x / DOWN) } : { a: a + (v * DOWN) / 2, v: 0 };
    return { a, v: 0 };
  }
  get angle() { return this.now().a; }
  private from(mode: Spin["mode"]) {
    const n = this.now();
    for (const m of this.moves) m.cancel();
    Object.assign(this, { moves: [], a: n.a % 360, v: n.v, t: performance.now(), mode });
    this.el.style.rotate = `${this.a}deg`;
    return this.a;
  }
  /** Una curva que empieza a `v0` y acaba a `v1` recorriendo justo lo que toca. */
  private ramp(to: number, ms: number, easing: string) { this.moves.push(this.el.animate({ rotate: [`${this.a}deg`, `${to}deg`] }, { duration: ms, easing, fill: "forwards" })); }
  run() {
    if (this.mode === "up") return;
    const a = this.from("up"), d = ((this.v + this.full) * UP) / 2, s = (this.v * UP) / 3 / d;
    this.ramp(a + d, UP, `cubic-bezier(.333,${s.toFixed(3)},.667,${(1 - (this.full * UP) / 3 / d).toFixed(3)})`);
    this.moves.push(this.el.animate({ rotate: [`${a + d}deg`, `${a + d + 360}deg`] }, { duration: this.lap, delay: UP, iterations: Infinity, easing: phone ? `steps(${Math.round(this.lap / 25)})` : "linear" }));
  }
  brake() {
    if (this.mode !== "up") return;
    const a = this.from("down");
    if (this.v) this.ramp(a + (this.v * DOWN) / 2, DOWN, "cubic-bezier(.333,.667,.667,1)");
  }
  /** Con la mano puesta. */
  put(a: number) {
    if (this.mode !== "still") this.from("still");
    this.a = a;
    this.v = 0;
    this.el.style.rotate = `${a}deg`;
  }
  stop() { this.from("still"); }
}
