<!-- El modo cine en el móvil: la portada arriba y todos los mandos abajo, donde llega el pulgar. No se esconden. -->
<script lang="ts">
  import { api, app, isLiked, lang, now, playing } from "../lib/api.svelte";
  import { like, playedFrom, songMenu, toArtist } from "../lib/actions.svelte";
  import { eq } from "../lib/eq.svelte";
  import type { Icon } from "../lib/icons";
  import { lyric, words } from "../lib/lyrics.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import { pass, rise, spin, trace } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { cycleRepeat, fixed, next, previous, toggleShuffle } from "../lib/player";
  import { prefs } from "../lib/prefs.svelte";
  import { badge } from "../lib/sound";
  import { dragBar, stage } from "../lib/stage.svelte";
  import { toast } from "../lib/toast.svelte";
  import CineAdjust from "../frame/CineAdjust.svelte";
  import Bi from "../parts/Bi.svelte";
  import Heart from "../parts/Heart.svelte";
  import PlayIcon from "../parts/PlayIcon.svelte";
  import Seek from "../parts/Seek.svelte";
  import { slideSong } from "./movil";
  const p = $derived(app.player), t = $derived(now());
  let grip = $state<HTMLElement>()!, top = $state<HTMLElement>()!;
  const slide = slideSong(() => [document.getElementById("viajera"), document.getElementById("ficha")]);
  $effect(() => dragBar(grip, { close: true, slide }));
  $effect(() => dragBar(top, { close: true }));
  const none = $derived(lyric.verses.length ? "" : words.busy ? "Buscando la letra…" : words.view?.instrumental ? "Es instrumental: no tiene letra" : "Esta canción no tiene letra");
  type View = { i: Icon; t: string; on: boolean; no?: string; f: () => void };
  const views = $derived<View[]>([
    { i: "vLetra", t: "La letra entera", on: stage.mode === "toda", no: none, f: () => (prefs.lyrics = "toda") },
    { i: "vVerso", t: "Verso a verso", on: stage.mode === "una", no: none || (lyric.timed ? "" : "Esta letra no tiene tiempos: solo se puede leer entera"), f: () => (prefs.lyrics = "una") },
    ...([["carta", "vCarta", "Solo la portada"], ["vinilo", "vDisco", "Solo el vinilo"]] as const).map(([k, i, t]) => ({ i, t, on: stage.mode === "nada" && prefs.art === k, f: () => { prefs.art = k; if (lyric.verses.length) prefs.lyrics = "nada"; } })),
  ]);
  const at = $derived(views.findIndex((v) => v.on));
  const repeat = $derived({ off: "Repetir", all: "Repitiendo todo", one: "Repitiendo esta" }[p?.repeat ?? "off"]);
</script>

<div class="c-agarra" aria-hidden="true" bind:this={grip}></div>
<div class="c-arriba" bind:this={top}>
  <Bi i="abajo" t="Cerrar" id="cerrarcine" onclick={() => (ui.music = false)} />
  <span class="corta">{playedFrom.name || (playedFrom.seed && playedFrom.seed !== t?.title ? `Parecido a «${playedFrom.seed}»` : "")}</span>
  <Bi i="puntos" t="Más opciones" onclick={(e) => { if (t) songMenu(t, e, { play: () => api("resume") }); }} />
</div>
<div class="c-pie" id="opcine" role="group" aria-label="Mandos">
  {#if t}
    <div class="c-quien">
      {#key t.id}<div {@attach rise}><h1 class="corta" lang={lang(t.title)}>{t.title}</h1>
        <p class="corta">{#if badge()}<span class="chapa">{badge()}</span> {/if}{#each t.artists as a, i}{i ? ", " : ""}<button class="enl" lang={lang(a.name)} onclick={() => toArtist(a)}>{a.name}</button>{/each}</p></div>{/key}
      <Heart on={isLiked(t)} onclick={() => like(t)} />
    </div>
  {/if}
  <Seek />
  <div class="c-mandos">
    <Bi i="azar" t={p?.shuffle ? "Quitar el aleatorio" : "Aleatorio"} data-hace="azar" aria-pressed={!fixed() && !!p?.shuffle} disabled={fixed()} onclick={(e) => { trace(e); toggleShuffle(); }} />
    <Bi i="ant" t="Anterior" onclick={(e) => { pass(e, -1); previous(); }} />
    <button class="toca" aria-label={playing() ? "Pausa" : "Reproducir"} data-marcha={playing() || undefined} onclick={() => api("toggle")}><PlayIcon on={playing()} /></button>
    <Bi i="sig" t="Siguiente" disabled={!p?.has_next} onclick={(e) => { pass(e, 1); next(); }} />
    <Bi i="rep" t={repeat} data-hace="rep" data-modo={p?.repeat} aria-pressed={!fixed() && p?.repeat !== "off"} disabled={fixed()} onclick={(e) => { spin(e); cycleRepeat(); }} />
  </div>
  <div class="c-mas">
    <div class="vistas" role="group" aria-label="Qué se ve" style:--k={at}>
      <i aria-hidden="true"></i>
      {#each views as v (v.i)}<Bi i={v.i} t={v.t} aria-pressed={v.on} aria-disabled={!!v.no} onclick={() => (v.no ? toast(v.no, { icon: "info" }) : v.f())} />{/each}
    </div>
    <Bi i="edita" t="Personalizar" onclick={(e) => openMenu([{ part: CineAdjust }], e, { up: true })} />
    {#if eq.ready}<Bi i="eq" t="Ecualizador" data-puesto={eq.enabled || undefined} onclick={() => (ui.eq = true)} />{/if}
    <Bi i="persona" t="El artista y sus vídeos" onclick={() => (ui.side = true)} />
    <Bi i="cola" t="Lo que viene después" onclick={() => (ui.queue = true)} />
  </div>
</div>
