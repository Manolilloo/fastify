// Lo que cada uno personaliza. Se guarda en este ordenador y se aplica en todas partes a la vez.
import { phone } from "./device";
import { spring, type Entry, type Follow, type Look } from "./looks";
import type { Mood } from "./mood";

const DEFAULTS = {
  v: 6,
  /** El ambiente. Los que no son Cristal traen su propio fondo, y Muro («cartel») llena una pared con la portada (lib/mood). */
  mood: "cristal" as Mood,
  color: "cover" as "cover" | "fixed", hue: 255,
  /** El fondo: en movimiento, quieto o un color; cuánto se desenfoca y cuánto lo tapa el velo, de 0 a 1. */
  back: "vivo" as "vivo" | "quieto" | "solido", blur: 0.7, veil: 0.35,
  scale: 1, corners: 1, density: "normal" as "normal" | "compacta",
  search: "centro" as "centro" | "ancha", raised: true,
  /** Cuánto empuja la portada con los bajos de la canción, si con ella sube y baja la luz del fondo (a algunos les marea), si las portadas se inclinan y si el móvil da toquecitos. */
  beat: "suave" as "no" | "suave" | "normal" | "fuerte", flash: false, /** Las ondas de detrás de la portada, en el ordenador. */ waves: true, tilt: true, touch: true,
  motion: "equilibrado" as "sutil" | "equilibrado" | "expresivo", saver: false,
  /** En el móvil, cómo se ve la letra cuando se enciende. */
  verse: "una" as "una" | "toda",
  lyrics: (phone ? "una" : "toda") as "nada" | "una" | "toda", face: "normal" as "normal" | "ancha" | "serifa", size: 1, align: "centro" as "izquierda" | "centro",
  /** Cómo se enciende cada palabra, cómo se pasa de verso, cómo entran y cuánto rebota todo, de 0 a 2. */
  look: (phone ? "barrido" : "rebote") as Look, follow: (phone ? "cascada" : "muelle") as Follow, entry: "palabra" as Entry, bounce: 1, ink: "blanca" as "blanca" | "portada",
  /** Repartir el verso entre sus palabras cuando la letra solo dice cuándo empieza. */
  guess: !phone,
  /** Cómo suena el japonés y el coreano: debajo, sola (sin su escritura) o nada. */
  roman: "debajo" as "debajo" | "sola" | "no", furigana: true, /** Cuánto se desenfocan los versos que no tocan, de 0 a 1. */ haze: phone ? 0 : 0.5, breathe: true,
  /** Sin letra, o con ella quitada: un vinilo girando o la tarjeta. Y el videoclip mudo dentro de la tarjeta. */
  art: "vinilo" as "vinilo" | "carta", clip: true,
  /** En la barra, lo que queda en vez de lo que dura. */
  left: false,
  /** El panel de la derecha, fuera y dentro del modo cine. */
  side: true, sideCine: false,
  /** Partes de Inicio que no se quieren ver. */
  hide: [] as string[],
};
export type Prefs = typeof DEFAULTS;
const LOOK = ["mood", "color", "hue", "back", "blur", "veil", "scale", "corners", "density", "search", "raised"] as const;
const quiet = matchMedia("(prefers-reduced-motion: reduce)");

const read = (): Partial<Prefs> => {
  try {
    const p = JSON.parse(localStorage.getItem("prefs") ?? "{}");
    // Los del fondo de antes no valen para este.
    // La letra del modo cine pasa a ir centrada: quien la quiera a la izquierda la vuelve a poner.
    if (p.v === 2) Object.assign(p, { v: 3, align: "centro" });
    // El fondo es ahora la portada girando: con el velo de antes casi no se veía. Solo a quien no lo haya tocado.
    if (p.v === 3) Object.assign(p, { v: 4, veil: p.veil === 0.5 ? 0.35 : p.veil });
    // En el móvil el velo venía más oscuro que en el ordenador y apagaba los colores.
    if (p.v === 4) Object.assign(p, { v: 5, veil: phone && p.veil === 0.45 ? 0.35 : p.veil });
    // El latido venía demasiado fuerte, y difuminar era sí o no.
    if (p.v === 5) { Object.assign(p, { v: 6, beat: p.beat === "normal" ? "suave" : p.beat }, p.soft === false ? { haze: 0 } : {}); delete p.soft; if (!p.beat) delete p.beat; }
    // Un ambiente que ya no está.
    if (p.mood && !["cristal", "noche", "cartel"].includes(p.mood)) p.mood = "cristal";
    return p.v ? p : { color: p.color ?? "cover", hue: p.hue ?? 255, face: p.face ?? "normal", size: p.size ?? 1, density: p.density ?? "normal", motion: p.motion ?? "equilibrado", saver: !!p.saver, furigana: p.furigana ?? true };
  } catch { return {}; }
};
export const prefs = $state<Prefs>({ ...DEFAULTS, ...(quiet.matches ? { motion: "sutil" as const } : {}), ...read() });
quiet.addEventListener("change", () => (prefs.motion = quiet.matches ? "sutil" : "equilibrado"));
export const resetLook = () => { for (const k of LOOK) (prefs as Record<string, unknown>)[k] = DEFAULTS[k]; };

