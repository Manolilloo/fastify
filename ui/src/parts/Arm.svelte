<!-- El brazo: la aguja avanza hacia el centro con la canción, se levanta en pausa y vuelve a su sitio para cambiar de disco. -->
<script lang="ts">
  import { app, duration } from "../lib/api.svelte";
  import { deck } from "../lib/deck.svelte";
  import { calm, onframe } from "../lib/motion";
  const REST = -7, IN = 2, OUT = 31.3;
  let el = $state<HTMLElement>()!, away = $state(false);
  const id = $derived(app.player?.song?.id), up = $derived(away || deck.hold != null || !app.player?.clock.rate);
  let seen: number | undefined, was = REST;
  /** Un cambio grande se ve ir; el avance normal es tan lento que va a saltitos de nada. */
  function put(a: number) {
    if (Math.abs(a - was) < 0.08) return;
    el.classList.toggle("va", Math.abs(a - was) > 1.2 && deck.hold == null && !calm());
    was = a;
    el.style.rotate = `${a.toFixed(2)}deg`;
  }
  $effect(() => {
    if (id === seen) return;
    const first = seen === undefined;
    seen = id;
    if (first) return;
    away = true;
    const t = setTimeout(() => (away = false), calm() ? 0 : 900);
    return () => clearTimeout(t);
  });
  $effect(() => { const off = away, by = deck.hold, all = duration(); return onframe((ms) => put(off || !all ? REST : IN + (OUT - IN) * Math.min(1, (by ?? ms) / all))); });
</script>

<span class={["brazo", { alza: up }]} aria-hidden="true" bind:this={el} style:rotate="{REST}deg">
  <svg viewBox="-12 -14 24 72"><g class="tubo"><path d="M0-9V34Q0 41-3.2 45L-5 48.5" /><rect x="-3" y="-12.5" width="6" height="7.5" rx="1.6" /><path class="cap" d="M-3.3 45.3-6.9 51.8-3.9 53.4-.6 47.2Z" /></g></svg>
  <i class="base"></i>
</span>
