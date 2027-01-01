// Lo que la app le dice al hilo que pinta el fondo (pintor.ts).
import { position } from "../lib/api.svelte";
import { hueOf } from "../lib/prefs.svelte";
import type { Clock } from "../lib/types";
import type { Order } from "./pintor";

let one: Fondo | null = null, hushed = false;
/** Mientras el modo cine se abre o se arrastra, el fondo espera: no se nota y ese medio segundo va más suelto. */
export const hush = (on: boolean) => { if (on !== hushed) { hushed = on; one?.send({ do: "hush", on }); } };

export class Fondo {
  private work = new Worker(new URL("./pintor.worker.ts", import.meta.url), { type: "module" });
  private cv = document.createElement("canvas");
  private turn = 0;
  private told = "";
  constructor(host: HTMLElement) {
    one = this;
    const w = 168, h = Math.round((w * Math.max(screen.width, screen.height)) / Math.min(screen.width, screen.height));
    host.append(this.cv);
    const canvas = this.cv.transferControlToOffscreen();
    this.send({ do: "start", canvas, w, h }, [canvas]);
  }
  send(o: Order, move: Transferable[] = []) { this.work.postMessage(o, move); }
  /** La imagen se abre aquí, que es donde vale su permiso, y se manda ya abierta. Si no se deja leer, quedan sus colores. */
  async show(src: string | HTMLCanvasElement | null, blur: number, hue: number, s: number) {
    const mine = ++this.turn, img = typeof src === "string" ? await open(src) : src, bit = img ? await createImageBitmap(img).catch(() => null) : null;
    if (mine !== this.turn) return bit?.close();
    this.send({ do: "show", src: bit, blur, hue, s }, bit ? [bit] : []);
  }
  run(on: boolean) { this.send({ do: "run", on }); }
  veil(v: number, open: boolean, color: string | null, fixed: number | null) {
    const { h, c } = fixed != null ? { h: fixed, c: 0.9 } : color ? hueOf(color) : { h: 255, c: 0.18 }, base = `oklch(0.17 ${(0.045 * c).toFixed(4)} ${h.toFixed(1)})`, said = `${v}${open}${base}`;
    if (said !== this.told) this.send({ do: "veil", v, open, base });
    this.told = said;
  }
  beats(o: { bass: Float32Array; clock: Clock; late: number; k: number } | null) {
    // El reloj del otro hilo empieza en otro momento: se manda por dónde va ahora y él cuenta desde que le llega.
    this.send({ do: "beats", of: o && { bass: o.bass, at: position() - o.late, now: 0, rate: o.clock.rate, k: o.k } });
  }
  stop() { if (one === this) one = null; this.work.terminate(); this.cv.remove(); }
}
const open = (src: string) => new Promise<HTMLImageElement | null>((r) => {
  const i = new Image();
  i.crossOrigin = "anonymous";
  i.onload = () => r(i);
  i.onerror = () => r(null);
  i.src = src;
});
