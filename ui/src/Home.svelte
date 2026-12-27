<!-- Pantalla de trabajo del Inicio: enseña lo que da `home`, sin diseño. -->
<script lang="ts">
  import { api, app, artists, cover, type Song, type Track } from "./lib.svelte";

  type Album = { id: string; name: string; artist: string; cover: string | null; color: string | null };
  type List = { id: number; name: string; cover: string | null; color: string | null };
  type Heard = { at: number } & ({ type: "song"; song: Song } | { type: "album"; album: Album } | { type: "playlist"; playlist: List });
  type Home = {
    searches: { id: number; query: string; song: Song | null }[]; heard: Heard[]; most_heard: Song[];
    suggestions: { track: Track; because: { id: number; title: string; artist: string } | null; color: string | null }[];
    suggested_at: number | null; refreshing: boolean;
  };
  let h = $state<Home>();
  $effect(() => {
    [app.home, app.library];
    api<Home>("home").then((r) => (h = r));
  });
  const album = async (id: string) => {
    const r = await api<{ tracks: Track[] }>("album", { id });
    if (r) api("play_tracks", { tracks: r.tracks, start: null, from: { type: "album", id } });
  };
  const list = async (id: number) => {
    const r = await api<{ song: Song }[]>("playlist", { id });
    if (r) api("play", { songs: r.map((e) => e.song.id), start: null, from: { type: "playlist", id } });
  };
</script>

{#snippet item(t: Song | Track, color: string | null, play: () => void, more = "")}
  <div>
    {#if cover(t)}<img src={cover(t)} alt="" loading="lazy" />{/if}
    <span style="background: #1c1c1c; color: {color ?? '#fff'}; padding: 2px 6px">{t.title}</span>
    {artists(t)} <button onclick={play}>▶</button> {more}
  </div>
{/snippet}

{#if h}
  <h3>Búsquedas {#if h.searches.length}<button onclick={() => api("forget_search", { id: null })}>Borrar todas</button>{/if}</h3>
  {#each h.searches as s}
    <div>{s.query} {#if s.song}→ {s.song.title} <button onclick={() => api("play", { songs: [s.song!.id], start: 0 })}>▶</button>{/if}
      <button onclick={() => api("forget_search", { id: s.id })} aria-label="Borrar búsqueda">×</button></div>
  {/each}
  <h3>Escuchado hace poco</h3>
  {#each h.heard as x}
    {#if x.type === "song"}{@render item(x.song, x.song.color, () => api("play", { songs: [x.song.id], start: 0 }))}
    {:else if x.type === "album"}<div>Álbum: {x.album.name} — {x.album.artist} <button onclick={() => album(x.album.id)}>▶</button></div>
    {:else}<div>Lista: {x.playlist.name} <button onclick={() => list(x.playlist.id)}>▶</button></div>{/if}
  {/each}
  <h3>Lo que más pones</h3>
  {#each h.most_heard as s}{@render item(s, s.color, () => api("play", { songs: [s.id], start: 0 }))}{/each}
  <h3>Sugerencias {h.refreshing ? "(renovando…)" : ""}</h3>
  {#each h.suggestions as s}
    {@render item(s.track, s.color, () => api("play_tracks", { tracks: [s.track], start: 0 }), s.because ? `porque escuchas ${s.because.title}` : "de lo más escuchado")}
  {/each}
{/if}
