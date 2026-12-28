// La silueta de lo que suena: gruesa donde la canción suena fuerte y fina donde se calma. La mide la lógica una vez por canción.
import { app, call } from "./api.svelte";

const N = 100;
/** Media altura de la cinta en cada punto, de 0 a 1. */
const FLAT = Array<number>(N + 1).fill(0.2);
const shape = $state({ id: 0, half: FLAT, real: false });
export const ribbon = { get path() { return draw(shape.half); }, get real() { return shape.real; } };

/** Curva cerrada y simétrica. Siempre con los mismos puntos: así una silueta se convierte en otra. */
export function draw(h: number[]) {
  const at = (i: number, s: number) => `${i} ${(1 - s * h[i]).toFixed(3)}`, mid = (i: number, j: number, s: number) => `${(i + j) / 2} ${(1 - (s * (h[i] + h[j])) / 2).toFixed(3)}`;
  let d = `M${at(0, 1)}`;
  for (let i = 1; i < N; i++) d += `Q${at(i, 1)} ${mid(i, i + 1, 1)}`;
  d += `L${at(N, 1)}L${at(N, -1)}`;
  for (let i = N - 1; i > 0; i--) d += `Q${at(i, -1)} ${mid(i, i - 1, -1)}`;
  return `${d}L${at(0, -1)}Z`;
}
/** De los puntos que da la lógica a los que se dibujan. Las puntas se afilan. */
const fit = (v: number[]) => Array.from({ length: N + 1 }, (_, i) => {
  const a = Math.floor((i / (N + 1)) * v.length), b = Math.max(a + 1, Math.floor(((i + 1) / (N + 1)) * v.length));
  const mean = v.slice(a, b).reduce((x, y) => x + y, 0) / (b - a) / 255;
  return (0.2 + 0.8 * mean ** 1.9) * Math.min(1, 0.45 + Math.min(i, N - i) * 0.28);
});

/** Una silueta inventada, para donde no hay canción: la portada de cada versión y los avisos. */
export const wave = (seed: number) => draw(fit(Array.from({ length: 200 }, (_, i) => { const x = i / 199; return 255 * Math.min(1, Math.max(0, 0.52 + 0.3 * Math.sin(x * 11 + seed) + 0.24 * Math.sin(x * 27 + seed * 2.3) + 0.12 * Math.sin(x * 61 + seed * 3.1))); })));
/** La de una persona: sus golpes y sus pausas salen de `seed`, para que dos no se parezcan. */
export function mark(seed: number) {
  let n = seed + 1;
  const luck = () => { n = (n * 48271) % 2147483647; return (n % 10007) / 10007; };
  for (let i = 0; i < 4; i++) luck();
  const count = 4 + Math.floor(luck() * 5);
  const hits = Array.from({ length: count }, (_, i) => ({ at: (i + 0.2 + luck() * 0.6) / count, tall: 0.35 + luck() * 0.65, wide: 0.018 + luck() * 0.055 }));
  return draw(fit(Array.from({ length: 200 }, (_, i) => { const x = i / 199; return 255 * Math.min(1, hits.reduce((v, h) => Math.max(v, h.tall * Math.exp(-(((x - h.at) / h.wide) ** 2) / 2)), 0.1 + 0.08 * Math.sin(x * 40 + seed))); })));
}
export const flat = draw(FLAT);

/** Se llama una vez, desde App. Mientras la canción no está entera en el disco no hay silueta: se vuelve a mirar al rato. */
export function followShape() {
  const id = $derived(app.player?.song?.id ?? 0);
  $effect(() => {
    const song = id;
    let timer = 0, tries = 0;
    if (shape.id !== song) Object.assign(shape, { id: song, half: FLAT, real: false });
    const ask = async () => {
      const v = await call<number[] | null>("shape", { song }).catch(() => []);
      if (song !== id) return;
      if (v?.length) Object.assign(shape, { half: fit(v), real: true });
      else if (!v && tries++ < 60) timer = window.setTimeout(ask, 2500);
    };
    if (song && !shape.real) timer = window.setTimeout(ask, 500);
    return () => clearTimeout(timer);
  });
}
