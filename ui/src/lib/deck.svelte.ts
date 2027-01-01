// El tocadiscos: girar el disco con la mano adelanta o atrasa la canción.
import { api, duration, position, time } from "./api.svelte";
import { buzz } from "../movil/movil";
import { onlost } from "./motion";
import type { Spin } from "./spin";

/** Una vuelta entera son estos milisegundos de canción: los mismos que tarda en darla solo. */
export const LAP = 16_000;
export const deck = $state({ /** Por dónde se lleva la canción con la mano puesta. */ hold: null as number | null });
/** El disco que se ve. Lo pone él mismo al llegar. */
export const plate: { now: { el: HTMLElement; spin: Spin; go: () => void } | null } = { now: null };
/** Empieza a girarlo si se toca el borde. Falso si se ha tocado fuera o en el centro: eso es para otra cosa. */
export function turnDisc(e: PointerEvent, host: HTMLElement, hole = 0.34) {
  const d = plate.now;
  if (!d || e.button || !duration()) return false;
  const q = d.el.getBoundingClientRect(), cx = q.left + q.width / 2, cy = q.top + q.height / 2, far = (x: PointerEvent) => Math.hypot(x.clientX - cx, x.clientY - cy) / (q.width / 2), where = (x: PointerEvent) => (Math.atan2(x.clientY - cy, x.clientX - cx) * 180) / Math.PI;
  if (far(e) > 1.06 || far(e) < hole) return false;
  e.preventDefault();
  host.setPointerCapture(e.pointerId);
  const p0 = position(), a0 = d.spin.angle;
  let last = where(e), turned = 0, notch = 0;
  d.spin.put(a0);
  buzz("toma");
  const move = (x: PointerEvent) => {
    const a = where(x), step = ((a - last + 540) % 360) - 180;
    last = a;
    // Al principio y al final de la canción el disco no gira más.
    const all = duration(), lo = (-p0 / LAP) * 360, hi = ((all - 400 - p0) / LAP) * 360;
    turned = Math.max(lo, Math.min(hi, turned + step));
    d.spin.put(a0 + turned);
    deck.hold = Math.round(p0 + (turned / 360) * LAP);
    const n = Math.floor(deck.hold / 1000);
    if (n !== notch) { notch = n; buzz("tic"); }
  };
  const end = () => {
    host.removeEventListener("pointermove", move);
    const to = deck.hold;
    if (to == null) return d.go();
    api("seek", { ms: to }).then(() => { deck.hold = null; d.go(); });
  };
  host.addEventListener("pointermove", move);
  onlost(host, end);
  return true;
}
export const held = () => time(deck.hold);
