<!-- Inicio: un mosaico con lo último, lo buscado, lo recomendado y lo tuyo. Cada parte llena filas enteras, haya mucho o poco. -->
<script lang="ts">
  import { tick } from "svelte";
  import { flip } from "svelte/animate";
  import { calm, EASING, rise } from "../lib/motion";
  import { ago, api, app, coverOf, lang, many, offline, since, sized } from "../lib/api.svelte";
  import { groupMenu, play, toArtist } from "../lib/actions.svelte";
  import { albumCard, groupCard, heardCard, songCard, type CardProps } from "../lib/cards";
  import { phone } from "../lib/device";
  import { find } from "../lib/finder.svelte";
  import { openMenu } from "../lib/menu.svelte";
  import { go, placeKey, settle, type Place } from "../lib/nav.svelte";
  import { HOME, prefs, showPart } from "../lib/prefs.svelte";
  import { scene } from "../lib/scene.svelte";
  import type { Group, Home, Item, Song } from "../lib/types";
  import Btn from "../parts/Btn.svelte";
  import Card from "../parts/Card.svelte";
  import Cover from "../parts/Cover.svelte";
  import Empty from "../parts/Empty.svelte";
  import Ic from "../parts/Ic.svelte";
  import Loose from "../parts/Loose.svelte";
  import Shelf from "../parts/Shelf.svelte";
  import Trouble from "../parts/Trouble.svelte";
  import AddFolder from "./AddFolder.svelte";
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
  const c = $derived(phone ? 3 : fit(10.4, 4, 9)), b = $derived(phone ? 4 : fit(7.8, 5, 14)), col = $derived(Math.max(1, Math.min(4, Math.floor(w / (18.5 * em)))));
  /** Pocas búsquedas no llenan la fila de cuadros: van en tarjetas anchas. */
  const few = $derived((h?.searches.length ?? 0) < b), wide = $derived(Math.max(1, Math.min(col, h?.searches.length ?? 1)));

  const tracks = (g: Group) => g.items.flatMap((x): Item[] => (x.type === "track" ? [x.track] : x.type === "song" ? [x.song] : []));
  /** Con dos grandes si hay ancho para ello. Siempre salen dos filas justas. */
  const big = $derived(c > 7 ? 2 : 1), room = $derived(big + 2 * (c - 2 * big));
  const mosaic = $derived.by(() => {
    if (!h) return [];
    const l = h.heard, albums = l.flatMap((x) => (x.type === "album" ? [x.album.id] : [])), seen = new Set<string>(), out: CardProps[] = [];
    // La canción de un álbum que ya sale no se repite suelta. Si lo escuchado no llega, se completa con lo que más pone, lo suyo y lo sugerido.
    const pool = [...l.filter((x) => x.type !== "song" || !albums.includes(x.song.album?.id ?? "")).map((x) => heardCard(x, `, ${ago(x.at)}`)), ...[...h.most_heard, ...own, ...h.suggestions.map((s) => s.track)].map((t) => songCard(t))];
    for (const x of pool) if (!seen.has(x.key) && out.length < room) { seen.add(x.key); out.push(x); }
    return out.length < room ? out.slice(0, out.length - ((out.length - big) % 2)) : out;
  });
  const used = $derived(Math.min(c, big * 2 + Math.ceil((mosaic.length - big) / 2)));
  $effect(() => { scene.spare = mosaic[0]?.cover ?? null; });

  // Lo recomendado llega repartido en filas. Las listas largas de canciones van en columnas; lo demás, en estantes: así no se ven todas iguales.
  const PART: Record<Group["kind"], string> = { mixes: "mezclas", because: "porque", from_artists: "parati", popular: "parati", again: "otravez", artists: "nuevos", albums: "nuevos", new_albums: "nuevos" };
  const groups = $derived((h?.groups ?? []).filter((g) => see(PART[g.kind]) && (!offline() || g.kind === "again")));
  const flat = (g: Group) => ["popular", "from_artists", "again"].includes(g.kind) || (g.kind === "because" && groups.filter((x) => x.kind === "because").indexOf(g) % 2 === 0);

  const gather = (of: (s: Song) => { name: string; id?: string | null }[]) => {
    const m = new Map<string, { name: string; id: string | null; songs: Song[] }>();
    for (const s of own) for (const x of of(s)) { const k = x.name.toLowerCase(), g = m.get(k) ?? { name: x.name, id: null, songs: [] }; g.id ??= x.id ?? null; g.songs.push(s); m.set(k, g); }
    return [...m.values()].sort((a, b) => b.songs.length - a.songs.length).slice(0, 14);
  };
  const people = $derived(gather((s) => s.artists.slice(0, 1))), discs = $derived(gather((s) => (s.album ? [s.album] : [])).filter((g) => g.songs[0].album?.name !== g.songs[0].title || g.songs.length > 1));
  type Own = (typeof people)[number];
  const person = (g: Own): CardProps => ({ key: g.name, kind: "artist", at: placeKey("artist", g.id ?? `~${g.name}`), cover: coverOf(g.songs[0], true), title: g.name, sub: many(g.songs.length), onopen: (el) => toArtist(g, el, coverOf(g.songs[0], true)), onmenu: (e) => groupMenu(e, { name: g.name, get: async () => g.songs }) });
  function disc(g: Own): CardProps {
    const cover = coverOf(g.songs[0], true), artist = g.songs[0].artists[0]?.name ?? "";
    if (g.id) return { ...albumCard({ id: g.id, title: g.name, artist, cover }), cover };
    const x = { name: g.name, get: async () => g.songs as Item[] };
    return { key: g.name, kind: "album", at: placeKey("album", `~${g.name}`), cover, title: g.name, sub: artist, onopen: (el) => go("album", `~${g.name}`, { title: g.name, cover, sub: artist }, el), onplay: () => play(g.songs, 0, x), onmenu: (e) => groupMenu(e, x) };
  }
  const empty = $derived(!!h && !h.heard.length && !h.most_heard.length && !app.lists.length && !own.length);
  const see = (k: string) => !prefs.hide.includes(k);
  const choose = () => HOME.map(([k, t]) => ({ t, on: see(k), f: () => showPart(k, !see(k)), keep: choose }));
