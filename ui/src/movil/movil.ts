// Lo que cambia cuando Fastify va en un móvil. En la versión de escritorio `phone` es falso y todo esto desaparece al compilar.
import { closeMenu, menu } from "../lib/menu.svelte";
import { EASE, onlost } from "../lib/motion";
import { back, nav, ui } from "../lib/nav.svelte";
import { phone } from "../lib/device";
import { next, previous } from "../lib/player";
import { prefs } from "../lib/prefs.svelte";
import { sheet } from "../lib/sheets.svelte";

/** Lo que ofrece `MainActivity.kt`. */
type Bridge = { margenes: () => string; vibra: (kind: string) => void; pideMusica: () => void };
const android = () => (window as unknown as { Movil?: Bridge }).Movil;
/** Un toque en la mano: `largo` al dejar pulsado o coger una fila, `tic` en cada paso de algo que corre, `toma` al agarrar, `si` al confirmar y `paso` al cambiar de canción. */
export type Touch = "largo" | "tic" | "toma" | "si" | "paso";
export const buzz = (kind: Touch = "largo") => { if (phone && (prefs.touch || kind === "largo")) android()?.vibra(kind); };

let asked: ((path: string | null) => void) | null = null;
/** Pide permiso para leer la música del móvil y dice en qué carpeta está. */
export const phoneMusic = () => new Promise<string | null>((r) => { const a = android(); if (!a) return r(null); asked = r; a.pideMusica(); });

/** El botón atrás de Android quita lo de más arriba. Falso si no queda nada: entonces se sale de la app. */
function up() {
  const d = [...document.querySelectorAll<HTMLDialogElement>("dialog[open]")].pop();
  if (d) d.dispatchEvent(new Event("cancel", { cancelable: true }));
  else if (menu.now) closeMenu();
  else if (sheet.open) sheet.open = "";
  else if (ui.eq || ui.queue || ui.side) [ui.eq, ui.queue, ui.side] = [false, false, false];
  else if (ui.music || nav.canBack) back();
  else return false;
  return true;
}
/** Lo que tapan la barra de estado, la de gestos y el teclado, en píxeles. */
function margins(t: string) {
  const [top, bottom, keys] = t.split(",").map(Number);
  const root = document.documentElement;
  root.style.setProperty("--sup", `${top}px`);
  root.style.setProperty("--inf", `${bottom}px`);
  root.style.setProperty("--tecla", `${keys}px`);
  root.toggleAttribute("data-tecla", keys > 0);
}
export function startPhone() {
  Object.assign(window, { movil: { atras: up, margenes: margins, musica: (p: string) => { asked?.(p || null); asked = null; } } });
  addEventListener("focusin", () => setTimeout(() => { if (document.documentElement.hasAttribute("data-tecla")) (document.activeElement as HTMLElement).scrollIntoView({ block: "center", behavior: "smooth" }); }, 350));
  margins(android()?.margenes() ?? "0,0,0");
}

/** Pasar de canción con el dedo: lo que suena se va con él, y al soltar vuelve a su sitio ya con la siguiente. */
export const slideSong = (what: () => (HTMLElement | null)[]) => { let over = false; return (dx: number, end: boolean, vel: number) => {
  const l = what().filter((e) => e !== null), far = Math.abs(dx) > 70;
  // Se nota en la mano cuándo ya va a cambiar si se suelta.
  if (!end && far !== over) { over = far; buzz(far ? "toma" : "tic"); }
  if (end) over = false;
  if (!end) { for (const e of l) e.style.translate = `${dx * 0.7}px`; return; }
  if (far || Math.abs(vel) > 450) { buzz("paso"); (dx < 0 ? next : previous)(); }
  for (const e of l) { const from = e.style.translate; e.style.translate = ""; e.animate([{ translate: from }, { translate: "0px" }], { duration: 420, easing: EASE }); }
}; };

/** Una hoja se cierra tirando de su cabecera hacia abajo. Va pegada al dedo y, al soltarla, sigue desde donde está. */
export const pull = (close: () => void) => (head: HTMLElement) => {
  const down = (e: PointerEvent) => {
    if ((e.target as Element).closest("button,input,[role=switch]")) return;
    const box = head.closest<HTMLElement>("aside")!, y0 = e.clientY;
    let y = 0, vel = 0, t = e.timeStamp, last = y0;
    head.setPointerCapture(e.pointerId);
    box.style.transition = "none";
    const move = (e: PointerEvent) => {
      const dt = Math.max(1, e.timeStamp - t);
      vel = vel * 0.4 + ((e.clientY - last) / dt) * 0.6;
      [t, last, y] = [e.timeStamp, e.clientY, Math.max(0, e.clientY - y0)];
      box.style.transform = `translateY(${y}px)`;
    };
    const end = () => {
      head.removeEventListener("pointermove", move);
      // Se lee para que el navegador parta de aquí y no de donde estaba al empezar.
      void box.offsetHeight;
      box.style.transition = box.style.transform = "";
      if (y > box.offsetHeight * 0.3 || (vel > 0.5 && y > 20)) close();
    };
    head.addEventListener("pointermove", move);
    onlost(head, end);
  };
  head.addEventListener("pointerdown", down);
  return () => head.removeEventListener("pointerdown", down);
};
