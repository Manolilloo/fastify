<!-- Inicio: un mosaico con lo último, lo buscado, música nueva y lo tuyo. Cada parte llena filas enteras, haya mucho o poco. -->
<script lang="ts">
  import { ago, api, app, artists, coverOf, keyOf, lang, many, offline, same, since, sized } from "../lib/api.svelte";
  import { albumGroup, groupMenu, listGroup, listOf, play, playOne, songMenu, songPlace, toArtist, toSong } from "../lib/actions.svelte";
  import { find } from "../lib/finder.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import { go, placeKey, settle, type Place } from "../lib/nav.svelte";
  import { HOME, prefs, showPart } from "../lib/prefs.svelte";
  import { scene } from "../lib/scene.svelte";
  import type { Heard, Home, Item, Song, Suggestion } from "../lib/types";
  import type { Kind } from "../parts/Art.svelte";
  import Btn from "../parts/Btn.svelte";
  import Card from "../parts/Card.svelte";
  import Cover from "../parts/Cover.svelte";
  import Empty from "../parts/Empty.svelte";
  import Ic from "../parts/Ic.svelte";
  import Loose from "../parts/Loose.svelte";
  import Shelf from "../parts/Shelf.svelte";
  import Trouble from "../parts/Trouble.svelte";
  import AddFolder from "./AddFolder.svelte";
  import { tick } from "svelte";
  let { place }: { place: Place } = $props();
  type Data = { h: Home; own: Song[] };
  // svelte-ignore state_referenced_locally
  let d = $state.raw(place.data as Data | undefined);
  $effect(() => {
    [app.home, app.library, app.ready, app.retry];
    Promise.all([api<Home>("home"), api<Song[]>("songs", { text: "", liked: false, limit: 300, offset: 0 })]).then(async ([h, own]) => { if (h) { d = place.data = { h, own: own ?? [] }; await tick(); settle(); } });
  });
  const h = $derived(d?.h), own = $derived(d?.own ?? []);

  /* cuántas columnas caben en cada parte, según el ancho y el tamaño de la letra */
  let w = $state(innerWidth * 0.88);
  const em = $derived(w && parseFloat(getComputedStyle(document.documentElement).fontSize));
  const fit = (one: number, min: number, max: number) => Math.max(min, Math.min(max, Math.round(w / (one * em))));
  const c = $derived(fit(10.4, 4, 9)), b = $derived(fit(7.8, 5, 14)), col = $derived(Math.max(1, Math.min(4, Math.floor(w / (18.5 * em)))));

  /** Pocas búsquedas no llenan la fila de cuadros: van en tarjetas anchas. */
  const few = $derived((h?.searches.length ?? 0) < b), wide = $derived(Math.max(1, Math.min(col, h?.searches.length ?? 1)));
  type Thing = { key: string; kind: Kind; at: string; cover: string | null; title: string; sub: string; open: (el: Element) => void; play: () => void; menu: (e: Event) => void };
  const ofSong = (t: Item, when = ""): Thing => ({ key: `s${t.title}${artists(t)}`, kind: "song", at: songPlace(t), cover: coverOf(t, true), title: t.title, sub: `${artists(t)}${when}`, open: (el) => toSong(t, el), play: () => playOne(t), menu: (e) => songMenu(t, e) });
  function thing(x: Heard): Thing {
    if (x.type === "playlist") {
      const l = listOf(x.playlist.id) ?? x.playlist, g = listGroup(l);
      return { key: `l${l.id}`, kind: "list", at: placeKey("list", l.id), cover: sized(l.cover, true), title: l.name, sub: `Lista${l.count ? `, ${many(l.count)}` : ""}`,
        open: (el) => go("list", l.id, { title: l.name, cover: sized(l.cover, true) }, el), play: async () => play(await g.get(), 0, g, { whole: true }), menu: (e) => groupMenu(e, g) };
    }
    if (x.type === "album") {
      const a = x.album, g = albumGroup(a.id, a.name);
      return { key: `a${a.id}`, kind: "album", at: placeKey("album", a.id), cover: sized(a.cover, true), title: a.name, sub: `Álbum de ${a.artist}`,
        open: (el) => go("album", a.id, { title: a.name, cover: sized(a.cover, true), sub: a.artist }, el), play: async () => play(await g.get(), 0, g, { whole: true }), menu: (e) => groupMenu(e, g) };
    }
    return ofSong(x.song, `, ${ago(x.at)}`);
  }
  /** Con dos grandes si hay ancho para ello. Siempre salen dos filas justas. */
  const big = $derived(c > 7 ? 2 : 1), room = $derived(big + 2 * (c - 2 * big));
  const mosaic = $derived.by(() => {
    if (!h) return [];
    const l = h.heard, albums = l.flatMap((x) => (x.type === "album" ? [x.album.id] : [])), seen = new Set<string>(), out: Thing[] = [];
    // La canción de un álbum que ya sale no se repite suelta. Si lo escuchado no llega, se completa con lo que más pone, lo suyo y lo sugerido.
    const pool = [...l.filter((x) => x.type !== "song" || !albums.includes(x.song.album?.id ?? "")).map(thing), ...[...h.most_heard, ...own, ...h.suggestions.map((s) => s.track)].map((t) => ofSong(t))];
    for (const x of pool) if (!seen.has(x.key) && out.length < room) { seen.add(x.key); out.push(x); }
    return out.length < room ? out.slice(0, out.length - ((out.length - big) % 2)) : out;
  });
  const used = $derived(Math.min(c, big * 2 + Math.ceil((mosaic.length - big) / 2)));
  $effect(() => { scene.spare = mosaic[0]?.cover ?? null; });

  /** Las sugerencias, alternando de dónde vienen; lo que sobra va a su estante. */
  const fresh = $derived.by(() => {
    const m = new Map<number, { why: Suggestion["because"]; items: Item[] }>(), top: Item[] = [], shown = mosaic.map((x) => x.key);
    for (const s of h?.suggestions ?? []) {
      if (shown.includes(ofSong(s.track).key)) continue;
      const k = s.because?.id ?? 0;
      if (!m.has(k)) m.set(k, { why: s.because, items: [] });
      m.get(k)!.items.push(s.track);
    }
    const want = col * (col > 2 ? 3 : 4), rows = [...m.values()], total = rows.reduce((n, r) => n + r.items.length, 0);
    for (let i = 0; top.length < Math.min(want, Math.floor(total / col) * col); i++) { const r = rows[i % rows.length]; if (r.items.length) top.push(r.items.shift()!); }
    return { top, rest: rows.filter((r) => r.items.length > 2) };
  });
  const group = (of: (s: Song) => { name: string; id?: string | null }[]) => {
    const m = new Map<string, { name: string; id: string | null; songs: Song[] }>();
    for (const s of own) for (const x of of(s)) { const k = x.name.toLowerCase(), g = m.get(k) ?? { name: x.name, id: null, songs: [] }; g.id ??= x.id ?? null; g.songs.push(s); m.set(k, g); }
    return [...m.values()].sort((a, b) => b.songs.length - a.songs.length).slice(0, 14);
  };
  const people = $derived(group((s) => s.artists.slice(0, 1))), discs = $derived(group((s) => (s.album ? [s.album] : [])).filter((g) => g.songs[0].album?.name !== g.songs[0].title || g.songs.length > 1));
  const empty = $derived(!!h && !h.heard.length && !h.most_heard.length && !app.lists.length && !own.length);

  const see = (k: string) => !prefs.hide.includes(k);
  const choose = () => HOME.map(([k, t]) => ({ t, on: see(k), f: () => showPart(k, !see(k)), keep: choose }));
