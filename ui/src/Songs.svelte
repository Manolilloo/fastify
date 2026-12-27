<!-- Lista de canciones: fichas de internet (`tracks`) o de la biblioteca (`songs`). -->
<script lang="ts">
  import { api, app, artists, cover, download, time, type Song, type Track } from "./lib.svelte";

  let { songs, tracks, extra, from = null, onplay, onartist, onalbum }: {
    songs?: Song[]; tracks?: Track[]; extra?: import("svelte").Snippet<[number]>;
    /** Lista o álbum del que son, para el historial. */
    from?: { type: "album"; id: string } | { type: "playlist"; id: number } | null; onplay?: (t: Track) => void;
    onartist?: (id: string) => void; onalbum?: (id: string) => void;
  } = $props();
  const rows = $derived<(Song | Track)[]>(songs ?? tracks ?? []);
  let lists = $state<{ id: number; name: string }[]>([]);

  const play = (i: number) => {
    if (songs) return api("play", { songs: songs.map((s) => s.id), start: i, from });
    onplay?.(tracks![i]);
    return api("play_tracks", { tracks, start: i, from });
  };
  const queue = (i: number, next: boolean) =>
    songs ? api("enqueue", { songs: [songs[i].id], next }) : api("enqueue_tracks", { tracks: [tracks![i]], next });
  const id = async (i: number) => (songs ? songs[i].id : (await api<number[]>("remember", { tracks: [tracks![i]] }))![0]);
  const like = async (i: number) => api("like", { id: await id(i), on: !(songs?.[i].liked ?? false) });
  const save = async (all: number[]) =>
    download(songs ? all.map((i) => songs[i].id) : ((await api<number[]>("remember", { tracks: all.map((i) => tracks![i]) })) ?? []));
  const add = async (i: number, list: number) => api("add_to_playlist", { id: list, songs: [await id(i)] });
</script>

{#if rows.length}<button onclick={() => save(rows.map((_, i) => i))}>Descargar todas ({rows.length})</button>{/if}
<table>
  <tbody>
    {#each rows as t, i}
      <tr class={{ now: songs && songs[i].id === app.player?.song?.id, off: "unavailable" in t && t.unavailable }}>
        <td style="width: 34px">{#if cover(t)}<img src={cover(t)} alt="" loading="lazy" />{/if}</td>
        <td><button onclick={() => play(i)}>▶</button> {t.title}{t.video ? " (vídeo)" : ""}</td>
        <td>
          {#each t.artists as a}
            {#if a.id && onartist}<button onclick={() => onartist(a.id!)}>{a.name}</button>{:else}{a.name}{/if}{" "}
          {:else}{artists(t)}{/each}
        </td>
        <td>{#if t.album?.id && onalbum}<button onclick={() => onalbum(t.album!.id!)}>{t.album.name}</button>{:else}{t.album?.name ?? ""}{/if}</td>
        <td>{time(t.duration_ms)}</td>
        <td class="act">
          <button onclick={() => like(i)}>{songs?.[i].liked ? "♥" : "♡"}</button>
          <button disabled={"offline" in t && t.offline} onclick={() => save([i])}>{"offline" in t && t.offline ? "Descargada" : "Descargar"}</button>
          <button onclick={() => queue(i, true)}>Después</button>
          <button onclick={() => queue(i, false)}>A la cola</button>
          <select aria-label="Añadir a una lista" onfocus={async () => (lists = (await api<typeof lists>("playlists")) ?? [])}
            onchange={(e) => { add(i, +e.currentTarget.value); e.currentTarget.value = ""; }}>
            <option value="">+ lista</option>
            {#each lists as l}<option value={l.id}>{l.name}</option>{/each}
          </select>
          {@render extra?.(i)}
        </td>
      </tr>
    {/each}
  </tbody>
</table>
