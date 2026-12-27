<!-- La portada tras el cristal, a ventana completa. Se pinta una vez por canción. -->
<script lang="ts">
  import { app, call, colorOf, coverOf, now } from "../lib/api.svelte";
  import { paintGlass } from "../lib/glass.svelte";
  import { calm } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { prefs, tint } from "../lib/prefs.svelte";
  let box = $state<HTMLElement>()!, size = $state(0), turn = 0;
  const src = $derived(now() ? coverOf(now()!, true) : null);
  const color = $derived(now() ? colorOf(now()!) : null);

  async function paint(src: string | null, relief: number, saver: boolean) {
    const mine = ++turn, c = document.createElement("canvas");
    c.style.opacity = "0";
    box.append(c);
    await paintGlass(c, { src, ribs: Math.max(28, innerWidth / 44), relief: Math.min(1.1, relief * 2.4), blur: 8, scale: saver ? 0.35 : 0.6, cap: 1 });
    if (mine !== turn) return c.remove();
    c.style.opacity = "";
    c.animate([{ opacity: 0 }, { opacity: 1 }], { duration: calm() ? 120 : 620, easing: "ease" }).onfinish = () => { while (box.firstChild && box.firstChild !== c) box.firstChild.remove(); };
  }
  $effect(() => { size; if (!ui.mini) paint(src, prefs.relief, prefs.saver); });
  $effect(() => { prefs.color; prefs.hue; tint(color); });
  // El color puede faltar la primera vez: se pide y llega con el evento «colors».
  $effect(() => { const t = now(); if (t?.cover && !color) call<Record<string, string>>("colors", { covers: [t.cover] }).then((c) => Object.assign(app.colors, c)).catch(() => {}); });
  let timer = 0;
</script>

<svelte:window onresize={() => { clearTimeout(timer); timer = window.setTimeout(() => size++, 160); }} />
<div id="fondo" aria-hidden="true" bind:this={box}></div>
<div id="velo" aria-hidden="true"></div>
