<!-- Tres barras en la canción que suena. Van a saltos con el reloj de la app: animadas sin parar gastaban un núcleo entero. -->
<script lang="ts">
  import { app } from "../lib/api.svelte";
  import { calm, onframe } from "../lib/motion";
  let el = $state<HTMLElement>()!;
  $effect(() => { app.player?.clock; let last = -1; return onframe((ms) => {
    const n = calm() ? 0 : Math.floor(ms / 160);
    if (n === last) return;
    last = n;
    [...el.children].forEach((b, i) => { (b as HTMLElement).style.transform = `scaleY(${(0.25 + 0.75 * Math.abs(Math.sin(n * (0.9 + i * 0.55) + i * 1.7))).toFixed(2)})`; });
  }); });
</script>

<span class="ecu" bind:this={el}><i></i><i></i><i></i></span>
