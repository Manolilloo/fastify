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
const SIDE = 256;
/** `blur` de 0 (se reconoce la portada) a 1 (solo colores). */
export async function melt(src: string | HTMLCanvasElement | null, blur: number, hue: number): Promise<Melt> {
  const img = typeof src === "string" ? await photo(src) : src, side = blur < 0.3 ? 480 : SIDE, [flat, x] = board(side, side);
  if (img) {
    // Ampliada: así no asoman ni el marco ni los textos del borde.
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
  // Lo muy claro se baja aquí: el texto blanco se lee igual sobre una portada blanca que sobre una negra.
  x.globalCompositeOperation = "multiply";
  x.fillStyle = "rgb(146 146 146)";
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
/** Los segundos que tarda la portada en dar una vuelta. */
const LAP = 110;
/** Coloca la portada en `t` segundos: gira entera, muy despacio, y encima otra mancha suya gira al revés para que nunca se repita igual. */
export function lay(x: CanvasRenderingContext2D, m: Melt, t: number, blur: number, alpha: number) {
  const { width: w, height: h } = x.canvas, mix = Math.max(0, Math.min(1, (blur - 0.3) / 0.3)), a = (t / LAP) * Math.PI * 2;
  const put = (c: HTMLCanvasElement, cx: number, cy: number, size: number, turn: number, a: number) => {
    x.setTransform(Math.cos(turn), Math.sin(turn), -Math.sin(turn), Math.cos(turn), cx, cy);
    x.globalAlpha = a * alpha;
    x.drawImage(c, -size / 2, -size / 2, size, size);
  };
  // La diagonal: así ninguna esquina se queda sin cubrir, gire como gire.
  const all = Math.hypot(w, h) * 1.02;
  put(m.flat, w / 2, h / 2, all, a, 1);
  if (mix) {
    put(m.spot, w * (0.78 + Math.cos(a * 1.7) * 0.1), h * (0.3 + Math.sin(a * 1.3) * 0.2), all * 0.78, 2.4 - a * 1.4, 0.9 * mix);
    put(m.spot, w * (0.16 + Math.sin(a * 1.2) * 0.1), h * (0.86 + Math.cos(a * 1.6) * 0.14), all * 0.62, 4.4 - a * 1.1, 0.75 * mix);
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
