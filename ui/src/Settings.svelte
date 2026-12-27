<script lang="ts">
  import { api } from "./lib.svelte";

  type Options = { cache_mb: number; close_to_tray: boolean; prefetch_lyrics: boolean };
  let s = $state<Options | null>(null);
  let folders = $state<string[]>([]);
  let path = $state("");
  let info = $state<Record<string, unknown> | null>(null);
  let result = $state("");

  const load = async () => {
    s = (await api<Options>("settings")) ?? null;
    folders = (await api<string[]>("folders")) ?? [];
    info = (await api<Record<string, unknown>>("info")) ?? null;
  };
  const save = () => api("set_settings", { settings: s });
  async function add() {
    const r = await api<{ total: number; added: number; unreadable: number }>("add_folder", { path });
    if (r) [result, path] = [`${r.total} archivos, ${r.added} nuevos, ${r.unreadable} ilegibles`, ""];
    load();
  }
  load();
</script>

{#if s}
  <p><label><input type="checkbox" bind:checked={s.close_to_tray} onchange={save} /> Al cerrar, seguir en la bandeja</label></p>
  <p><label><input type="checkbox" bind:checked={s.prefetch_lyrics} onchange={save} /> Buscar la letra de lo que suena</label></p>
  <p>Caché de audio: <input type="number" bind:value={s.cache_mb} onchange={save} aria-label="Caché" /> MB
    <button onclick={async () => { await api("clear_cache"); load(); }}>Vaciar</button></p>
{/if}
<h3>Carpetas con música</h3>
{#each folders as f}<div>{f} <button onclick={async () => { await api("remove_folder", { path: f }); load(); }}>Quitar</button></div>{/each}
<form onsubmit={(e) => { e.preventDefault(); add(); }}><input bind:value={path} size="50" placeholder="C:\Música" /> <button>Añadir</button> {result}</form>
<h3>Información</h3>
<pre>{JSON.stringify(info, null, 2)}</pre>
