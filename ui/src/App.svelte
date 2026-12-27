<script lang="ts">
  import { tick, untrack } from "svelte";
  import { app, offline, now, playing, start } from "./lib/api.svelte";
  import { keys } from "./lib/keys";
  import { followLyrics } from "./lib/lyrics.svelte";
  import { enter, wake } from "./lib/motion";
  import { back, forward, here, settle, ui, type Name } from "./lib/nav.svelte";
  import { panel } from "./lib/panel.svelte";
  import { applyPrefs } from "./lib/prefs.svelte";
  import { followMusic } from "./lib/stage.svelte";
  import Backdrop from "./frame/Backdrop.svelte";
  import Bar from "./frame/Bar.svelte";
  import LyricsSheet from "./frame/LyricsSheet.svelte";
  import Mini from "./frame/Mini.svelte";
  import Music from "./frame/Music.svelte";
  import Panel from "./frame/Panel.svelte";
  import Queue from "./frame/Queue.svelte";
  import TopBar from "./frame/TopBar.svelte";
  import Menu from "./parts/Menu.svelte";
  import Toasts from "./parts/Toasts.svelte";
  import Album from "./screens/Album.svelte";
  import Artist from "./screens/Artist.svelte";
  import Downloads from "./screens/Downloads.svelte";
  import Home from "./screens/Home.svelte";
  import Import from "./screens/Import.svelte";
  import Library from "./screens/Library.svelte";
  import List from "./screens/List.svelte";
  import Search from "./screens/Search.svelte";
  import Settings from "./screens/Settings.svelte";
  import type { Component } from "svelte";
  import type { Place } from "./lib/nav.svelte";

  const SCREENS: Record<Name, Component<{ place: Place }>> = { home: Home, search: Search, library: Library, list: List, album: Album, artist: Artist, downloads: Downloads, import: Import, settings: Settings };
  const PANT: Record<Name, string> = { home: "inicio", search: "buscar", library: "biblioteca", list: "lista", album: "album", artist: "artista", downloads: "descargas", import: "importar", settings: "ajustes" };
  const place = $derived(here()), Screen = $derived(SCREENS[place.name]);
  let slot = $state<HTMLElement>(), view = $state<HTMLElement>()!;

  applyPrefs();
  followLyrics();
  followMusic();
  start();
  // El estilo lee de aquí cómo está todo.
  $effect(() => {
    const d = document.documentElement.dataset, p = app.player;
    d.son = playing() && p?.status !== "waiting" ? "1" : "0";
    d.estado = !now() ? "nada" : p?.status === "loading" ? "cargando" : "";
    d.red = offline() ? "0" : "1";
    d.musica = ui.music ? "1" : "0";
    d.cola = ui.queue ? "1" : "0";
    d.mini = ui.mini;
    d.panel = panel.state;
    p?.clock;
    wake();
  });
  let first = true;
  $effect(() => {
    place.n;
    untrack(() => { settle(true); tick().then(() => settle()); });
    if (!first) for (const c of view.children) enter(c);
    first = false;
  });
</script>

<svelte:window onkeydown={keys} onmouseup={(e) => { if (e.button === 3) back(); if (e.button === 4) forward(); }}
  oncontextmenu={(e) => { if (!(e.target as Element).closest("input,textarea,[contenteditable]")) e.preventDefault(); }}
  ondragover={(e) => e.preventDefault()} ondrop={(e) => e.preventDefault()} />

{#if ui.mini}<Mini />{/if}
<div id="entera" hidden={!!ui.mini}>
  <Backdrop />
  <main id="vista" tabindex="-1" data-pant={PANT[place.name]} bind:this={view} inert={ui.music}>
    {#key place.n}<Screen {place} />{/key}
  </main>
  <TopBar />
  {#if slot}<Music {slot} />{/if}
  <Panel />
  <Queue />
  <Bar bind:slot />
  <LyricsSheet />
</div>
<Toasts />
<Menu />
