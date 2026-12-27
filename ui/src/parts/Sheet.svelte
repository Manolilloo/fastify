<!-- Hoja de cristal: la portada tras el acanalado, que se aparta al señalarla. -->
<script lang="ts">
  import { lang } from "../lib/api.svelte";
  import { glass } from "../lib/glass.svelte";
  import Cover from "./Cover.svelte";
  import Ic from "./Ic.svelte";
  let { cover, title, sub, onopen, onplay, onmenu }: {
    cover: string | null; title: string; sub: string; onopen: (el: Element) => void; onplay: () => void; onmenu?: (e: Event) => void;
  } = $props();
</script>

<div class="hoja" role="group" oncontextmenu={(e) => { e.preventDefault(); onmenu?.(e); }}>
  <canvas {@attach glass(() => cover)}></canvas>
  <span class="clara"><Cover src={cover} name={title} /></span>
  <button class="ent" aria-label={title} onclick={(e) => onopen(e.currentTarget)}></button>
  <button class="da" aria-label="Poner {title}" onclick={onplay}><Ic n="play" /></button>
  <span class="pie"><b lang={lang(title)}>{title}</b><small>{sub}</small></span>
</div>
