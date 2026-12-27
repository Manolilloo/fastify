<!-- Barra: posición, lo que suena y sus mandos. Arrastrada hacia arriba abre el modo cine. -->
<script lang="ts">
  import { api, app, artists, duration, isLiked, now, playing, time } from "../lib/api.svelte";
  import { like, songMenu } from "../lib/actions.svelte";
  import { eq } from "../lib/eq.svelte";
  import { onframe, rise } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { DIRECT, direct } from "../lib/sound";
  import { cycleRepeat, next, previous, setVolume, toggleMute, toggleShuffle } from "../lib/player";
  import { dragBar } from "../lib/stage.svelte";
  import { setMini } from "../lib/window";
  import Bi from "../parts/Bi.svelte";
  import Heart from "../parts/Heart.svelte";
  import Muda from "../parts/Muda.svelte";
  import Slider from "../parts/Slider.svelte";

  let { slot = $bindable() }: { slot?: HTMLElement } = $props();
  const p = $derived(app.player), t = $derived(now()), all = $derived(duration());
  let el = $state<HTMLElement>()!, sec = $state(0), hold = $state<number | null>(null), tip = $state(0);
  $effect(() => dragBar(el));
  // El avance se pinta en el estilo; el número, una vez por segundo.
  $effect(() => { p?.clock; hold; let last = -1e9; return onframe((ms) => {
    const at = hold ?? ms;
    if (hold == null && Math.abs(at - last) < 160) return;
    last = at;
    el.style.setProperty("--av", all ? (at / all).toFixed(4) : "0");
    const s = Math.floor(at / 1000);
    if (s !== sec) sec = s;
  }); });
  const PROBLEM: Record<string, string> = { offline: "Sin conexión. Sigue en cuanto vuelva", rate_limited: "YouTube pide una pausa. Sigue sola en un rato", unavailable: "Ya no está en YouTube. Busco otra igual", outdated: "Poniendo al día la pieza de YouTube", missing: "Falta una pieza para que suene" };
  const word = $derived(p?.problem ? (PROBLEM[p.problem.kind] ?? p.problem.message) : p?.status === "waiting" ? "Esperando para seguir" : "");
  const loud = $derived(p?.muted ? 0 : (p?.volume ?? 1));
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<footer id="barra" bind:this={el} oncontextmenu={(e) => { e.preventDefault(); if (t) songMenu(t, e, { play: () => api("resume") }); }}>
  <div class="avance">
    <span>{time(sec * 1000)}</span>
    <Slider class="canto" label="Posición en la canción" value={hold ?? sec * 1000} max={all || 1} step={0.02} text="{time(sec * 1000)} de {time(all)}"
      onset={(v) => (hold = v)} ondone={(v) => { api("seek", { ms: Math.round(v) }).then(() => (hold = null)); }} onhover={(v) => (tip = v)}>
      <div class="riel"><i class="luz"></i></div><i class="bola"></i><span class="cursor" style:left="{((hold ?? tip) / (all || 1)) * 100}%">{time(hold ?? tip)}</span>
    </Slider>
    <span>{time(all)}</span>
  </div>
  <div class="hueco" id="huecoBarra" bind:this={slot}></div>
  <button id="abre" class="quien" title={ui.music ? "Cerrar el modo cine (Esc)" : "Abrir el modo cine (Ctrl+↑)"} onclick={() => (ui.music = !ui.music)}>
    {#key t?.id}<b class="corta" {@attach rise}>{t?.title ?? "Nada sonando"}</b>{/key}
    <span class={["corta", { av: word }]}>{word || (t ? artists(t) : "Elige algo y empieza")}</span>
  </button>
  <div class="mandos">
    {#if t}<Heart on={isLiked(t)} onclick={() => like(t)} />{:else}<Bi i="cor" t="Me gusta" data-hace="gusta" />{/if}
    <Bi i="azar" t="Aleatorio" data-hace="azar" aria-pressed={!!p?.shuffle} onclick={toggleShuffle} />
    <Bi i="ant" t="Anterior" data-hace="ant" onclick={previous} />
    <button class="toca" aria-label={playing() ? "Pausa" : "Reproducir"} title={playing() ? "Pausa" : "Reproducir"} onclick={() => api("toggle")}><Muda a="play" b="pausa" on={playing()} /></button>
    <Bi i="sig" t="Siguiente" disabled={!p?.has_next} onclick={next} />
    <Bi i="rep" t={{ off: "Repetir", all: "Repitiendo todo", one: "Repitiendo esta" }[p?.repeat ?? "off"]} data-hace="rep" data-modo={p?.repeat} aria-pressed={p?.repeat !== "off"} onclick={cycleRepeat} />
    <Bi i="cine" t={ui.music ? "Cerrar el modo cine (Esc)" : "Modo cine (Ctrl+↑)"} id="bCine" aria-pressed={ui.music} onclick={() => (ui.music = !ui.music)} />
  </div>
  <div class="mas">
    {#if eq.ready}<Bi i="eq" t={`Ecualizador (Ctrl+E)${eq.enabled ? ", encendido" : ""}`} id="bEq" data-puesto={eq.enabled || undefined} aria-pressed={ui.eq} onclick={() => { ui.queue = false; ui.eq = !ui.eq; }} />{/if}
    <Bi i="cola" t="Cola (Ctrl+J)" id="bCola" aria-pressed={ui.queue} onclick={() => { ui.eq = false; ui.queue = !ui.queue; }} />
    <Bi i="mini" t="Ventana pequeña (Ctrl+M)" id="bMini" onclick={() => setMini("square")} />
    <button class="bi" disabled={direct()} aria-label={p?.muted ? "Volver a oír" : "Silenciar"} title={direct() ? DIRECT : p?.muted ? "Volver a oír" : "Silenciar"} onclick={toggleMute} onwheel={(e) => setVolume((p?.volume ?? 1) - Math.sign(e.deltaY) * 0.05)}><Muda a="vol" b="mudo" on={!loud} /></button>
    <div onwheel={(e) => setVolume((p?.volume ?? 1) - Math.sign(e.deltaY) * 0.05)} role="presentation" class="volumen" inert={direct()} title={direct() ? DIRECT : undefined}><Slider class="vol" label="Volumen" value={loud} text="{Math.round(loud * 100)} %" onset={setVolume} /></div>
  </div>
</footer>
