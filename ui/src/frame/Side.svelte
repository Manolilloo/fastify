<!-- El panel de la derecha: lo que suena, su letra en pequeño, los vídeos del artista y quién es. -->
<script lang="ts">
  import { fade, slide } from "svelte/transition";
  import { api, app, coverOf, isLiked, keyOf, lang, now, sized, cut } from "../lib/api.svelte";
  import { artistPage, like, play, playedFrom, playOne, songMenu, toArtist } from "../lib/actions.svelte";
  import { langOf, lyric, seekVerse, words } from "../lib/lyrics.svelte";
  import { calm, EASING } from "../lib/motion";
  import { ui } from "../lib/nav.svelte";
  import { side, toggleSide } from "../lib/side.svelte";
  import type { ArtistPage, Item } from "../lib/types";
  import { phone } from "../lib/device";
  import { pull } from "../movil/movil";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Cover from "../parts/Cover.svelte";
  import Heart from "../parts/Heart.svelte";
  import Ic from "../parts/Ic.svelte";
  import Row from "../parts/Row.svelte";

  const t = $derived(now()), who = $derived(t?.artists[0]), arg = $derived(who ? (who.id ?? `~${who.name}`) : "");
  let page = $state.raw<ArtistPage | null>(null), of = "", long = $state(false);
  // Se pide un poco después de cambiar: al saltar canciones deprisa no se pregunta por todas.
  $effect(() => {
    app.retry;
    const id = arg;
    if (!side.on || !id || (of === id && page)) return;
    if (of !== id) { page = null; long = false; }
    of = id;
    const w = setTimeout(() => { artistPage(id).then((p) => { if (of === id) page = p; }, () => {}); }, 700);
    return () => clearTimeout(w);
  });
  const from = $derived((x: Item) => x.video && x.title !== t?.title);
  const videos = $derived((page?.videos ?? []).slice(0, 10));
  const more = $derived((page?.top ?? []).filter((x) => x.title !== t?.title && !from(x)).slice(0, 4));
  const next = $derived(app.queue.items[(app.queue.index ?? -1) + 1]?.song);
  /** «32.8M» se lee «32,8 millones». */
  const heard = $derived((page?.listeners ?? "").replace(".", ",").replace(/K$/, " mil").replace(/M$/, " millones de").replace(/B$/, " mil millones de"));

  /* la letra en pequeño: rueda sola con la canción */
  let roll = $state<HTMLElement>(), y = $state(0);
  $effect(() => {
    lyric.verses;
    const v = roll?.children[Math.max(0, words.line)] as HTMLElement | undefined;
    y = v ? v.offsetTop + v.offsetHeight / 2 : 0;
  });
  const dur = $derived(calm() ? 0 : 240);
  /* Al esconderse sale lleno, tal y como estaba, y se vacía cuando ya no se ve. */
  let late = $state(false), small = $state(!ui.music);
  $effect.pre(() => { if (side.on) { late = true; small = !ui.music; return; } const w = setTimeout(() => (late = false), 420); return () => clearTimeout(w); });
</script>

<aside id="lado" class={{ ve: side.on }} aria-label="Lo que suena" inert={!side.on}>
  {#if t && (side.on || late)}
    <header {@attach phone && pull(toggleSide)}><span class="corta">{playedFrom.name || (playedFrom.seed && playedFrom.seed !== t.title ? `Parecido a «${cut(playedFrom.seed, 30)}»` : "Sonando ahora")}</span><Bi i="puntos" t="Más opciones" onclick={(e) => songMenu(t, e, { play: () => api("resume") })} /><Bi i="x" t={phone ? "Cerrar" : "Ocultar el panel (Ctrl+D)"} onclick={toggleSide} /></header>
    <div class="cu">
      <div class="gran">
        {#key t.id}<div class="frente" in:fade={{ duration: dur }}><Cover src={coverOf(t, true)} name={t.title} lazy={false} /></div>{/key}
        <div class="qn">
          <div>
            <b class={{ largo: t.title.length > 30 }} lang={lang(t.title)}>{t.title}</b>
            <p class="corta">{#each t.artists as a, i}{i ? ", " : ""}<button class="enl" lang={lang(a.name)} onclick={() => toArtist(a)}>{a.name}</button>{/each}</p>
          </div>
          <Heart on={isLiked(t)} onclick={() => like(t)} />
        </div>
      </div>

      {#if small && lyric.verses.length}
        <section class="caja chica" transition:slide={{ duration: dur, easing: EASING }}>
          <h3><Ic n="micro" />Letra<Bi i="llena" t="Verla en el modo cine" onclick={() => (ui.music = true)} /></h3>
          <div class={["ven", { libre: !lyric.timed }]}><div style:transform={lyric.timed ? `translateY(${-y}px)` : undefined} bind:this={roll}>
            {#each lyric.verses as v, i}<button class={{ act: lyric.timed && i === words.line }} tabindex="-1" lang={langOf(v)} onclick={() => seekVerse(v)}>{v.line.text || "· · ·"}</button>{/each}
          </div></div>
        </section>
      {/if}

      {#if videos.length}
        <section class="caja" in:fade={{ duration: dur }}>
          <h3>Vídeos de {page!.artist.name}</h3>
          <div class="tele" data-flechas>
            {#each videos as v (keyOf(v))}<button onclick={() => playOne(v)} oncontextmenu={(e) => { e.preventDefault(); e.stopPropagation(); songMenu(v, e); }}><i class="frente"><Cover src={v.cover} name={v.title} /><Ic n="play" /></i><b class="corta" lang={lang(v.title)}>{v.title}</b></button>{/each}
          </div>
        </section>
      {/if}

      {#if page && (page.about || heard || page.artist.cover)}
        <section class="caja quien-es" in:fade={{ duration: dur }}>
          <button class="frente" aria-label="Ver a {page.artist.name}" onclick={() => toArtist({ name: page!.artist.name, id: page!.artist.id })}><Cover src={sized(page.artist.cover, true)} name={page.artist.name} /><h3>Sobre el artista</h3></button>
          <div>
            <b lang={lang(page.artist.name)}>{page.artist.name}</b>
            {#if heard}<small>{heard} oyentes al mes</small>{/if}
            {#if page.about}<p class={{ entero: long }}>{page.about}</p>{#if page.about.length > 150}<button class="enl" onclick={() => (long = !long)}>{long ? "Menos" : "Leer más"}</button>{/if}{/if}
          </div>
        </section>
      {/if}

      {#if next}
        <section class="caja"><h3>A continuación<Btn kind="sutil" onclick={() => { ui.eq = false; ui.queue = true; }}>Ver la cola</Btn></h3><div class="tabla"><Row t={next} mark={false} onplay={() => api("jump", { uid: app.queue.items[(app.queue.index ?? -1) + 1].uid })} /></div></section>
      {/if}
      {#if more.length}
        <section class="caja" in:fade={{ duration: dur }}><h3>Más de {page!.artist.name}</h3><div class="tabla">{#each more as m, i (keyOf(m))}<Row t={m} onplay={() => play(more, i, { name: page!.artist.name })} />{/each}</div></section>
      {/if}
    </div>
  {/if}
</aside>
