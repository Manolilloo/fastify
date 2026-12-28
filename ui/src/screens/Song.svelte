<!-- Una canción: su portada, lo que se sabe de ella y más música como esta. Solo suena con su botón. -->
<script lang="ts">
  import { tick, untrack } from "svelte";
  import { api, app, call, coverOf, isLiked, keyOf, lang, many, now, playing, same, time } from "../lib/api.svelte";
  import { download, enqueue, like, playOne, songMenu, toAlbum, toArtist, toTrack } from "../lib/actions.svelte";
  import { albumCard, once, songCard, type CardProps } from "../lib/cards";
  import { rise } from "../lib/motion";
  import { settle, type Place } from "../lib/nav.svelte";
  import type { Item, Song, SongPage } from "../lib/types";
  import PlayIcon from "../parts/PlayIcon.svelte";
  import Bi from "../parts/Bi.svelte";
  import Card from "../parts/Card.svelte";
  import Header from "../parts/Header.svelte";
  import Heart from "../parts/Heart.svelte";
  import Muda from "../parts/Muda.svelte";
  import Rows from "../parts/Rows.svelte";
  import Shelf from "../parts/Shelf.svelte";
  import Skeleton from "../parts/Skeleton.svelte";
  import Trouble from "../parts/Trouble.svelte";
  let { place }: { place: Place } = $props();
  // svelte-ignore state_referenced_locally
  let d = $state.raw(place.data as SongPage | undefined);
  let w = $state(innerWidth * 0.88);
  const t = $derived((d?.song ?? place.hint.item) as Item);
  async function load() {
    // svelte-ignore state_referenced_locally
    const i = (d?.song ?? place.hint.item) as Item;
    const r = await call<SongPage>("song_page", "id" in i ? { song: (i as Song).id } : { track: toTrack(i) }).catch(() => null);
    if (!r) return;
    d = place.data = r;
    // Trae lo guardado y dice aparte qué falló: se avisa como en las demás pantallas.
    if (r.problem) app.trouble = r.problem;
    await tick();
    settle();
  }
  // Lo que falta llega por partes: con cada una se vuelve a pedir.
  $effect(() => { app.retry; const { n, song } = app.page; untrack(() => { if (!n || !d || song === d.song.id) load(); }); });
  const on = $derived(same(now(), t)), rows = (x: Item[]) => x.map((t, i) => ({ key: `${i}${keyOf(t)}`, t }));
  const who = $derived(t.artists[0]?.name ?? "");
  const cols = $derived(w > 900 ? 2 : 1);
</script>

{#snippet cards(l: CardProps[])}{#each once(l) as { key, ...x } (key)}<Card {...x} />{/each}{/snippet}

<Header title={t.title} cover={coverOf(t, true)} kind="song">
  {#snippet meta()}
    <span>{#each t.artists as a, i}{i ? ", " : ""}<button class="enl" style="color:var(--texto);font-weight:560" lang={lang(a.name)} onclick={() => toArtist(a)}>{a.name}</button>{/each}</span>
    {#if t.album}<button class="enl" lang={lang(t.album.name)} onclick={() => toAlbum(t)}>{t.album.name}</button>{/if}
    {#if d?.album?.year}<span>{d.album.year}</span>{/if}
    {#if t.duration_ms}<span>{time(t.duration_ms)}</span>{/if}
    {#if d?.plays}<span>La has puesto {many(d.plays, "vez", "veces")}</span>{/if}
  {/snippet}
  {#snippet acts()}
    <button class="toca" aria-label={on && playing() ? "Pausa" : "Reproducir"} title={on && playing() ? "Pausa" : "Reproducir"} onclick={() => (on ? api("toggle") : playOne(t))}><PlayIcon on={on && playing()} /></button>
    <Heart on={isLiked(t)} onclick={() => like(t)} />
    <Bi i="luego" t="Poner a continuación" onclick={() => enqueue([t], true)} />
    <Bi i="baja" t="Descargar" onclick={() => download([t])} />
    <Bi i="puntos" t="Más opciones" onclick={(e) => songMenu(t, e)} />
  {/snippet}
</Header>
<div bind:clientWidth={w}>
  <Trouble />
  {#if d?.similar.length}
    <Shelf>{#snippet head()}<h2>Si te gusta esta</h2>{/snippet}
      {@render cards(d.similar.map((s) => songCard(s)))}</Shelf>
  {:else if !d || d.loading}<section class="sec"><Skeleton n={4} /></section>{/if}
  {#if d}
    <div class="parejas" style:--col={cols}>
      {#if d.artist_songs.length}<section class="sec" {@attach rise}><h2>Más de <button class="enl" lang={lang(who)} onclick={() => toArtist(t.artists[0])}>{who}</button></h2><Rows rows={rows(d.artist_songs.slice(0, 6))} onplay={(i) => playOne(d!.artist_songs[i])} /></section>{/if}
      {#if d.album && d.album_tracks.length > 1}{const g = $derived({ name: d.album.title, origin: d.album.id ? { type: "album" as const, id: d.album.id } : undefined })}
        <section class="sec" {@attach rise}><h2>Del álbum <button class="enl" lang={lang(d.album.title)} onclick={() => toAlbum(t)}>{d.album.title}</button></h2><Rows rows={rows(d.album_tracks)} num from={g} /></section>{/if}
    </div>
    {#if d.artist_albums.length}<Shelf>{#snippet head()}<h2>Discos de {who}</h2>{/snippet}{@render cards(d!.artist_albums.map((a) => albumCard(a, a.year ?? a.kind)))}</Shelf>{/if}
  {/if}
</div>
