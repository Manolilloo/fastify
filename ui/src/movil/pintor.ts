// El fondo del móvil, pintado en otro hilo y en un cuadro pequeño que la gráfica estira. Una sola pieza y opaca: mientras todo lo demás se mueve,
// la pantalla se rellena una vez y no cinco. Va a 24 dibujos por segundo, y quieto no gasta nada.
export type Order =
  | { do: "start"; canvas: OffscreenCanvas; w: number; h: number }
  | { do: "show"; src: ImageBitmap | null; blur: number; hue: number; s: number }
  | { do: "run"; on: boolean } | { do: "hush"; on: boolean }
  | { do: "veil"; v: number; open: boolean; base: string }
  | { do: "beats"; of: { bass: Float32Array; at: number; now: number; rate: number; k: number } | null };

type Paper = OffscreenCanvas;
type Brush = OffscreenCanvasRenderingContext2D;
type Layer = { flat: Paper; spot: Paper; mix: number; a: number; s: number };
const SIDE = 192, GAP = 1000 / 24, LAP = 78;
/** Cada mancha gira sobre sí misma y pasea, sin volver nunca a la misma foto. */
const SPOTS = [
  { size: 0.74, x: 0.86, y: 0.27, dx: 0.22, dy: 0.16, from: 2.4, turn: -1.45, path: 48, a: 0.9 },
  { size: 0.6, x: 0.1, y: 0.8, dx: 0.24, dy: 0.14, from: 4.4, turn: -1.18, path: 64, a: 0.8 },
  { size: 0.54, x: 0.2, y: 0.22, dx: 0.3, dy: 0.18, from: 1, turn: 1.6, path: 32, a: 0.55 },
];
// Sin gráfica a propósito: es tan pequeño que al procesador no le cuesta nada, y la gráfica del móvil es justo lo que falta.
const paper = (w: number, h: number) => { const c = new OffscreenCanvas(w, h); return [c, c.getContext("2d", { willReadFrequently: true })!] as const; };

export class Painter {
  private cv!: Paper;
  /** Se pinta aparte y se entrega cada dibujo terminado: un lienzo sin gráfica puesto directamente en la página sale en blanco en Android. */
  private out!: ImageBitmapRenderingContext;
  private x!: Brush;
  private layers: Layer[] = [];
  private t = 40;
  private speed = 0;
  private last = 0;
  private timer = 0;
  private on = false;
  private hushed = false;
  private veil = { v: 0.35, base: "", open: 0, to: 0 };
  private beats: Extract<Order, { do: "beats" }>["of"] = null;

  take(o: Order) {
    if (o.do === "start") {
      [o.canvas.width, o.canvas.height] = [o.w, o.h];
      this.out = o.canvas.getContext("bitmaprenderer")!;
      this.cv = new OffscreenCanvas(o.w, o.h);
      this.x = this.cv.getContext("2d", { willReadFrequently: true, alpha: false })!;
    } else if (o.do === "show") {
      const l = this.melt(o.src, o.blur, o.hue);
      o.src?.close();
      this.layers = [...this.layers.slice(-1), { ...l, a: this.layers.length ? 0 : 1, s: o.s }];
    } else if (o.do === "run") this.on = o.on;
    else if (o.do === "hush") this.hushed = o.on;
    else if (o.do === "veil") { Object.assign(this.veil, { v: o.v, base: o.base, to: o.open ? 1 : 0 }); if (!this.layers.length) this.veil.open = this.veil.to; }
    else if (o.do === "beats") this.beats = o.of && { ...o.of, now: performance.now() };
    this.wake();
  }
  private wake() { if (!this.timer && this.x) { this.last = performance.now(); this.timer = self.setTimeout(() => this.draw(), 0) as unknown as number; } }

