// El corazón estalla en chispas del color de la portada y de sus vecinos.
import { phone } from "./device";
import { calm } from "./motion";

export function burst(from: Element, big = false) {
  if (calm()) return;
  const q = from.getBoundingClientRect(), box = document.createElement("div"), n = phone ? 9 : big ? 18 : 12, far = (big ? 1.05 : 1.5) * q.width, dot = Math.max(5, q.width * (big ? 0.085 : 0.2));
  box.className = "chispas";
  box.style.cssText = `left:${q.left + q.width / 2}px;top:${q.top + q.height / 2}px`;
  const ring = document.createElement("b");
  ring.style.cssText = `width:${q.width * 1.5}px;height:${q.width * 1.5}px`;
  box.append(ring);
  document.body.append(box);
  const all = [ring.animate([{ scale: 0.2, opacity: 0.9 }, { scale: 1, opacity: 0 }], { duration: 460, easing: "cubic-bezier(.1,.7,.3,1)", fill: "both" })];
  for (let i = 0; i < n; i++) {
    const e = document.createElement("i"), a = (i / n) * Math.PI * 2 + Math.random() * 0.5, d = far * (0.62 + Math.random() * 0.55), s = dot * (0.55 + Math.random() * 0.8);
    e.style.cssText = `width:${s}px;height:${s}px;margin:${-s / 2}px;background:oklch(from var(--luz) ${0.72 + Math.random() * 0.2} max(c,.13) calc(h + ${Math.round(Math.random() * 110 - 55)}))`;
    box.append(e);
    const [x, y] = [Math.cos(a) * d, Math.sin(a) * d];
    all.push(e.animate([{ transform: "translate(0,0) scale(.4)", opacity: 1 }, { transform: `translate(${x}px,${y}px) scale(1)`, opacity: 1, offset: 0.45, easing: "cubic-bezier(.3,0,.7,1)" }, { transform: `translate(${x * 1.12}px,${y * 1.12 + d * 0.28}px) scale(0)`, opacity: 1 }], { duration: 620 + Math.random() * 260, easing: "cubic-bezier(.05,.75,.3,1)", fill: "both" }));
  }
  Promise.allSettled(all.map((m) => m.finished)).then(() => box.remove());
}
