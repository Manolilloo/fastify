// De cada cosa (canción, álbum, lista, artista, mezcla), su ficha: qué se ve, a dónde lleva y qué suena.
import { phone } from "./device";
import type { Kind } from "../parts/Art.svelte";
import { albumGroup, groupMenu, listGroup, listOf, play, playOne, songMenu, songPlace, tapSong, toArtist, toSong } from "./actions.svelte";
import { artists, call, coverOf, many, sized } from "./api.svelte";
import { go, placeKey } from "./nav.svelte";
import type { AlbumHit, ArtistHit, GroupCard, Heard, Item, Mix, OnlineList, Outside, Playlist } from "./types";

export type CardProps = { key: string; kind: Kind; at: string; cover: string | null; covers?: string[]; title: string; sub: string; onopen: (el: Element) => void; onplay?: () => void; onmenu?: (e: Event) => void };

export const songCard = (t: Item, when = ""): CardProps => ({
  key: `s${t.title}${artists(t)}`, kind: "song", at: songPlace(t), cover: coverOf(t, true), title: t.title, sub: artists(t) ? `${artists(t)}${when}` : when.replace(/^, (.)/, (_, c) => c.toUpperCase()),
  onopen: (el) => (phone ? tapSong(t) : toSong(t, el)), onplay: () => playOne(t), onmenu: (e) => songMenu(t, e),
});
export function albumCard(a: Pick<AlbumHit, "id" | "title" | "artist" | "cover">, sub = a.artist): CardProps {
  const g = albumGroup(a.id, a.title), cover = sized(a.cover, true);
  return { key: `a${a.id}`, kind: "album", at: placeKey("album", a.id), cover, title: a.title, sub, onopen: (el) => go("album", a.id, { title: a.title, cover, sub: a.artist }, el), onplay: async () => play(await g.get(), 0, g, { whole: true }), onmenu: (e) => groupMenu(e, g) };
}
export function listCard(l: Playlist, sub = many(l.count)): CardProps {
  const g = listGroup(l), cover = sized(l.cover, true);
  return { key: `l${l.id}`, kind: "list", at: placeKey("list", l.id), cover, title: l.name, sub, onopen: (el) => go("list", l.id, { title: l.name, cover }, el), onplay: async () => play(await g.get(), 0, g, { whole: true }), onmenu: (e) => groupMenu(e, g) };
}
export const artistCard = (a: ArtistHit, sub = "Artista"): CardProps => ({ key: `p${a.id}`, kind: "artist", at: placeKey("artist", a.id), cover: sized(a.cover, true), title: a.name, sub, onopen: (el) => toArtist(a, el, sized(a.cover, true)) });

const outside = (key: string, id: string, o: Outside, sub: string, get: () => Promise<Item[]>): CardProps => {
  const g = { name: o.title, get };
  return { key, kind: "list", at: placeKey("outside", id), cover: o.cover, covers: o.covers, title: o.title, sub, onopen: (el) => go("outside", id, { title: o.title, cover: o.cover, sub: o.by, item: o }, el), onplay: async () => play(await get(), 0, g, { whole: true }), onmenu: (e) => groupMenu(e, g) };
};
export const mixCard = (m: Mix): CardProps => outside(`m${m.id}`, m.id, { title: m.title, cover: sized(m.covers[0] ?? null, true), covers: m.covers, by: m.subtitle, tracks: m.tracks }, m.subtitle, async () => m.tracks);
/** Una lista pública de YouTube. */
export const publicCard = (l: OnlineList): CardProps => outside(`o${l.id}`, l.id, { title: l.title, cover: sized(l.cover, true), by: l.author ?? "YouTube" }, l.author ?? "Lista de YouTube", async () => (await call<{ tracks: Item[] }>("online_playlist", { link: l.id })).tracks);

export function heardCard(x: Heard, when: string): CardProps {
  if (x.type === "playlist") { const l = listOf(x.playlist.id) ?? x.playlist; return listCard(l, `Lista${l.count ? `, ${many(l.count)}` : ""}`); }
  if (x.type === "album") return albumCard({ ...x.album, title: x.album.name }, `Álbum de ${x.album.artist}`);
  return songCard(x.song, when);
}
/** Sin fichas repetidas: dos con la misma clave rompen la pantalla entera. */
export const once = <T extends { key: string }>(l: T[]): T[] => { const seen = new Set<string>(); return l.filter((x) => !seen.has(x.key) && seen.add(x.key)); };
export const groupCard = (x: GroupCard): CardProps => (x.type === "track" ? songCard(x.track) : x.type === "song" ? songCard(x.song) : x.type === "album" ? albumCard(x.album) : x.type === "artist" ? artistCard(x.artist) : mixCard(x.mix));
