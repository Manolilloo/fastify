<!-- El rótulo del ambiente Muro: el título tan grande como quepa en su sitio y, debajo, quién canta. -->
<script lang="ts">
  import { fly } from "svelte/transition";
  import { toArtist } from "../lib/actions.svelte";
  import { lang } from "../lib/api.svelte";
  import { calm, EASING } from "../lib/motion";
  import type { Song } from "../lib/types";
  let { t }: { t: Song } = $props();
  let head = $state<HTMLElement>()!, w = $state(0), h = $state(0), ready = $state(false);
  document.fonts.ready.then(() => (ready = true));
  /** La letra más grande con la que el título entra entero, sin partir palabras. */
  $effect(() => {
    if (!ready || w < 20 || h < 20) return;
    t.title;
    let a = 12, b = h;
    for (let i = 0; i < 9; i++) {
      const m = (a + b) / 2;
      head.style.fontSize = `${m}px`;
      if (head.offsetHeight <= h && head.scrollWidth <= w) a = m; else b = m;
    }
    head.style.fontSize = `${a.toFixed(1)}px`;
  });
</script>

<div class="rotulo" in:fly={{ y: calm() ? 0 : 22, duration: calm() ? 90 : 620, delay: calm() ? 0 : 200, easing: EASING }} out:fly={{ y: calm() ? 0 : -12, duration: calm() ? 90 : 200 }}>
  <i class="sitio" bind:clientWidth={w} bind:clientHeight={h}></i>
  <h1 lang={lang(t.title)} bind:this={head}>{t.title}</h1>
  <p class="corta">{#each t.artists as a, i}{i ? ", " : ""}<button class="enl" lang={lang(a.name)} onclick={() => toArtist(a)}>{a.name}</button>{/each}</p>
</div>
