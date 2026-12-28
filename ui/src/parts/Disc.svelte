<!-- Un vinilo: los surcos y la galleta giran; el brillo se queda quieto, como la luz de una sala. `full`: la portada impresa en el disco entero. -->
<script lang="ts">
  import Cover from "./Cover.svelte";
  let { src, name, full = false }: { src: string | null; name: string; full?: boolean } = $props();
</script>

<span class={["vin", { impreso: full }]} aria-hidden="true">
  <span class="plato">{#if full}<Cover {src} {name} lazy={false} />{/if}<i class="surcos"></i><span class="galleta">{#if !full}<Cover {src} {name} lazy={false} />{/if}</span></span>
  <i class="brillo"></i>
</span>
