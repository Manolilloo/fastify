<!-- Una persona en una fila: su silueta en su color, su nombre y su código. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { lang } from "../lib/api.svelte";
  import { hueFor, seedOf } from "../lib/friends.svelte";
  import { mark } from "../lib/shape.svelte";
  let { p, note = "", children, oncontextmenu }: { p: { name: string; code: string }; note?: string; children?: Snippet; oncontextmenu?: (e: MouseEvent) => void } = $props();
</script>

<div class="persona" role="listitem" style:--t={hueFor(p.code)} {oncontextmenu}>
  <span class="sello" aria-hidden="true"><svg viewBox="0 0 100 2" preserveAspectRatio="none"><path style:d="path('{mark(seedOf(p.code))}')" /></svg></span>
  <span class="quien"><b class="corta" lang={lang(p.name)}>{p.name}</b><small class="corta">{note || `#${p.code}`}</small></span>
  {@render children?.()}
</div>
