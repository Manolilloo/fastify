<!-- Una lista: se ordena, se filtra y se le cambia el nombre en su sitio. -->
<script lang="ts">
  import { tick } from "svelte";
  import { api, app, artists, coverOf, hasFile, hours, many, sized } from "../lib/api.svelte";
  import { dropFromList, listOf, playOne, renameList, songMenu, songPlace, toSong } from "../lib/actions.svelte";
  import { finder } from "../lib/finder.svelte";
  import { go, settle, ui, type Place } from "../lib/nav.svelte";
  import type { Entry, Home, Row } from "../lib/types";
  import Btn from "../parts/Btn.svelte";
  import Card from "../parts/Card.svelte";
  import Empty from "../parts/Empty.svelte";
  import Header from "../parts/Header.svelte";
  import Note from "../parts/Note.svelte";
  import Shelf from "../parts/Shelf.svelte";
  import Skeleton from "../parts/Skeleton.svelte";
  import Songs from "../parts/Songs.svelte";
  import Trouble from "../parts/Trouble.svelte";
  let { place }: { place: Place } = $props();
  const id = $derived(+place.arg), l = $derived(listOf(id));
  // svelte-ignore state_referenced_locally
  let items = $state.raw(place.data as Entry[] | undefined);
  let ideas = $state.raw<Home["suggestions"]>([]);
  $effect(() => {
    [app.library, app.imports];
    api<Entry[]>("playlist", { id }).then(async (r) => { if (r) { items = place.data = r; await tick(); settle(); } });
  });
  const rows = $derived<Row[]>((items ?? []).map((e) => ({ key: e.item, t: e.song })));
  const total = $derived((items ?? []).reduce((n, e) => n + (e.song.duration_ms ?? 0), 0));
  const saved = $derived((items ?? []).filter((e) => hasFile(e.song)).length);
  $effect(() => { if (items && !items.length) api<Home>("home").then((h) => (ideas = h?.suggestions.slice(0, 12) ?? [])); });
  let edit = $state(false);
  $effect(() => { if (ui.rename === id && l) { edit = true; ui.rename = 0; } });
  const entry = (r: Row) => items!.find((e) => e.item === r.key)!;
</script>

{#if !l && app.ready}
  <Empty title="Esta lista ya no existe">Puede que la borraras.{#snippet actions()}<Btn onclick={() => go("library", "lists")}>Ir a la biblioteca</Btn>{/snippet}</Empty>
{:else}
  <Header title={l?.name ?? place.hint.title ?? ""} cover={l ? sized(l.cover, true) : (place.hint.cover ?? null)} kind="list" {edit} onrename={(v) => { edit = false; renameList(id, v); }}>
    {#snippet meta()}
      {#if items?.length}<span>{many(items.length)}</span><span>{hours(total)}</span>{#if saved}<span>{saved === items.length ? "Entera sin conexión" : `${saved} sin conexión`}</span>{/if}{:else if items}<span>Vacía</span>{/if}
    {/snippet}
  </Header>
  {#if !items}<div style="margin-top:20px"><Skeleton n={8} /></div>
  {:else if items.length}
    <Songs {rows} list={l} from={{ name: l?.name ?? "", origin: { type: "playlist", id } }}
      move={(r, to) => api("move_in_playlist", { item: r.key, to })} drop={(r) => dropFromList(id, entry(r), items!.findIndex((e) => e.item === r.key))}>
      {#snippet between()}
        <Trouble />
        {#if l?.to_review}<Note i="alerta">{many(l.to_review)} de esta lista {l.to_review === 1 ? "necesita" : "necesitan"} que elijas cuál es.{#snippet actions()}<Btn onclick={() => go("import", "review")}>Revisar</Btn>{/snippet}</Note>{/if}
      {/snippet}
    </Songs>
  {:else}
    <Empty i="suma" title="Por estrenar">Busca canciones y añádelas con el botón de los tres puntos, o empieza con alguna de estas.
      {#snippet actions()}<Btn i="lupa" kind="pri" onclick={() => { go("search"); finder.box?.focus(); }}>Buscar canciones</Btn>{/snippet}</Empty>
    {#if ideas.length}
      <Shelf>{#snippet head()}<h2>Para empezar</h2>{/snippet}
        {#each ideas as { track: t }}<Card kind="song" at={songPlace(t)} cover={coverOf(t, true)} title={t.title} sub={artists(t)} onopen={(el) => toSong(t, el)} onplay={() => playOne(t)} onmenu={(e) => songMenu(t, e)} />{/each}</Shelf>
    {/if}
  {/if}
{/if}
