// El ecualizador: lo que se ha puesto y lo que se manda. Mientras se arrastra se manda lo último, nunca una orden por píxel.
import { call } from "./api.svelte";

export const BANDS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
export const TOP = 12;
export type Preset = { id: string; name: string; own: boolean; preamp: number; bands: number[] };
export type Equalizer = { on: boolean; preamp: number; bands: number[]; presets: Preset[] };
/** `ready`: la lógica lo tiene. Sin eso no se enseña ni el botón. */
export const eq = $state({ ready: false, on: false, preamp: 0, bands: BANDS.map(() => 0), presets: [] as Preset[] });

const near = (a: number, b: number) => Math.abs(a - b) < 0.05;
/** El preajuste que coincide con lo que hay puesto. */
export const current = () => eq.presets.find((p) => near(p.preamp, eq.preamp) && p.bands.every((b, i) => near(b, eq.bands[i])));
/** De medio en medio decibelio, con el cero un poco pegajoso. */
export const tidy = (v: number) => { const x = Math.max(-TOP, Math.min(TOP, v)); return Math.abs(x) < 0.45 ? 0 : Math.round(x * 2) / 2; };
export const db = (v: number) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v).toLocaleString("es", { maximumFractionDigits: 1 })}`;
export const hz = (f: number) => (f < 1000 ? `${f}` : `${f / 1000}k`);

let busy = false, again = false, timer = 0;
export async function loadEq() {
  if (busy || timer) return;
  try { Object.assign(eq, await call<Equalizer>("equalizer"), { ready: true }); } catch { eq.ready = false; }
}
async function push() {
  timer = 0;
  if (busy) { again = true; return; }
  busy = true;
  try { await call("set_equalizer", { on: eq.on, preamp: eq.preamp, bands: [...eq.bands] }); } catch { /* al soltar se vuelve a mandar */ }
  busy = false;
  if (again) { again = false; send(); }
}
/** Como mucho una orden cada 50 ms, y siempre la última. */
export const send = () => { timer ||= window.setTimeout(push, 50); };

export function setBand(i: number, v: number) {
  const x = tidy(v);
  if (!eq.on) eq.on = true;
  else if ((i < 0 ? eq.preamp : eq.bands[i]) === x) return;
  if (i < 0) eq.preamp = x; else eq.bands[i] = x;
  send();
}
export const setOn = (on: boolean) => { eq.on = on; send(); };
export function usePreset(p: Preset) { [eq.on, eq.preamp, eq.bands] = [true, p.preamp, [...p.bands]]; send(); }
