// Los colores de un videoclip: se mira un fotograma diminuto cada pocos segundos, nunca el vídeo entero.
import { phone } from "./device";
import { film } from "./scene.svelte";
import { hueOf } from "./prefs.svelte";

/** Cada cuánto se mira, y cuánto tarda el fondo en llegar al fotograma nuevo: así siempre se está fundiendo, muy despacio. */
/** En el móvil, la mitad de veces: leer el vídeo para la app unos 40 ms. */
export const EVERY = phone ? 5200 : 2600;
const W = 160, H = 90, S = 32, BINS = 24;

/** Sigue un vídeo ya en marcha. `once`: solo el primer fotograma que valga, para el fondo quieto. Devuelve cómo parar. */
export function watchFilm(v: HTMLVideoElement, song: number, once: () => boolean) {
  // Cada tono junta votos y los va olvidando: un plano suelto no cambia el color de toda la app.
  const votes = Array.from({ length: BINS }, () => [0, 0, 0, 0]), tiny = document.createElement("canvas");
  [tiny.width, tiny.height] = [S, S];
  const look = tiny.getContext("2d", { willReadFrequently: true })!;
  let color: string | null = null, at = 0, done = false;
  /** Vota con los píxeles vivos y dice cuánta luz tiene el fotograma, de 0 a 1. */
  function read() {
    look.drawImage(v, 0, 0, S, S);
    const d = look.getImageData(0, 0, S, S).data;
    let light = 0;
    for (const b of votes) for (let i = 0; i < 4; i++) b[i] *= 0.88;
    for (let i = 0; i < d.length; i += 4) {
      const [r, g, b] = [d[i], d[i + 1], d[i + 2]], hi = Math.max(r, g, b), c = hi - Math.min(r, g, b);
      light += hi;
      if (c < 28 || hi < 40) continue;
      const h = (hi === r ? ((g - b) / c + 6) % 6 : hi === g ? (b - r) / c + 2 : (r - g) / c + 4) * (BINS / 6), w = votes[Math.floor(h) % BINS];
      w[0] += c; w[1] += c * r; w[2] += c * g; w[3] += c * b;
    }
    return light / (S * S * 255);
  }
  /** El tono que manda, junto con sus vecinos. Sin apenas color, un gris: la interfaz se queda neutra, como el vídeo. */
  function main() {
    const near = votes.map((_, i) => [-1, 0, 1].reduce((a, k) => a.map((x, j) => x + votes[(i + k + BINS) % BINS][j]), [0, 0, 0, 0])), m = near.reduce((a, b) => (b[0] > a[0] ? b : a));
    if (m[0] < S * S * 1.5) return "#c4c4c8";
    return `#${[1, 2, 3].map((i) => Math.round(m[i] / m[0]).toString(16).padStart(2, "0")).join("")}`;
  }
  function take() {
    if (done || v.readyState < 2 || v.paused || document.hidden) return;
    try {
      const light = read();
      // Los fundidos a negro no valen.
      if (light < 0.09) return;
      const c = main(), t = performance.now(), apart = color ? Math.abs(((hueOf(c).h - hueOf(color).h + 540) % 360) - 180) : 360;
      // El color de los botones cambia poco: solo si el vídeo ya es otra cosa, y no más de una vez cada veinte segundos.
      if (!color || (apart > 28 && t - at > 20000)) [color, at] = [c, t];
      const frame = document.createElement("canvas");
      [frame.width, frame.height] = [W, H];
      const x = frame.getContext("2d")!;
      // Una escena oscura dejaría el fondo negro: se aclara, y encima lleva un baño del color que manda.
      x.filter = `brightness(${Math.max(1, Math.min(2.4, 0.52 / light)).toFixed(2)}) saturate(1.2)`;
      x.drawImage(v, 0, 0, W, H);
      x.filter = "none";
      x.globalAlpha = 0.24;
      x.fillStyle = color;
      x.fillRect(0, 0, W, H);
      film.now = { song, frame, color };
      done = once();
    } catch { done = true; /* sin permiso para leerlo, se queda la portada */ }
  }
  take();
  const timer = setInterval(take, EVERY);
  return () => { clearInterval(timer); if (film.now?.song === song) film.now = null; };
}
