// El oído de las letras: escuchar la canción para saber cuándo empieza cada palabra. Solo en ordenadores.
import { api, call } from "./api.svelte";
import type { Ear } from "./types";

export const ear = $state({ now: null as Ear | null });
export const loadEar = () => call<Ear>("ear").then((v) => { ear.now = v; }, () => {});
export async function setEar(on: boolean) {
  // El interruptor contesta ya; si no se puede, vuelve a su sitio.
  if (ear.now) ear.now = { ...ear.now, on };
  const v = await api<Ear>("set_ear", { on });
  if (v) ear.now = v; else loadEar();
}
/** Qué se cuenta debajo del interruptor. */
export function earSays(e: Ear) {
  if (e.on && e.state === "downloading") return `Bajando la pieza que escucha: ${e.percent} %.`;
  if (e.on && e.state === "failed") return `No se ha podido bajar la pieza: ${e.problem ?? "sin conexión"}.`;
  return "Escucha la canción en este ordenador y pone cada palabra justo cuando se canta. Tarda unos segundos por canción, sin quitar sitio a lo demás, y no manda nada fuera." + (e.on ? "" : " Al encenderlo baja una pieza de 31 MB, una sola vez.");
}

/** Megas, con las palabras de siempre. */
export const gb = (mb: number) => (mb < 1000 ? `${mb} MB` : `${(mb / 1000).toLocaleString("es", { minimumFractionDigits: 1, maximumFractionDigits: 1 })} GB`);
export async function setFine(on: boolean) {
  if (ear.now) ear.now = { ...ear.now, fine: { ...ear.now.fine, on } };
  const v = await api<Ear>("set_ear_fine", { on });
  if (v) ear.now = v; else loadEar();
}
export async function forgetFine() {
  const v = await api<Ear>("forget_ear_fine");
  if (v) ear.now = v; else loadEar();
}
/** Qué se cuenta de la máxima precisión. `playing`: la canción que suena. */
export function fineSays({ fine: f }: Ear, playing?: number) {
  if (!f.available) return `Necesita una gráfica con 6 GB de memoria, y ${f.gpu ? `la tuya (${f.gpu}) no llega` : "aquí no hay ninguna"}.`;
  if (f.on && f.state === "failed") return `No ha funcionado: ${f.problem ?? "sin conexión"}.`;
  if (f.on && f.state === "downloading" && f.kept_mb < f.size_mb) return `Bajando: ${f.percent} % de ${gb(f.size_mb)}. Puedes seguir usando la app.`;
  if (!f.on && f.kept_mb > 0 && f.kept_mb < f.size_mb) return `En pausa: ${gb(f.kept_mb)} de ${gb(f.size_mb)}.`;
  if (f.on && f.song !== null) return f.song === playing ? "Preparando la canción que suena." : "Preparando una canción de la cola.";
  if (f.on && f.waiting) return "Esperando a que salgas de la pantalla completa.";
  return "Aparta la voz de la música antes de escucharla, y así clava más palabras." + (f.kept_mb ? "" : ` Usa la gráfica y ocupa ${gb(f.size_mb)}.`);
}
