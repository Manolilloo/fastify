// Qué pasa al pulsar algo: poner, encolar, guardar en listas, descargar. Todas las pantallas llaman aquí.
import { api, app, artists, call, coverOf, cut, downloadOf, hasFile, isLiked, isSong, keyOf, loadDownloads, loadLists, loadQueue, many, now, offline, bytes, same, sourcesOf } from "./api.svelte";
import { hands, hostName } from "./jam.svelte";
import { openMenu, type Ops } from "./menu.svelte";
import { back, go, isAt, placeKey, ui } from "./nav.svelte";
import { later, toast } from "./toast.svelte";
import type { ArtistPage, Entry, Home, Item, Lyrics, Origin, Playlist, Queue, Results, Song, Track } from "./types";

/** De dónde salen unas canciones: el nombre se ve en la cola; el origen lo recuerda Inicio. */
export type From = { name: string; origin?: Origin };
export const playedFrom = $state({ name: "", seed: "" });

const track = (t: Item): Track => (isSong(t) ? { title: t.title, artists: t.artists, album: t.album, duration_ms: t.duration_ms, isrc: t.isrc, cover: t.cover, video: t.video, source: t.sources[0] } : t);
export { track as toTrack };
/** Números de biblioteca: las fichas de fuera se dan de alta. */
export async function ids(ts: Item[]): Promise<number[]> {
  if (ts.every(isSong)) return ts.map((t) => (t as Song).id);
  return (await api<number[]>("remember", { tracks: ts.map(track) })) ?? [];
}

export async function play(ts: Item[], start = 0, from?: From, o: { shuffle?: boolean; whole?: boolean } = {}) {
  if (!ts.length) return toast("Aquí no hay nada que poner", { icon: "disco" });
  // Sin red, una lista empieza por lo primero que pueda sonar.
  if (o.whole && offline() && !hasFile(ts[start])) {
    const i = ts.findIndex(hasFile);
    if (i < 0) return toast("Nada de esto está descargado y ahora no hay conexión", { icon: "sinred", bad: true, action: "Ver descargadas", run: () => go("library", "offline") });
    start = i;
  }
  [playedFrom.name, playedFrom.seed] = [from?.name ?? "", ""];
  if (o.shuffle) {
    ts = [...ts];
    for (let i = ts.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [ts[i], ts[j]] = [ts[j], ts[i]]; }
  }
  const at = { start, from: from?.origin ?? null };
  const ok = ts.every(isSong) ? await api("play", { songs: ts.map((t) => (t as Song).id), ...at }) : await api("play_tracks", { tracks: ts.map(track), ...at });
  if (ok !== undefined) offered(ts[start]);
}
/** En una jam que lleva otro, poner algo es proponerlo: que no parezca que no ha pasado nada. */
const offered = (t: Item) => { if (!hands()) toast(`«${cut(t.title)}» va a la cola: la música la lleva ${hostName()}`, { icon: "cola" }); };
let given = "";
/** Elige la app: una de tus mezclas, distinta de la última; si aún no hay, algo recomendado o tu propia música. */
export async function surprise() {
  const h = await api<Home>("home");
  const mixes = (h?.groups ?? []).flatMap((g) => g.items).flatMap((x) => (x.type === "mix" && x.mix.tracks.length ? [x.mix] : [])), fresh = mixes.filter((m) => m.id !== given);
  const from = fresh.length ? fresh : mixes, m = from[Math.floor(Math.random() * from.length)];
  if (m && !offline()) { given = m.id; toast(`Suena ${m.title}`, { icon: "dado" }); return play(m.tracks, 0, { name: m.title }, { shuffle: true }); }
  const own = (await library()).filter((s) => !offline() || hasFile(s)), rest = offline() ? [] : (h?.suggestions ?? []).map((s) => s.track);
  if (!own.length && !rest.length) return toast(offline() ? "Sin conexión, y no tienes nada descargado" : "Pon alguna canción y sabré qué te gusta", { icon: "dado" });
  toast("Suena algo al azar para ti", { icon: "dado" });
  return play(rest.length ? rest : own, 0, { name: "Sorpresa" }, { shuffle: true });
}
/** Una canción suelta: detrás va sonando música parecida, no lo que hubiera al lado. */
export async function playOne(t: Item) {
  if (sourcesOf(t).every((s) => s.source === "local") || offline()) return play([t], 0, { name: t.title });
  [playedFrom.name, playedFrom.seed] = ["", t.title];
  if ((await api("play_track", { track: track(t) })) !== undefined) offered(t);
}
/** En el móvil, tocar una canción la pone; si ya suena, la abre. */
export const tapSong = (t: Item) => (same(now(), t) ? void (ui.music = true) : void playOne(t));
export async function enqueue(ts: Item[], next: boolean) {
  if (!ts.length) return;
  const old = new Set(app.queue.items.map((i) => i.uid)), idle = !app.player?.song;
  if (idle) return play(ts);
  const songs = await ids(ts);
  if (!songs.length || (await api("enqueue", { songs, next })) === undefined) return;
  const t = ts.length > 1 ? `${many(ts.length)} ${next ? "a continuación" : "al final de la cola"}` : `${next ? "Suena después" : "En la cola"}: «${cut(ts[0].title)}»`;
  toast(t, { action: "Deshacer", run: async () => {
    const q = await api<Queue>("queue");
    for (const i of q?.items ?? []) if (!old.has(i.uid)) api("remove_from_queue", { uid: i.uid });
  } });
}
export async function clearQueue() {
  const next = app.queue.items.slice((app.queue.index ?? -1) + 1).map((i) => i.song.id);
  await api("clear_upcoming");
  toast("Cola vacía", { icon: "cola", action: "Deshacer", run: () => api("enqueue", { songs: next, next: false }) });
}
export async function dropFromQueue(uid: number, t: Song) {
  const at = app.queue.items.findIndex((i) => i.uid === uid), old = new Set(app.queue.items.map((i) => i.uid));
  await api("remove_from_queue", { uid });
  toast(`«${cut(t.title)}» fuera de la cola`, { icon: "x", action: "Deshacer", run: async () => {
    await api("enqueue", { songs: [t.id], next: false });
    // La orden la atiende el motor: se espera a verla en la cola antes de devolverla a su sitio.
    for (let i = 0; i < 10; i++) {
      const n = (await api<Queue>("queue"))?.items.find((x) => !old.has(x.uid));
      if (n) { await api("move_in_queue", { uid: n.uid, to: at }); break; }
      await new Promise((r) => setTimeout(r, 50));
    }
    loadQueue();
  } });
}

