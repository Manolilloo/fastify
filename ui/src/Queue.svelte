<script lang="ts">
  import { api, app, artists, time, type Song } from "./lib.svelte";

  let q = $state<{ index: number | null; items: { uid: number; song: Song }[] }>({ index: null, items: [] });
  $effect(() => {
    app.queue;
    api<typeof q>("queue").then((r) => r && (q = r));
  });
</script>

<button onclick={() => api("clear_upcoming")}>Quitar lo que falta</button> <button onclick={() => api("stop")}>Vaciar</button>
<table>
  <tbody>
    {#each q.items as i, n (i.uid)}
      <tr class={{ now: n === q.index }}>
        <td><button onclick={() => api("jump", { uid: i.uid })}>▶</button> {i.song.title}</td>
        <td>{artists(i.song)}</td><td>{time(i.song.duration_ms)}</td>
        <td class="act">
          <button disabled={!n} onclick={() => api("move_in_queue", { uid: i.uid, to: n - 1 })}>↑</button>
          <button disabled={n === q.items.length - 1} onclick={() => api("move_in_queue", { uid: i.uid, to: n + 1 })}>↓</button>
          <button onclick={() => api("remove_from_queue", { uid: i.uid })}>×</button>
        </td>
      </tr>
    {/each}
  </tbody>
</table>
