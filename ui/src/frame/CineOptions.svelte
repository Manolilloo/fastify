<!-- Los mandos del modo cine: una sola pastilla que sale al mover el ratón y se esconde sola, con el puntero. -->
<script lang="ts">
  import { api, app, playing } from "../lib/api.svelte";
  import { eq } from "../lib/eq.svelte";
  import { lyric, words } from "../lib/lyrics.svelte";
  import { menu, openMenu } from "../lib/menu.svelte";
  import { ui } from "../lib/nav.svelte";
  import { pass, spin, trace } from "../lib/motion";
  import { cycleRepeat, fixed, next, previous, toggleShuffle } from "../lib/player";
  import type { Icon } from "../lib/icons";
  import { prefs } from "../lib/prefs.svelte";
  import { side, toggleSide } from "../lib/side.svelte";
  import { stage } from "../lib/stage.svelte";
  import { setFull } from "../lib/window";
  import PlayIcon from "../parts/PlayIcon.svelte";
  import Bi from "../parts/Bi.svelte";
  import Muda from "../parts/Muda.svelte";
  import Seek from "../parts/Seek.svelte";
  import CineAdjust from "./CineAdjust.svelte";
  import Moods from "./Moods.svelte";
  import LyricsStyle from "./LyricsStyle.svelte";
  const p = $derived(app.player);
  let near = $state(false), timer = 0, el = $state<HTMLElement>()!, held = $state(false);
  const wait = (ms: number) => { clearTimeout(timer); timer = window.setTimeout(() => (near = false), ms); };
  // Al abrir se enseña un momento: así se sabe que está.
  $effect(() => { if (ui.music) { near = true; wait(2600); } else { near = false; setFull(false); } });
  function look(e: PointerEvent) {
    // Al cambiar algo debajo del puntero también llega un aviso, sin que se haya movido.
    if (!ui.music || (!e.movementX && !e.movementY)) return;
    near = true;
    if ((e.target as Element).closest?.("#opcine,#marco")) clearTimeout(timer); else wait(2000);
  }
  const show = $derived(ui.music && (near || held || ui.queue || ui.eq || !!menu.now?.from?.closest("#opcine")));
  $effect(() => { document.documentElement.toggleAttribute("data-quieto", ui.music && !show); });
  const none = $derived(lyric.verses.length ? "" : words.busy ? "Buscando la letra…" : words.view?.instrumental ? "Es instrumental: no tiene letra" : "Esta canción no tiene letra");
  type View = { i: Icon; t: string; on: boolean; no?: string; f: () => void };
  const views = $derived<View[]>([
    { i: "vLetra", t: "Tarjeta y letra", on: stage.mode === "toda", no: none, f: () => (prefs.lyrics = "toda") },
    { i: "vVerso", t: "Verso a verso", on: stage.mode === "una", no: none || (lyric.timed ? "" : "Esta letra no tiene tiempos: solo se puede leer entera"), f: () => (prefs.lyrics = "una") },
    ...([["carta", "vCarta", "Solo la tarjeta"], ["vinilo", "vDisco", "Solo el vinilo"]] as const).map(([k, i, t]) => ({
      i, t, on: stage.mode === "nada" && prefs.art === k,
      // Si esta canción no tiene letra, no se quita para las que sí.
      f: () => { prefs.art = k; if (lyric.verses.length) prefs.lyrics = "nada"; },
    })),
  ]);
  const full = $derived(ui.full ? "Salir de pantalla completa" : "Pantalla completa");
  const at = $derived(views.findIndex((v) => v.on));
</script>

<svelte:window onpointermove={look} />
<svelte:document onpointerleave={() => { if (near) wait(400); }} />
<div id="opcine" role="group" aria-label="Mandos del modo cine" data-ve={show || undefined} bind:this={el}
  onfocusin={(e) => (held = (e.target as Element).matches(":focus-visible"))} onfocusout={() => (held = false)}>
  <Seek />
  <div class="fila-cine">
    {@render b("azar", p?.shuffle ? "Quitar el aleatorio" : "Aleatorio", (e) => { trace(e); toggleShuffle(); }, { "aria-pressed": !fixed() && !!p?.shuffle, disabled: fixed(), "data-hace": "azar" })}
    {@render b("ant", "Anterior", (e) => { pass(e, -1); previous(); })}
    <button class="bi toca" aria-label={playing() ? "Pausa" : "Reproducir"} data-t={playing() ? "Pausa" : "Reproducir"} data-marcha={playing() || undefined} onclick={() => api("toggle")}><PlayIcon on={playing()} /></button>
    {@render b("sig", "Siguiente", (e) => { pass(e, 1); next(); }, { disabled: !p?.has_next })}
    {@render b("rep", { off: "Repetir", all: "Repitiendo todo", one: "Repitiendo esta" }[p?.repeat ?? "off"], (e) => { spin(e); cycleRepeat(); }, { "aria-pressed": !fixed() && p?.repeat !== "off", disabled: fixed(), "data-hace": "rep", "data-modo": p?.repeat })}
    <s></s>
    <!-- La marca es una sola y se desliza hasta la vista elegida. -->
    <div class="vistas" role="group" aria-label="Qué se ve" style:--k={at}>
      <i aria-hidden="true"></i>
      {#each views as v (v.i)}{@render b(v.i, v.no || v.t, () => { if (!v.no) v.f(); }, { "aria-pressed": v.on, "aria-disabled": !!v.no })}{/each}
    </div>
    <s></s>
    {#if stage.mode !== "nada"}{@render b("baila", "Estilo de la letra", (e) => openMenu([{ part: LyricsStyle }], e, { up: true, aside: true }))}{/if}
    {@render b("luces", "Ambiente", (e) => openMenu([{ part: Moods }], e, { up: true }))}
    {@render b("edita", "Personalizar", (e) => openMenu([{ part: CineAdjust }], e, { up: true }))}
    {#if eq.ready}{@render b("eq", "Ecualizador", () => { ui.queue = false; ui.eq = !ui.eq; }, { "aria-pressed": ui.eq, "data-hace": "eq" })}{/if}
    {@render b("cola", "Lo que viene después", () => { ui.eq = false; ui.queue = !ui.queue; }, { "aria-pressed": ui.queue })}
    {#if side.fits}{@render b("lado", side.on ? "Ocultar el panel" : "Panel del artista", toggleSide, { "aria-pressed": side.on })}{/if}
    <s></s>
    <button class="bi" aria-label={full} data-t={full} aria-pressed={ui.full} onclick={() => setFull(!ui.full)}><Muda a="llena" b="recoge" on={ui.full} /></button>
    {@render b("abajo", "Salir del modo cine", () => (ui.music = false), { id: "cerrarcine" })}
  </div>
</div>

<!-- El nombre sale encima al momento: el de Windows tarda y tapa lo de abajo. -->
{#snippet b(i: Icon, t: string, f: (e: MouseEvent) => void, more: Record<string, unknown> = {})}<Bi {i} {t} title={undefined} data-t={t} onclick={f} {...more} />{/snippet}
