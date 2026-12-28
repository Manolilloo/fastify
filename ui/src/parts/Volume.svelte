<!-- El volumen: silenciar y su deslizador, una cuña que engorda hacia lo fuerte. Con la rueda encima también cambia. -->
<script lang="ts">
  import { app } from "../lib/api.svelte";
  import { setVolume, toggleMute } from "../lib/player";
  import { DIRECT, direct } from "../lib/sound";
  import Slider from "./Slider.svelte";
  let { up = false }: { up?: boolean } = $props();
  const p = $derived(app.player), loud = $derived(p?.muted ? 0 : (p?.volume ?? 1));
  const wheel = (e: WheelEvent) => setVolume((p?.volume ?? 1) - Math.sign(e.deltaY) * 0.05);
  const word = $derived(p?.muted ? "Volver a oír" : "Silenciar");
  const WEDGE = "M3 7.500 94 .6Q100 .2 100 5V15Q100 19.800 94 19.400L3 12.500Q0 12.200 0 10T3 7.500Z";
</script>

<button class="bi" disabled={direct()} aria-label={word} title={up ? word : undefined} data-t={direct() ? DIRECT : word} onclick={toggleMute} onwheel={wheel}>
  <!-- Una onda, dos o el aspa, según lo fuerte que esté. -->
  <svg class="ic altavoz" data-n={!loud ? 0 : loud < 0.45 ? 1 : 2} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 9.500v5h3.500l4.500 4v-13l-4.500 4H4Z" /><path class="o1" pathLength="1" d="M15.500 9a4.200 4.200 0 0 1 0 6" /><path class="o2" pathLength="1" d="M18 6.500a7.800 7.800 0 0 1 0 11" /><path class="ax" pathLength="1" d="m16 9.500 5 5" /><path class="ax" pathLength="1" d="m21 9.500-5 5" /></svg>
</button>
<div onwheel={wheel} role="presentation" class={["volumen", { depie: up }]} inert={direct()} title={direct() ? DIRECT : undefined}>
  {#if up}<Slider class="alza" up label="Volumen" value={loud} text="{Math.round(loud * 100)} %" onset={setVolume} />
  {:else}<Slider class="cuna" label="Volumen" value={loud} text="{Math.round(loud * 100)} %" onset={setVolume}>
    <div class="cinta"><svg class="falta" viewBox="0 0 100 20" preserveAspectRatio="none" aria-hidden="true"><path d={WEDGE} /></svg><svg class="luz" viewBox="0 0 100 20" preserveAspectRatio="none" aria-hidden="true"><path d={WEDGE} /></svg></div>
    <i class="aguja"></i><span class="cursor"><b>{Math.round(loud * 100)} %</b></span>
  </Slider>{/if}
</div>
