<script lang="ts">
  import { api, app, artists, position, start, time } from "./lib.svelte";
  import Downloads from "./Downloads.svelte";
  import Home from "./Home.svelte";
  import Import from "./Import.svelte";
  import Library from "./Library.svelte";
  import Lyrics from "./Lyrics.svelte";
  import Playlists from "./Playlists.svelte";
  import Queue from "./Queue.svelte";
  import Search from "./Search.svelte";
  import Settings from "./Settings.svelte";

  const tabs = { Inicio: Home, Buscar: Search, Biblioteca: Library, Listas: Playlists, Importar: Import, Descargas: Downloads, Cola: Queue, Letra: Lyrics, Ajustes: Settings };
  let tab = $state<keyof typeof tabs>("Buscar");
  const Tab = $derived(tabs[tab]);
  const p = $derived(app.player);
  const pos = $derived((app.now, position()));
  const repeats = { off: "all", all: "one", one: "off" } as const;
  start();
</script>

<nav>
  {#each Object.keys(tabs) as t}
    <button class={{ on: t === tab }} onclick={() => (tab = t as keyof typeof tabs)}>{t}</button>
  {/each}
  {#if app.error}<div class="err">{app.error} <button onclick={() => (app.error = "")}>×</button></div>{/if}
  {#each app.notes as n}<div class="note">{n}</div>{/each}
</nav>

<main><Tab /></main>

<footer>
  {#if p}
    <div>
      <b>{p.song?.title ?? "Nada puesto"}</b>
      {p.song ? artists(p.song) : ""} · {p.status}
      {#if p.problem}<span class="err">{p.problem.kind}: {p.problem.message}</span>{/if}
    </div>
    <button onclick={() => api("previous")}>⏮</button>
    <button onclick={() => api("toggle")}>{p.status === "paused" || p.status === "stopped" ? "▶" : "⏸"}</button>
    <button onclick={() => api("next")} disabled={!p.has_next}>⏭</button>
    {time(pos)}
    <input type="range" min="0" max={p.duration_ms ?? 1} value={pos} style="width: 40%" aria-label="Posición"
      onchange={(e) => api("seek", { ms: Math.round(+e.currentTarget.value) })} />
    {time(p.duration_ms)}
    <button onclick={() => api("shuffle", { on: !p.shuffle })}>Aleatorio: {p.shuffle ? "sí" : "no"}</button>
    <button onclick={() => api("repeat", { mode: repeats[p.repeat] })}>Repetir: {p.repeat}</button>
    <button onclick={() => api("mute", { on: !p.muted })}>{p.muted ? "🔇" : "🔊"}</button>
    <input type="range" min="0" max="1" step="0.01" value={p.volume} aria-label="Volumen"
      oninput={(e) => api("volume", { value: +e.currentTarget.value })} />
    <select value={p.device ?? ""} onchange={(e) => api("set_device", { id: e.currentTarget.value || null })} aria-label="Dispositivo">
      <option value="">Predeterminado</option>
      {#each app.devices as d}<option value={d.id}>{d.name}</option>{/each}
      {#if p.device_missing}<option value={p.device}>(desconectado)</option>{/if}
    </select>
  {/if}
</footer>
