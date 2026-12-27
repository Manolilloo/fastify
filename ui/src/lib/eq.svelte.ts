// El ecualizador: lo que se ha puesto y lo que se manda. Mientras se arrastra se manda lo último, nunca una orden por píxel.
import { call } from "./api.svelte";

export const BANDS = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];
export const TOP = 12;
export type Preset = { id: string; name: string; custom: boolean; preamp: number; bands: number[] };
export type Equalizer = { enabled: boolean; preamp: number; bands: number[]; gain: number; presets: Preset[] };
/** `ready`: la lógica lo tiene; sin eso no se enseña ni el botón. `gone`: preajustes borrados que aún se pueden recuperar. */
export const eq = $state({ ready: false, enabled: false, preamp: 0, bands: BANDS.map(() => 0), gain: 0, presets: [] as Preset[], gone: [] as string[] });

const near = (a: number, b: number) => Math.abs(a - b) < 0.05;
/** Los suyos primero: son los que más usa. */
export const presets = () => { const all = eq.presets.filter((p) => !eq.gone.includes(p.id)); return [...all.filter((p) => p.custom), ...all.filter((p) => !p.custom)]; };
/** El que coincide con lo puesto. Se mira aquí y no en la respuesta: así cambia mientras se arrastra. */
export const current = () => presets().find((p) => near(p.preamp, eq.preamp) && p.bands.every((b, i) => near(b, eq.bands[i])));
/** Lo que baja el volumen, además del previo, para que lo que sube no distorsione. */
export const lowered = () => (eq.enabled ? Math.max(0, Math.round((eq.preamp - eq.gain) * 2) / 2) : 0);
/** De medio en medio decibelio, con el cero un poco pegajoso. */
const tidy = (v: number) => { const x = Math.max(-TOP, Math.min(TOP, v)); return Math.abs(x) < 0.45 ? 0 : Math.round(x * 2) / 2; };
export const db = (v: number) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v).toLocaleString("es", { maximumFractionDigits: 1 })}`;
export const hz = (f: number) => (f < 1000 ? `${f}` : `${f / 1000}k`);

let busy = false, timer = 0, dirty = false;
/** Todas las órdenes contestan con la vista entera. Lo que se esté moviendo ahora manda sobre lo que llegue. */
export function take(v: Equalizer | undefined) {
  if (!v) return;
  [eq.gain, eq.presets] = [v.gain, v.presets];
  if (!dirty) [eq.enabled, eq.preamp, eq.bands] = [v.enabled, v.preamp, v.bands];
  eq.ready = true;
}
export const loadEq = () => call<Equalizer>("equalizer").then(take).catch(() => {});
async function push() {
  timer = 0;
  [busy, dirty] = [true, false];
  const v = await call<Equalizer>("set_equalizer", { enabled: eq.enabled, preamp: eq.preamp, bands: [...eq.bands] }).catch(() => undefined);
  busy = false;
  take(v);
  if (dirty) send();
}
/** Como mucho una orden cada 50 ms, nunca dos a la vez, y siempre llega la última. */
function send() {
  dirty = true;
  if (!busy) timer ||= window.setTimeout(push, 50);
}
/** Antes de guardar un preajuste: que la lógica tenga lo que se ve. */
export async function sent() {
  while (busy || dirty) await new Promise((r) => setTimeout(r, 20));
}

/** Mover una banda (o el previo, con -1) lo enciende: quien la mueve quiere oírla. */
export function setBand(i: number, v: number) {
  const x = tidy(v);
  if (eq.enabled && (i < 0 ? eq.preamp : eq.bands[i]) === x) return;
  eq.enabled = true;
  if (i < 0) eq.preamp = x; else eq.bands[i] = x;
  send();
}
export const setOn = (on: boolean) => { eq.enabled = on; send(); };
export function usePreset(p: Preset) { [eq.enabled, eq.preamp, eq.bands] = [true, p.preamp, [...p.bands]]; send(); }
