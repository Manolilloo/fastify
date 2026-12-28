// Los mandos que usan a la vez la barra, el teclado y la ventana pequeña.
import { api, app, duration, position } from "./api.svelte";
import { together } from "./jam.svelte";
import { direct } from "./sound";

/** Hacia dónde se ha cambiado de canción: la portada nueva entra por ese lado. */
export const turn = { dir: 1 };
export const next = () => { turn.dir = 1; return api("next"); };
export const previous = () => { turn.dir = -1; setTimeout(() => (turn.dir = 1), 1500); return api("previous"); };
/** Con más gente, el orden es de todos: ni se mezcla ni se repite. */
export const fixed = together;
export const toggleShuffle = () => api("shuffle", { on: !app.player?.shuffle });
export const cycleRepeat = () => api("repeat", { mode: ({ off: "all", all: "one", one: "off" } as const)[app.player?.repeat ?? "off"] });
export const toggleMute = () => api("mute", { on: !app.player?.muted });
/** Al arrastrar llegan muchos valores seguidos: se manda el último cada 40 ms. */
let timer = 0, loud = 0;
export function setVolume(v: number) {
  if (!app.player || direct()) return;
  loud = app.player.volume = Math.max(0, Math.min(1, v));
  if (app.player.muted) toggleMute();
  timer ||= window.setTimeout(() => { timer = 0; api("volume", { value: loud }); }, 40);
}
export const jumpBy = (s: number) => api("seek", { ms: Math.round(Math.max(0, Math.min(duration() - 500, position() + s * 1000))) });
