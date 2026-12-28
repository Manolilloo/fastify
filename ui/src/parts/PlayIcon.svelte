<!-- Reproducir y pausa en un solo dibujo: el triángulo se parte en dos barras, y al revés. -->
<script lang="ts">
  let { on }: { on: boolean } = $props();
</script>

<svg class={["ic", "enmarcha", { on }]} viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path /><path /></svg>
