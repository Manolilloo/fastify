// El menú flotante: uno solo para toda la app.
import type { Component } from "svelte";
import type { Icon } from "./icons";
import { phone } from "./device";
import { buzz } from "../movil/movil";
export type Op =
  | { t: string; icon?: Icon; cover?: { cover: string | null; name: string }; s?: string; on?: boolean; bad?: boolean; f?: () => void; inside?: () => Ops; keep?: () => Ops }
  | { p: string } | { sep: true } | { field: string; value?: string; lang?: string; icon?: Icon; done: (v: string) => void }
  | { part: Component };
export type Ops = (Op | false | null | undefined | "" | 0)[];
export type Open = { ops: Op[]; x: number; y: number; from: HTMLElement | null; up: boolean; anchored: boolean; aside: boolean };
let now = $state.raw<Open | null>(null);
export const menu = { get now() { return now; } };
export const clean = (ops: Ops) => ops.filter(Boolean) as Op[];
/** Lo abre pegado a un botón (`e` es un clic) o donde está el ratón (clic derecho). */
export function openMenu(ops: Ops, e: Event, o: { up?: boolean; el?: HTMLElement; /** Pegado al borde izquierdo, para no tapar lo que se está cambiando. */ aside?: boolean } = {}) {
  const el = o.el ?? (e.currentTarget as HTMLElement), m = e as MouseEvent;
  if (now?.from === el && e.type === "click") return closeMenu();
  const point = e.type === "contextmenu" && (m.clientX || m.clientY), q = el.getBoundingClientRect();
  if (phone && e.type === "contextmenu") buzz();
  now = { ops: clean(ops), from: el, up: !!o.up, aside: !!o.aside, anchored: !point, x: point ? m.clientX : q.right, y: point ? m.clientY : o.up ? q.top - 8 : q.bottom + 6 };
}
export function closeMenu() { now = null; }
