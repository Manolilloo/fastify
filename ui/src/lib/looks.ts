// Las formas de ver cantar: cómo se enciende cada palabra, cómo se pasa de un verso a otro y cómo entran. El aspecto está en styles/11-letras.css.

/** El nombre va cortado en trozos: cada uno se enciende como si fuera una palabra, y así el botón enseña lo que hace. */
export const LOOKS = [
  ["barrido", "Ba|rri|do"], ["rebote", "Re|bo|te"], ["pelota", "Pe|lo|ta"], ["ola", "O|la"], ["gelatina", "Ge|la|ti|na"],
  ["impacto", "Im|pac|to"], ["neon", "Ne|ón"], ["marcador", "Mar|ca|dor"], ["colores", "Co|lo|res"], ["contorno", "Con|tor|no"],
  ["foco", "Fo|co"], ["maquina", "Má|qui|na"], ["relieve", "Re|lie|ve"], ["eco", "E|co"], ["limpio", "Lim|pio"],
] as const;
export const FOLLOWS = [
  ["muelle", "Muelle"], ["cascada", "Cascada"], ["bloque", "En bloque"], ["rueda", "Rueda"], ["hondo", "Profundidad"], ["arco", "Arco"], ["seco", "Al instante"],
] as const;
export const ENTRIES = [
  ["palabra", "Palabra a palabra"], ["caida", "Caída"], ["zoom", "Zoom"], ["giro", "Persiana"], ["cruce", "Cruce"], ["niebla", "Niebla"], ["sube", "Subida"],
] as const;
export type Look = (typeof LOOKS)[number][0];
export type Follow = (typeof FOLLOWS)[number][0];
export type Entry = (typeof ENTRIES)[number][0];

/** Un muelle escrito como curva de CSS: a más rebote, más veces se pasa antes de pararse. Al ser una transición, se redirige a mitad sin saltos. */
export function spring(bounce: number) {
  const z = Math.max(0.3, 1 - 0.35 * bounce), w = 5.5 / z, d = w * Math.sqrt(Math.max(0, 1 - z * z)), n = 32;
  const at = (t: number) => 1 - Math.exp(-5.5 * t) * (d < 0.01 ? 1 + 5.5 * t : Math.cos(d * t) + (5.5 / d) * Math.sin(d * t));
  return `linear(${Array.from({ length: n + 1 }, (_, i) => (i === n ? "1" : at(i / n).toFixed(4))).join(",")})`;
}
