<script lang="ts">
  import { api, app, time, type Song } from "./lib.svelte";
  import Songs from "./Songs.svelte";

  type List = { id: number; name: string; count: number; duration_ms: number; to_review: number };
  let lists = $state<List[]>([]);
  let open = $state<number | null>(null);
  let items = $state<{ item: number; song: Song }[]>([]);

  $effect(() => {
    app.library;
    app.imports;
    api<List[]>("playlists").then((l) => (lists = l ?? []));
    if (open !== null) api<typeof items>("playlist", { id: open }).then((i) => (items = i ?? []));
  });
  function create() {
    const name = prompt("Nombre de la lista");
    if (name) api("create_playlist", { name });
  }
  function rename(l: List) {
    const name = prompt("Nombre", l.name);
    if (name) api("rename_playlist", { id: l.id, name });
  }
  function remove(l: List) {
    if (confirm(`¿Borrar la lista «${l.name}»? Las canciones siguen en la biblioteca.`)) {
      if (open === l.id) open = null;
      api("delete_playlist", { id: l.id });
    }
  }
</script>

<button onclick={create}>Nueva lista</button>
{#each lists as l}
  <div>
    <button onclick={() => (open = l.id)}>{l.name}</button> {l.count} · {time(l.duration_ms)}
    {l.to_review ? `· ${l.to_review} por revisar` : ""}
    <button onclick={() => rename(l)}>Renombrar</button> <button onclick={() => remove(l)}>Borrar</button>
  </div>
{/each}
{#if open !== null}
  <hr />
  <Songs songs={items.map((i) => i.song)} from={{ type: "playlist", id: open }}>
    {#snippet extra(i: number)}
      <button disabled={!i} onclick={() => api("move_in_playlist", { item: items[i].item, to: i - 1 })}>↑</button>
      <button disabled={i === items.length - 1} onclick={() => api("move_in_playlist", { item: items[i].item, to: i + 1 })}>↓</button>
      <button onclick={() => api("remove_from_playlist", { item: items[i].item })}>×</button>
    {/snippet}
  </Songs>
{/if}
