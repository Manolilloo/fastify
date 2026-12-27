<!-- Un álbum. Sin conexión, o si no tiene página fuera, lo que haya de él en la biblioteca. -->
<script lang="ts">
  import { tick } from "svelte";
  import { app, call, coverOf, hours, keyOf, lang, many, sentence, sized } from "../lib/api.svelte";
  import { library, toArtist } from "../lib/actions.svelte";
  import { settle, type Place } from "../lib/nav.svelte";
  import type { AlbumHit, Item, Problem, Track } from "../lib/types";
  import Btn from "../parts/Btn.svelte";
  import Empty from "../parts/Empty.svelte";
  import Header from "../parts/Header.svelte";
  import Note from "../parts/Note.svelte";
  import Skeleton from "../parts/Skeleton.svelte";
  import Songs from "../parts/Songs.svelte";
  import Trouble from "../parts/Trouble.svelte";
  type Page = { title: string; artist: string; year: string | null; cover: string | null; tracks: Item[]; part: boolean };
  let { place }: { place: Place } = $props();
  // svelte-ignore state_referenced_locally
  let a = $state.raw(place.data as Page | undefined);
  let bad = $state("");
  const own = $derived(place.arg.startsWith("~"));
  async function load() {
    bad = "";
    let why = "";
    if (!own)
      try {
        const r = await call<{ album: AlbumHit; tracks: Track[] }>("album", { id: place.arg });
        a = { ...r.album, cover: sized(r.album.cover, true), tracks: r.tracks, part: false };
      } catch (e) { why = (e as Problem).message; }
    if (!a) {
      const mine = (await library().catch(() => [])).filter((s) => (own ? s.album?.name === place.arg.slice(1) : s.album?.id === place.arg));
      if (mine.length) a = { title: mine[0].album!.name, artist: mine[0].artists[0]?.name ?? "", year: null, cover: coverOf(mine[0], true), tracks: mine, part: !own };
      else bad = why || "No queda nada de él en la biblioteca";
    }
    if (a && !a.part) place.data = a;
    await tick();
    settle();
  }
  $effect(() => { app.retry; if (!a || a.part) load(); });
  const rows = $derived((a?.tracks ?? []).map((t, i) => ({ key: `${i}${keyOf(t)}`, t })));
  const by = $derived(a?.tracks[0]?.artists.find((x) => x.name === a!.artist) ?? { name: a?.artist ?? place.hint.sub ?? "" });
</script>

<Header title={a?.title ?? place.hint.title ?? "Álbum"} cover={a?.cover ?? place.hint.cover ?? null} kind="album">
  {#snippet meta()}
    {#if by.name}<button class="enl" lang={lang(by.name)} onclick={() => toArtist(by)}>{by.name}</button>{/if}
    {#if a}{#if a.year}<span>{a.year}</span>{/if}<span>{many(a.tracks.length)}</span><span>{hours(a.tracks.reduce((n, t) => n + (t.duration_ms ?? 0), 0))}</span>{/if}
  {/snippet}
</Header>
{#if a}
  <Songs {rows} num search={false} from={{ name: a.title, origin: own ? undefined : { type: "album", id: place.arg } }}>
    {#snippet between()}<Trouble />{#if a!.part && !app.trouble}<Note i="disco">Solo se ve lo que tienes de él en la biblioteca.{#snippet actions()}<Btn onclick={load}>Reintentar</Btn>{/snippet}</Note>{/if}{/snippet}
  </Songs>
{:else if bad}
  <Trouble />
  <Empty title="No se ha podido abrir">{sentence(bad)}.{#snippet actions()}<Btn i="otra" onclick={load}>Reintentar</Btn>{/snippet}</Empty>
{:else}<div style="margin-top:20px"><Skeleton n={8} /></div>{/if}
