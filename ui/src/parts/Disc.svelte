<!-- Un vinilo pequeño: los surcos y la galleta giran; el brillo se queda quieto, como la luz de una sala. El grande es Turntable. -->
<script lang="ts">
  import Cover from "./Cover.svelte";
  let { src, name }: { src: string | null; name: string } = $props();
</script>

<span class="vin" aria-hidden="true">
  <span class="plato"><i class="surcos"></i><span class="galleta"><Cover {src} {name} lazy={false} /></span></span>
  <i class="brillo"></i>
</span>
