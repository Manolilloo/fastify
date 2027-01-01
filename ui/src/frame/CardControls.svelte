<!-- Lo que sale al pasar el ratón por la tarjeta o por el disco: me gusta en grande, los mandos, el avance y el volumen a su lado. -->
<script lang="ts">
  import { api, app, isLiked, playing } from "../lib/api.svelte";
  import { like } from "../lib/actions.svelte";
  import { burst } from "../lib/burst";
  import { calm, pass, spin, trace } from "../lib/motion";
  import { cycleRepeat, fixed, next, previous, toggleShuffle } from "../lib/player";
  import type { Song } from "../lib/types";
  import PlayIcon from "../parts/PlayIcon.svelte";
  import Bi from "../parts/Bi.svelte";
  import Ic from "../parts/Ic.svelte";
  import Seek from "../parts/Seek.svelte";
  import Volume from "../parts/Volume.svelte";
  let { t }: { t: Song } = $props();
  const p = $derived(app.player), on = $derived(isLiked(t));
  function heart(e: MouseEvent) {
    if (!calm()) (e.currentTarget as Element).firstElementChild!.animate([{ scale: 1 }, { scale: 0.8, offset: 0.2 }, { scale: 1.16, offset: 0.55 }, { scale: 1 }], { duration: 460, easing: "ease-out" });
    if (!on) burst((e.currentTarget as Element).firstElementChild!, true);
    like(t);
  }
</script>

<div class="sobre">
  <button class="corazon" aria-pressed={on} aria-label={on ? "Quitar de Me gusta" : "Me gusta"} onclick={heart}><Ic n="cor" /></button>
  <div class="bajo">
    <Seek />
    <div class="fila-cine">
      <Bi i="azar" t="Aleatorio" aria-pressed={!fixed() && !!p?.shuffle} disabled={fixed()} onclick={(e) => { trace(e); toggleShuffle(); }} />
      <Bi i="ant" t="Anterior" onclick={(e) => { pass(e, -1); previous(); }} />
      <button class="bi" aria-label={playing() ? "Pausa" : "Reproducir"} onclick={() => api("toggle")}><PlayIcon on={playing()} /></button>
      <Bi i="sig" t="Siguiente" disabled={!p?.has_next} onclick={(e) => { pass(e, 1); next(); }} />
      <Bi i="rep" t={{ off: "Repetir", all: "Repitiendo todo", one: "Repitiendo esta" }[p?.repeat ?? "off"]} data-hace="rep" data-modo={p?.repeat} aria-pressed={!fixed() && p?.repeat !== "off"} disabled={fixed()} onclick={(e) => { spin(e); cycleRepeat(); }} />
    </div>
  </div>
</div>
<div class="mandovol"><Volume up /></div>
