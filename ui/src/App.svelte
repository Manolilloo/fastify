<script lang="ts">
  import { tick, untrack } from "svelte";
  import { app, offline, now, playing, start } from "./lib/api.svelte";
  import { eq, loadEq } from "./lib/eq.svelte";
  import { keys } from "./lib/keys";
  import { followLyrics } from "./lib/lyrics.svelte";
  import { calm, enter, wake } from "./lib/motion";
  import { arriveBack } from "./lib/flight";
  import { followFriends, fr } from "./lib/friends.svelte";
  import { followMail } from "./lib/mail.svelte";
  import { followJam } from "./lib/jam.svelte";
  import { phone } from "./lib/device";
  import { menu } from "./lib/menu.svelte";
  import PhoneBar from "./movil/Bar.svelte";
  import PhoneTabs from "./movil/Tabs.svelte";
  import { back, forward, getView, here, nav, settle, ui, type Name } from "./lib/nav.svelte";
  import { applyPrefs } from "./lib/prefs.svelte";
  import { followPulse } from "./lib/pulse.svelte";
  import { tiltCards } from "./lib/tilt";
  import { followShape } from "./lib/shape.svelte";
  import { side } from "./lib/side.svelte";
  import { followUpdates, up } from "./lib/updates.svelte";
  import { followMusic, spread } from "./lib/stage.svelte";
  import Backdrop from "./frame/Backdrop.svelte";
  import Bar from "./frame/Bar.svelte";
  import Equalizer from "./frame/Equalizer.svelte";
  import LyricsSheet from "./frame/LyricsSheet.svelte";
  import Mini from "./frame/Mini.svelte";
  import Music from "./frame/Music.svelte";
  import News from "./frame/News.svelte";
  import Panel from "./frame/Panel.svelte";
  import Side from "./frame/Side.svelte";
  import Queue from "./frame/Queue.svelte";
  import TopBar from "./frame/TopBar.svelte";
  import Update from "./frame/Update.svelte";
  import Welcome from "./frame/Welcome.svelte";
  import Menu from "./parts/Menu.svelte";
  import Toasts from "./parts/Toasts.svelte";
  import Album from "./screens/Album.svelte";
  import Artist from "./screens/Artist.svelte";
  import Downloads from "./screens/Downloads.svelte";
  import Friends from "./screens/Friends.svelte";
  import Report from "./screens/Report.svelte";
  import Home from "./screens/Home.svelte";
  import Import from "./screens/Import.svelte";
  import Library from "./screens/Library.svelte";
  import List from "./screens/List.svelte";
  import Search from "./screens/Search.svelte";
  import Song from "./screens/Song.svelte";
  import Outside from "./screens/Outside.svelte";
  import Settings from "./screens/Settings.svelte";
  import type { Component } from "svelte";
  import type { Place } from "./lib/nav.svelte";

  const SCREENS: Record<Name, Component<{ place: Place }>> = { home: Home, search: Search, library: Library, list: List, album: Album, artist: Artist, song: Song, outside: Outside, downloads: Downloads, import: Import, settings: Settings, friends: Friends, report: Report };
  const PANT: Record<Name, string> = { home: "inicio", search: "buscar", library: "biblioteca", list: "lista", album: "album", artist: "artista", song: "cancion", outside: "lista", downloads: "descargas", import: "importar", settings: "ajustes", friends: "amigos", report: "avisar" };
  const place = $derived(here()), Screen = $derived(SCREENS[place.name]);
  let slot = $state<HTMLElement>();

  applyPrefs();
  followLyrics();
  followMusic();
  followShape();
  followPulse();
  if (!phone) $effect(tiltCards);
  followUpdates();
  followFriends();
  followMail();
  followJam();
  start().then(loadEq);
  // El estilo lee de aquí cómo está todo.
  $effect(() => {
    const d = document.documentElement.dataset, p = app.player;
    d.son = playing() && p?.status !== "waiting" ? "1" : "0";
    d.estado = !now() ? "nada" : p?.status === "loading" ? "cargando" : "";
    d.red = offline() ? "0" : "1";
    d.musica = ui.music ? "1" : "0";
    d.cola = ui.queue ? "1" : "0";
    d.eq = ui.eq ? "1" : "0";
    d.mini = ui.mini;
    d.panel = ui.panel ? "abierto" : "tira";
    p?.clock;
    wake();
  });
  $effect.pre(() => { const d = document.documentElement.dataset; d.lado = side.out ? "1" : "0"; d.ladocine = side.cine ? "1" : "0"; });
  // La pantalla que se deja se funde mientras entra la nueva: nada desaparece de golpe.
  const leave = (n: HTMLElement) => { n.style.pointerEvents = "none"; const d = nav.turned; return { duration: ui.mini ? 0 : phone ? 90 : 130, css: (k: number, u: number) => (calm() ? `opacity:${k}` : `opacity:${k ** 3};transform:translateY(${-d * u * 0.7}rem)`) }; };
  let first = true;
  $effect(() => {
    place.n;
    untrack(() => { settle(true); tick().then(() => { settle(); arriveBack(getView()); }); });
    // Al entrar, el contenido sube; al volver, baja: se nota hacia dónde vas.
    spread();
    const view = getView(), kids = view.children.length === 1 ? view.children[0].children : view.children;
    // En el móvil entra la pantalla entera, que es una sola pieza: siete por separado cuestan siete veces más.
    if (!first && phone) view.animate([{ opacity: 0, transform: calm() ? "none" : `translate3d(0,${nav.turned * 12}px,0)` }, { opacity: 1, transform: "none" }], { duration: calm() ? 90 : 260, easing: "cubic-bezier(.2,.8,.2,1)" });
    else if (!first) [...kids].slice(0, 7).forEach((c, k) => enter(c, { opacity: 0, transform: `translateY(${nav.turned * 14}px)` }, 420, 45 + k * 32));
    first = false;
  });
</script>

<svelte:window onkeydown={keys} onmouseup={(e) => { if (e.button === 3) back(); if (e.button === 4) forward(); }}
  oncontextmenu={(e) => { if (!(e.target as Element).closest("input,textarea,[contenteditable]")) e.preventDefault(); }}
  ondragover={(e) => e.preventDefault()} ondrop={(e) => e.preventDefault()} />

{#if ui.mini}<Mini />{/if}
<div id="entera" hidden={!!ui.mini}>
  <Backdrop />
  {#key place.n}
    <main id="vista" tabindex="-1" data-pant={PANT[place.name]} inert={!phone && ui.music} aria-hidden={(phone && ui.music) || undefined} out:leave|global><Screen {place} /></main>
  {/key}
  <TopBar />
  {#if slot}<Music {slot} />{/if}
  {#if phone}<PhoneTabs />{:else}<Panel />{/if}
  <Side />
  <Queue />
  {#if eq.ready}<Equalizer />{/if}
  {#if phone}<PhoneBar bind:slot />{:else}<Bar bind:slot />{/if}
  <LyricsSheet />
</div>
{#if !ui.mini}<Update />{/if}
{#if fr.welcome && !ui.mini}<Welcome />{/if}
{#if up.sheet}<News {...up.sheet} />{/if}
{#if phone}<div class={["telon", { ve: ui.queue || ui.eq || ui.side }]} role="presentation" onpointerdown={() => (ui.side = false)}></div><div class={["telon", "alto", { ve: !!menu.now }]}></div>{/if}
<Toasts />
<Menu />
