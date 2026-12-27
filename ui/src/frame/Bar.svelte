<!-- Barra: posición, lo que suena y sus mandos. Arrastrada hacia arriba abre la música. -->
<script lang="ts">
  import { api, app, artists, duration, isLiked, now, playing, position, time } from "../lib/api.svelte";
  import { like, songMenu } from "../lib/actions.svelte";
  import type { Icon } from "../lib/icons";
  import { onframe } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { cycleRepeat, setVolume, toggleMute, toggleShuffle } from "../lib/player";
  import { prefs } from "../lib/prefs.svelte";
  import { dragBar } from "../lib/stage.svelte";
  import { setMini } from "../lib/window";
  import Bi from "../parts/Bi.svelte";
  import Ic from "../parts/Ic.svelte";
  import Slider from "../parts/Slider.svelte";
  import LyricsMenu from "./LyricsMenu.svelte";

  let { slot = $bindable() }: { slot?: HTMLElement } = $props();
  const p = $derived(app.player), t = $derived(now()), all = $derived(duration());
  let el = $state<HTMLElement>()!, sec = $state(0), hold = $state<number | null>(null), tip = $state(0);
  $effect(() => dragBar(el));
  // El avance se pinta en el estilo; el número, una vez por segundo.
  $effect(() => { p?.clock; hold; let last = -1e9; return onframe((ms) => {
    const at = hold ?? ms;
    if (Math.abs(at - last) < 160) return;
    last = at;
    el.style.setProperty("--av", all ? (at / all).toFixed(4) : "0");
    const s = Math.floor(at / 1000);
    if (s !== sec) sec = s;
  }); });
  const PROBLEM: Record<string, string> = { offline: "Sin conexión. Sigue en cuanto vuelva", rate_limited: "YouTube pide una pausa. Sigue sola en un rato", unavailable: "Ya no está en YouTube. Busco otra igual", outdated: "Poniendo al día la pieza de YouTube", missing: "Falta una pieza para que suene" };
  const word = $derived(p?.problem ? (PROBLEM[p.problem.kind] ?? p.problem.message) : p?.status === "waiting" ? "Esperando para seguir" : "");
  const MODES: ["nada" | "una" | "toda", Icon, string][] = [["nada", "l0", "Sin letra"], ["una", "l1", "Una línea"], ["toda", "l2", "Toda la letra"]];
  const loud = $derived(p?.muted ? 0 : (p?.volume ?? 1));
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<footer id="barra" bind:this={el} oncontextmenu={(e) => { e.preventDefault(); if (t) songMenu(t, e, { play: () => api("resume") }); }}>
  <Slider class="canto" label="Posición en la canción" value={(hold ?? sec * 1000)} max={all || 1} step={0.02} text="{time(sec * 1000)} de {time(all)}"
    onset={(v) => (hold = v)} ondone={(v) => { api("seek", { ms: Math.round(v) }).then(() => (hold = null)); }} onhover={(v) => (tip = v)}>
    <i class="luz"></i><span class="cursor" style:left="{Math.max(3, Math.min(97, (tip / (all || 1)) * 100))}%">{time(tip)}</span>
  </Slider>
  <div class="hueco" id="huecoBarra" bind:this={slot}></div>
  <button id="abre" class="quien" title="Abrir la música (Ctrl+↑)" onclick={() => (ui.music = !ui.music)}>
    <b class="corta">{t?.title ?? "Nada sonando"}</b>
    <span class={["corta", { av: word }]}>{word || (t ? artists(t) + (t.album && t.album.name !== t.title && t.album.name !== artists(t) ? `, ${t.album.name}` : "") : "Elige algo y empieza")}</span>
  </button>
  <div class="mandos">
    <Bi i="azar" t="Aleatorio" data-hace="azar" aria-pressed={!!p?.shuffle} onclick={toggleShuffle} />
    <Bi i="ant" t="Anterior" data-hace="ant" onclick={() => api("previous")} />
    <button class="toca" aria-label={playing() ? "Pausa" : "Reproducir"} title={playing() ? "Pausa" : "Reproducir"} onclick={() => api("toggle")}><Ic n={playing() ? "pausa" : "play"} /></button>
    <Bi i="sig" t="Siguiente" disabled={!p?.has_next} onclick={() => api("next")} />
    <Bi i="rep" t={{ off: "Repetir", all: "Repitiendo todo", one: "Repitiendo esta" }[p?.repeat ?? "off"]} data-hace="rep" data-modo={p?.repeat} aria-pressed={p?.repeat !== "off"} onclick={cycleRepeat} />
  </div>
  <div class="mas">
    <span class="tiempo">{time(sec * 1000)} / {time(all)}</span>
    {#if t}<Bi i="cor" t={isLiked(t) ? "Quitar de Me gusta" : "Me gusta"} data-hace="gusta" aria-pressed={isLiked(t)} onclick={() => like(t)} />{/if}
    <div class="modos" role="group" aria-label="Letra">
      {#each MODES as [v, i, name]}<Bi {i} t={name} aria-pressed={prefs.lyrics === v} onclick={() => (prefs.lyrics = v)} />{/each}
    </div>
    <LyricsMenu />
    <Bi i="cola" t="Cola (Ctrl+J)" id="bCola" aria-pressed={ui.queue} onclick={() => (ui.queue = !ui.queue)} />
    <Bi i="mini" t="Ventana pequeña (Ctrl+M)" id="bMini" onclick={() => setMini("square")} />
    <Bi i={loud ? "vol" : "mudo"} t={p?.muted ? "Volver a oír" : "Silenciar"} data-hace="mudo" onclick={toggleMute} />
    <div onwheel={(e) => setVolume((p?.volume ?? 1) - Math.sign(e.deltaY) * 0.05)} role="presentation"><Slider class="vol" label="Volumen" value={loud} text="{Math.round(loud * 100)} %" onset={setVolume} /></div>
  </div>
</footer>
