<!-- Inicio: lo último, lo que más se pone y sugerencias. -->
<script lang="ts">
  import { ago, api, app, artists, coverOf, lang, many, offline, since, sized } from "../lib/api.svelte";
  import { albumGroup, groupMenu, listGroup, listOf, play, songMenu, toArtist } from "../lib/actions.svelte";
  import { find } from "../lib/finder.svelte";
  import { go, settle, type Place } from "../lib/nav.svelte";
  import type { Heard, Home, Item, Suggestion } from "../lib/types";
  import Btn from "../parts/Btn.svelte";
  import Card from "../parts/Card.svelte";
  import Cover from "../parts/Cover.svelte";
  import Empty from "../parts/Empty.svelte";
  import Sheet from "../parts/Sheet.svelte";
  import Shelf from "../parts/Shelf.svelte";
  import Skeleton from "../parts/Skeleton.svelte";
  import Trouble from "../parts/Trouble.svelte";
  import AddFolder from "./AddFolder.svelte";
  import { tick } from "svelte";
  let { place }: { place: Place } = $props();
  // svelte-ignore state_referenced_locally
  let h = $state.raw(place.data as Home | undefined);
  $effect(() => {
    [app.home, app.library, app.ready, app.retry];
    api<Home>("home").then(async (r) => { if (r) { h = place.data = r; await tick(); settle(); } });
  });

  type Thing = { key: string; cover: string | null; big: string | null; title: string; sub: string; open: (el: Element) => void; play: () => void; menu: (e: Event) => void };
  function thing(x: Heard): Thing {
    if (x.type === "playlist") {
      const l = listOf(x.playlist.id) ?? x.playlist, g = listGroup(l);
      return { key: `l${l.id}`, cover: sized(l.cover, false), big: sized(l.cover, true), title: l.name, sub: `${l.count ? `${many(l.count)}, ` : "Lista, "}${ago(x.at)}`,
        open: (el) => go("list", l.id, { title: l.name, cover: sized(l.cover, true) }, el), play: async () => play(await g.get(), 0, g, { whole: true }), menu: (e) => groupMenu(e, g) };
    }
    if (x.type === "album") {
      const a = x.album, g = albumGroup(a.id, a.name);
      return { key: `a${a.id}`, cover: sized(a.cover, false), big: sized(a.cover, true), title: a.name, sub: `Álbum de ${a.artist}, ${ago(x.at)}`,
        open: (el) => go("album", a.id, { title: a.name, cover: sized(a.cover, true), sub: a.artist }, el), play: async () => play(await g.get(), 0, g, { whole: true }), menu: (e) => groupMenu(e, g) };
    }
    const t = x.song, on = () => play([t], 0, { name: t.title });
    return { key: `s${t.id}`, cover: coverOf(t), big: coverOf(t, true), title: t.title, sub: `${artists(t)}, ${ago(x.at)}`, open: on, play: on, menu: (e) => songMenu(t, e) };
  }
  const all = $derived.by(() => {
    const l = h?.heard ?? [], albums = l.flatMap((x) => (x.type === "album" ? [x.album.id] : []));
    // La canción de un álbum que ya sale no se repite suelta.
    return l.filter((x) => x.type !== "song" || !albums.includes(x.song.album?.id ?? "")).map(thing);
  });
  // Arriba van listas y álbumes; si no hay bastantes, se completa con canciones.
  const sheets = $derived(all.length < 2 ? [] : [...all.filter((x) => x.key[0] !== "s"), ...all.filter((x) => x.key[0] === "s")].slice(0, 4));
  const rest = $derived(all.filter((x) => !sheets.includes(x)));
  const shelves = $derived.by(() => {
    const m = new Map<number, { why: Suggestion["because"]; items: Item[] }>();
    for (const s of h?.suggestions ?? []) {
      const k = s.because?.id ?? 0;
      if (!m.has(k)) m.set(k, { why: s.because, items: [] });
      m.get(k)!.items.push(s.track);
    }
    return [...m.values()];
  });
  const empty = $derived(!!h && !h.heard.length && !h.most_heard.length && !app.lists.length);
