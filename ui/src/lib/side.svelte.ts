// El panel de la derecha: se recuerda si está abierto, aparte dentro y fuera del modo cine. En una ventana estrecha no cabe.
import { MediaQuery } from "svelte/reactivity";
import { now } from "./api.svelte";
import { phone } from "./device";
import { ui } from "./nav.svelte";
import { prefs } from "./prefs.svelte";

const wide = new MediaQuery("min-width: 1080px");
const can = () => side.fits && !ui.mini && !!now();
export const side = {
  get fits() { return wide.current && !phone; },
  /** El sitio que deja cada parte: las pantallas y el modo cine no se mueven al pasar de unas a otro. */
  get out() { return can() && prefs.side; },
  get cine() { return can() && prefs.sideCine; },
  /** En el móvil es una hoja, y no aparta nada. */
  get on() { return phone ? ui.side && !!now() : ui.music ? this.cine : this.out; },
};
export const toggleSide = () => { if (phone) ui.side = !ui.side; else if (ui.music) prefs.sideCine = !prefs.sideCine; else prefs.side = !prefs.side; };
