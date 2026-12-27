// El panel lateral: cómo lo deja el usuario (`base`) y si está abierto ahora por tener el ratón encima.
import { prefs } from "./prefs.svelte";
let over = $state(false), timer = 0;
const later = (v: boolean, ms: number) => { clearTimeout(timer); timer = window.setTimeout(() => (over = v), ms); };
export const panel = {
  get base() { return prefs.panel; },
  get state() { return over && prefs.panel !== "fijo" ? "abierto" : prefs.panel; },
  open: (ms: number) => later(true, ms),
  close: (ms: number) => later(false, ms),
  /** Lo fija o lo esconde; repetido, vuelve a la tira. */
  pin(v: "fijo" | "oculto") {
    prefs.panel = prefs.panel === v ? "tira" : v;
    clearTimeout(timer);
    over = false;
    (document.activeElement as HTMLElement | null)?.blur();
  },
};
