<!-- Ficha: portada con el nombre debajo. Con `onopen` se entra; con `onplay` se pone. -->
<script lang="ts">
  import { lang, middle } from "../lib/api.svelte";
  import Cover from "./Cover.svelte";
  import Ic from "./Ic.svelte";
  let { cover, title, sub, round = false, onopen, onplay, onmenu }: {
    cover: string | null; title: string; sub: string; round?: boolean; onopen?: (el: Element) => void; onplay?: () => void; onmenu?: (e: Event) => void;
  } = $props();
  const click = (e: Event) => (onopen ? onopen(e.currentTarget as Element) : onplay?.());
</script>

<div class={["ficha", { red: round }]} role="button" tabindex="0" onclick={click}
  onkeydown={(e) => { if (e.key === "Enter" && e.target === e.currentTarget) { e.preventDefault(); click(e); } }}
  oncontextmenu={(e) => { e.preventDefault(); onmenu?.(e); }}>
  <i class="port">
    <Cover src={middle(cover)} name={title} />
    {#if onplay}<button class="da" tabindex="-1" aria-label="Poner {title}" onclick={(e) => { e.stopPropagation(); onplay(); }}><Ic n="play" /></button>{/if}
  </i>
  <b class="corta" lang={lang(title)}>{title}</b>
  <small class="corta" style="display:block" lang={lang(sub)}>{sub}</small>
</div>
