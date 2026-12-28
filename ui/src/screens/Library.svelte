<!-- Biblioteca: todo lo guardado, por canciones, listas, álbumes o artistas. -->
<script lang="ts">
  import { tick } from "svelte";
  import { app, artists, coverOf, hasFile, isLiked, many, sized } from "../lib/api.svelte";
  import { groupMenu, library, listGroup, newList, play, shownLists, toArtist } from "../lib/actions.svelte";
  import { go, placeKey, settle, type Place } from "../lib/nav.svelte";
  import type { Origin, Song } from "../lib/types";
  import Btn from "../parts/Btn.svelte";
  import Card from "../parts/Card.svelte";
  import Empty from "../parts/Empty.svelte";
  import Skeleton from "../parts/Skeleton.svelte";
  import Songs from "../parts/Songs.svelte";
  import Tabs from "../parts/Tabs.svelte";
  import Trouble from "../parts/Trouble.svelte";
  import { phone } from "../lib/device";
  import AddFolder from "./AddFolder.svelte";
  type Tab = "songs" | "lists" | "albums" | "artists" | "liked" | "offline";
  const TABS: [Tab, string][] = [["songs", "Canciones"], ["lists", "Listas"], ["albums", "Álbumes"], ["artists", "Artistas"], ["liked", "Me gusta"], ["offline", "Sin conexión"]];
  let { place }: { place: Place } = $props();
  const tab = $derived((place.arg || "songs") as Tab);
  // svelte-ignore state_referenced_locally
  let all = $state.raw(place.data as Song[] | undefined);
  $effect(() => {
    app.library;
    if (tab === "lists") return;
    // Lo descargado sale aunque no se haya guardado en la biblioteca.
    if (tab === "offline") { const d = app.downloads?.items.filter((i) => i.state === "done").map((i) => i.song) ?? []; library().catch(() => []).then((r) => show([...d, ...r.filter((s) => hasFile(s) && !d.some((x) => x.id === s.id))])); }
    else library(tab === "liked").then(show).catch(() => show([]));
  });
  async function show(r: Song[]) { all = place.data = r; await tick(); settle(); }
  const songs = $derived((all ?? []).filter((s) => (tab === "liked" ? isLiked(s) : tab === "offline" ? hasFile(s) : true)));
  const waiting = $derived(app.downloads?.items.filter((d) => d.state === "queued").length ?? 0);
  const from = $derived({ name: tab === "liked" ? "Me gusta" : tab === "offline" ? "Sin conexión" : "Biblioteca" });

  type Group = { key: string; id: string | null; name: string; sub: string; cover: string | null; songs: Song[] };
  function group(of: (s: Song) => { name: string; id?: string | null }[], sub: (s: Song[]) => string) {
    const m = new Map<string, Group>();
    for (const s of all ?? []) for (const x of of(s)) {
      const k = x.name.toLowerCase();
      let g = m.get(k);
      if (!g) m.set(k, (g = { key: k, id: null, name: x.name, sub: "", cover: null, songs: [] }));
      g.id ??= x.id ?? null;
      g.cover ??= coverOf(s, true);
      g.songs.push(s);
    }
    for (const g of m.values()) g.sub = sub(g.songs);
    return [...m.values()].sort((a, b) => a.name.localeCompare(b.name, "es", { numeric: true }));
  }
  const groups = $derived(tab === "albums" ? group((s) => (s.album ? [s.album] : []), (s) => artists({ artists: s[0].artists.slice(0, 1) })) : tab === "artists" ? group((s) => s.artists, (s) => many(s.length)) : []);
  const origin = (g: Group): Origin | undefined => (tab === "albums" && g.id ? { type: "album", id: g.id } : undefined);
</script>

