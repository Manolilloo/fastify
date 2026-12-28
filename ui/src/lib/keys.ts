// Teclado de toda la app. Escribir en cualquier sitio ya busca.
import { api } from "./api.svelte";
import { eq } from "./eq.svelte";
import { finder } from "./finder.svelte";
import { back, forward, ui } from "./nav.svelte";
import { jumpBy, next, previous } from "./player";
import { prefs } from "./prefs.svelte";
import { toggleSide } from "./side.svelte";
import { setFull, setMini } from "./window";

const MODES = ["nada", "una", "toda"] as const;
export function keys(e: KeyboardEvent) {
  const t = e.target as HTMLElement, typing = t.matches?.("input,textarea,[contenteditable]"), k = e.key.toLowerCase();
  const run = (f: () => unknown) => { e.preventDefault(); f(); };
  if (e.key === "F5" || (e.ctrlKey && ["r", "p", "g", "u"].includes(k))) return e.preventDefault();
  if (ui.mini) {
    if (e.key === "Escape" || (e.ctrlKey && k === "m")) return run(() => setMini(""));
    if (e.key === " " && !t.closest("button")) return run(() => api("toggle"));
    return;
  }
  if (e.ctrlKey) {
    if (k === "j") return run(() => { ui.eq = false; ui.queue = !ui.queue; });
    if (k === "e" && eq.ready) return run(() => { ui.queue = false; ui.eq = !ui.eq; });
    if (k === "m") return run(() => setMini("square"));
    if (k === "d") return run(toggleSide);
    if (k === "f" || k === "k") return run(() => finder.box?.focus());
    if (typing) return;
    if (k === "l") return run(() => { if (ui.music) prefs.lyrics = MODES[(MODES.indexOf(prefs.lyrics) + 1) % 3]; else ui.music = true; });
    if (e.key === "ArrowRight") return run(next);
    if (e.key === "ArrowLeft") return run(previous);
    if (e.key === "ArrowUp") return run(() => (ui.music = true));
    if (e.key === "ArrowDown") return run(() => (ui.music = false));
    return;
  }
  if (e.altKey) {
    if (e.key === "ArrowLeft") run(back);
    if (e.key === "ArrowRight") run(forward);
    return;
  }
  if (e.key === "F11") return run(() => { setFull(!ui.full); if (ui.full) ui.music = true; });
  if (e.key === "Escape" && ui.full) return setFull(false);
  if (e.key === "Escape" && ui.music) return void (ui.music = false);
  if (typing || e.metaKey) return;
  if (e.key === " " && !t.closest?.("button,a")) return run(() => api("toggle"));
  if ((e.key === "ArrowRight" || e.key === "ArrowLeft") && !t.closest?.("[data-flechas],[role=slider]")) return jumpBy(e.key === "ArrowRight" ? 5 : -5);
  if (e.key.length === 1 && /[\p{L}\p{N}]/u.test(e.key)) { ui.music = false; finder.box?.focus(); }
}
