<!-- Una persona en una fila: su silueta en su color, su nombre y su código. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { lang } from "../lib/api.svelte";
  import Seal from "./Seal.svelte";
  let { p, note = "", away = false, children, oncontextmenu }: { p: { name: string; code: string }; note?: string; away?: boolean; children?: Snippet; oncontextmenu?: (e: MouseEvent) => void } = $props();
</script>

<div class={["persona", { fuera: away }]} role="listitem" {oncontextmenu}>
  <Seal code={p.code} />
  <span class="quien"><b class="corta" lang={lang(p.name)}>{p.name}</b><small class="corta">{note || `#${p.code}`}</small></span>
  {@render children?.()}
</div>
