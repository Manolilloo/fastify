<!-- Ficha: su forma dice qué es. Pulsarla la abre; el botón la pone. `wide` escribe el nombre encima, para el mosaico. -->
<script lang="ts">
  import { lang } from "../lib/api.svelte";
  import Art, { type Kind } from "./Art.svelte";
  import Covers from "./Covers.svelte";
  import Ic from "./Ic.svelte";
  let { kind, cover, covers, title, sub, at, over = false, sharp = false, onopen, onplay, onmenu }: {
    kind: Kind; cover: string | null; covers?: string[]; title: string; sub: string;
    /** A qué pantalla lleva: al volver, la portada regresa aquí. */
    at?: string; over?: boolean; sharp?: boolean; onopen: (el: Element) => void; onplay?: () => void; onmenu?: (e: Event) => void;
  } = $props();
</script>

<div class={["ficha", { encima: over }]} data-k={kind} data-vuela data-lugar={at} role="button" tabindex="0" onclick={(e) => onopen(e.currentTarget)}
  onkeydown={(e) => { if (e.key === "Enter" && e.target === e.currentTarget) { e.preventDefault(); onopen(e.currentTarget); } }}
  oncontextmenu={(e) => { e.preventDefault(); onmenu?.(e); }}>
  <Art {kind}>
    <div class="frente"><Covers {cover} {covers} name={title} {sharp} /></div>
    {#if onplay}<button class="da" tabindex="-1" aria-label="Poner {title}" onclick={(e) => { e.stopPropagation(); onplay(); }}><Ic n="play" /></button>{/if}
  </Art>
  <div class="txt"><b class="corta" lang={lang(title)}>{title}</b><small class="corta" lang={lang(sub)}>{sub}</small></div>
</div>
