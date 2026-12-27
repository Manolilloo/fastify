// Los mandos que usan a la vez la barra, el teclado y la ventana pequeña.
import { api, app, duration, position } from "./api.svelte";

export const toggleShuffle = () => api("shuffle", { on: !app.player?.shuffle });
export const cycleRepeat = () => api("repeat", { mode: ({ off: "all", all: "one", one: "off" } as const)[app.player?.repeat ?? "off"] });
export const toggleMute = () => api("mute", { on: !app.player?.muted });
/** Al arrastrar llegan muchos valores seguidos: se manda el último cada 40 ms. */
let timer = 0, next = 0;
export function setVolume(v: number) {
  if (!app.player) return;
  next = app.player.volume = Math.max(0, Math.min(1, v));
  if (app.player.muted) toggleMute();
  timer ||= window.setTimeout(() => { timer = 0; api("volume", { value: next }); }, 40);
}
export const jumpBy = (s: number) => api("seek", { ms: Math.round(Math.max(0, Math.min(duration() - 500, position() + s * 1000))) });
