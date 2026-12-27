<!-- Estante: una fila de fichas que corre de lado. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import { rise, smooth } from "../lib/motion";
  import Bi from "./Bi.svelte";
  let { head, children }: { head: Snippet; children: Snippet } = $props();
  let box = $state<HTMLElement>()!;
  let start = $state(true), end = $state(false);
  const look = () => { start = box.scrollLeft < 4; end = box.scrollLeft + box.clientWidth > box.scrollWidth - 4; };
  /** A dónde va mientras corre: pulsar varias veces seguidas suma, no vuelve a contar desde medio camino. */
  let goal = -1;
  const run = (d: number) => {
    goal = Math.max(0, Math.min(box.scrollWidth - box.clientWidth, (goal < 0 ? box.scrollLeft : goal) + d * box.clientWidth * 0.85));
    box.scrollTo({ left: goal, behavior: smooth() });
  };
  $effect(() => { const o = new ResizeObserver(look); o.observe(box); return () => o.disconnect(); });
</script>

<section class="sec estante" {@attach rise}>
  <div class="cabe">
    {@render head()}
    <span hidden={start && end}><Bi i="atras" t="Atrás en la fila" disabled={start} onclick={() => run(-1)} /><Bi i="atras" t="Más" style="rotate:180deg" disabled={end} onclick={() => run(1)} /></span>
  </div>
  <div class="corre" data-flechas bind:this={box} onscroll={look} onscrollend={() => (goal = -1)} onwheel={() => (goal = -1)}>{@render children()}</div>
</section>
