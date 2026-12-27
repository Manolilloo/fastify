<!-- Dos dibujos en el mismo sitio: al cambiar, uno se funde en el otro. -->
<script lang="ts">
  import type { Icon } from "../lib/icons";
  import Ic from "./Ic.svelte";
  let { a, b, on }: { a: Icon; b: Icon; on: boolean } = $props();
</script>

<span class="muda"><Ic n={a} no={on} /><Ic n={b} no={!on} /></span>
