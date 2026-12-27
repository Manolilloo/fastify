// La portada desenfocada. Se funde una vez en un cuadro pequeño; moverla es solo volver a colocar ese cuadro, sin desenfocar nada más.
// No lee píxeles, así que vale con portadas de internet.
const photos = new Map<string, Promise<HTMLImageElement | null>>();
function photo(src: string) {
  let p = photos.get(src);
  if (!p) {
    p = new Promise((r) => {
      const i = new Image();
      i.onload = () => r(i);
      i.onerror = () => { photos.delete(src); r(null); };
      i.src = src;
    });
    photos.set(src, p);
    if (photos.size > 6) photos.delete(photos.keys().next().value!);
  }
  return p;
}
const board = (w: number, h: number) => { const c = document.createElement("canvas"); [c.width, c.height] = [w, h]; return [c, c.getContext("2d")!] as const; };

/** `flat` llena el fondo; `spot` es lo mismo con los bordes difuminados, para superponerlo girado. */
export type Melt = { flat: HTMLCanvasElement; spot: HTMLCanvasElement };
const SIDE = 160;
/** `blur` de 0 (se reconoce la portada) a 1 (solo colores). */
export async function melt(src: string | null, blur: number, hue: number): Promise<Melt> {
  const img = src ? await photo(src) : null, side = blur < 0.3 ? 480 : SIDE, [flat, x] = board(side, side);
  if (img) {
    // Ampliada: así no asoman ni el marco ni los textos del borde.
    const k = Math.max(side / img.width, side / img.height) * (1.08 + blur * 0.3), w = img.width * k, h = img.height * k, r = side * (0.004 + blur * blur * 0.1);
    x.filter = `blur(${r.toFixed(1)}px) saturate(${1 + blur * 0.45})`;
    x.drawImage(img, (side - w) / 2 - r, (side - h) / 2 - r, w + r * 2, h + r * 2);
    x.filter = "none";
  } else {
    const g = x.createLinearGradient(0, 0, side, side);
    for (const [p, l, d] of [[0, 0.46, 0], [0.45, 0.28, 30], [1, 0.38, 60]]) g.addColorStop(p, `oklch(${l} .07 ${hue + d})`);
    x.fillStyle = g;
    x.fillRect(0, 0, side, side);
  }
  // Lo muy claro se limita aquí: el texto blanco se lee igual sobre una portada blanca que sobre una negra.
  x.globalCompositeOperation = "multiply";
  x.fillStyle = "rgb(172 172 172)";
  x.fillRect(0, 0, side, side);
  x.globalCompositeOperation = "darken";
  x.fillStyle = "rgb(128 128 128/.85)";
  x.fillRect(0, 0, side, side);
  const [spot, y] = board(side, side), g = y.createRadialGradient(side / 2, side / 2, side * 0.12, side / 2, side / 2, side / 2);
  g.addColorStop(0, "#000");
  g.addColorStop(1, "#0000");
  y.drawImage(flat, 0, 0);
  y.globalCompositeOperation = "destination-in";
  y.fillStyle = g;
  y.fillRect(0, 0, side, side);
  return { flat, spot };
}
/** Coloca las copias en `t` segundos. Con poco desenfoque solo se desplaza despacio: girada se vería rara. */
export function lay(x: CanvasRenderingContext2D, m: Melt, t: number, blur: number, alpha: number) {
  const { width: w, height: h } = x.canvas, s = Math.max(w, h), mix = Math.max(0, Math.min(1, (blur - 0.3) / 0.3));
  const put = (c: HTMLCanvasElement, cx: number, cy: number, size: number, turn: number, a: number) => {
    x.setTransform(Math.cos(turn), Math.sin(turn), -Math.sin(turn), Math.cos(turn), cx * w, cy * h);
    x.globalAlpha = a * alpha;
    x.drawImage(c, -size / 2, -size / 2, size, size);
  };
  put(m.flat, 0.5 + Math.sin(t * 0.05) * 0.03, 0.5 + Math.cos(t * 0.041) * 0.04, s * 1.14, 0, 1);
  if (mix) {
    put(m.spot, 0.2 + Math.sin(t * 0.07) * 0.14, 0.25 + Math.cos(t * 0.06) * 0.16, s * 1.15, t * 0.06 + 2.2, 0.85 * mix);
    put(m.spot, 0.82 + Math.cos(t * 0.05) * 0.12, 0.62 + Math.sin(t * 0.08) * 0.2, s * 1.05, -t * 0.075 + 4.1, 0.8 * mix);
    put(m.spot, 0.52 + Math.sin(t * 0.045 + 2) * 0.25, 0.95 + Math.cos(t * 0.055) * 0.12, s * 0.8, t * 0.09 + 0.7, 0.7 * mix);
  }
  x.setTransform(1, 0, 0, 1, 0, 0);
  x.globalAlpha = 1;
}
/** Un cuadro quieto, para la ventana pequeña y las muestras. */
export const softly = (src: () => string | null, blur: () => number, hue: () => number) => (cv: HTMLCanvasElement) => {
  let turn = 0;
  $effect(() => {
    const mine = ++turn, b = blur();
    melt(src(), b, hue()).then((m) => {
      if (mine !== turn) return;
      [cv.width, cv.height] = [240, Math.max(1, Math.round((240 * cv.clientHeight) / Math.max(1, cv.clientWidth)))];
      lay(cv.getContext("2d")!, m, 0, b, 1);
    });
  });
  return () => { turn++; };
};
