// Enciende las palabras de un verso según lo que se lleva cantado, y mueve la pelota que salta de una a otra.
import type { Word } from "./types";

/** Una palabra puesta en pantalla. `a` y `b` son su sitio en la línea, en letras. */
export type Pal = { el: HTMLElement; a: number; b: number; f: number };
export const palsOf = (at: ParentNode): Pal[] => [...at.querySelectorAll<HTMLElement>(".pal")].map((el) => ({ el, a: +el.dataset.a!, b: +el.dataset.b!, f: -1 }));

/** `c`: letras cantadas. `soft`: cuántas letras se adelanta y se atrasa la luz, para los tiempos que van a ojo. */
export function light(pals: Pal[], c: number, soft = 0) {
  for (const p of pals) {
    const f = Math.round(Math.max(0, Math.min(1, (c - p.a + soft) / (p.b - p.a + soft * 2))) * 500) / 500;
    if (f === p.f) continue;
    p.f = f;
    p.el.style.setProperty("--f", String(f));
    p.el.classList.toggle("canta", f > 0 && f < 1);
    p.el.classList.toggle("ya", f === 1);
  }
}

/** En qué momento se llega a cada palabra, y al final cuándo se acaba la última. */
export function starts(pals: Pal[], words: Word[]) {
  const when = (c: number) => {
    let at = 0;
    for (const w of words) {
      if (c < at + w.text.length) return w.start_ms + ((w.end_ms - w.start_ms) * Math.max(0, c - at)) / w.text.length;
      at += w.text.length;
    }
    return words.at(-1)?.end_ms ?? 0;
  };
  return [...pals.map((p) => when(p.a)), when(Infinity)];
}

/** Los saltos de la pelota dentro de un verso. Se mide una vez, al empezar. */
export class Ball {
  private spots: { x: number; y: number }[];
  constructor(private el: HTMLElement, pals: Pal[], private times: number[], private em: number, private high: number) {
    this.spots = pals.map(({ el }) => ({ x: el.offsetLeft + el.offsetWidth / 2, y: el.offsetTop }));
  }
  at(t: number) {
    const { spots: s, times: w } = this, n = s.length;
    if (!n) return;
    let i = -1;
    while (i + 1 < n && w[i + 1] <= t) i++;
    let x: number, y: number, on = 1;
    if (i < 0) {
      // Antes de la primera palabra, cae sobre ella.
      const u = Math.max(0, Math.min(1, 1 - (w[0] - t) / 260));
      [x, y, on] = [s[0].x, s[0].y - (1 - u * u) * this.em * 1.3, u];
    } else if (i === n - 1) {
      // En la última bota cada vez menos hasta que se acaba el verso.
      const d = Math.max(0, t - w[i]), u = (d % 420) / 420, k = Math.max(0, 1 - d / 1700);
      [x, y, on] = [s[i].x, s[i].y - 4 * u * (1 - u) * this.em * Math.min(0.5, 0.42 * this.high) * k, Math.min(1, Math.max(0, (2400 - d) / 500))];
    } else {
      const u = (t - w[i]) / Math.max(1, w[i + 1] - w[i]), long = Math.sqrt(Math.min(1.8, (w[i + 1] - w[i]) / 320));
      const next = s[i + 1];
      if (Math.abs(next.y - s[i].y) > this.em * 0.5) {
        // Al cambiar de renglón no cruza por encima del texto: salta fuera y cae en el siguiente.
        const k = u * 2, up = k < 1;
        [x, y, on] = up ? [s[i].x + k * this.em * 0.5, s[i].y - k * this.em * 0.45, 1 - k] : [next.x, next.y - (1 - (k - 1) ** 2) * this.em * 0.45, k - 1];
      } else {
        x = s[i].x + (next.x - s[i].x) * u;
        y = s[i].y + (next.y - s[i].y) * u - 4 * u * (1 - u) * this.em * Math.min(0.5, 0.42 * long * this.high);
      }
    }
    this.el.style.transform = `translate3d(${x.toFixed(1)}px,${y.toFixed(1)}px,0)`;
    this.el.style.opacity = on.toFixed(2);
  }
}
