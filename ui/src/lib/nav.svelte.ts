// Ir, volver y recordar por dónde ibas.
import { smooth } from "./motion";

export type Name = "home" | "search" | "library" | "list" | "album" | "artist" | "downloads" | "import" | "settings";
/** Lo que ya se sabe de la pantalla (nombre, portada) mientras llega el resto. */
export type Hint = { title?: string; cover?: string | null; sub?: string; q?: string };
/** `data` es lo que la pantalla ya cargó: al volver sale sin esperas. */
export type Place = { n: number; name: Name; arg: string; y: number; hint: Hint; data?: unknown };

let n = 0, i = $state(0);
let stack = $state.raw<Place[]>([{ n: 0, name: "home", arg: "", y: 0, hint: {} }]);
export const nav = { get canBack() { return i > 0; } };
export const ui = $state({ music: false, queue: false, mini: "" as "" | "square" | "thin", rename: 0 });
export const here = () => stack[i];
export const isAt = (name: Name, arg = "") => here().name === name && here().arg === arg;

/** La zona que rueda. */
export const getView = () => document.getElementById("vista")!;
/** Vuelve a la altura en la que se dejó, en cuanto hay contenido para ello. */
let want = 0;
export function settle(start = false) {
  const v = getView();
  if (start) { want = here().y; v.scrollTop = 0; }
  if (want && v.scrollHeight - v.clientHeight >= want) { v.scrollTop = want; want = 0; }
}

/** La portada pulsada viaja hasta la cabecera de la pantalla nueva. La recoge Header. */
let flight: { rect: DOMRect; round: string; node: Node } | null = null;
export const land = () => { const f = flight; flight = null; return f; };

const leave = () => { here().y = want || getView().scrollTop; };
export function go(name: Name, arg: string | number = "", hint: Hint & { rename?: boolean } = {}, from?: Element | null) {
  arg = String(arg);
  ui.music = false;
  if (hint.rename) ui.rename = +arg;
  if (isAt(name, arg)) return hint.rename ? undefined : getView().scrollTo({ top: 0, behavior: smooth() });
  leave();
  const pic = from?.closest(".hoja,.ficha,.it,.fila,.ch")?.querySelector(".clara,.port,.cu"), img = pic?.querySelector("img,.sinport");
  flight = pic && img ? { rect: pic.getBoundingClientRect(), round: getComputedStyle(pic).borderRadius, node: img.cloneNode(true) } : null;
  stack = [...stack.slice(0, i + 1), { n: ++n, name, arg, y: 0, hint }];
  i = stack.length - 1;
  // De las pantallas muy de atrás solo se guarda el sitio.
  for (const p of stack.slice(0, -12)) p.data = undefined;
}
export function back() {
  if (ui.music) return void (ui.music = false);
  if (!i) return go("home");
  leave();
  flight = null;
  i--;
}
export function forward() {
  if (i < stack.length - 1) { leave(); flight = null; i++; }
}
