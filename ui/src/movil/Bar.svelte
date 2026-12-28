<!-- El reproductor pequeño, encima de las pestañas. Tocarlo o subirlo abre el modo cine; de lado, cambia de canción. -->
<script lang="ts">
  import { api, app, artists, duration, now, playing } from "../lib/api.svelte";
  import { jam, together } from "../lib/jam.svelte";
  import { onframe, pass, rise } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { next } from "../lib/player";
  import { dragBar } from "../lib/stage.svelte";
  import Bi from "../parts/Bi.svelte";
  import PlayIcon from "../parts/PlayIcon.svelte";
  import { slideSong } from "./movil";

  let { slot = $bindable() }: { slot?: HTMLElement } = $props();
  const p = $derived(app.player), t = $derived(now());
  let el = $state<HTMLElement>()!, name = $state<HTMLElement>()!, line = $state<HTMLElement>()!;
  $effect(() => dragBar(el, { slide: slideSong(() => [name, document.getElementById("viajera")]) }));
  $effect(() => { p?.clock; const all = duration(); return onframe((ms) => { line.style.transform = `scaleX(${all ? Math.min(1, ms / all).toFixed(4) : 0})`; }); });
  const PROBLEM: Record<string, string> = { offline: "Sin conexión. Sigue en cuanto vuelva", rate_limited: "YouTube pide una pausa", unavailable: "Ya no está en YouTube", outdated: "Poniendo al día la pieza de YouTube", missing: "Falta una pieza para que suene" };
  const word = $derived(p?.problem ? (PROBLEM[p.problem.kind] ?? p.problem.message) : p?.status === "waiting" ? "Esperando para seguir" : "");
</script>

<footer id="barra" inert={ui.music || !t} bind:this={el}>
  <div class="hueco" id="huecoBarra" bind:this={slot}></div>
  <button id="abre" class="quien" aria-label="Abrir lo que suena" onclick={() => (ui.music = true)}>
    <span bind:this={name}>{#key t?.id}<b class="corta" {@attach rise}>{t?.title ?? ""}</b>{/key}
      <small class={["corta", { av: word }]}>{word || (t ? artists(t) : "")}</small></span>
  </button>
  {#if together()}<Bi i="gente" t="Jam, {jam.now.people.length} personas" class="enjam" onclick={() => (ui.queue = true)} />{/if}
  <button class="toca" aria-label={playing() ? "Pausa" : "Reproducir"} data-marcha={playing() || undefined} onclick={() => api("toggle")}><PlayIcon on={playing()} /></button>
  <Bi i="sig" t="Siguiente" disabled={!p?.has_next} onclick={(e) => { pass(e, 1); next(); }} />
  <i class="hilo" aria-hidden="true"><i bind:this={line}></i></i>
</footer>
