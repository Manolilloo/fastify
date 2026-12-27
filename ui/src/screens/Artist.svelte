<!-- Un artista: lo más escuchado, sus discos y lo que hay suyo en la biblioteca. -->
<script lang="ts">
  import { tick } from "svelte";
  import { api, app, call, coverOf, keyOf, many, sentence, sized } from "../lib/api.svelte";
  import { albumGroup, groupMenu, library, play } from "../lib/actions.svelte";
  import { rise } from "../lib/motion";
  import { go, placeKey, settle, type Place } from "../lib/nav.svelte";
  import type { AlbumHit, ArtistPage, Item, Problem, Results, Song, Track } from "../lib/types";
  import Btn from "../parts/Btn.svelte";
  import Card from "../parts/Card.svelte";
  import Empty from "../parts/Empty.svelte";
  import Header from "../parts/Header.svelte";
  import Rows from "../parts/Rows.svelte";
  import Shelf from "../parts/Shelf.svelte";
  import Skeleton from "../parts/Skeleton.svelte";
  import Songs from "../parts/Songs.svelte";
  import Trouble from "../parts/Trouble.svelte";
  type Page = { page: ArtistPage | null; mine: Song[]; all: Track[] };
  let { place }: { place: Place } = $props();
  // svelte-ignore state_referenced_locally
  let d = $state.raw(place.data as Page | undefined);
  let bad = $state(""), more = $state(false);
  const name = $derived(d?.page?.artist.name ?? place.hint.title ?? place.arg.replace(/^~/, ""));
  async function load() {
    bad = "";
    let id: string | undefined = place.arg, page: ArtistPage | null = null;
    try {
      // Solo se sabe su nombre: se busca su página, y vale si se llama igual.
      if (id.startsWith("~")) {
        const n = id.slice(1).toLowerCase();
        id = (await call<Results>("search", { query: id.slice(1), kind: "artists" })).artists.find((a) => a.name.toLowerCase() === n)?.id;
      }
      if (id) page = await call<ArtistPage>("artist", { id });
    } catch (e) { bad = (e as Problem).message; }
    const who = page?.artist.name ?? name;
    const mine = (await library().catch(() => [])).filter((s) => s.artists.some((a) => (id && a.id === id) || a.name === who));
    d = { page, mine, all: [] };
    if (page) place.data = d;
    await tick();
    settle();
  }
  $effect(() => { app.retry; if (!d?.page) load(); });
  async function every() {
    more = true;
    const r = await api<{ tracks: Track[] }>("online_playlist", { link: d!.page!.all_songs });
    more = false;
    if (r) d = place.data = { ...d!, all: r.tracks };
  }
  const row = (x: Item[]) => x.map((t, i) => ({ key: `${i}${keyOf(t)}`, t }));
  const top = $derived<Item[]>(d?.page?.top.length ? d.page.top : (d?.mine ?? []));
  const cover = $derived(d?.page ? sized(d.page.artist.cover, true) : (place.hint.cover ?? (d?.mine[0] ? coverOf(d.mine[0], true) : null)));
</script>

{#snippet discs(t: string, l: AlbumHit[])}
  {#if l.length}
    <Shelf>{#snippet head()}<h2>{t}</h2>{/snippet}
      {#each l as a (a.id)}
        {const g = $derived(albumGroup(a.id, a.title))}
        <Card kind="album" at={placeKey("album", a.id)} cover={sized(a.cover, true)} title={a.title} sub={a.year ?? a.kind} onopen={(el) => go("album", a.id, { title: a.title, cover: sized(a.cover, true), sub: name }, el)}
          onplay={async () => play(await g.get(), 0, g, { whole: true })} onmenu={(e) => groupMenu(e, g)} />
      {/each}</Shelf>
  {/if}
{/snippet}

<Header title={name} {cover} kind="artist">
  {#snippet meta()}{#if d}<span>{d.mine.length ? `${many(d.mine.length)} en tu biblioteca` : "Aún no tienes nada suyo"}</span>{/if}{/snippet}
</Header>
{#if !d}<div style="margin-top:20px"><Skeleton n={8} /></div>
{:else if !top.length}
  <Trouble />
  <Empty i="persona" title="No hay nada que enseñar">{bad ? `${sentence(bad)}.` : "No tiene página en YouTube Music. Busca su nombre arriba y saldrán sus canciones."}{#snippet actions()}<Btn i="otra" onclick={load}>Reintentar</Btn>{/snippet}</Empty>
{:else}
  <Songs rows={row(d.all.length ? d.all : top.slice(0, 10))} num={!d.all.length} search={d.all.length > 0} own="Lo más escuchado" from={{ name }}>
    {#snippet between()}<Trouble /><h2 style="margin:10px 0 12px">{d!.all.length ? "Todas sus canciones" : d!.page ? "Lo más escuchado" : "En tu biblioteca"}</h2>{/snippet}
  </Songs>
  {#if d.page?.all_songs && !d.all.length}<Btn kind="sutil" disabled={more} style="margin:8px 0 0 -4px" onclick={every}>{more ? "Trayéndolas…" : "Ver todas sus canciones"}</Btn>{/if}
  {#if d.page}
    {@render discs("Álbumes", d.page.albums)}
    {@render discs("Sencillos", d.page.singles)}
    {#if d.mine.length}<section class="sec" {@attach rise}><h2>En tu biblioteca</h2><Rows rows={row(d.mine)} from={{ name }} /></section>{/if}
  {/if}
{/if}
