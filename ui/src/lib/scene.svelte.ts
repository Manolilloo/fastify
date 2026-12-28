// De qué portada sale el fondo: la de la pantalla abierta, la que suena o, sin nada, la última que se escuchó.
import { app, call, colorOf, coverOf, now } from "./api.svelte";
import { ui } from "./nav.svelte";

export const scene = $state({ page: null as string | null, spare: null as string | null });
/** Lo que se ve en el videoclip del modo cine: un fotograma pequeño cada pocos segundos y su color. Mientras lo haya, manda sobre la portada. */
type Film = { song: number; frame: HTMLCanvasElement; color: string | null };
let shown = $state.raw<Film | null>(null);
export const film = { get now() { return shown; }, set now(f: Film | null) { shown = f; } };
export const sceneFilm = () => (ui.music && film.now?.song === now()?.id ? film.now : null);
let owner = {};
/** Pinta el fondo con la portada de una pantalla. Al irse solo quita la suya: la siguiente puede haber llegado antes, y hasta con la misma portada. */
export const paint = (cover: string | null) => { const mine = (owner = {}); scene.page = cover; return () => { if (owner === mine) scene.page = null; }; };
export const sceneCover = () => {
  const t = now(), mine = t ? coverOf(t, true) : null;
  return ui.music || ui.mini ? mine : (scene.page ?? mine ?? scene.spare);
};
export const sceneColor = () => {
  const f = sceneFilm();
  if (f?.color) return f.color;
  const c = sceneCover(), t = now();
  return c ? ((t && c === coverOf(t, true) ? colorOf(t) : null) ?? app.colors[c] ?? null) : null;
};
/** El color puede faltar la primera vez: se pide y llega con el evento «colors». */
export function askColor(cover: string | null) {
  if (!cover || app.colors[cover] || cover.startsWith("http://cover.")) return;
  call<Record<string, string>>("colors", { covers: [cover] }).then((c) => Object.assign(app.colors, c)).catch(() => {});
}
