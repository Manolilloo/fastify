<!-- Las ondas de detrás de la portada. La siguen en todo su viaje, desde la barra hasta su sitio, y crecen al llegar. Parado o escondido no dibuja nada. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { cubicInOut } from "svelte/easing";
  import { app, coverOf, now } from "../lib/api.svelte";
  import { calm } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { three, tonesOf, type Tone } from "../lib/palette";
  import { hueOf, prefs } from "../lib/prefs.svelte";
  import { heard, moving, pulse, STEP, wide } from "../lib/pulse.svelte";
  import { sceneColor } from "../lib/scene.svelte";
  import { at, open, stage } from "../lib/stage.svelte";
  import { LAG, LAYERS, PARTS, Waves } from "../lib/waves";

  let cv = $state<HTMLCanvasElement>()!, raf = 0, last = 0, time = 20, live = 0, grow = 0, high = 0, ink = 1, still = 0, flip = -9999, tones: [Tone, Tone, Tone] | null = null, was = "";
  const values = new Float32Array(PARTS * LAYERS), smooth = new Float32Array(PARTS * LAYERS);
  /** Lo que se dibuja de cada punto de la pantalla: son luz suave, y a tres cuartos se ven igual. */
  const FINE = 0.75;
  let waves: Waves | null = null;
  const size = () => { const on = stage.seen, w = on ? Math.round(innerWidth * FINE) : 1, h = on ? Math.round(innerHeight * FINE) : 1; if (cv.width !== w || cv.height !== h) { [cv.width, cv.height] = [w, h]; wake(); } };

  /** Lo que empuja cada parte en ese momento: los bajos van a cuarenta por segundo y lo demás a veinte. */
  function hear(ms: number, layer: number) {
    const p = pulse(), o = layer * PARTS;
    if (!p) return values.fill(0.12, o, o + PARTS);
    const t = (ms - LAG[layer]) / STEP, i = Math.floor(t), f = t - i, j = Math.floor(t / 2), g = t / 2 - j;
    values[o] = (p.bass[i] ?? 0) * (1 - f) + (p.bass[i + 1] ?? 0) * f;
    for (let k = 1; k < PARTS; k++) { const a = j * (PARTS - 1) + k - 1; values[o + k] = (p.bands[a] ?? 0) * (1 - g) + (p.bands[a + PARTS - 1] ?? 0) * g; }
  }
  function frame(n: number) {
    raf = 0;
    if (!waves?.ok || !stage.seen || document.hidden) return;
    // Ya en su sitio, con unas ochenta veces por segundo sobra: el sonido viene a cuarenta. De viaje o girando, en cada cuadro.
    if (n - last < 10 && grow > 0.98 && ui.music && open.v > 0.999 && n - flip > 1000) { raf = requestAnimationFrame(frame); return; }
    const dt = Math.min(0.05, (n - last) / 1000), go = moving() && ui.music, ease = (v: number, to: number, s: number) => v + (to - v) * Math.min(1, dt / s);
    last = n;
    // En pausa se meten detrás de la portada y se apagan del todo.
    live = ease(live, go ? 1 : 0, go ? 0.35 : 0.22);
    if (!go && live < 0.004) live = 0;
    // Nacen cuando la portada ya casi está en su sitio, y se recogen antes de que se vaya.
    grow = calm() ? open.v : ease(grow, ui.music && open.v > 0.86 ? 1 : 0, ui.music ? 0.38 : 0.1);
    time += dt * live;
    const ms = heard(), p = pulse();
    high = ease(high, go && p?.high.some(([a, b]) => ms >= a - 120 && ms < b) ? 1 : 0, 0.5);
    for (let l = 0; l < LAYERS; l++) hear(ms, l);
    // Sube casi al momento y baja con calma: se ve el golpe, no un temblor.
    for (let i = 0; i < smooth.length; i++) { const v = values[i] * live; smooth[i] = ease(smooth[i], v, v > smooth[i] ? 0.018 : 0.085); }
    if (tones && ink < 1) { const k = 1 - Math.exp(-dt / 0.35); waves.ink(tones, k); ink = Math.min(1, ink + dt / 1.6); }
    // Ni se cortan arriba ni llegan a la letra.
    const room = Math.min(at.w * 0.11, innerHeight * 0.042, Math.max(18, at.y * 0.7));
    // La tarjeta da media vuelta y las ondas se estrechan con ella; un disco sale por un lado, y se encogen hasta que entra el otro.
    const k = Math.min(1, (n - flip) / (prefs.art === "vinilo" && stage.mode === "nada" ? 980 : 880)), disc = prefs.art === "vinilo" && stage.mode === "nada", thin = k >= 1 || disc ? 1 : Math.max(0.03, Math.abs(Math.cos(Math.PI * cubicInOut(k))));
    const box = thin < 1 ? { ...at, x: at.x + (at.w * (1 - thin)) / 2, w: at.w * thin } : at, dip = disc && k < 1 ? 1 - 0.9 * Math.sin(Math.PI * k) ** 0.6 : 1;
    waves.draw({ box, gap: Math.max(60, Math.min(at.w, at.h) * 0.32), glow: live * (disc ? dip : 1), reach: dip * thin * room * (0.05 + grow * 0.9) * (0.25 + live * 0.75) * wide() * (1 + high * 0.1), time, values: smooth });
    // Quieto de verdad, se deja de dibujar.
    const sign = `${at.x.toFixed(1)} ${at.y.toFixed(1)} ${at.w.toFixed(1)} ${at.h.toFixed(1)} ${grow.toFixed(3)} ${live.toFixed(3)}`;
    still = sign === was ? still + 1 : 0;
    was = sign;
    if (go || ink < 1 || k < 1 || still < 20) raf = requestAnimationFrame(frame);
  }
  function wake() { if (raf || !waves) return; last = performance.now(); still = 0; raf = requestAnimationFrame(frame); }

  $effect(() => {
    waves = new Waves(cv);
    document.documentElement.toggleAttribute("data-ondas", waves.ok);
    return () => { cancelAnimationFrame(raf); raf = 0; waves = null; document.documentElement.removeAttribute("data-ondas"); };
  });
  // Al cerrar se suelta la memoria del lienzo, pero un rato después: hacerlo en pleno viaje se nota.
  $effect(() => { const t = setTimeout(size, stage.seen ? 0 : 1500); return () => clearTimeout(t); });
  $effect(() => { stage.seen; stage.mode; ui.music; moving(); prefs.art; app.player?.clock; untrack(wake); });
  let playing = 0;
  $effect.pre(() => { const id = now()?.id ?? 0; if (playing && id !== playing && !calm()) flip = performance.now(); playing = id; untrack(wake); });
  // Los colores: los de la portada, salvo que se haya elegido uno fijo.
  const src = $derived.by(() => { const t = now(); return t ? coverOf(t) : null; }), main = $derived(prefs.color === "fixed" ? { h: prefs.hue, c: 0.9 } : hueOf(sceneColor() ?? "#8f8fa8"));
  $effect(() => {
    const m = main, s = src, fixed = prefs.color === "fixed";
    let on = true;
    const put = (t: Tone[] | null) => { if (!on) return; const first = !tones; tones = three(t, m); if (first) waves?.ink(tones, 1); ink = first ? 1 : 0; wake(); };
    if (fixed || !s) put(null); else tonesOf(s).then(put);
    return () => { on = false; };
  });
</script>

<svelte:window onresize={size} />
<svelte:document onvisibilitychange={wake} />
<canvas class="ondas" aria-hidden="true" bind:this={cv}></canvas>
