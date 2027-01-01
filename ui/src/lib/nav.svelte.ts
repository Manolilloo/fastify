// Ir, volver y recordar por dónde ibas. No es un historial: es el camino desde Inicio, y volver sube un escalón.
import { smooth } from "./motion";
import { takeOff } from "./flight";
import { phone } from "./device";

export type Name = "home" | "search" | "library" | "list" | "album" | "artist" | "song" | "outside" | "downloads" | "import" | "settings" | "friends" | "report";
/** Lo que ya se sabe de la pantalla (nombre, portada) mientras llega el resto. */
export type Hint = { title?: string; cover?: string | null; sub?: string; q?: string; tab?: string; item?: unknown };
/** `data` es lo que la pantalla ya cargó: al volver sale sin esperas. */
export type Place = { n: number; name: Name; arg: string; y: number; hint: Hint; data?: unknown };

let n = 0;
let path = $state.raw<Place[]>([{ n: 0, name: "home", arg: "", y: 0, hint: {} }]);
/** Lo que se ha dejado al volver, para «adelante». */
let ahead: Place[] = [];
/** Estas cuelgan siempre de Inicio; lo demás, de donde se abrió. */
const ROOTS = new Set<Name>(["search", "library", "settings", "friends", "report"]);
export const nav = {
  get canBack() { return path.length > 1; },
  /** De qué sección cuelga lo que se ve. */
  get root(): Name { return ROOTS.has(path[1]?.name) ? path[1].name : "home"; },
  turned: 1,
};
export const ui = $state({ music: false, full: false, queue: false, eq: false, side: false, mini: "" as "" | "square" | "thin", rename: 0, panel: false });
export const here = () => path[path.length - 1];
export const isAt = (name: Name, arg = "") => here().name === name && here().arg === arg;
export const placeKey = (name: Name, arg: string | number) => `${name}:${arg}`;

/** La zona que rueda. */
export const getView = () => { const v = document.querySelectorAll<HTMLElement>("#vista"); return v[v.length - 1]; };
/** Vuelve a la altura en la que se dejó, en cuanto hay contenido para ello. */
let want = 0;
export function settle(start = false) {
  const v = getView();
  if (start) { want = here().y; v.scrollTop = 0; }
  if (want && v.scrollHeight - v.clientHeight >= want) { v.scrollTop = want; want = 0; }
}

const leave = () => { here().y = want || getView().scrollTop; };
export function go(name: Name, arg: string | number = "", hint: Hint & { rename?: boolean } = {}, from?: Element | null) {
  arg = String(arg);
  ui.music = false;
  // En el móvil las hojas tapan la pantalla: al ir a otra, se quitan.
  if (phone) [ui.queue, ui.eq, ui.side] = [false, false, false];
  if (hint.rename) ui.rename = +arg;
  if (isAt(name, arg)) return hint.rename ? undefined : getView().scrollTo({ top: 0, behavior: smooth() });
  leave();
  takeOff(from?.closest("[data-vuela]")?.querySelector(".frente"));
  const p: Place = { n: ++n, name, arg, y: 0, hint }, old = path.findIndex((x) => x.name === name && x.arg === arg);
  nav.turned = 1;
  ahead = [];
  // Nunca dos veces la misma: si ya está en el camino, se vuelve a ella.
  if (old >= 0) path = [...path.slice(0, old), { ...path[old], n: p.n, y: 0, hint: { ...path[old].hint, ...hint } }];
  else if (name === "library" && here().name === "library") path = [...path.slice(0, -1), p];
  // Un apartado de Ajustes cuelga de Ajustes.
  else if (ROOTS.has(name) && !(phone && name === "settings" && arg)) path = [path[0], p];
  else path = [...path, p];
  // De las pantallas muy de atrás solo se guarda el sitio.
  for (const x of path.slice(1, -10)) x.data = undefined;
}
export function back() {
  if (ui.music) return void (ui.music = false);
  if (path.length < 2) return getView().scrollTo({ top: 0, behavior: smooth() });
  leave();
  takeOff(getView().querySelector(".portico .frente"), placeKey(here().name, here().arg));
  ahead.push(here());
  nav.turned = -1;
  // Siempre una pantalla nueva: la que se estaba yendo no se reaprovecha a medias.
  path = [...path.slice(0, -2), { ...path[path.length - 2], n: ++n }];
}
export function forward() {
  const p = ahead.pop();
  if (!p || ui.music) return;
  leave();
  nav.turned = 1;
  path = [...path, { ...p, n: ++n }];
}