/** Las partes de Inicio que se pueden quitar. */
export const HOME: [string, string][] = [["buscado", "Buscado hace poco"], ["mezclas", "Mezclas"], ["porque", "Porque te gusta…"], ["mas", "Lo que más pones"], ["parati", "Canciones para descubrir"], ["nuevos", "Artistas y discos para descubrir"], ["otravez", "Para volver a oír"], ["artistas", "Tus artistas"], ["discos", "Tus discos"]];
export const showPart = (k: string, on: boolean) => (prefs.hide = on ? prefs.hide.filter((x) => x !== k) : [...prefs.hide, k]);

/** El fondo que toca de verdad: solo Cristal lleva la portada por detrás. */
export const backNow = () => (prefs.mood === "cristal" ? prefs.back : "solido");

const root = document.documentElement;
/** Todo se mide en «rem»: al crecer la ventana, crece la app entera y no solo los huecos. */
function fit() {
  // Un móvil no es una ventana encogida: se parte de su tamaño normal y solo se ajusta un poco a lo ancho que sea.
  if (phone) { root.style.fontSize = `${Math.round(16 * Math.max(0.9, Math.min(1.12, innerWidth / 400)) * prefs.scale * 2) / 2}px`; return; }
  const k = Math.max(0.94, Math.min(innerWidth / 1280, innerHeight / 780) ** 0.6);
  root.style.fontSize = `${Math.round(16 * Math.min(1.7, k) * prefs.scale * 2) / 2}px`;
}
/** Se llama una vez, desde App. */
export function applyPrefs() {
  addEventListener("resize", fit);
  $effect(() => {
    const all = JSON.stringify(prefs);
    try { localStorage.setItem("prefs", all); } catch { /* sin sitio: vale para esta sesión */ }
  });
  $effect.pre(fit);
  // Antes de que nadie mida: si no, la letra se colocaba con el tamaño y el tipo de antes y se iba de su sitio.
  $effect.pre(() => {
    Object.assign(root.dataset, { mov: prefs.motion, tipo: prefs.face, densidad: prefs.density, caja: prefs.search, alinea: prefs.align, roman: prefs.roman, fondo: backNow(), ambiente: prefs.mood, sigue: prefs.follow, entra: prefs.entry, tinta: prefs.ink });
    root.style.setProperty("--bote", String(prefs.bounce));
    root.style.setProperty("--muelle", spring(prefs.motion === "expresivo" ? prefs.bounce * 1.25 : prefs.bounce));
    root.style.setProperty("--velo", String(prefs.veil));
    root.style.setProperty("--cantada", String(prefs.size));
    root.style.setProperty("--redondo", String(prefs.corners));
    root.toggleAttribute("data-ahorro", prefs.saver);
    root.toggleAttribute("data-respira", prefs.breathe);
    root.toggleAttribute("data-relieve", prefs.raised);
    root.toggleAttribute("data-difumina", prefs.haze > 0 && !prefs.saver);
    root.style.setProperty("--bruma", prefs.haze.toFixed(2));
    root.toggleAttribute("data-destello", prefs.flash);
    root.classList.toggle("sinruby", !prefs.furigana);
  });
}

/** Tono y viveza de un «#rrggbb». La claridad la fija el estilo: así el texto siempre se lee. */
export function hueOf(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => { const c = parseInt(hex.slice(i, i + 2), 16) / 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; });
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b), m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b), s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const x = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, y = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return { h: ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360, c: Math.min(1, Math.hypot(x, y) / 0.1) };
}
let last = localStorage.getItem("tinte");
export function tint(color: string | null) {
  // Al abrir aún no hay portada: hasta que llegue, el último color y no un gris.
  color ??= last;
  if (color && color !== last) { last = color; try { localStorage.setItem("tinte", color); } catch { /* no pasa nada */ } }
  const { h, c } = prefs.color === "fixed" ? { h: prefs.hue, c: 0.9 } : color ? hueOf(color) : { h: 255, c: 0.18 };
  root.style.setProperty("--h", h.toFixed(1));
  root.style.setProperty("--c", c.toFixed(2));
}
