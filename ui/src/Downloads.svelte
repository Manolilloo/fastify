<script lang="ts">
  import { api, app, artists, type Problem, type Song } from "./lib.svelte";

  type Item = { song: Song; state: "queued" | "done" | "failed"; bytes: number; size: number | null; error: string | null };
  type View = { paused: boolean; problem: Problem | null; used_bytes: number; free_bytes: number | null; items: Item[] };
  let v = $state<View | null>(null);
  $effect(() => {
    app.downloads;
    api<View>("downloads").then((r) => (v = r ?? null));
  });
  const mb = (n: number) => `${(n / 1048576).toFixed(1)} MB`;
  const waiting = $derived(v?.items.filter((i) => i.state !== "done") ?? []);
  const done = $derived(v?.items.filter((i) => i.state === "done") ?? []);
  const bytes = (i: Item) => Math.max(i.bytes, app.progress[i.song.id] ?? 0);
  function remove(songs: Song[]) {
    if (confirm(`¿Borrar del disco ${songs.length === 1 ? `«${songs[0].title}»` : `${songs.length} descargas`}? Siguen en la biblioteca.`))
      api("delete_downloads", { songs: songs.map((s) => s.id) });
  }
</script>

{#if v}
  <p>
    {done.length} descargadas · {waiting.length} pendientes · ocupan {mb(v.used_bytes)}
    {#if v.free_bytes !== null}· quedan {(v.free_bytes / 2 ** 30).toFixed(1)} GB libres{/if}
    {#if v.problem}<span class="err">{v.problem.message}</span>{/if}
  </p>
  <button onclick={() => api("pause_downloads", { on: !v!.paused })}>{v.paused ? "Seguir" : "Pausar"}</button>
  <button disabled={!waiting.length} onclick={() => api("cancel_downloads", { songs: null })}>Cancelar pendientes</button>
  <button disabled={!done.length} onclick={() => api("play", { songs: done.map((i) => i.song.id), start: 0 })}>Escuchar descargadas</button>
  <button disabled={!done.length} onclick={() => remove(done.map((i) => i.song))}>Borrar descargadas</button>
  <table>
    <tbody>
      {#each [...waiting, ...done] as i (i.song.id)}
        <tr>
          <td>{i.song.title} — {artists(i.song)}</td>
          <td>
            {#if i.state === "done"}{mb(i.bytes)}
            {:else if i.state === "failed"}<span class="err">{i.error}</span>
            {:else}<progress max={i.size ?? 1} value={bytes(i)}></progress> {i.size ? `${mb(bytes(i))} de ${mb(i.size)}` : "en cola"}{/if}
          </td>
          <td>
            {#if i.state === "done"}<button onclick={() => remove([i.song])}>Borrar</button>
            {:else}
              {#if i.state === "failed"}<button onclick={() => api("download", { songs: [i.song.id], force: false })}>Reintentar</button>{/if}
              <button onclick={() => api("cancel_downloads", { songs: [i.song.id] })}>Cancelar</button>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}
