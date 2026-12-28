<!-- Buscar: lo tuyo sale al escribir; lo de YouTube, al parar un momento o con Intro. -->
<script lang="ts" module>
  import type { Results, Song, Track } from "../lib/types";
  type Kind = "songs" | "videos" | "albums" | "artists" | "playlists";
  /** Lo ya buscado, para no volver a pedirlo al cambiar de pestaña o al volver. */
  const known = new Map<string, Results>();
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import { commas, api, app, artists, call, coverOf, cut, keyOf, lang, many, offline, same, sized, time } from "../lib/api.svelte";
  import { play, playOne, shownLists, songMenu, songPlace, toSong, toTrack } from "../lib/actions.svelte";
  import { albumCard, artistCard, listCard, once, publicCard, type CardProps } from "../lib/cards";
  import { phone } from "../lib/device";
  import { find, finder } from "../lib/finder.svelte";
  import { rise } from "../lib/motion";
  import { getView, go, ui, type Place } from "../lib/nav.svelte";
  import { toast } from "../lib/toast.svelte";
  import type { Home, Imported, Item, Problem, Search } from "../lib/types";
  import Bi from "../parts/Bi.svelte";
  import Btn from "../parts/Btn.svelte";
  import Card from "../parts/Card.svelte";
  import Cover from "../parts/Cover.svelte";
  import Empty from "../parts/Empty.svelte";
  import Ic from "../parts/Ic.svelte";
  import Rows from "../parts/Rows.svelte";
  import Shelf from "../parts/Shelf.svelte";
  import Skeleton from "../parts/Skeleton.svelte";
  import Tabs from "../parts/Tabs.svelte";
  import Trouble from "../parts/Trouble.svelte";
  let { place }: { place: Place } = $props();

  const TABS = [["all", "Todo"], ["songs", "Canciones"], ["videos", "Vídeos"], ["albums", "Álbumes"], ["artists", "Artistas"], ["playlists", "Listas"]] as [string, string][];
  let tab = $state(untrack(() => place.hint.tab) ?? "all"), asked = $state(""), busy = $state(false), bad = $state<Problem | null>(null);
  let mine = $state.raw<Song[]>([]), net = $state.raw<Partial<Record<Kind, Results>>>({});
  let before = $state.raw<Search[]>([]);
  const q = $derived(finder.q.trim()), link = $derived(/^https?:\/\/|^spotify:|youtu\.?be/.test(q));

  // Al volver, el campo y los resultados están como estaban.
  untrack(() => { if (place.hint.q && !finder.q) { finder.q = place.hint.q; } });
  $effect(() => { place.hint.q = q; place.hint.tab = tab; });
  // En el móvil el teclado taparía media pantalla: sale al tocar el campo.
  $effect(() => { if (!phone && !untrack(() => finder.q) && !ui.music) finder.box?.focus({ preventScroll: true }); });
  $effect(() => { app.home; api<Home>("home").then((h) => (before = h?.searches ?? [])); });

  const spotify = $derived(/spotify/.test(q));
  const at = (kind: Kind, t: string) => `${kind}:${t.toLowerCase()}`;
  let turn = 0;
  async function ask(kinds: Kind[], t: string) {
    const mineTurn = ++turn;
    for (const k of kinds) if (known.has(at(k, t))) net = { ...net, [k]: known.get(at(k, t)) };
    const left = kinds.filter((k) => !known.has(at(k, t)));
    if (!left.length) return void (busy = false);
    [busy, bad] = [true, null];
    for (const k of left) {
      try {
        const r = await call<Results>("search", { query: t, kind: k });
        known.set(at(k, t), r);
        if (known.size > 40) known.delete(known.keys().next().value!);
        if (mineTurn !== turn) return;
        net = { ...net, [k]: r };
      } catch (e) {
        if (mineTurn !== turn) return;
        bad = e as Problem;
        break;
      }
    }
    busy = false;
  }
  const need = (t = tab): Kind[] => (t === "all" ? ["songs", "artists", "albums", "playlists"] : [t as Kind]);
  let timer = 0, entered = 0;
  function online(t: string) {
    clearTimeout(timer);
    if (asked !== t) { net = {}; asked = t; getView().scrollTop = 0; }
    ask(need(), t);
  }
  $effect(() => {
    [finder.typed, app.retry];
    const t = q, now = finder.enter !== entered;
    entered = finder.enter;
    untrack(() => {
      clearTimeout(timer);
      if (!t) { turn++; [mine, net, asked, busy, bad, tab] = [[], {}, "", false, null, "all"]; return; }
      if (link) return void readLink(t);
      api<Song[]>("songs", { text: t, liked: false, limit: 60, offset: 0 }).then((r) => { if (t === q) mine = r ?? []; });
      if (now) { online(t); api("searched", { query: t, track: null }); }
      else if (known.has(at("songs", t))) online(t);
      else if (t.length > 2) { busy = true; timer = window.setTimeout(() => online(t), 650); }
    });
    return () => clearTimeout(timer);
  });
  const pick = (k: string) => { tab = k; getView().scrollTop = 0; if (q) online(q); };

  /* lo tuyo primero, y sin repetirlo */
  const songs = $derived<Item[]>([...mine.slice(0, 3), ...(net.songs?.tracks ?? []).filter((t) => !mine.slice(0, 3).some((m) => same(m, t))), ...mine.slice(3).filter((m) => !(net.songs?.tracks ?? []).some((t) => same(m, t)))]);
  const lists = $derived(q ? shownLists().filter((l) => l.name.toLowerCase().includes(q.toLowerCase())) : []);
  const rows = (x: Item[]) => x.map((t, i) => ({ key: `${i}${keyOf(t)}`, t }));
  // Suena esa, y detrás música parecida: los demás resultados suelen llamarse igual.
  const note = (t: Item) => { api("searched", { query: q, track: toTrack(t) }); };
  const start = (t: Item) => { note(t); playOne(t); };
  const nothing = $derived(!busy && !songs.length && !lists.length && !net.albums?.albums.length && !net.artists?.artists.length && !net.playlists?.playlists?.length);

  async function forget(s: Search | null) {
    const old = s ? [s] : before;
    before = s ? before.filter((x) => x.id !== s.id) : [];
    await api("forget_search", { id: s?.id ?? null });
    toast(s ? "Búsqueda olvidada" : "Búsquedas olvidadas", { icon: "borra", action: "Deshacer", run: async () => { for (const x of [...old].reverse()) await api("searched", { query: x.query, track: x.song && toTrack(x.song) }); } });
  }

  /* un enlace pegado: una lista se puede oír o guardar; una canción, poner */
  let seen = $state.raw<{ title: string; tracks: Track[]; list: boolean } | null>(null);
  async function readLink(t: string) {
    if (/spotify/.test(t)) return void ([seen, busy, bad] = [null, false, null]);
    [seen, busy, bad] = [null, true, null];
    try {
      const id = t.match(/(?:v=|youtu\.be\/|shorts\/)([\w-]{11})/)?.[1];
      if (/[?&]list=/.test(t)) seen = { ...(await call<{ title: string; tracks: Track[] }>("online_playlist", { link: t })), list: true };
      else if (id) {
        const hit = async (kind: Kind) => (await call<Results>("search", { query: id, kind })).tracks.find((x) => x.source.id === id);
        const one = (await hit("songs")) ?? (await hit("videos"));
        if (t === q) seen = one ? { title: one.title, tracks: [one], list: false } : null;
      }
    } catch (e) { bad = e as Problem; }
    busy = false;
  }
  const hear = () => (seen!.list ? play(seen!.tracks, 0, { name: seen!.title }) : playOne(seen!.tracks[0]));
  let keeping = $state(false);
  async function keep() {
    if (keeping) return;
    keeping = true;
    const r = await api<Imported>("import_link", { link: q });
    keeping = false;
    if (r) { toast(`«${cut(r.name)}» guardada con ${many(r.total)}`); go("list", r.playlist, { title: r.name }); }
  }