</script>

{#snippet why(g: Group)}<h2>{#if g.because}Porque te gusta <button class="enl" lang={lang(g.because.title)} onclick={() => toArtist({ name: g.because!.artist })}>{g.because.title}</button>{:else}{g.title}{/if}</h2>{/snippet}
{#snippet columns(l: Item[], num = false)}<div class="columnas" style:--col={col}>{#each l.slice(0, Math.min(col > 2 ? col * 3 : col * 4, Math.max(1, Math.floor(l.length / col)) * col)) as t, i (i)}<Loose {t} num={num ? i + 1 : 0} />{/each}</div>{/snippet}

<div bind:clientWidth={w}>
<Trouble />
{#if !h}
  <div class="mosaico" style:--c={c} aria-busy="true">{#each { length: room } as _, i}<div class={["esq", { grande: i < big }]}></div>{/each}</div>
{:else if empty}
  <Empty i="biblio" title="Aquí vivirá tu música">{phone ? "Busca" : "Escribe arriba"} lo primero que te apetezca oír. También puedes traer tus listas de Spotify o de YouTube, o {phone ? "sumar la música que ya llevas en el móvil" : "abrir una carpeta del ordenador"}.
    {#snippet actions()}<Btn i="baja" kind="pri" onclick={() => go("import")}>Traer mis listas</Btn><AddFolder>{phone ? "Usar mi música" : "Elegir una carpeta"}</AddFolder>{/snippet}</Empty>
{:else}
  <section class="mosaico" style:--c={used} aria-label="Lo último" {@attach rise}>{#each mosaic as { key, ...x }, i (key)}<div class={{ grande: i < big }} animate:flip={{ duration: calm() ? 0 : 520, easing: EASING }}><Card {...x} over sharp={i < big} /></div>{/each}</section>
{/if}
{#if h}
  {#if h.searches.length && see("buscado")}
    <section class="sec" {@attach rise}>
      <div class="cabe2"><h2>Buscado hace poco</h2></div>
      <div class={["buscados", { anchas: few }]} style:--b={few ? wide : b}>
        {#each h.searches.slice(0, few ? Math.floor(h.searches.length / wide) * wide : b) as s (s.id)}
          <button class="buscado" title="Buscar «{s.query}»" onclick={() => find(s.query)}><span class="frente">{#if s.song}<Cover src={sized(coverOf(s.song, true), true)} name={s.song.title} />{:else}<span class="pa" lang={lang(s.query)}>{s.query}</span>{/if}<i class="lupa"><Ic n="lupa" /></i></span><span style="min-width:0"><b class="corta" lang={lang(s.query)}>{s.query}</b><small class="corta">{s.song ? s.song.title : "Volver a buscar"}</small></span></button>
        {/each}
      </div>
    </section>
  {/if}
  {#each groups as g, i (`${g.kind}${g.because?.id ?? ""}`)}
    {#if flat(g)}{const l = $derived(tracks(g))}
      <section class="sec" {@attach rise}><div class="cabe2">{@render why(g)}<Btn i="play" kind="sutil" onclick={() => play(l, 0, { name: g.title })}>Ponerlo todo</Btn></div>{@render columns(l)}</section>
    {:else}
      <Shelf>{#snippet head()}{@render why(g)}{/snippet}{#each g.items as x, k (k)}{const { key: _, ...card } = $derived(groupCard(x))}<Card {...card} />{/each}</Shelf>
    {/if}
    {#if i === 1 || (i === 0 && groups.length === 1)}{@render most()}{/if}
  {/each}
  {#if !groups.length}{@render most()}{/if}
  {#if people.length > 3 && see("artistas")}<Shelf>{#snippet head()}<h2>Tus artistas</h2>{/snippet}{#each people as g (g.name)}{const { key: _, ...card } = $derived(person(g))}<Card {...card} />{/each}</Shelf>{/if}
  {#if discs.length > 3 && see("discos")}<Shelf>{#snippet head()}<h2>Tus discos</h2>{/snippet}{#each discs as g (g.name)}{const { key: _, ...card } = $derived(disc(g))}<Card {...card} />{/each}</Shelf>{/if}
  {#if !empty}<div class="hechas"><Btn i="orden" kind="sutil" onclick={(e) => openMenu(choose(), e, { up: true })}>Elegir qué sale aquí</Btn>{#if h.refreshing}<span>Buscando sugerencias nuevas…</span>{:else if h.suggested_at}<span>Sugerencias {since(h.suggested_at)}. Se renuevan solas.</span>{/if}</div>{/if}
{/if}
</div>

{#snippet most()}
  {#if h!.most_heard.length >= Math.max(3, col) && see("mas")}
    <section class="sec" {@attach rise}><div class="cabe2"><h2>Lo que más pones</h2><Btn i="play" kind="sutil" onclick={() => play(h!.most_heard, 0, { name: "Lo que más pones" }, { whole: true })}>Ponerlo todo</Btn></div>{@render columns(h!.most_heard, true)}</section>
  {/if}
{/snippet}
