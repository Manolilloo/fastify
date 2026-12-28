// La portada que viaja de una pantalla a otra, de ida y de vuelta. Persigue a su sitio de verdad en cada fotograma: aunque la página se mueva, aterriza justo encima.
import { phone } from "./device";
import { calm, hold, Spring } from "./motion";

type Cargo = { x: number; y: number; w: number; r: number; node: Node; key: string };
let cargo: Cargo | null = null, flying: { n: HTMLElement; dest: HTMLElement; end: () => void } | null = null;

export function takeOff(pic: Element | null | undefined, key = "") {
  cargo = null;
  // Si sale antes de haber aterrizado, sale desde donde va.
  const src = flying && (flying.dest === pic || !pic?.checkVisibility({ visibilityProperty: true })) ? flying.n : pic, img = pic?.querySelector(".cuatro,img,.sinport");
  if (src && img && !calm()) {
    const q = src.getBoundingClientRect();
    if (q.width > 8 && q.bottom > 0 && q.top < innerHeight) cargo = { x: q.left, y: q.top, w: q.width, r: (parseFloat(getComputedStyle(pic!).borderTopLeftRadius) || 0) * (q.width / (pic as HTMLElement).offsetWidth || 1), node: img.cloneNode(true), key };
    // Se ve ya en el primer fotograma, y la de debajo no se queda repetida.
    for (const i of cargo ? [cargo.node as Element, ...(cargo.node as Element).children] : []) if (i instanceof HTMLImageElement) { i.decoding = "sync"; i.loading = "eager"; }
    if (cargo && pic!.closest("#vista")) (pic as HTMLElement).style.visibility = "hidden";
  }
  flying?.end();
}
/** Para la cabecera de la pantalla nueva. */
export const arrive = (dest: HTMLElement) => { if (cargo && !cargo.key) land(dest); return () => { if (flying?.dest === dest) flying.end(); }; };
/** Al volver: busca la ficha de donde salió. */
export function arriveBack(view: Element) {
  if (!cargo?.key) return;
  const key = CSS.escape(cargo.key), dest = [...view.querySelectorAll<HTMLElement>(`[data-lugar="${key}"] .frente`)].find((e) => { const q = e.getBoundingClientRect(); return q.width && q.bottom > 40 && q.top < innerHeight - 60 && q.left < innerWidth; });
  if (dest) land(dest);
  cargo = null;
}
function land(dest: HTMLElement) {
  const f = cargo!, n = document.createElement("div"), size = Math.max(f.w, dest.offsetWidth);
  cargo = null;
  if (!dest.offsetWidth) return;
  const round = parseFloat(getComputedStyle(dest).borderTopLeftRadius) || 0, circle = getComputedStyle(dest).borderTopLeftRadius.endsWith("%");
  n.className = "vuelo";
  n.style.width = n.style.height = `${size}px`;
  n.append(f.node);
  document.body.append(n);
  dest.style.visibility = "hidden";
  /** Lo que le queda por recorrer, en píxeles: con menos de medio ya ha llegado, y no se espera a que el muelle se duerma. */
  const left = (q: DOMRect, p: number) => Math.abs(1 - p) * Math.max(Math.abs(q.left - f.x), Math.abs(q.top - f.y), Math.abs(q.width - f.w));
  const put = (p: number) => {
    const q = dest.getBoundingClientRect(), w = f.w + (q.width - f.w) * p, k = w / size;
    n.style.transform = `translate3d(${f.x + (q.left - f.x) * p}px,${f.y + (q.top - f.y) * p}px,0) scale(${k})`;
    n.style.borderRadius = `${(f.r + ((circle ? q.width / 2 : round) - f.r) * p) / k}px`;
    if (p === 1 || (p > 0 && left(q, p) < 0.5)) end(true);
  };
  const s = phone ? null : new Spring(0, put, { resp: 0.38, eps: 0.0008 });
  // Al posarse se funde sobre la de verdad: el texto y las sombras que esa lleva encima no saltan.
  const end = (soft = false) => {
    if (flying?.n !== n) return;
    flying = null;
    s?.stop();
    dest.style.visibility = "";
    if (soft) n.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 180, easing: "ease-out", fill: "forwards" }).finished.finally(() => n.remove());
    else n.remove();
  };
  flying = { n, dest, end };
  if (!s) {
    // En el móvil el viaje se da entero a la gráfica: perseguir el sitio obligaría a recolocar la página en cada fotograma.
    const q = dest.getBoundingClientRect(), to = q.width / size, free = hold();
    n.style.borderRadius = `${(circle ? q.width / 2 : round) / to}px`;
    n.style.transform = `translate3d(${q.left}px,${q.top}px,0) scale(${to})`;
    n.animate([{ transform: `translate3d(${f.x}px,${f.y}px,0) scale(${f.w / size})` }, { transform: n.style.transform }], { duration: 340, easing: "cubic-bezier(.3,.9,.25,1)" }).finished.then(() => end(true), () => {}).finally(free);
    return;
  }
  // Ya en su sitio de salida antes del primer fotograma.
  put(0);
  s.to(1);
}
