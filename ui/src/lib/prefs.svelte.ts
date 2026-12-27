// Lo que cada uno personaliza. Se guarda en este ordenador y se aplica en todas partes a la vez.
const DEFAULTS = {
  color: "cover" as "cover" | "fixed", hue: 255,
  /** Cuánto tapa el velo (0 a 1) y cuánto se marca el acanalado. */
  veil: 0.62, relief: 0.38,
  face: "normal" as "normal" | "ancha" | "serifa", size: 1, density: "normal" as "normal" | "compacta",
  motion: "equilibrado" as "sutil" | "equilibrado" | "expresivo", saver: false,
  furigana: true, latin: true, lyrics: "una" as "nada" | "una" | "toda", panel: "tira" as "tira" | "fijo" | "oculto",
};
export type Prefs = typeof DEFAULTS;
const LOOK = ["color", "hue", "veil", "relief", "face", "size", "density"] as const;
const quiet = matchMedia("(prefers-reduced-motion: reduce)");

const read = (): Partial<Prefs> => { try { return JSON.parse(localStorage.getItem("prefs") ?? "{}"); } catch { return {}; } };
export const prefs = $state<Prefs>({ ...DEFAULTS, ...(quiet.matches ? { motion: "sutil" as const } : {}), ...read() });
quiet.addEventListener("change", () => (prefs.motion = quiet.matches ? "sutil" : "equilibrado"));
export const resetLook = () => { for (const k of LOOK) (prefs as Record<string, unknown>)[k] = DEFAULTS[k]; };

const root = document.documentElement;
/** Se llama una vez, desde App. */
export function applyPrefs() {
  $effect(() => {
    const all = JSON.stringify(prefs);
    try { localStorage.setItem("prefs", all); } catch { /* sin sitio: vale para esta sesión */ }
  });
  $effect(() => {
    Object.assign(root.dataset, { mov: prefs.motion, tipo: prefs.face, densidad: prefs.density, letra: prefs.lyrics });
    root.style.setProperty("--velo", String(prefs.veil));
    root.style.setProperty("--cantada", String(prefs.size));
    root.toggleAttribute("data-ahorro", prefs.saver);
    root.classList.toggle("sinruby", !prefs.furigana);
    root.classList.toggle("sinlat", !prefs.latin);
    root.classList.toggle("con-letra", prefs.lyrics === "toda");
  });
}

/** Tono y viveza de un «#rrggbb». La claridad la fija el estilo: así el texto siempre se lee. */
export function hueOf(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => { const c = parseInt(hex.slice(i, i + 2), 16) / 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; });
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b), m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b), s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const x = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, y = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return { h: ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360, c: Math.min(1, Math.hypot(x, y) / 0.1) };
}
export function tint(color: string | null) {
  const { h, c } = prefs.color === "fixed" ? { h: prefs.hue, c: 0.9 } : color ? hueOf(color) : { h: 255, c: 0.18 };
  root.style.setProperty("--h", h.toFixed(1));
  root.style.setProperty("--c", c.toFixed(2));
}
