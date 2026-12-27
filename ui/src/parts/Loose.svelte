<!-- Canción suelta de Inicio: portada mediana, nombre y su botón. Pulsarla la abre. -->
<script lang="ts">
  import { artists, coverOf, lang, middle } from "../lib/api.svelte";
  import { playOne, songMenu, songPlace, toSong } from "../lib/actions.svelte";
  import type { Item } from "../lib/types";
  import Bi from "./Bi.svelte";
  import Cover from "./Cover.svelte";
  let { t, num = 0 }: { t: Item; num?: number } = $props();
</script>

<div class={["suelta", { puesto: num }]} data-vuela data-lugar={songPlace(t)} role="button" tabindex="0" onclick={(e) => toSong(t, e.currentTarget)}
  onkeydown={(e) => { if (e.key === "Enter" && e.target === e.currentTarget) { e.preventDefault(); toSong(t, e.currentTarget); } }} oncontextmenu={(e) => { e.preventDefault(); songMenu(t, e); }}>
  {#if num}<i>{num}</i>{/if}
  <i class="frente"><Cover src={middle(coverOf(t, true))} name={t.title} /></i>
  <span style="min-width:0"><b class="corta" lang={lang(t.title)}>{t.title}</b><small class="corta" lang={lang(artists(t))}>{artists(t)}</small></span>
  <Bi i="play" t="Poner {t.title}" tabindex={-1} onclick={(e) => { e.stopPropagation(); playOne(t); }} />
</div>
