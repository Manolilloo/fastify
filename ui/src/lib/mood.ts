// Los tres ambientes. Lo que cada uno fija no toca lo que se haya elegido para Cristal: al volver, sigue como estaba.
import { calm } from "./motion";
import { prefs } from "./prefs.svelte";

export type Mood = "cristal" | "noche" | "cartel";
export const MOODS: [Mood, string, string][] = [
  ["cristal", "Cristal", "La portada, fundida por detrás"],
  ["noche", "Noche", "Negro puro: solo brillan la portada y la letra"],
  ["cartel", "Muro", "Una pared llena de la portada, y el título en grande"],
];
/** El cambio se funde entero, como al encender otra luz. */
export function setMood(k: Mood) {
  if (k === prefs.mood) return;
  const put = () => { prefs.mood = k; };
  if (calm() || prefs.saver || !document.startViewTransition) return put();
  document.documentElement.dataset.cambia = "";
  document.startViewTransition(async () => { put(); await new Promise((r) => setTimeout(r, 30)); }).finished.finally(() => delete document.documentElement.dataset.cambia);
}
