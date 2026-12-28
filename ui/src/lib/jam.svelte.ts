// Escuchar juntos: en qué jam se está, quién hay y lo que hace cada uno. La música la sigue poniendo la lógica.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { cut, iconOf, many, sentence } from "./api.svelte";
import { ask as friends } from "./friends.svelte";
import { toast } from "./toast.svelte";
import type { Problem } from "./types";

export type Guest = { code: string; name: string; here: boolean };
export type View = { phase: "off" | "joining" | "on" | "lost"; me: string; host: string; open: boolean; people: Guest[]; by: Record<string, string> };
type Ev = { type: "view"; view: View } | { type: "did"; code: string; name: string; what: string; title: string; n: number; mine: boolean } | { type: "no" | "bye"; message: string };

const OFF: View = { phase: "off", me: "", host: "", open: true, people: [], by: {} };
export const jam = $state({ now: OFF, busy: false });
/** Se acaba de salir de una: si la hereda un amigo, no es que haya abierto otra. */
let left = 0;
export const justLeft = () => Date.now() - left < 8000;
/** Quien se va deja canciones puestas: su nombre se recuerda mientras dure. */
let names: Record<string, string> = {};

/** La música la lleva una jam, aunque se haya cortado un momento. */
export const together = () => jam.now.phase === "on" || jam.now.phase === "lost";
export const leading = () => jam.now.host === jam.now.me;
/** Puede cambiar lo que suena. Si no, solo añadir. */
export const hands = () => !together() || jam.now.open || leading();
export const hostName = () => names[jam.now.host] ?? "otra persona";
export const nameOf = (code: string) => (code === jam.now.me ? "Tú" : (names[code] ?? "Alguien"));
export const title = () => (leading() ? "Tu jam" : `La jam de ${hostName()}`);

function take(v: View) {
  const old = jam.now;
  if (v.phase === "off") names = {};
  for (const p of v.people) names[p.code] = p.name;
  jam.now = v;
  // Mientras se estaba dentro, los amigos han podido abrir o cerrar las suyas.
  if (v.phase === "off" && old.phase !== "off" && old.phase !== "joining") { left = Date.now(); friends("refresh").catch(() => {}); }
  if (old.phase === "on" && v.phase === "on" && old.host && old.host !== v.me && v.host === v.me) toast("Ahora llevas tú la jam", { icon: "gente" });
}

const TOLD: Record<string, (who: string, t: string, n: number) => string> = {
  in: (w) => `${w} se ha unido`,
  out: (w) => `${w} se ha ido`,
  kick: (w) => `${w} ya no está en la jam`,
  play: (w, t) => `${w} ha puesto «${t}»`,
  add: (w, t, n) => `${w} ha añadido ${n > 1 ? many(n) : `«${t}»`}`,
  next: (w, t, n) => `${w} ha puesto a continuación ${n > 1 ? many(n) : `«${t}»`}`,
  skip: (w, t) => `${w} ha saltado «${t}»`,
  previous: (w) => `${w} ha vuelto a la anterior`,
  pause: (w) => `${w} ha pausado`,
  resume: (w) => `${w} ha seguido con la música`,
  remove: (w, t) => `${w} ha quitado «${t}»`,
  clear: (w) => `${w} ha vaciado la cola`,
  broken: (_, t) => `«${t}» no le suena a nadie: se pasa a la siguiente`,
};

async function ask(cmd: string, args?: Record<string, unknown>) {
  if (jam.busy) return false;
  jam.busy = true;
  try {
    // Cómo queda llega por el aviso: la respuesta puede ser más vieja.
    await invoke<View>("jam", { request: args ? { cmd, args } : { cmd } });
    return true;
  } catch (e) {
    const p = e as Problem;
    toast(sentence(p.message ?? String(e)), { icon: iconOf(p.kind), bad: true });
    if (cmd === "join") friends("refresh").catch(() => {});
    return false;
  } finally { jam.busy = false; }
}
export const openJam = () => ask("open").then((ok) => { if (ok) toast("Jam abierta. Tus amigos ya pueden unirse", { icon: "gente" }); });
export const joinJam = (p: { code: string; name: string }) => ask("join", { code: p.code }).then((ok) => { if (ok) toast(`Estás en la jam de ${p.name}`, { icon: "gente" }); });
export const leaveJam = () => ask("leave").then((ok) => { if (ok) toast("Has salido de la jam. Tu cola sigue donde estaba", { icon: "gente" }); });
export const setHands = (open: boolean) => ask("control", { open });
export const kick = (code: string) => ask("kick", { code });

/** Se llama una vez, desde App. */
export async function followJam() {
  await listen<Ev>("jam", ({ payload: e }) => {
    if (e.type === "view") take(e.view);
    else if (e.type === "did") { if (!e.mine && Object.hasOwn(TOLD, e.what)) toast(TOLD[e.what](e.name, cut(e.title), e.n), { icon: "gente" }); }
    else toast(sentence(e.message), { icon: e.type === "bye" ? "gente" : "alerta", bad: e.type === "no" });
  });
  // Al recargar la ventana se puede seguir dentro.
  invoke<View>("jam", { request: { cmd: "state" } }).then(take, () => {});
}