<Trouble />
<div class="tit" style="margin-bottom:12px">
  <Tabs tabs={TABS} value={tab} label="Parte de la biblioteca" onpick={(k) => go("library", k)} />
  {#if tab === "offline"}<Btn i="baja" kind="sutil" onclick={() => go("downloads")}>Ver las descargas{waiting ? ` (${waiting})` : ""}</Btn>{/if}
  {#if tab === "lists"}<span style="display:flex;gap:4px"><Btn i="baja" kind="sutil" onclick={() => go("import")}>Traer listas</Btn><Btn i="suma" onclick={() => newList()}>Lista nueva</Btn></span>{/if}
</div>
{#if tab === "lists"}
  {#if shownLists().length}
    <div class="rejilla" style:--n={shownLists().length}>
      {#each shownLists() as l (l.id)}{const g = $derived(listGroup(l))}
        <Card kind="list" at={placeKey("list", l.id)} cover={sized(l.cover, true)} title={l.name} sub={l.count ? many(l.count) : "Vacía"} sharp={shownLists().length < 8} onopen={(el) => go("list", l.id, { title: l.name, cover: sized(l.cover, true) }, el)} onplay={async () => play(await g.get(), 0, g, { whole: true })} onmenu={(e) => groupMenu(e, g)} />
      {/each}
    </div>
  {:else}
    <Empty i="biblio" title="Todavía no hay listas">Haz una desde cero o trae las que ya tienes en Spotify o en YouTube. Se buscan solas, canción a canción.
      {#snippet actions()}<Btn i="baja" kind="pri" onclick={() => go("import")}>Traer mis listas</Btn><Btn i="suma" onclick={() => newList()}>Lista nueva</Btn>{/snippet}</Empty>
  {/if}
{:else if !all}<Skeleton n={9} />
{:else if tab === "albums" || tab === "artists"}
  {#if groups.length}
    <div class="rejilla" style:--n={groups.length}>
      {#each groups as g (g.key)}
        <Card kind={tab === "artists" ? "artist" : "album"} at={placeKey(tab === "artists" ? "artist" : "album", g.id ?? `~${g.name}`)} cover={g.cover} title={g.name} sub={g.sub} sharp={groups.length < 8} onplay={() => play(g.songs, 0, { name: g.name, origin: origin(g) }, { whole: true })}
          onopen={(el) => (tab === "albums" ? go("album", g.id ?? `~${g.name}`, { title: g.name, cover: g.cover, sub: g.sub }, el) : toArtist(g, el))} onmenu={(e) => groupMenu(e, { name: g.name, origin: origin(g), get: async () => g.songs })} />
      {/each}
    </div>
  {:else}<Empty title="La biblioteca está por llenar">Guarda canciones, trae tus listas o suma una carpeta y aquí saldrán {tab === "albums" ? "sus álbumes" : "sus artistas"}.</Empty>{/if}
{:else if songs.length}
  <Songs rows={songs.map((t) => ({ key: t.id, t }))} {from} own={tab === "liked" ? "Marcadas hace poco" : "Añadidas hace poco"}>
    {#snippet lead()}<span style="color:var(--suave);margin-left:8px">{many(songs.length)}</span>{/snippet}
  </Songs>
{:else if tab === "liked"}<Empty i="cor" title="Nada marcado aún">Pulsa el corazón en lo que te guste y lo tendrás aquí junto.</Empty>
{:else if tab === "offline"}<Empty i="baja" title="Nada descargado">Descarga listas o canciones sueltas para oírlas sin conexión.</Empty>
{:else}
  <Empty title="La biblioteca está por llenar">Lo que guardes se queda aquí. También puedes sumar {phone ? "la música que ya llevas en el móvil" : "una carpeta con tu música"}: no se mueve ni se toca ningún archivo.
    {#snippet actions()}<AddFolder kind="pri">{phone ? "Usar mi música" : "Elegir una carpeta"}</AddFolder><Btn i="baja" onclick={() => go("import")}>Traer mis listas</Btn>{/snippet}</Empty>
{/if}
