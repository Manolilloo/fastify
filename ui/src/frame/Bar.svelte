<!-- Barra: posición, lo que suena y sus mandos. Arrastrada hacia arriba abre el modo cine. -->
<script lang="ts">
  import { api, app, artists, isLiked, now, playing } from "../lib/api.svelte";
  import { like, songMenu } from "../lib/actions.svelte";
  import { eq } from "../lib/eq.svelte";
  import { jam, together } from "../lib/jam.svelte";
  import { pass, rise, spin, trace } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { cycleRepeat, fixed, next, previous, toggleShuffle } from "../lib/player";
  import { side, toggleSide } from "../lib/side.svelte";
  import { dragBar } from "../lib/stage.svelte";
  import { setMini } from "../lib/window";
  import Bi from "../parts/Bi.svelte";
  import Heart from "../parts/Heart.svelte";
  import PlayIcon from "../parts/PlayIcon.svelte";
  import Seek from "../parts/Seek.svelte";
  import Volume from "../parts/Volume.svelte";

  let { slot = $bindable() }: { slot?: HTMLElement } = $props();
  const p = $derived(app.player), t = $derived(now());
  let el = $state<HTMLElement>()!;
  $effect(() => dragBar(el));
  const PROBLEM: Record<string, string> = { offline: "Sin conexión. Sigue en cuanto vuelva", rate_limited: "YouTube pide una pausa. Sigue sola en un rato", unavailable: "Ya no está en YouTube. Busco otra igual", outdated: "Poniendo al día la pieza de YouTube", missing: "Falta una pieza para que suene" };
  const again = $derived({ off: "Repetir", all: "Repitiendo todo", one: "Repitiendo esta" }[p?.repeat ?? "off"]);
  const word = $derived(p?.problem ? (PROBLEM[p.problem.kind] ?? p.problem.message) : p?.status === "waiting" ? "Esperando para seguir" : "");
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<footer id="barra" inert={ui.music} bind:this={el} oncontextmenu={(e) => { e.preventDefault(); if (t) songMenu(t, e, { play: () => api("resume") }); }}>
  <Seek />
  <div class="hueco" id="huecoBarra" bind:this={slot}></div>
  <button id="abre" class="quien" title="Abrir el modo cine (Ctrl+↑)" onclick={() => (ui.music = true)}>
    {#key t?.id}<b class="corta" {@attach rise}>{t?.title ?? "Nada sonando"}</b>{/key}
    <span class={["corta", { av: word }]}>{word || (t ? artists(t) : "Elige algo y empieza")}</span>
  </button>
  <div class="mandos">
    {#if t}<Heart on={isLiked(t)} onclick={() => like(t)} />{:else}<Bi i="cor" t="Me gusta" title={undefined} data-t="Me gusta" data-hace="gusta" />{/if}
    <Bi i="azar" t="Aleatorio" title={undefined} data-t={p?.shuffle ? "Dejar de mezclar" : "Aleatorio"} data-hace="azar" aria-pressed={!fixed() && !!p?.shuffle} disabled={fixed()} onclick={(e) => { trace(e); toggleShuffle(); }} />
    <Bi i="ant" t="Anterior" title={undefined} data-t="Anterior" data-hace="ant" onclick={(e) => { pass(e, -1); previous(); }} />
    <button class="toca" aria-label={playing() ? "Pausa" : "Reproducir"} data-t={playing() ? "Pausa (espacio)" : "Reproducir (espacio)"} data-marcha={playing() || undefined} onclick={() => api("toggle")}><PlayIcon on={playing()} /></button>
    <Bi i="sig" t="Siguiente" title={undefined} data-t="Siguiente" data-hace="sig" disabled={!p?.has_next} onclick={(e) => { pass(e, 1); next(); }} />
    <Bi i="rep" t={again} title={undefined} data-t={again} data-hace="rep" data-modo={p?.repeat} aria-pressed={!fixed() && p?.repeat !== "off"} disabled={fixed()} onclick={(e) => { spin(e); cycleRepeat(); }} />
    <Bi i="cine" t="Modo cine (Ctrl+↑)" title={undefined} data-t="Modo cine (Ctrl+↑)" id="bCine" onclick={() => (ui.music = true)} />
  </div>
  <div class="mas">
    {#if eq.ready}<Bi i="eq" t={`Ecualizador (Ctrl+E)${eq.enabled ? ", encendido" : ""}`} title={undefined} data-t="Ecualizador (Ctrl+E)" id="bEq" data-puesto={eq.enabled || undefined} aria-pressed={ui.eq} onclick={() => { ui.queue = false; ui.eq = !ui.eq; }} />{/if}
    {#if together()}{const n = $derived(jam.now.people.length)}<Bi i="gente" t="Jam, {n === 1 ? "solo tú" : `${n} personas`}" title={undefined} data-t={n === 1 ? "Jam: aún solo tú" : `Jam: sois ${n}`} id="bJam" data-puesto onclick={() => { ui.eq = false; ui.queue = !ui.queue; }} />{/if}
    <Bi i="cola" t="Cola (Ctrl+J)" title={undefined} data-t="Cola (Ctrl+J)" id="bCola" aria-pressed={ui.queue} onclick={() => { ui.eq = false; ui.queue = !ui.queue; }} />
    {#if side.fits}<Bi i="lado" t="Panel del artista (Ctrl+D)" title={undefined} data-t="Panel del artista (Ctrl+D)" id="bLado" aria-pressed={side.on} onclick={toggleSide} />{/if}
    <Bi i="mini" t="Ventana pequeña (Ctrl+M)" title={undefined} data-t="Ventana pequeña (Ctrl+M)" id="bMini" onclick={() => setMini("square")} />
    <Volume />
  </div>
</footer>