export async function like(t: Item) {
  const on = !isLiked(t), k = keyOf(t);
  app.liked[k] = on;
  const [id] = await ids([t]);
  if (id == null || (await api("like", { id, on })) === undefined) delete app.liked[k];
  else app.liked[`s${id}`] = on;
}

export async function download(ts: Item[]) {
  const left = ts.filter((t) => !hasFile(t) && downloadOf(t)?.state !== "queued");
  if (!left.length) return toast("Ya lo tienes descargado");
  const songs = await ids(left);
  if (!songs.length) return;
  type Asked = { fits: boolean; added: number; estimated_bytes: number; free_bytes: number | null };
  const r = await api<Asked>("download", { songs, force: false });
  if (!r) return;
  if (!r.fits)
    return toast(`Ocuparía unos ${bytes(r.estimated_bytes)} y quedan ${bytes(r.free_bytes ?? 0)} libres`, { icon: "alerta", bad: true, ms: 9000, action: "Hasta donde quepa", run: () => api("download", { songs, force: true }) });
  toast(`${left.length === 1 ? `«${cut(left[0].title)}»` : many(left.length)} a la cola de descargas`, { icon: "baja", action: "Deshacer", run: () => api("cancel_downloads", { songs }) });
}
export async function undownload(ts: Item[]) {
  const songs = await ids(ts), done = ts.some((t) => downloadOf(t)?.state === "done");
  if (!done) return void api("cancel_downloads", { songs });
  app.dropping.push(...songs);
  const undo = () => { app.dropping = app.dropping.filter((x) => !songs.includes(x)); };
  later(ts.length === 1 ? `Descarga de «${cut(ts[0].title)}» quitada` : `${many(ts.length)} fuera del disco`, "borra", () => api("delete_downloads", { songs }).then(loadDownloads).then(undo), undo);
}

