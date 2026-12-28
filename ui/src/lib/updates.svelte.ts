// Versiones nuevas: por dónde va la descarga, cuándo se puede reiniciar sin molestar y qué ha cambiado.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { app, bytes, playing } from "./api.svelte";
import { ui } from "./nav.svelte";
import { toast } from "./toast.svelte";
import news from "../novedades.json";

export type Phase = "off" | "idle" | "checking" | "current" | "downloading" | "ready" | "installing" | "manual" | "error";
export type Update = { phase: Phase; current: string; version: string; done: number; total: number; message: string };
export type Edition = { version: string; title: string; items: { kind: string; title: string; text: string }[] };
export const KINDS: [string, string][] = [["new", "Nuevo"], ["better", "Mejorado"], ["fixed", "Arreglado"], ["gone", "Retirado"]];
const EDITIONS: Edition[] = news;
export const VERSION = EDITIONS[0].version;

/** Segundos de aviso antes de reiniciar. */
export const COUNT = 25;
export const up = $state({
  now: null as Update | null, left: COUNT,
  /** El aviso está a la vista. */
  open: false,
  /** «Al cerrar»: en esta sesión no se vuelve a avisar. */
  later: false,
  /** La portada de la versión: al irse, al llegar, o solo para leerla. */
  sheet: null as null | { mode: "leave" | "arrive" | "read"; from: string; editions: Edition[] },
});
export const downloaded = () => (up.now?.total ? up.now.done / up.now.total : 0);
const megas = () => (up.now?.total ? `${bytes(up.now.done)} de ${bytes(up.now.total)}` : "");
export const status = () => {
  const u = up.now;
  if (!u) return "";
  return { off: "Se activarán cuando haya un sitio público del que bajarlas.", idle: "", checking: "Buscando…", current: "Tienes la última.", downloading: `Bajando la ${u.version}: ${megas()}`, ready: `La ${u.version} está lista. Se pone al cerrar Fastify.`, installing: "Instalando…", manual: `Ha salido la ${u.version}, pero esta copia no se actualiza sola.`, error: u.message }[u.phase];
};

const num = (v: string) => v.split(".").reduce((a, n) => a * 1000 + +n, 0);
const VALID = /^\d+\.\d+\.\d+$/;
/* Se mira antes de pintar nada: si se viene de otra versión, lo primero que se ve es la portada de la nueva. */
try {
  // Las primeras copias no apuntaban su versión.
  const seen = localStorage.getItem("version") ?? (localStorage.getItem("prefs") ? "0.1.0" : VERSION);
  localStorage.setItem("version", VERSION);
  if (VALID.test(seen) && num(seen) < num(VERSION)) up.sheet = { mode: "arrive", from: seen, editions: EDITIONS.filter((e) => num(e.version) > num(seen)) };
} catch { /* sin sitio donde apuntarlo, no se presenta nada */ }
export const readNews = () => (up.sheet = { mode: "read", from: VERSION, editions: EDITIONS.slice(0, 1) });

let typed = 0;
/** Reiniciar ahora interrumpiría algo: música, una ventana abierta o alguien escribiendo. */
const busy = () => playing() || !document.hasFocus() || !!ui.mini || ui.music || ui.queue || ui.eq || !!up.sheet || !!document.querySelector("dialog[open],#menu") || Date.now() - typed < 6000;

export const check = () => invoke("update_check").catch(() => {});
export async function restart() {
  if (up.sheet?.mode === "leave") return;
  up.open = false;
  up.sheet = { mode: "leave", from: VERSION, editions: [] };
  await new Promise((r) => setTimeout(r, 1500));
  try { await invoke("update_restart"); } catch (e) {
    up.sheet = null;
    up.later = true;
    toast(String(e), { icon: "alerta", bad: true });
  }
}

/** Se llama una vez, desde App. */
export function followUpdates() {
  const take = (u: Update | null) => {
    const was = up.now?.phase;
    up.now = u;
    if (u && was !== u.phase && ["ready", "manual"].includes(u.phase) && !up.later) { up.left = COUNT; up.open = true; }
  };
  invoke<Update | null>("update_state").then((u) => { if (!up.now) take(u); }, () => {});
  listen<Update>("update", (e) => take(e.payload));
  addEventListener("keydown", () => (typed = Date.now()), true);
  // Solo hay reloj mientras hay algo que contar.
  $effect(() => {
    if (up.now?.phase !== "ready" || !up.open || up.later) return;
    app.player?.status;
    const t = setInterval(() => {
      if (busy()) up.left = COUNT;
      else if (!document.querySelector("#nueva:is(:hover,:focus-within)")) up.left -= 0.25;
      if (up.left <= 0) { clearInterval(t); restart(); }
    }, 250);
    return () => clearInterval(t);
  });
}
/** Está contando: nada que interrumpir. */
export const counting = () => up.now?.phase === "ready" && up.left < COUNT;
