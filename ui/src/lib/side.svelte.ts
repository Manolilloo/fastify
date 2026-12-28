// El panel de la derecha: se recuerda si está abierto, aparte dentro y fuera del modo cine. En una ventana estrecha no cabe.
import { MediaQuery } from "svelte/reactivity";
import { now } from "./api.svelte";
import { ui } from "./nav.svelte";
import { prefs } from "./prefs.svelte";

const wide = new MediaQuery("min-width: 1080px");
const can = () => wide.current && !ui.mini && !!now();
export const side = {
  get fits() { return wide.current; },
  /** El sitio que deja cada parte: las pantallas y el modo cine no se mueven al pasar de unas a otro. */
  get out() { return can() && prefs.side; },
  get cine() { return can() && prefs.sideCine; },
  get on() { return ui.music ? this.cine : this.out; },
};
export const toggleSide = () => { if (ui.music) prefs.sideCine = !prefs.sideCine; else prefs.side = !prefs.side; };
