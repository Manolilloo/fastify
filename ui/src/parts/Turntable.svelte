<!-- El vinilo del modo cine: la portada impresa en el disco entero. Arranca y frena como uno de verdad, y se gira con la mano para mover la canción. -->
<script lang="ts">
  import { app, duration, time } from "../lib/api.svelte";
  import { deck, held, LAP, plate } from "../lib/deck.svelte";
  import { calm } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { prefs } from "../lib/prefs.svelte";
  import { Spin } from "../lib/spin";
  import Cover from "./Cover.svelte";
  let { src, name, who }: { src: string | null; name: string; who: string } = $props();
  let el = $state<HTMLElement>()!, dish = $state<HTMLElement>()!;
  const on = $derived(!!app.player?.clock.rate && ui.music && !ui.mini && !prefs.saver && !calm());
  $effect(() => {
    const spin = new Spin(dish, LAP), go = () => (on ? spin.run() : spin.brake()), me = { el, spin, go };
    plate.now = me;
    $effect(() => { on; if (deck.hold == null) go(); });
    return () => { spin.stop(); if (plate.now === me) plate.now = null; };
  });
</script>

<span class="vin impreso" aria-hidden="true" bind:this={el}>
  <span class="plato" bind:this={dish}><Cover {src} {name} lazy={false} /><i class="surcos"></i><span class="galleta"><b class="corta">{name}</b><small class="corta">{who}</small></span></span>
  <i class="brillo"></i>
  <span class={["aqui", { ve: deck.hold != null }]}><b>{held()}</b><small>{time(duration())}</small></span>
</span>
