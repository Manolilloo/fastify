<!-- El muro del ambiente Muro: la portada repetida en una pared inclinada, con columnas que se cruzan muy despacio. Al cambiar de canción las losetas se dan la vuelta, de la portada hacia fuera. -->
<script lang="ts">
  import { cubicIn, cubicOut } from "svelte/easing";
  import { app, coverOf, now } from "../lib/api.svelte";
  import { phone } from "../lib/device";
  import { calm } from "../lib/motion";
  import { prefs } from "../lib/prefs.svelte";
  const COLS = phone ? 5 : 9, ROWS = phone ? 8 : 10, LOOP = 3;
  /** Siempre el mismo muro: unas losetas más encendidas que otras y, de vez en cuando, un trozo de la portada de cerca. */
  const dice = (a: number, b: number) => { const v = Math.sin(a * 127.1 + b * 311.7) * 43758.5453; return v - Math.floor(v); };
  const wall = Array.from({ length: COLS }, (_, c) => Array.from({ length: ROWS }, (_, r) => {
    const k = r % LOOP, close = dice(c + 9, k) > 0.66;
    return { o: 0.42 + dice(c, k) * 0.5, z: close ? 1.9 + dice(c, k + 7) * 0.7 : 1, x: 20 + dice(c + 3, k) * 60, y: 15 + dice(c + 5, k) * 55, late: Math.hypot(c - (COLS - 1) / 2, (r - ROWS / 2) * 0.9) };
  }));
  const cover = $derived.by(() => { const t = now(); return t ? coverOf(t, true) : null; });
  // La pared no cambia hasta tener la nueva: si no, se vería un hueco por loseta.
  let src = $state<string | null>(null), ready = $state(false);
  $effect(() => {
    const want = cover;
    let on = true;
    if (!want) { src = null; return; }
    const i = new Image(), put = () => { if (on) { src = want; requestAnimationFrame(() => requestAnimationFrame(() => (ready = true))); } };
    i.src = want;
    i.decode().then(put, () => {});
    return () => { on = false; };
  });
  const still = $derived(calm() || prefs.saver || phone), go = $derived(!still && !!app.player?.clock.rate);
  const turn = (_: Element, o: { late: number; out?: boolean }) => (calm() || prefs.saver || !ready ? { duration: ready ? 160 : 0, css: (k: number) => `opacity:${k}` } : {
    delay: o.late * (phone ? 30 : 62) + (o.out ? 0 : 240), duration: 240, easing: o.out ? cubicIn : cubicOut,
    css: (k: number, u: number) => `transform:perspective(60rem) rotateY(${((o.out ? 90 : -90) * u).toFixed(1)}deg);filter:brightness(${(1 + u * 0.9).toFixed(2)})`,
  });
  /** La pared se aparta un poco del ratón: se nota que hay fondo. */
  let plane = $state<HTMLElement>()!;
  const look = (e: PointerEvent) => { if (!still && plane) plane.style.translate = `${((0.5 - e.clientX / innerWidth) * 2.2).toFixed(2)}rem ${((0.5 - e.clientY / innerHeight) * 1.6).toFixed(2)}rem`; };
</script>

<svelte:window onpointermove={phone ? undefined : look} />
<div class={["pared", { ve: ready }]} aria-hidden="true">
  <div class="aparta" bind:this={plane}><div class="plano">
    {#each wall as col, c}
      <div class={["columna", { sube: c % 2, va: !still }]} style:--dura="{88 + dice(c, 50) * 46}s" style:animation-play-state={go ? "running" : "paused"}>
        {#each col as l}
          <span style:opacity={l.o}>{#key src}{#if src}<i in:turn={{ late: l.late }} out:turn={{ late: l.late, out: true }}><img {src} alt="" draggable="false" decoding="async" style={l.z > 1 ? `transform:scale(${l.z.toFixed(2)});transform-origin:${l.x.toFixed(0)}% ${l.y.toFixed(0)}%` : undefined} /></i>{/if}{/key}</span>
        {/each}
      </div>
    {/each}
  </div></div>
  <div class="foco"></div>
</div>
