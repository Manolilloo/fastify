// Perfil y amigos: lo último que se sabe, y pedir cada cosa. Sin servicio, `fr.on` es falso y nada de esto se ve.
import { invoke } from "@tauri-apps/api/core";
import { app, iconOf, sentence } from "./api.svelte";
import { joinJam, justLeft, together } from "./jam.svelte";
import { go, isAt, ui } from "./nav.svelte";
import { toast } from "./toast.svelte";
import type { Problem } from "./types";
import { up } from "./updates.svelte";

export type Person = { code: string; name: string; at: number; /** Está en una jam que lleva. */ jam?: boolean };
export type Circle = { me: { code: string; name: string } | null; friends: Person[]; received: Person[]; sent: Person[] };
export type Relation = "me" | "friend" | "received" | "sent" | "none";
export type Found = { code: string; name: string; relation: Relation };
export const NAME = 20;

export const fr = $state({
  on: false,
  now: { me: null, friends: [], received: [], sent: [] } as Circle,
  /** Se está presentando el perfil. */
  welcome: false,
});

const ALPHABET = "23456789BCDFGHJKMNPQRSTVWXYZ";
/** El código que hay en lo escrito, o vacío si aún no está entero. */
export function codeIn(s: string) {
  const c = s.slice(s.lastIndexOf("#") + 1).trim().toUpperCase();
  return c.length === 5 && [...c].every((x) => ALPHABET.includes(x)) ? c : "";
}
/** Un número propio de cada texto: de él salen su silueta y su color. */
export const seedOf = (s: string) => [...s].reduce((a, c) => (a * 31 + c.codePointAt(0)!) % 9973, 7);
export const hueFor = (code: string) => (seedOf(code) * 137.508) % 360;

/** Pide algo; el fallo sale como excepción (`Problem`), ya escrito para enseñarlo. */
export async function ask<T = Circle>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    const r = await invoke<T>("friends", { request: args ? { cmd, args } : { cmd } });
    if (r && typeof r === "object" && "friends" in r) take(r as unknown as Circle);
    return r;
  } catch (e) {
    const p: Problem = { kind: (e as Problem).kind ?? "fatal", message: sentence((e as Problem).message ?? String(e)) };
    // El perfil se ha borrado en otra parte: que se vea.
    if (p.kind === "unavailable" && cmd !== "find") invoke<Circle>("friends", { request: { cmd: "state" } }).then(take, () => {});
    throw p;
  }
}
/** Pide algo y, si falla, lo cuenta en un aviso. */
export const tell = (cmd: string, args?: Record<string, unknown>) => ask(cmd, args).then(() => true, (p: Problem) => { toast(p.message, { icon: iconOf(p.kind), bad: true }); return false; });

function take(c: Circle) {
  const old = fr.now;
  fr.now = c;
  if (!old.me || !c.me) return;
  // Solo se avisa de lo que ha hecho otra persona.
  const fresh = c.received.filter((p) => !old.received.some((x) => x.code === p.code));
  const see = { icon: "gente", action: "Ver", run: () => go("friends"), ms: 9000 };
  // En la propia pantalla ya se ven llegar.
  if (isAt("friends") && !ui.music) { /* nada */ }
  else if (fresh.length === 1) toast(`${fresh[0].name} quiere añadirte a sus amigos`, see);
  else if (fresh.length) toast(`Tienes ${fresh.length} solicitudes nuevas`, see);
  for (const p of c.friends) if (old.sent.some((x) => x.code === p.code)) toast(`${p.name} y tú ya sois amigos`, { icon: "gente" });
  // Alguien ha abierto una jam mientras se estaba mirando a otro lado.
  if (!together() && !justLeft()) for (const p of c.friends) if (p.jam && !old.friends.some((x) => x.code === p.code && x.jam)) toast(`${p.name} ha abierto una jam`, { icon: "gente", ms: 12_000, action: "Unirme", run: () => joinJam(p) });
}
export const copyMe = () => { const m = fr.now.me; if (m) navigator.clipboard.writeText(`${m.name}#${m.code}`).then(() => toast("Copiado. Pégaselo a quien quieras", { icon: "ok" }), () => toast(`Tu código es #${m.code}`, { icon: "info" })); };

const SEEN = "perfil";
export const later = () => { fr.welcome = false; try { localStorage.setItem(SEEN, "1"); } catch { /* volverá a preguntar */ } };

/** Una jam se abre para ahora: si se tardara más en ver, ya se habría pasado. */
const EVERY = 60_000;
/** Se llama una vez, desde App. */
export async function followFriends() {
  const c = await invoke<Circle | null>("friends", { request: { cmd: "state" } }).catch(() => null);
  if (!c) return;
  fr.now = c;
  fr.on = true;
  let last = 0;
  // Con la ventana escondida no se pregunta nada.
  const look = (gap: number) => { if (!fr.now.me || document.hidden || Date.now() - last < gap) return; last = Date.now(); ask("refresh").catch(() => {}); };
  look(0);
  setInterval(() => look(EVERY), 20_000);
  addEventListener("focus", () => look(30_000));
  addEventListener("online", () => look(5_000));
  let seen = true;
  try { seen = !!localStorage.getItem(SEEN); } catch { /* sin sitio donde apuntarlo, no se presenta */ }
  // La primera vez, cuando ya no haya nada delante.
  const greet = () => { if (fr.now.me || fr.welcome) return; if (!app.ready || up.sheet || up.open || ui.mini || ui.music || document.querySelector("dialog[open],#menu")) return void setTimeout(greet, 600); fr.welcome = true; };
  if (!c.me && !seen) setTimeout(greet, 900);
}