  /** La portada hecha manchas: entera, y otra igual con los bordes difuminados para ponerla encima. */
  private melt(img: ImageBitmap | null, blur: number, hue: number) {
    const side = blur < 0.3 ? 420 : SIDE, [flat, x] = paper(side, side);
    if (img) {
      const k = Math.max(side / img.width, side / img.height) * (1.04 + blur * 0.12), w = img.width * k, h = img.height * k, r = side * (0.003 + blur * blur * 0.082);
      x.filter = `blur(${r.toFixed(1)}px) saturate(${1 + blur * 0.4}) contrast(${1 + blur * 0.35})`;
      x.drawImage(img, (side - w) / 2 - r, (side - h) / 2 - r, w + r * 2, h + r * 2);
      x.filter = "none";
    } else {
      const g = x.createLinearGradient(0, 0, side, side);
      for (const [p, l, d] of [[0, 0.46, 0], [0.45, 0.28, 30], [1, 0.38, 60]]) g.addColorStop(p, `oklch(${l} .07 ${hue + d})`);
      x.fillStyle = g;
      x.fillRect(0, 0, side, side);
    }
    x.globalCompositeOperation = "multiply";
    x.fillStyle = "rgb(146 146 146)";
    x.fillRect(0, 0, side, side);
    const [spot, y] = paper(side, side), g = y.createRadialGradient(side / 2, side / 2, side * 0.12, side / 2, side / 2, side / 2);
    g.addColorStop(0, "#000");
    g.addColorStop(1, "#0000");
    y.drawImage(flat, 0, 0);
    y.globalCompositeOperation = "destination-in";
    y.fillStyle = g;
    y.fillRect(0, 0, side, side);
    return { flat, spot, mix: Math.max(0, Math.min(1, (blur - 0.3) / 0.3)) };
  }
  /** Cuánto empujan los bajos ahora mismo: cuarenta valores por segundo. */
  private hit(now: number) {
    const b = this.beats;
    if (!b) return 0;
    const t = (b.at + (now - b.now) * b.rate) / 25, i = Math.floor(t), v = b.bass[i] ?? 0;
    return (v + ((b.bass[i + 1] ?? 0) - v) * (t - i)) * b.k;
  }
  private draw() {
    this.timer = 0;
    const now = performance.now(), dt = Math.min(0.12, (now - this.last) / 1000), { x, cv, veil } = this, { width: w, height: h } = cv, go = this.on && !this.hushed;
    this.last = now;
    this.speed += ((go ? 1 : 0) - this.speed) * Math.min(1, dt * 2.6);
    if (!go && this.speed < 0.03) this.speed = 0;
    this.t += dt * this.speed;
    const top = this.layers.at(-1);
    if (top && top.a < 1) { top.a = Math.min(1, top.a + dt / top.s); if (top.a === 1) this.layers = [top]; }
    veil.open += (veil.to - veil.open) * Math.min(1, dt * 7);
    if (Math.abs(veil.to - veil.open) < 0.01) veil.open = veil.to;
    const k = this.hit(now), a = (this.t / LAP) * Math.PI * 2, all = Math.hypot(w, h) * (1.03 + k * 0.05);
    const put = (c: Paper, cx: number, cy: number, size: number, turn: number, alpha: number) => {
      const s = size / c.width;
      x.setTransform(Math.cos(turn) * s, Math.sin(turn) * s, -Math.sin(turn) * s, Math.cos(turn) * s, cx, cy);
      x.globalAlpha = alpha;
      x.drawImage(c, -c.width / 2, -c.width / 2);
    };
    this.layers.forEach((l, i) => {
      const f = i ? l.a * l.a * (3 - 2 * l.a) : 1;
      put(l.flat, w / 2, h / 2, all, a, f);
      if (l.mix) for (const s of SPOTS) { const p = (this.t / s.path) * Math.PI * 2; put(l.spot, (s.x + Math.cos(p) * s.dx) * w, (s.y + Math.sin(p) * s.dy) * h, all * s.size, s.from + a * s.turn, s.a * l.mix * f); }
    });
    x.setTransform(1, 0, 0, 1, 0, 0);
    // La luz de los bajos sube desde abajo.
    if (k > 0.01) {
      const g = x.createRadialGradient(w / 2, h * 0.62, 0, w / 2, h * 0.62, h * 0.62);
      g.addColorStop(0, `rgb(255 255 255/${Math.min(0.34, k * 0.2).toFixed(3)})`);
      g.addColorStop(1, "#fff0");
      x.globalAlpha = 1;
      x.globalCompositeOperation = "soft-light";
      x.fillStyle = g;
      x.fillRect(0, 0, w, h);
      x.globalCompositeOperation = "source-over";
    }
    // El velo que oscurece va ya pintado: en la página sería otra pantalla entera que mezclar. Con el modo cine abierto casi se retira.
    if (veil.base) {
      const g = x.createLinearGradient(0, 0, 0, h), v = veil.v;
      for (const [p, o] of [[0, v * 0.88], [0.6, 0.22 + v * 0.76], [1, 0.34 + v * 0.66]]) g.addColorStop(p, veil.base.replace(")", ` / ${Math.min(1, o).toFixed(3)})`));
      x.globalAlpha = 1 - veil.open * 0.4;
      x.fillStyle = g;
      x.fillRect(0, 0, w, h);
    }
    x.globalAlpha = 1;
    if (this.layers.length) this.out.transferFromImageBitmap(cv.transferToImageBitmap());
    const busy = this.speed > 0 || go || (top && top.a < 1) || veil.open !== veil.to || k > 0.01;
    if (busy) this.timer = self.setTimeout(() => this.draw(), Math.max(4, GAP - (performance.now() - now))) as unknown as number;
  }
}