</script>

{#snippet card(x: Thing, large = false)}<div class={{ grande: large }}><Card over sharp={large} kind={x.kind} at={x.at} cover={x.cover} title={x.title} sub={x.sub} onopen={x.open} onplay={x.play} onmenu={x.menu} /></div>{/snippet}

<div bind:clientWidth={w}>
<Trouble />
{#if !h}
  <div class="mosaico" style:--c={c} aria-busy="true">{#each { length: room } as _, i}<div class={["esq", { grande: i < big }]}></div>{/each}</div>
{:else if empty}
  <Empty i="biblio" title="Aquí vivirá tu música">Escribe arriba lo primero que te apetezca oír. También puedes traer tus listas de Spotify o de YouTube, o abrir una carpeta del ordenador.
    {#snippet actions()}<Btn i="baja" kind="pri" onclick={() => go("import")}>Traer mis listas</Btn><AddFolder>Elegir una carpeta</AddFolder>{/snippet}</Empty>
{:else}
  <section class="mosaico" style:--c={used} aria-label="Lo último">{#each mosaic as x, i (x.key)}{@render card(x, i < big)}{/each}</section>
{/if}
{#if h}
  {#if h.searches.length && see("buscado")}
    <section class="sec">
      <div class="cabe2"><h2>Buscado hace poco</h2></div>
      <div class={["buscados", { anchas: few }]} style:--b={few ? wide : b}>
        {#each h.searches.slice(0, few ? Math.floor(h.searches.length / wide) * wide : b) as s (s.id)}
          <button class="buscado" title="Buscar «{s.query}»" onclick={() => find(s.query)}><span class="frente">{#if s.song}<Cover src={sized(coverOf(s.song, true), true)} name={s.song.title} />{:else}<span class="pa" lang={lang(s.query)}>{s.query}</span>{/if}<i class="lupa"><Ic n="lupa" /></i></span><span style="min-width:0"><b class="corta" lang={lang(s.query)}>{s.query}</b><small class="corta">{s.song ? s.song.title : "Volver a buscar"}</small></span></button>
        {/each}
      </div>
    </section>
  {/if}
  {#if !offline() && fresh.top.length && see("parati")}
    <section class="sec">
      <div class="cabe2"><h2>Para descubrir</h2><Btn i="play" kind="sutil" onclick={() => play(fresh.top, 0, { name: "Para descubrir" })}>Ponerlo todo</Btn></div>
      <div class="columnas" style:--col={col}>{#each fresh.top as t (keyOf(t))}<Loose {t} />{/each}</div>
    </section>
  {/if}
  {#if h.most_heard.length >= Math.max(3, col) && see("mas")}
    <section class="sec">
      <div class="cabe2"><h2>Lo que más pones</h2><Btn i="play" kind="sutil" onclick={() => play(h!.most_heard, 0, { name: "Lo que más pones" }, { whole: true })}>Ponerlo todo</Btn></div>
      <div class="columnas" style:--col={col}>{#each h.most_heard.slice(0, Math.min(col * 3, Math.floor(h.most_heard.length / col) * col)) as t, i (t.id)}<Loose {t} num={i + 1} />{/each}</div>
    </section>
  {/if}
  {#if people.length > 3 && see("artistas")}
    <Shelf>{#snippet head()}<h2>Tus artistas</h2>{/snippet}
      {#each people as g (g.name)}<Card kind="artist" at={placeKey("artist", g.id ?? `~${g.name}`)} cover={coverOf(g.songs[0], true)} title={g.name} sub={many(g.songs.length)} onopen={(el) => toArtist(g, el)} onmenu={(e) => groupMenu(e, { name: g.name, get: async () => g.songs })} />{/each}</Shelf>
  {/if}
  {#if !offline() && see("porque")}
    {#each fresh.rest as { why, items } (why?.id ?? 0)}
      <Shelf>
        {#snippet head()}{#if why}<h2>Porque pones <button class="enl" lang={lang(why.title)} onclick={() => toArtist({ name: why.artist })}>{why.title}</button></h2>{:else}<h2>Muy escuchado ahora mismo</h2>{/if}{/snippet}
        {#each items as t (keyOf(t))}{const x = $derived(ofSong(t))}<Card kind="song" at={x.at} cover={x.cover} title={x.title} sub={x.sub} onopen={x.open} onplay={x.play} onmenu={x.menu} />{/each}
      </Shelf>
    {/each}
  {/if}
  {#if discs.length > 3 && see("discos")}
    <Shelf>{#snippet head()}<h2>Tus discos</h2>{/snippet}
      {#each discs as g (g.name)}<Card kind="album" at={placeKey("album", g.id ?? `~${g.name}`)} cover={coverOf(g.songs[0], true)} title={g.name} sub={artists({ artists: g.songs[0].artists.slice(0, 1) })}
        onopen={(el) => go("album", g.id ?? `~${g.name}`, { title: g.name, cover: coverOf(g.songs[0], true), sub: g.songs[0].artists[0]?.name }, el)} onplay={async () => play(g.id ? await albumGroup(g.id, g.name).get() : g.songs, 0, { name: g.name, origin: g.id ? { type: "album", id: g.id } : undefined })} onmenu={(e) => groupMenu(e, g.id ? albumGroup(g.id, g.name) : { name: g.name, get: async () => g.songs })} />{/each}</Shelf>
  {/if}
  {#if !empty}<div class="hechas"><Btn i="orden" kind="sutil" onclick={(e) => openMenu(choose(), e, { up: true })}>Elegir qué sale aquí</Btn>{#if h.refreshing}<span>Buscando sugerencias nuevas…</span>{:else if h.suggested_at}<span>Sugerencias {since(h.suggested_at)}. Se renuevan solas.</span>{/if}</div>{/if}
{/if}
</div>
