<script lang="ts">
  import { api, type Track } from "./lib.svelte";
  import Songs from "./Songs.svelte";

  type Album = { id: string; title: string; artist: string; kind: string; year: string | null };
  type Artist = { id: string; name: string };
  let query = $state("");
  let kind = $state("songs");
  let title = $state("");
  let busy = $state(false);
  let tracks = $state<Track[]>([]);
  let albums = $state<Album[]>([]);
  let artists = $state<Artist[]>([]);

  async function load(name: string, f: () => Promise<void>) {
    [busy, title, tracks, albums, artists] = [true, name, [], [], []];
    await f();
    busy = false;
  }
  const search = () =>
    load("", async () => {
      const r = await api<{ tracks: Track[]; albums: Album[]; artists: Artist[] }>("search", { query, kind });
      if (r) ({ tracks, albums, artists } = r);
    });
  const album = (id: string) =>
    load("Álbum", async () => {
      const r = await api<{ album: Album; tracks: Track[] }>("album", { id });
      if (r) [title, tracks] = [`${r.album.title} — ${r.album.artist} (${r.album.year ?? "?"})`, r.tracks];
    });
  const artist = (id: string) =>
    load("Artista", async () => {
      const r = await api<{ artist: Artist; top: Track[]; albums: Album[]; singles: Album[] }>("artist", { id });
      if (r) [title, tracks, albums] = [r.artist.name, r.top, [...r.albums, ...r.singles]];
    });
</script>

<form onsubmit={(e) => { e.preventDefault(); search(); }}>
  <input bind:value={query} placeholder="Canción, artista o álbum" size="40" />
  <select bind:value={kind} aria-label="Qué buscar">
    <option value="songs">Canciones</option><option value="videos">Vídeos</option>
    <option value="albums">Álbumes</option><option value="artists">Artistas</option>
  </select>
  <button>Buscar</button>
  {busy ? "…" : ""}
</form>
{#if title}
  <h3>{title} {#if tracks.length}<button onclick={() => api("play_tracks", { tracks, start: null })}>Reproducir todo</button>{/if}</h3>
{/if}
<Songs {tracks} onartist={artist} onalbum={album} />
{#each artists as a}<div><button onclick={() => artist(a.id)}>{a.name}</button></div>{/each}
{#each albums as a}<div><button onclick={() => album(a.id)}>{a.title}</button> {a.artist} · {a.kind} · {a.year ?? ""}</div>{/each}
