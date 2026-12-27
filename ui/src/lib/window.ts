// La ventana de verdad: sus botones y su versión pequeña. Fuera de la app (en un navegador) no hacen nada.
import { invoke } from "@tauri-apps/api/core";
import { ui } from "./nav.svelte";

export const win = (action: "minimize" | "maximize" | "close" | "drag") => { invoke("window", { action }).catch(() => {}); };
/** «square» y «thin» la reducen y la dejan siempre encima; vacío la devuelve a su sitio. */
export async function setMini(shape: typeof ui.mini) {
  ui.music = false;
  ui.queue = false;
  await invoke("mini", { shape: shape || null }).catch(() => {});
  ui.mini = shape;
}
export const pickFolder = () => invoke<string | null>("pick_folder").catch(() => null);
