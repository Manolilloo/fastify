// Avisos para quien hace la app. Lo que no se puede enviar espera en este equipo y sale solo al volver la conexión.
import { invoke } from "@tauri-apps/api/core";
import { phone } from "./device";
import type { Problem } from "./types";
import { VERSION } from "./updates.svelte";

export type Kind = "fallo" | "idea";
type Letter = { id: string; kind: Kind; text: string; name: string; version: string; system: string };
const BOX = "avisos", read = (): Letter[] => { try { return JSON.parse(localStorage.getItem(BOX) ?? "[]"); } catch { return []; } };
/** Lo escrito se queda al cambiar de pantalla. */
export const draft = $state({ kind: "fallo" as Kind, text: "", name: localStorage.getItem("avisos-nombre") ?? "" });
export const mail = $state({ waiting: read().length });
const keep = (l: Letter[]) => { localStorage.setItem(BOX, JSON.stringify(l)); mail.waiting = l.length; };

/** «Windows 11» o «Android 15». Nada que diga de quién es el equipo. */
export async function system() {
  const d = (navigator as { userAgentData?: { getHighEntropyValues(k: string[]): Promise<{ platformVersion?: string }> } }).userAgentData;
  const v = (await d?.getHighEntropyValues(["platformVersion"]).catch(() => null))?.platformVersion?.split(".")[0] ?? "";
  if (phone) return `Android ${v || /Android (\d+)/.exec(navigator.userAgent)?.[1] || ""}`.trim();
  return v ? `Windows ${Number(v) >= 13 ? 11 : 10}` : "Windows";
}
const post = (letter: Letter) => invoke<void>("report", { letter });

/** Dice si ha llegado ya o si se queda esperando. Si no lo admiten, falla. */
export async function send(): Promise<"sent" | "waiting"> {
  const letter: Letter = { id: crypto.randomUUID(), kind: draft.kind, text: draft.text.trim(), name: draft.name.trim(), version: VERSION, system: await system() };
  localStorage.setItem("avisos-nombre", letter.name);
  let how: "sent" | "waiting" = "sent";
  try { await post(letter); } catch (e) {
    if ((e as Problem).kind !== "transient") throw e;
    keep([...read(), letter].slice(-20));
    how = "waiting";
  }
  draft.text = "";
  return how;
}
let busy = false;
async function flush() {
  if (busy) return;
  busy = true;
  for (const l of read()) {
    try { await post(l); } catch (e) { if ((e as Problem).kind !== "fatal") break; }
    keep(read().filter((x) => x.id !== l.id));
  }
  busy = false;
}
export function followMail() { setTimeout(flush, 8000); addEventListener("online", () => setTimeout(flush, 3000)); setInterval(() => { if (mail.waiting) flush(); }, 600_000); }
