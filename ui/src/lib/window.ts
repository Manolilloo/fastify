// La ventana de verdad: sus botones y su versión pequeña. Fuera de la app (en un navegador) no hacen nada.
import { invoke } from "@tauri-apps/api/core";
import { calm } from "./motion";
import { ui } from "./nav.svelte";
import { phone } from "./device";
import { phoneMusic } from "../movil/movil";

export const win = (action: "minimize" | "maximize" | "close" | "drag" | "fill" | "unfill") => { if (!phone) invoke("window", { action }).catch(() => {}); };
/** Las franjas de arriba mueven la ventana, como su barra de título; dos pulsaciones la maximizan. A pantalla completa no hay nada que mover. */
export const grab = (e: PointerEvent) => { if (!e.button && e.detail < 2 && !ui.full) win("drag"); };
export const widen = () => { if (!ui.full) win("maximize"); };
/** Pantalla completa, solo en el modo cine. */
export function setFull(on: boolean) {
  if (ui.full === on) return;
  ui.full = on;
  win(on ? "fill" : "unfill");
}
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
let busy = false;
/** «square» y «thin» la reducen y la dejan siempre encima; vacío la devuelve a su sitio. */
export async function setMini(shape: typeof ui.mini) {
  if (busy || shape === ui.mini) return;
  busy = true;
  // La ventana cambia de tamaño de golpe: se hace con todo fundido, para no ver la app aplastada.
  const fade = (a: number, b: number, ms: number) => document.body.animate([{ opacity: a }, { opacity: b }], { duration: calm() ? 60 : ms, easing: "ease-out", fill: "forwards" });
  const out = fade(1, 0, 120);
  await wait(calm() ? 60 : 130);
  [ui.music, ui.queue, ui.eq] = [false, false, false];
  const w = innerWidth;
  await invoke("mini", { shape: shape || null }).catch(() => {});
  ui.mini = shape;
  for (let i = 0; i < 12 && innerWidth === w; i++) await wait(16);
  await wait(50);
  const back = fade(0, 1, 220);
  out.cancel();
  setTimeout(() => back.cancel(), 240);
  busy = false;
}
export const pickFolder = () => phone ? phoneMusic() : invoke<string | null>("pick_folder").catch(() => null);
