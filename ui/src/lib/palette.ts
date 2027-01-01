// Los colores de una portada: hasta tres tonos que de verdad están en ella. Se mira una vez, en un cuadro diminuto.
import { hueOf } from "./prefs.svelte";

/** Tono en grados y viveza de 0 a 1. */
export type Tone = { h: number; c: number };
const S = 40, BINS = 24, done = new Map<string, Tone[] | null>();
const apart = (a: number, b: number) => Math.abs(((a - b + 540) % 360) - 180);

/** De más a menos presente. `null` si la portada no se deja leer. */
export async function tonesOf(src: string): Promise<Tone[] | null> {
  const known = done.get(src);
  if (known !== undefined) return known;
  let out: Tone[] | null = null;
  try {
    const i = new Image();
    i.crossOrigin = "anonymous";
    // Con otra dirección: la que ya está guardada se pidió sin permiso para leerla. Y para esto basta la pequeña.
    i.src = src.includes("googleusercontent") ? src.replace(/=w\d+-h\d+/, "=w60-h60") : `${src}${src.includes("?") ? "&" : "?"}c=1`;
    await i.decode();
    const cv = document.createElement("canvas");
    [cv.width, cv.height] = [S, S];
    const x = cv.getContext("2d", { willReadFrequently: true })!;
    x.drawImage(i, 0, 0, S, S);
    out = read(x.getImageData(0, 0, S, S).data);
  } catch { /* se queda con el color que ya tiene la app */ }
  done.set(src, out);
  if (done.size > 60) done.delete(done.keys().next().value!);
  return out;
}
export function read(d: Uint8ClampedArray): Tone[] {
  const votes = Array.from({ length: BINS }, () => [0, 0, 0, 0]);
  for (let i = 0; i < d.length; i += 4) {
    const [r, g, b] = [d[i], d[i + 1], d[i + 2]], hi = Math.max(r, g, b), c = hi - Math.min(r, g, b);
    if (c < 26 || hi < 42) continue;
    const h = (hi === r ? ((g - b) / c + 6) % 6 : hi === g ? (b - r) / c + 2 : (r - g) / c + 4) * (BINS / 6), w = votes[Math.floor(h) % BINS];
    w[0] += c; w[1] += c * r; w[2] += c * g; w[3] += c * b;
  }
  const near = votes.map((_, i) => [-1, 0, 1].reduce((a, k) => a.map((x, j) => x + votes[(i + k + BINS) % BINS][j]), [0, 0, 0, 0])).filter((n) => n[0] > S * S * 1.2).sort((a, b) => b[0] - a[0]);
  const out: Tone[] = [];
  for (const n of near) {
    const t = hueOf(`#${[1, 2, 3].map((i) => Math.round(n[i] / n[0]).toString(16).padStart(2, "0")).join("")}`);
    // Un tono de verdad distinto, y que no sean cuatro píxeles sueltos.
    if (out.length < 3 && n[0] > near[0][0] * 0.1 && out.every((o) => apart(o.h, t.h) > 38)) out.push(t);
  }
  return out;
}
/** Siempre tres, con `main` por delante: lo que falte se saca de sus vecinos. */
export function three(tones: Tone[] | null, main: Tone): [Tone, Tone, Tone] {
  const rest = (tones ?? []).filter((t) => apart(t.h, main.h) > 30), first = main.c < 0.12 && tones?.length ? tones[0] : main;
  const a = rest.find((t) => apart(t.h, first.h) > 30) ?? { h: first.h + 42, c: first.c }, b = rest.find((t) => t !== a && apart(t.h, a.h) > 30) ?? { h: first.h - 34, c: first.c };
  return [first, a, b];
}
/** De tono a luz, que es como suma la gráfica. */
export function lit(l: number, c: number, h: number): [number, number, number] {
  const r = (h * Math.PI) / 180, a = c * Math.cos(r), b = c * Math.sin(r);
  const x = (l + 0.3963377774 * a + 0.2158037573 * b) ** 3, y = (l - 0.1055613458 * a - 0.0638541728 * b) ** 3, z = (l - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z, -1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z, -0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z].map((v) => Math.max(0, v)) as [number, number, number];
}
