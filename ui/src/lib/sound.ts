// Cómo sale el sonido de verdad. Solo se nombra Dolby Atmos cuando la lógica lo ha comprobado, y nunca se dice que lo lleva una canción que no lo lleva.
import { app } from "./api.svelte";

/** El archivo va sin tocar al equipo: ni el volumen ni el ecualizador de la app hacen nada. */
export const direct = () => !!app.sound?.playing?.direct;
export const DIRECT = "Va sin tocar a tu equipo: el volumen se cambia en él";

const LAYOUTS: Record<string, string> = { mono: "mono", stereo: "estéreo" };
const layout = (l: string) => LAYOUTS[l] ?? l.replace(/\(.*/, "");
const BY_WINDOWS: Record<string, string> = {
  atmos_headphones: "Dolby Atmos para auriculares", atmos_home_theater: "Dolby Atmos para tu equipo de cine", atmos_speakers: "Dolby Atmos para los altavoces",
  dts: "DTS", windows_sonic: "Windows Sonic", other: "un sonido espacial",
};
export function describe() {
  const p = app.sound?.playing, by = BY_WINDOWS[app.sound?.spatial ?? ""];
  if (p?.direct) return "Dolby Atmos, sin tocar hacia tu equipo. El volumen se cambia en él, y el ecualizador no actúa.";
  const song = !p ? "" : p.atmos ? `El archivo lleva Dolby Atmos y suena en ${layout(p.layout)}.` : `Lo que suena es ${layout(p.layout)}.`;
  const windows = by ? `Windows aplica ${by} a tu salida.` : app.sound?.spatial === "off" ? "Windows no aplica ninguno a tu salida. Se elige en su Configuración, en Sistema › Sonido." : "Windows no ha dicho si aplica alguno a tu salida.";
  // Repartida por la app: ya no es lo que traía el archivo.
  if (p && p.channels < 3 && (p.out_channels ?? 0) > 2) return `La canción es ${layout(p.layout)}; la app la reparte en 7.1 y ${by ?? "Windows"} la coloca a tu alrededor.`;
  return `${windows} ${song}`.trim();
}
/** Para la ficha de la canción en el modo cine. */
export const badge = () => { const p = app.sound?.playing; return !p?.atmos ? "" : p.direct ? "Dolby Atmos, sin tocar" : `Dolby Atmos, suena en ${layout(p.layout)}`; };
