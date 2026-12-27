<script lang="ts">
  import { api, app, artists, time, type Track } from "./lib.svelte";

  type Candidate = { track: Track; score: number; reasons: string[] };
  type Review = { id: number; playlist_name: string; entry: { wanted: { title: string; artists: string[]; duration_ms: number | null } }; candidates: Candidate[] };
  type Progress = { playlist: number; name: string; total: number; pending: number; added: number; review: number; missing: number };
  type Done = { playlist: number; name: string; total: number; skipped: number };
  let link = $state("");
  let done = $state<Done[]>([]);
  let progress = $state<Progress[]>([]);
  let review = $state<Review[]>([]);
  let other = $state<{ item: number; tracks: Track[] } | null>(null);

  $effect(() => {
    app.imports;
    app.library;
    api<Review[]>("review").then((r) => (review = r ?? []));
    api<{ id: number }[]>("playlists").then(async (l) => {
      const p = await Promise.all((l ?? []).map((x) => api<Progress | null>("import_progress", { playlist: x.id })));
      progress = p.filter((x): x is Progress => !!x);
    });
  });
  async function file(f: File | undefined) {
    if (!f) return;
    const bytes = new Uint8Array(await f.arrayBuffer());
    let s = "";
    for (let i = 0; i < bytes.length; i += 32768) s += String.fromCharCode(...bytes.subarray(i, i + 32768));
    done = (await api<Done[]>("import_file", { name: f.name, data: btoa(s) })) ?? [];
  }
  async function online() {
    const r = await api<Done>("import_link", { link });
    if (r) [done, link] = [[r], ""];
  }
  async function find(r: Review) {
    const query = prompt("Buscar otra", `${r.entry.wanted.artists[0] ?? ""} ${r.entry.wanted.title}`);
    if (query) other = { item: r.id, tracks: (await api<{ tracks: Track[] }>("search", { query, kind: "songs" }))?.tracks ?? [] };
  }
  const accept = (item: number, track: Track) => ((other = null), api("accept_review", { item, track }));
</script>

<p>
  Archivo (CSV de TuneMyMusic o Exportify, JSON de Spotify, M3U o texto):
  <input type="file" accept=".csv,.json,.m3u,.m3u8,.txt" onchange={(e) => file(e.currentTarget.files?.[0])} />
</p>
<form onsubmit={(e) => { e.preventDefault(); online(); }}>
  Lista de YouTube: <input bind:value={link} size="50" placeholder="https://…" /> <button>Importar</button>
</form>
{#each done as d}<div class="note">«{d.name}»: {d.total} canciones{d.skipped ? `, ${d.skipped} que no se pueden leer` : ""}</div>{/each}
{#each progress as p}
  <div>
    {p.name}: {p.added} dentro, {p.pending} por buscar, {p.review} por revisar, {p.missing} sin encontrar, de {p.total}
    {#if p.pending}<button onclick={() => api("cancel_import", { playlist: p.playlist })}>Parar</button>{/if}
  </div>
{/each}

<h3>Revisar ({review.length})</h3>
{#snippet option(item: number, t: Track, why: string)}
  <div style="margin-left: 20px">
    <button onclick={() => api("play_tracks", { tracks: [t], start: 0 })}>▶</button>
    <button onclick={() => accept(item, t)}>Es esta</button>
    {t.title} — {artists(t)} · {t.album?.name ?? ""} · {time(t.duration_ms)} <i>{why}</i>
  </div>
{/snippet}
{#each review as r}
  <div>
    <b>{r.entry.wanted.title}</b> — {r.entry.wanted.artists.join(", ")} · {time(r.entry.wanted.duration_ms)} · {r.playlist_name}
    <button onclick={() => find(r)}>Buscar otra</button> <button onclick={() => api("dismiss_review", { item: r.id })}>Descartar</button>
    {#each r.candidates.slice(0, 4) as c}{@render option(r.id, c.track, c.reasons.join(", "))}{/each}
    {#if other?.item === r.id}<hr />{#each other.tracks.slice(0, 8) as t}{@render option(r.id, t, "")}{/each}{/if}
  </div>
{/each}
