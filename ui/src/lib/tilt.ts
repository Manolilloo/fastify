// Portadas con vida: se inclinan hacia el ratón, o con la mano que sostiene el móvil, y la luz les pasa por encima.
import { phone } from "./device";
import { calm } from "./motion";
import { ui } from "./nav.svelte";
import { prefs } from "./prefs.svelte";

export const tilts = () => prefs.tilt && !prefs.saver && !calm();
/** `x` e `y` de -1 a 1: de un borde al otro. */
const turn = (x: number, y: number, most: number) => { const d = Math.min(1, Math.hypot(x, y)); return d < 0.02 ? "none" : `${(-y / d).toFixed(3)} ${(x / d).toFixed(3)} 0 ${(d * most).toFixed(2)}deg`; };
const shine = (e: HTMLElement | null | undefined, x: number, y: number, on: boolean) => { if (!e) return; e.style.translate = `${(x * 24).toFixed(1)}% ${(y * 24).toFixed(1)}%`; e.style.opacity = on ? "1" : ""; };

/** La tarjeta grande: la portada y lo que lleva encima son dos piezas, y giran a la vez. */
export function tiltCine(card: HTMLElement, cover: HTMLElement) {
  const both = [card.querySelector<HTMLElement>(".cuerpo"), cover.querySelector<HTMLElement>(".foto")];
  const put = (x: number, y: number, on: boolean, most: number) => { for (const e of both) if (e) e.style.rotate = turn(x, y, most); if (!phone) shine(card.querySelector<HTMLElement>(".reflejo i"), x, y, on); };
  if (phone) return hand(put);
  const move = (e: PointerEvent) => {
    if (!tilts() || !ui.music || e.buttons) return;
    const q = card.getBoundingClientRect();
    put(((e.clientX - q.left) / q.width) * 2 - 1, ((e.clientY - q.top) / q.height) * 2 - 1, true, 7);
  };
  const out = () => put(0, 0, false, 0);
  card.addEventListener("pointermove", move);
  card.addEventListener("pointerleave", out);
  return () => { card.removeEventListener("pointermove", move); card.removeEventListener("pointerleave", out); out(); };
}
/** Con el móvil en la mano: cuenta lo que se ha movido desde la postura de hace un momento, no cómo se sujeta. Doce veces por segundo sobra. */
function hand(put: (x: number, y: number, on: boolean, most: number) => void) {
  let home: [number, number] | null = null, last = 0, was = [0, 0];
  const feel = (e: DeviceOrientationEvent) => {
    if (e.beta == null || e.gamma == null || e.timeStamp - last < 84) return;
    last = e.timeStamp;
    if (!home || Math.abs(e.gamma - home[1]) > 60) home = [e.beta, e.gamma];
    home = [home[0] + (e.beta - home[0]) * 0.02, home[1] + (e.gamma - home[1]) * 0.02];
    const at = [(e.gamma - home[1]) / 22, (e.beta - home[0]) / 22].map((v) => Math.max(-1, Math.min(1, v)));
    // El pulso de la mano no cuenta: quieto de verdad, no se dibuja nada.
    if (Math.hypot(at[0] - was[0], at[1] - was[1]) < 0.035) return;
    was = at;
    put(at[0], at[1], Math.hypot(at[0], at[1]) > 0.12, 9);
  };
  addEventListener("deviceorientation", feel);
  return () => { removeEventListener("deviceorientation", feel); put(0, 0, false, 0); };
}

/** Las portadas de las pantallas, con un solo par de oídos para todas y un solo brillo que va de una a otra. */
export function tiltCards() {
  const light = Object.assign(document.createElement("span"), { className: "reflejo" });
  light.append(document.createElement("i"));
  let at: HTMLElement | null = null;
  const drop = () => { if (at) at.style.transform = ""; at = null; light.remove(); };
  const move = (e: PointerEvent) => {
    const on = tilts() && !e.buttons ? (e.target as Element).closest?.<HTMLElement>("#vista .arte") : null;
    if (on !== at) { drop(); at = on ?? null; if (at) { shine(light.firstElementChild as HTMLElement, 0, 0, false); at.querySelector(".frente")?.append(light); } }
    if (!at) return;
    const q = at.getBoundingClientRect(), x = ((e.clientX - q.left) / q.width) * 2 - 1, y = ((e.clientY - q.top) / q.height) * 2 - 1;
    at.style.transform = `perspective(${Math.round(q.width * 3.2)}px) rotateX(${(-y * 6).toFixed(1)}deg) rotateY(${(x * 6).toFixed(1)}deg)`;
    shine(light.firstElementChild as HTMLElement, x, y, true);
  };
  addEventListener("pointermove", move, { passive: true });
  document.addEventListener("pointerleave", drop);
  return () => { removeEventListener("pointermove", move); document.removeEventListener("pointerleave", drop); drop(); };
}