</script>

{#snippet cards(l: CardProps[])}{#each once(l) as { key, ...x } (key)}<Card {...x} />{/each}{/snippet}

<div aria-live="polite">
<Trouble />
{#if !q}
  {#if before.length}
    <div class="tit" style="margin:8px 0 12px"><h2>Buscado hace poco</h2><Btn kind="sutil" onclick={() => forget(null)}>Borrar todo</Btn></div>
    <div class="rec">
      {#each before as s (s.id)}
        <div><button class="p" onclick={() => find(s.query)}><i class="port">{#if s.song}<Cover src={coverOf(s.song)} name={s.song.title} />{:else}<Ic n="lupa" />{/if}</i>
          <span style="min-width:0"><b class="corta" style="display:block" lang={lang(s.query)}>{s.query}</b>{#if s.song}<small class="corta">Pusiste {s.song.title}</small>{/if}</span></button><Bi i="x" t="Quitar de la lista" onclick={() => forget(s)} /></div>
      {/each}
    </div>
  {:else}<Empty i="lupa" title="Busca lo que sea">Títulos, artistas o lo poco que recuerdes. También puedes pegar un enlace de YouTube o de una lista de Spotify.</Empty>{/if}
{:else if spotify && /playlist|album/.test(q)}
  <Empty i="enlace" title="Es una lista de Spotify">Puedo leer los nombres y buscar cada canción. Se guarda como lista tuya y se va llenando sola.
    {#snippet actions()}<Btn i="baja" kind="pri" disabled={keeping} onclick={keep}>{keeping ? "Trayéndola…" : "Traer la lista"}</Btn>{/snippet}</Empty>
{:else if link}
  {#if busy}<div class="dos"><div class="mejor esq"></div><Skeleton n={3} /></div>
  {:else if seen}
    {const t = $derived(seen.tracks[0])}
    <div class="dos">
      <div class="mejor"><div class="grande"><Card over sharp kind={seen.list ? "list" : "song"} cover={t ? coverOf(t, true) : null} title={seen.title} sub={seen.list ? `Lista de YouTube, ${many(seen.tracks.length)}` : commas(artists(t), time(t.duration_ms))} onopen={(el) => { if (!seen!.list) toSong(t, el); }} onplay={hear} /></div></div>
      <div>
        <h2>{seen.list ? "Es una lista de YouTube" : "Es una canción de YouTube"}</h2>
        <p style="color:var(--suave);margin:6px 0 18px;max-width:46ch">{seen.list ? "Puedes escucharla ahora o guardarla como lista tuya. Lo que cambie en YouTube no tocará tu copia." : "Puedes ponerla ya o guardarla en una lista."}</p>
        <Btn i="play" kind="pri" onclick={hear}>Poner</Btn>
        {#if seen.list}<Btn i="suma" onclick={keep}>Guardar como lista</Btn>{:else}<Btn i="puntos" onclick={(e) => songMenu(t, e)}>Más opciones</Btn>{/if}
      </div>
    </div>
    {#if seen.list}<section class="sec" {@attach rise}><Rows rows={rows(seen.tracks)} from={{ name: seen.title }} /></section>{/if}
  {:else}<Empty i="enlace" title="No se puede abrir ese enlace">{spotify ? "De Spotify puedo traer listas y álbumes. Una canción suelta, búscala por su nombre." : (bad?.message ?? "Tiene que ser de una canción o de una lista pública de YouTube.")}{#snippet actions()}<Btn onclick={() => go("import")}>Traer una lista</Btn>{/snippet}</Empty>{/if}
{:else}
  <Tabs tabs={TABS} value={tab} label="Qué buscar" onpick={pick} />
  {#if nothing && !busy}
    {#if offline()}<Empty i="sinred" title="Nada tuyo con ese nombre">Sin conexión solo puedo mirar en tu biblioteca. En cuanto vuelva, busco también en YouTube.</Empty>
    {:else if bad}<Empty i="alerta" title="No he podido buscar en YouTube">{bad.message}.{#snippet actions()}<Btn i="otra" onclick={() => online(q)}>Reintentar</Btn>{/snippet}</Empty>
    {:else if asked === q}<Empty i="lupa" title="Nada con «{cut(q)}»">Prueba con menos palabras o con el nombre del artista. Si tienes el enlace de YouTube, pégalo arriba.</Empty>
    {:else}<p class="sinada">{phone ? "Pulsa la lupa del teclado" : "Pulsa Intro"} para buscar en YouTube.</p>{/if}
  {:else if tab === "all"}
    <div class="dos">
      {#if songs[0]}
        <div class="mejor"><div class="grande"><Card over sharp kind="song" at={songPlace(songs[0])} cover={coverOf(songs[0], true)} title={songs[0].title} sub={artists(songs[0])} onopen={(el) => { if (phone) return start(songs[0]); note(songs[0]); toSong(songs[0], el); }} onplay={() => start(songs[0])} onmenu={(e) => songMenu(songs[0], e)} /></div></div>
        <div><Rows rows={rows(songs.slice(0, 5))} onplay={(i) => start(songs[i])} />{#if songs.length > 5}<Btn kind="sutil" style="margin:8px 0 0 -4px" onclick={() => pick("songs")}>Ver más canciones</Btn>{/if}</div>
      {:else if busy}<div class="mejor esq"></div><Skeleton n={4} />{/if}
    </div>
    {#if lists.length}<Shelf>{#snippet head()}<h2>Tus listas</h2>{/snippet}{@render cards(lists.map((l) => listCard(l)))}</Shelf>{/if}
    {#if net.artists?.artists.length}<Shelf>{#snippet head()}<h2>Artistas</h2>{/snippet}{@render cards(net.artists!.artists.map((a) => artistCard(a)))}</Shelf>{/if}
    {#if net.albums?.albums.length}<Shelf>{#snippet head()}<h2>Álbumes</h2>{/snippet}{@render cards(net.albums!.albums.map((a) => albumCard(a)))}</Shelf>{/if}
    {#if net.playlists?.playlists?.length}<Shelf>{#snippet head()}<h2>Listas de otra gente</h2>{/snippet}{@render cards(net.playlists!.playlists!.map(publicCard))}</Shelf>{/if}
  {:else if tab === "songs" || tab === "videos"}
    {const x = $derived(tab === "songs" ? songs : (net.videos?.tracks ?? []))}
    <div style="margin-top:18px">{#if x.length}<Rows rows={rows(x)} onplay={(i) => start(x[i])} />{:else if busy}<Skeleton n={8} />{:else}<p class="sinada">Aquí no hay nada con «{q}», pero mira en Todo.</p>{/if}</div>
  {:else}
    {const all = $derived(tab === "albums" ? net.albums?.albums.map((a) => albumCard(a)) : tab === "artists" ? net.artists?.artists.map((a) => artistCard(a)) : [...lists.map((l) => listCard(l, "Tuya")), ...(net.playlists?.playlists ?? []).map(publicCard)])}
    {#if all?.length}<div class="rejilla" style="margin-top:22px">{@render cards(all)}</div>
    {:else if busy}<div style="margin-top:18px"><Skeleton n={6} /></div>
    {:else}<p class="sinada">Aquí no hay nada con «{q}», pero mira en Todo.</p>{/if}
  {/if}
{/if}
</div>