</script>

<Trouble />
{#if !h}
  <div class="antes" aria-busy="true">{#each [90, 130, 70, 150] as w}<i class="esq" style="height:16px;width:{w}px"></i>{/each}</div>
  <div class="vidriera">{#each { length: 4 } as _}<div class="hoja esq"></div>{/each}</div>
  <section class="sec"><Skeleton n={4} /></section>
{:else}
  {#if empty}
    <Empty i="biblio" title="Aquí vivirá tu música">Trae tus listas de Spotify o de YouTube, abre una carpeta del ordenador o escribe arriba lo primero que te apetezca oír.
      {#snippet actions()}<Btn i="baja" kind="pri" onclick={() => go("import")}>Traer mis listas</Btn><AddFolder>Elegir una carpeta</AddFolder>{/snippet}</Empty>
  {:else}
    {#if h.searches.length}
      <div class="antes" aria-label="Buscado hace poco">
        {#each h.searches.slice(0, 8) as s (s.id)}<button onclick={() => find(s.query)}>{#if s.song}<i class="port"><Cover src={coverOf(s.song)} name={s.song.title} /></i>{/if}<span class="corta" lang={lang(s.query)}>{s.query}</span></button>{/each}
      </div>
    {/if}
    {#if sheets.length}<div class="vidriera" data-n={sheets.length}>{#each sheets as x (x.key)}<Sheet cover={x.big} title={x.title} sub={x.sub} onopen={x.open} onplay={x.play} onmenu={x.menu} />{/each}</div>{/if}
    {#if rest.length}
      <div class="tira" data-flechas>
        {#each rest as x (x.key)}
          <button class="ch" onclick={(e) => x.open(e.currentTarget)} oncontextmenu={(e) => { e.preventDefault(); x.menu(e); }}><i class="port"><Cover src={x.cover} name={x.title} /></i><div><b class="corta" lang={lang(x.title)}>{x.title}</b><small class="corta">{x.sub}</small></div></button>
        {/each}
      </div>
    {/if}
    {#if h.most_heard.length > 2}
      {const from = $derived({ name: "Lo que más pones" })}
      <section class="sec">
        <div class="tit"><h2>Lo que más pones</h2><Btn i="play" kind="sutil" onclick={() => play(h!.most_heard, 0, from, { whole: true })}>Ponerlo todo</Btn></div>
        <div class="masoidas" style:--n={Math.ceil(h.most_heard.slice(0, 12).length / 3)}>
          {#each h.most_heard.slice(0, 12) as t, i (t.id)}
            <button class="puesto" onclick={() => play(h!.most_heard, i, from)} oncontextmenu={(e) => { e.preventDefault(); songMenu(t, e); }}><i>{i + 1}</i><i class="port"><Cover src={coverOf(t)} name={t.title} /></i><span style="min-width:0"><b class="corta" lang={lang(t.title)}>{t.title}</b><small class="corta">{artists(t)}</small></span></button>
          {/each}
        </div>
      </section>
    {/if}
  {/if}
  {#if !offline()}
    {#each shelves as { why, items } (why?.id ?? 0)}
      {const from = $derived({ name: why ? `Porque pones ${why.title}` : "Muy escuchado ahora" })}
      <Shelf>
        {#snippet head()}{#if why}<h2>Porque pones <button class="enl" lang={lang(why.title)} onclick={() => toArtist({ name: why.artist })}>{why.title}</button></h2>{:else}<h2>Muy escuchado ahora mismo</h2>{/if}{/snippet}
        {#each items as t, i}<Card cover={coverOf(t, true)} title={t.title} sub={artists(t)} onplay={() => play(items, i, from)} onmenu={(e) => songMenu(t, e)} />{/each}
      </Shelf>
    {/each}
    {#if h.refreshing}<p class="hechas">Buscando sugerencias nuevas…</p>{:else if h.suggested_at}<p class="hechas">Sugerencias {since(h.suggested_at)}. Se renuevan solas.</p>{/if}
  {/if}
{/if}
