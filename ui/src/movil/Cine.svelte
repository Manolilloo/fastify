<!-- El modo cine en el móvil: la portada arriba y todos los mandos abajo, donde llega el pulgar. No se esconden. -->
<script lang="ts">
  import { api, app, isLiked, lang, now, playing } from "../lib/api.svelte";
  import { like, playedFrom, songMenu, toArtist } from "../lib/actions.svelte";
  import { lyric, words } from "../lib/lyrics.svelte";
  import { turnDisc } from "../lib/deck.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import { pass, rise } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { next, previous } from "../lib/player";
  import { prefs } from "../lib/prefs.svelte";
  import { badge } from "../lib/sound";
  import { dragBar } from "../lib/stage.svelte";
  import { toast } from "../lib/toast.svelte";
  import CineAdjust from "../frame/CineAdjust.svelte";
  import Bi from "../parts/Bi.svelte";
  import Heart from "../parts/Heart.svelte";
  import PlayIcon from "../parts/PlayIcon.svelte";
  import Seek from "../parts/Seek.svelte";
  import Moods from "../frame/Moods.svelte";
  import { buzz, slideSong } from "./movil";
  const p = $derived(app.player), t = $derived(now());
  let grip = $state<HTMLElement>()!, top = $state<HTMLElement>()!;
  const slide = slideSong(() => [document.getElementById("viajera"), document.getElementById("ficha")]);
  // El borde del disco lo gira; el centro sigue cerrando y cambiando de canción. Se mira antes de que llegue a los otros gestos.
  $effect(() => { const turn = (e: PointerEvent) => { if (turnDisc(e, grip, 0.5)) e.stopImmediatePropagation(); }; grip.addEventListener("pointerdown", turn, true); return () => grip.removeEventListener("pointerdown", turn, true); });
  $effect(() => dragBar(grip, { close: true, slide }));
  $effect(() => dragBar(top, { close: true }));
  const none = $derived(lyric.verses.length ? "" : words.busy ? "Buscando la letra…" : words.view?.instrumental ? "Es instrumental: no tiene letra" : "Esta canción no tiene letra");
  /** Con letra o solo la portada. Cómo se ve la letra se elige en Ajustes. */
  const verses = () => { if (none) toast(none, { icon: "info" }); else prefs.lyrics = prefs.lyrics === "nada" ? prefs.verse : "nada"; };
  /** Lo que se usa de vez en cuando va en el menú de la canción. */
  const more = (e: Event) => { if (t) songMenu(t, e, { play: () => api("resume"), extra: [{ sep: true }, !!lyric.verses.length && { t: "Ajustar la letra", icon: "edita", inside: () => [{ part: CineAdjust }] }, { t: "Vídeos y más del artista", icon: "cine", f: () => (ui.side = true) }] }); };
</script>

<div class="c-agarra" aria-hidden="true" bind:this={grip}></div>
<div class="c-arriba" bind:this={top}>
  <Bi i="abajo" t="Cerrar" id="cerrarcine" onclick={() => (ui.music = false)} />
  <span class="corta">{playedFrom.name || (playedFrom.seed && playedFrom.seed !== t?.title ? `Parecido a «${playedFrom.seed}»` : "")}</span>
  <Bi i="puntos" t="Más opciones" onclick={more} />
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
    <Bi i="ant" t="Anterior" onclick={(e) => { pass(e, -1); buzz("paso"); previous(); }} />
    <button class="toca" aria-label={playing() ? "Pausa" : "Reproducir"} data-marcha={playing() || undefined} onclick={() => api("toggle")}><PlayIcon on={playing()} /></button>
    <Bi i="sig" t="Siguiente" disabled={!p?.has_next} onclick={(e) => { pass(e, 1); buzz("paso"); next(); }} />
  </div>
  <div class="c-mas">
    <Bi i="micro" t={prefs.lyrics === "nada" ? "Ver la letra" : "Quitar la letra"} aria-pressed={!none && prefs.lyrics !== "nada"} aria-disabled={!!none} onclick={verses} />
    <Bi i="luces" t="Ambiente" onclick={(e) => openMenu([{ part: Moods }], e)} />
    <Bi i="cola" t="Lo que viene después" onclick={() => (ui.queue = true)} />
  </div>
</div>
