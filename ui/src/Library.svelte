<script lang="ts">
  import { api, app, type Song } from "./lib.svelte";
  import Songs from "./Songs.svelte";

  let view = $state("all");
  let text = $state("");
  let page = $state(0);
  let songs = $state<Song[]>([]);
  const size = 200;

  $effect(() => {
    app.library;
    const ask = view === "recent"
      ? api<Song[]>("recent", { limit: size })
      : api<Song[]>("songs", { text, liked: view === "liked", limit: size, offset: page * size });
    ask.then((s) => (songs = s ?? []));
  });
  async function correct(s: Song) {
    const field = prompt("Qué corregir: title, artists o album", "title");
    const value = field && prompt("Valor nuevo (vacío quita la corrección)", "");
    if (field && value !== null) await api("correct", { id: s.id, field, value });
  }
</script>

<select bind:value={view} onchange={() => (page = 0)} aria-label="Vista">
  <option value="all">Todas</option><option value="liked">Me gusta</option><option value="recent">Historial</option>
</select>
<input bind:value={text} oninput={() => (page = 0)} placeholder="Filtrar" />
<button disabled={!page} onclick={() => page--}>←</button> {page + 1}
<button disabled={songs.length < size} onclick={() => page++}>→</button>
{#if view === "recent"}<button onclick={() => api("clear_history")}>Borrar historial</button>{/if}
<Songs {songs}>
  {#snippet extra(i: number)}
    <button onclick={() => correct(songs[i])}>Corregir</button>
    <button onclick={() => api("save", { id: songs[i].id, on: !songs[i].saved })}>{songs[i].saved ? "Quitar" : "Guardar"}</button>
  {/snippet}
</Songs>
