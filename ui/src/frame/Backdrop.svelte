<!-- Fondo: la portada, desenfocada en grandes manchas y girando muy despacio. Quieto no gasta nada; en movimiento, unos 20 dibujos pequeños por segundo mientras suena. En el móvil lo pinta otro hilo (movil/fondo). -->
<script lang="ts">
  import { app } from "../lib/api.svelte";
  import { phone } from "../lib/device";
  import { calm } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { beat, beating, force, moving, pulse, throb } from "../lib/pulse.svelte";
  import { backNow, prefs, tint } from "../lib/prefs.svelte";
  import { EVERY } from "../lib/film";
  import { askColor, sceneColor, sceneCover, sceneFilm } from "../lib/scene.svelte";
  import { lay, melt, type Melt } from "../lib/soft.svelte";
  import { stage } from "../lib/stage.svelte";
  import { words } from "../lib/lyrics.svelte";
  import { Fondo } from "../movil/fondo";
  let cv = $state<HTMLCanvasElement>()!, host = $state<HTMLElement>()!, turn = 0;
  /** En el móvil se pinta fuera de la app: aquí solo se le dice qué. */
  const far = $derived(phone && host ? new Fondo(host) : null);
  const src = $derived(sceneCover()), frame = $derived(sceneFilm()?.frame ?? null), color = $derived(sceneColor());
  const moves = $derived(backNow() === "vivo" && !prefs.saver && prefs.motion !== "sutil" && !!app.player?.clock.rate && !ui.mini);

  /** Cambiar de colores repinta la app entera: en el móvil, después de que el modo cine llegue a su sitio y no durante. */
  const wait = $derived(phone && stage.moving);

  /** Las capas que se están cambiando: la última es la que queda. */
  let layers: { m: Melt; a: number; s: number }[] = [], t = 40, speed = 0, last = 0, timer = 0, raf = 0;
  const REST = 40;
  function draw(now: number) {
    raf = 0;
    const dt = Math.min(0.1, (now - last) / 1000), x = cv.getContext("2d")!;
    last = now;
    speed += ((moves ? 1 : 0) - speed) * Math.min(1, dt * 2.2);
    if (!moves && speed < 0.02) speed = 0;
    t += dt * speed;
    const top = layers[layers.length - 1];
    if (top && top.a < 1) { top.a = Math.min(1, top.a + dt / top.s); if (top.a === 1) layers = [top]; }
    layers.forEach((l, i) => lay(x, l.m, t, prefs.blur, i ? l.a * l.a * (3 - 2 * l.a) : 1));
    if (!document.hidden && (speed || moves || (top && top.a < 1))) next(top?.a < 1 && top.s < 1 ? 16 : REST);
  }
  function next(ms: number) {
    if (raf || timer) return;
    if (ms < 20) raf = requestAnimationFrame(draw);
    else timer = window.setTimeout(() => { timer = 0; raf ||= requestAnimationFrame(draw); }, ms);
  }
  const go = () => { if (phone) return; clearTimeout(timer); timer = 0; if (!raf) last = performance.now(); next(0); };
  function fit() {
    if (phone) return;
    const w = prefs.blur < 0.3 ? 640 : 256, h = Math.max(1, Math.round((w * innerHeight) / innerWidth));
    if (cv.width === w && cv.height === h) return;
    [cv.width, cv.height] = [w, h];
    go();
  }
  let shown: unknown[] = [];
  $effect(() => {
    if (backNow() === "solido" || ui.mini || wait) return;
    // Al acabar un viaje se vuelve a mirar: con lo mismo puesto no hay nada que fundir.
    const what = [frame ?? src, prefs.blur, prefs.hue, far];
    if (phone && what.every((x, i) => x === shown[i])) return;
    shown = what;
    const mine = ++turn;
    if (far) return void far.show(frame ?? src, frame ? Math.max(0.6, prefs.blur) : prefs.blur, prefs.hue, calm() ? 0.15 : frame ? EVERY / 1000 : 0.9);
    fit();
    // Del vídeo quedan solo manchas: con menos desenfoque se vería a saltos.
    const live = !!frame;
    melt(frame ?? src, live ? Math.max(0.6, prefs.blur) : prefs.blur, prefs.hue).then((m) => {
      if (mine !== turn) return;
      layers = [...layers.slice(-2), { m, a: layers.length ? 0 : 1, s: calm() ? 0.15 : live ? EVERY / 1000 : 0.75 }];
      go();
    });
  });
  $effect(() => { far?.run(moves); if (moves) go(); });
  $effect(() => () => far?.stop());
  $effect(() => { far?.veil(prefs.veil, ui.music, color, prefs.color === "fixed" ? prefs.hue : null); });
  // Si se pide, los golpes van también al fondo: en el ordenador lo empuja la gráfica, y en el móvil van dentro de lo que se pinta.
  $effect(() => { const c = app.player?.clock, p = pulse(); far?.beats(moving() && ui.music && beating() && prefs.flash && p && c ? { bass: p.bass, clock: c, late: words.delay, k: force() } : null); });
  const push = () => beat("scale", (k) => (1 + k * 0.045 * force()).toFixed(4)), glow = () => beat("opacity", (k) => Math.min(1, k * 0.75 * force()).toFixed(3));
  const beats = () => ui.music && beating() && prefs.flash && !phone;
  $effect(() => { askColor(src); });
  $effect(() => { prefs.color; prefs.hue; if (!wait) tint(color); });
</script>

<svelte:window onresize={fit} />
<svelte:document onvisibilitychange={go} />
{#if phone}<div id="fondo" aria-hidden="true" hidden={backNow() === "solido"} bind:this={host}></div>
{:else}<canvas id="fondo" aria-hidden="true" hidden={backNow() === "solido"} bind:this={cv} {@attach throb("scale", push, () => beats() && backNow() !== "solido")}></canvas>{/if}
<div id="velo" aria-hidden="true"></div>
{#if !phone}<div id="pulso" aria-hidden="true" {@attach throb("opacity", glow, beats)}></div>{/if}