/* ---- listas ---- */
export const listOf = (id: string | number) => app.lists.find((l) => l.id === +id);
export const songsOfList = async (id: number) => (await api<Entry[]>("playlist", { id })) ?? [];
export async function addTo(l: { id: number; name: string }, ts: Item[]) {
  const songs = await ids(ts), old = new Set((await songsOfList(l.id)).map((e) => e.item));
  if (!songs.length || (await api("add_to_playlist", { id: l.id, songs })) === undefined) return;
  toast(`${ts.length > 1 ? many(ts.length) : "Añadida"} a «${cut(l.name)}»`, { action: "Deshacer", run: async () => {
    for (const e of await songsOfList(l.id)) if (!old.has(e.item)) api("remove_from_playlist", { item: e.item });
  } });
}
export async function dropFromList(list: number, e: Entry, at: number) {
  await api("remove_from_playlist", { item: e.item });
  toast(`«${cut(e.song.title)}» fuera de la lista`, { icon: "x", action: "Deshacer", run: async () => {
    const old = new Set((await songsOfList(list)).map((x) => x.item));
    await api("add_to_playlist", { id: list, songs: [e.song.id] });
    const n = (await songsOfList(list)).find((x) => !old.has(x.item));
    if (n) await api("move_in_playlist", { item: n.item, to: at });
  } });
}
const newId = (r: unknown) => (typeof r === "number" ? r : (r as { id?: number } | undefined)?.id);
export async function newList(name?: string, ts: Item[] = []) {
  let n = name ?? "Lista nueva";
  for (let k = 2; !name && app.lists.some((l) => l.name === n); k++) n = `Lista nueva ${k}`;
  const id = newId(await api("create_playlist", { name: n }));
  if (id == null) return;
  await loadLists();
  if (ts.length) return addTo({ id, name: n }, ts);
  go("list", id, { title: n, rename: true });
}
export async function renameList(id: number, name: string) {
  await api("rename_playlist", { id, name });
  loadLists();
}
export function deleteList(l: Playlist) {
  app.gone.push(l.id);
  if (isAt("list", String(l.id))) back();
  const undo = () => { app.gone = app.gone.filter((x) => x !== l.id); };
  later(`Lista «${cut(l.name)}» borrada`, "borra", () => api("delete_playlist", { id: l.id }).then(loadLists).then(undo), undo);
}

