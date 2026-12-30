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
