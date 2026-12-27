// Avisos cortos que salen de la barra. Lo que se quita se puede deshacer.
export type Toast = {
  id: number; text: string; icon: string; bad: boolean; ms: number; action?: string; run?: () => void;
  /** Se llama si el aviso se va sin pulsar su botón. */
  gone?: () => void;
};
type Options = Partial<Pick<Toast, "icon" | "bad" | "ms" | "action" | "run" | "gone">>;
let n = 0;
export const toasts = $state<Toast[]>([]);
export function toast(text: string, o: Options = {}) {
  // El mismo aviso dos veces no dice nada nuevo.
  const again = toasts.find((t) => t.text === text);
  if (again) drop(again.id);
  if (toasts.length > 1) drop(toasts[0].id);
  toasts.push({ id: ++n, text, icon: "ok", bad: false, ms: 4800, ...o });
}
/** `used`: se ha pulsado su botón. */
export function drop(id: number, used = false) {
  const i = toasts.findIndex((t) => t.id === id);
  if (i < 0) return;
  const [t] = toasts.splice(i, 1);
  (used ? t.run : t.gone)?.();
}
/** Para lo que no tiene vuelta atrás: se hace cuando el aviso se va, y «Deshacer» lo evita. */
export function later(text: string, icon: string, run: () => void, undo: () => void) {
  toast(text, { icon, ms: 7000, action: "Deshacer", run: undo, gone: run });
}
addEventListener("beforeunload", () => { for (const t of [...toasts]) drop(t.id); });