/* ---- menús ---- */
const toList = (ts: () => Promise<Item[]>, up: () => Ops): (() => Ops) => () => [
  { t: "Añadir a una lista", icon: "atras", inside: up },
  { field: "Lista nueva", icon: "suma", done: async (v) => newList(v || "Lista nueva", await ts()) },
  ...shownLists().map((l) => ({ t: l.name, cover: l, f: async () => addTo(l, await ts()) })),
];
export const shownLists = () => app.lists.filter((l) => !app.gone.includes(l.id));
export type Context = { play?: () => void; drop?: { t: string; f: () => void }; extra?: Ops };
export function songMenu(t: Item, e: Event, c: Context = {}, el?: HTMLElement) {
  const d = downloadOf(t), one = async () => [t], own = isSong(t) && t.sources.every((s) => s.source === "local");
  const ops = (): Ops => [
    { t: "Poner ahora", icon: "play", f: c.play ?? (() => playOne(t)) },
    { t: "Poner a continuación", icon: "luego", f: () => enqueue([t], true) },
    { t: "Añadir a la cola", icon: "cola", f: () => enqueue([t], false) },
    { t: "Añadir a una lista", icon: "suma", s: "›", inside: toList(one, ops) },
    { t: isLiked(t) ? "Quitar de Me gusta" : "Me gusta", icon: "cor", f: () => like(t) },
    isSong(t) && { t: t.saved ? "Quitar de la biblioteca" : "Guardar en la biblioteca", icon: "biblio", f: () => save(t) },
    { sep: true },
    !isAt("song", keyOf(t)) && { t: "Ver la canción", icon: "info", f: () => toSong(t) },
    ...t.artists.slice(0, 3).map((a) => ({ t: t.artists.length > 1 ? `Ir a ${a.name}` : "Ir al artista", icon: "persona" as const, f: () => toArtist(a) })),
    t.album && { t: "Ir al álbum", icon: "disco", f: () => toAlbum(t) },
    !own && (d ? { t: d.state === "done" ? "Quitar la descarga" : "Quitar de descargas", icon: "borra", f: () => undownload([t]) } : { t: "Descargar", icon: "baja", f: () => download([t]) }),
    ...(c.extra ?? []),
    c.drop && { sep: true },
    c.drop && { t: c.drop.t, icon: "x", f: c.drop.f },
  ];
  openMenu(ops(), e, { el });
}
async function save(t: Song) {
  await api("save", { id: t.id, on: !t.saved });
  toast(t.saved ? "Fuera de la biblioteca" : "Guardada en la biblioteca", { action: "Deshacer", run: async () => {
    await api("save", { id: t.id, on: t.saved });
    if (t.liked) await api("like", { id: t.id, on: true });
  } });
}
/** Menú de una lista, un álbum o un artista. */
export function groupMenu(e: Event, g: { name: string; get: () => Promise<Item[]>; origin?: Origin; list?: Playlist; el?: HTMLElement }) {
  const from = { name: g.name, origin: g.origin };
  const ops = (): Ops => [
    { t: "Poner", icon: "play", f: async () => play(await g.get(), 0, from, { whole: true }) },
    { t: "Poner en aleatorio", icon: "azar", f: async () => play(await g.get(), 0, from, { whole: true, shuffle: true }) },
    { t: "Poner a continuación", icon: "luego", f: async () => enqueue(await g.get(), true) },
    { t: "Añadir a la cola", icon: "cola", f: async () => enqueue(await g.get(), false) },
    { t: g.list ? "Añadir a otra lista" : "Añadir a una lista", icon: "suma", s: "›", inside: toList(g.get, ops) },
    { t: "Descargar entera", icon: "baja", f: async () => download(await g.get()) },
    ...(g.list ? ([{ sep: true }, { t: "Cambiar el nombre", icon: "edita", f: () => go("list", g.list!.id, { title: g.list!.name, rename: true }) }, { t: "Borrar la lista", icon: "borra", bad: true, f: () => deleteList(g.list!) }] as Ops) : []),
  ];
  openMenu(ops(), e, { el: g.el });
}
export const listGroup = (l: Playlist) => ({ name: l.name, list: l, origin: { type: "playlist", id: l.id } as Origin, get: async () => (await songsOfList(l.id)).map((x) => x.song) });
export const albumGroup = (id: string, name: string) => ({ name, origin: { type: "album", id } as Origin, get: async () => (await api<{ tracks: Track[] }>("album", { id }))?.tracks ?? [] });

/* ---- ir a ---- */
export const toSong = (t: Item, from?: Element | null) => go("song", keyOf(t), { title: t.title, cover: coverOf(t, true), sub: artists(t), item: t }, from);
export const songPlace = (t: Item) => placeKey("song", keyOf(t));
/** Lo que no tiene página fuera se junta con lo que hay en la biblioteca: el nombre va detrás de «~». */
export const toArtist = (a: { name: string; id?: string | null }, from?: Element, cover?: string | null) => go("artist", a.id ?? `~${a.name}`, { title: a.name, cover }, from);
export const toAlbum = (t: Item, from?: Element) => t.album && go("album", t.album.id ?? `~${t.album.name}`, { title: t.album.name, cover: coverOf(t, true), sub: artists(t) }, from);

/** Toda la biblioteca de una vez: para ordenar, filtrar y agrupar. */
export async function library(liked = false): Promise<Song[]> {
  const all: Song[] = [];
  for (const limit = 2000; ; ) {
    const r = await call<Song[]>("songs", { text: "", liked, limit, offset: all.length });
    all.push(...r);
    if (r.length < limit) return all;
  }
}
export type { Lyrics };

/** La página de un artista. Si solo se sabe su nombre («~nombre»), se busca, y vale si se llama igual. */
export async function artistPage(arg: string): Promise<ArtistPage | null> {
  let id: string | undefined = arg;
  if (arg.startsWith("~")) {
    const n = arg.slice(1).toLowerCase();
    id = (await call<Results>("search", { query: arg.slice(1), kind: "artists" })).artists.find((a) => a.name.toLowerCase() === n)?.id;
  }
  return id ? call<ArtistPage>("artist", { id }) : null;
}
