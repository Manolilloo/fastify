// La letra de lo que suena: la pide, la corta en trozos y dice por dónde va.
import { api, app, position } from "./api.svelte";
import { prefs } from "./prefs.svelte";
import { toast } from "./toast.svelte";
import type { Line, Lyrics } from "./types";

/** Un trozo que no se parte al saltar de línea: una palabra, o en japonés una pieza con su lectura. `a` y `b` son su sitio en la línea. */
export type Seg = { text: string; ruby: { base: string; reading: string | null }[]; latin: string; a: number; b: number; gap: boolean; fix: boolean };
export type Verse = { line: Line; lang?: string; segs: Seg[]; latin: string; start: number | null };

export const words = $state({ view: null as Lyrics | null, busy: false, delay: 0, line: -1 });
let verses = $state.raw<Verse[]>([]), edition = $state(0);
export const lyric = { get verses() { return verses; },
  /** Sube cuando cambia lo que se lee; no si solo se afinan los tiempos de la misma letra. */
  get edition() { return edition; }, get timed() { return !!words.view && words.view.sync !== "none" && verses.length > 0; },
  /** Hasta dónde se puede seguir la voz dentro del verso: con tiempos de verdad, a ojo o nada. */
  get fill(): "word" | "soft" | undefined { const v = words.view; return prefs.saver || !v || v.sync === "none" ? undefined : v.sync !== "line" ? "word" : v.guessed && prefs.guess ? "soft" : undefined; } };

/** Si dos textos dicen lo mismo, sin mirar espacios ni diferencias sueltas («wo» y «o»). */
function alike(a: string, b: string) {
  const pairs = (t: string) => { const s = t.toLowerCase().normalize("NFD").replace(/[^\p{L}]/gu, ""); return Array.from({ length: Math.max(0, s.length - 1) }, (_, i) => s.slice(i, i + 2)); };
  const x = pairs(a), y = pairs(b), left = [...y];
  let same = 0;
  for (const p of x) { const i = left.indexOf(p); if (i >= 0) { same++; left.splice(i, 1); } }
  return x.length > 0 && (2 * same) / (x.length + y.length) > 0.7;
}

function cutLine(l: Line, language: string | null): Verse {
  const r = l.reading, ja = !!r && !/[가-힣]/.test(l.text), segs: Seg[] = [];
  let at = 0;
  const add = (text: string, o: Partial<Seg> = {}) => {
    const lead = text.length - text.trimStart().length, body = text.trim();
    if (segs.length && lead) segs[segs.length - 1].gap = true;
    if (body) segs.push({ text: body, ruby: [], latin: "", fix: false, ...o, a: at + lead, b: at + lead + body.length, gap: text.length > lead + body.length });
    at += text.length;
  };
  if (ja) for (const p of r!.pieces) add(p.text, { ruby: p.ruby.some((x) => x.reading) ? p.ruby : [], latin: p.latin, fix: true });
  else for (const w of l.text.match(/\s*\S+\s*/g) ?? []) add(w);
  // Algunas fuentes traen como «traducción» la misma romanización que ya se pone debajo.
  if (r && l.extra && alike(ja ? r.pieces.map((p) => p.latin).join("") : r.latin, l.extra)) l = { ...l, extra: null };
  return { line: l, lang: r ? (ja ? "ja" : "ko") : language && !["ja", "ko"].includes(language) ? language : undefined, segs, latin: r && !ja ? r.latin : "", start: l.start_ms };
}
/** Solo cómo suena, en trozos que se pueden cantar. En coreano, palabra a palabra si cuadran. Nulo si no hay lectura. */
export function latinOnly(v: Verse): { latin: string; a: number; b: number }[] | null {
  if (v.latin) {
    const l = v.latin.split(/\s+/).filter(Boolean), last = v.segs[v.segs.length - 1];
    return l.length === v.segs.length ? v.segs.map((s, i) => ({ latin: l[i], a: s.a, b: s.b })) : [{ latin: v.latin, a: 0, b: last?.b ?? 1 }];
  }
  if (!v.segs.some((s) => s.latin)) return null;
  const l = v.segs.map((s) => ({ latin: s.latin || (/[a-z0-9]/i.test(s.text) ? s.text : ""), a: s.a, b: s.b })).filter((s) => s.latin);
  if (l[0]) l[0].latin = l[0].latin.charAt(0).toUpperCase() + l[0].latin.slice(1);
  return l;
}
/** Cuándo se acaba de cantar un verso; si la letra no lo dice, a ojo por lo largo que es. */
const endOf = (l: Line) => l.words.at(-1)?.end_ms ?? l.end_ms ?? (l.start_ms ?? 0) + 1500 + l.text.length * 90;
/** Donde nadie canta un buen rato va un verso vacío, que se ve como tres puntos; los vacíos de un instante sobran. */
function rests(lines: Line[]) {
  const out: Line[] = [], rest = (start_ms: number): Line => ({ start_ms, end_ms: null, text: "", words: [], extra: null, reading: null });
  lines.forEach((l, i) => {
    const next = lines[i + 1]?.start_ms, start = l.start_ms ?? 0;
    if (!i && l.text && start > 5000) out.push(rest(0));
    if (!l.text && next != null && next - start < 3000) return;
    out.push(l);
    if (l.text && lines[i + 1]?.text && next != null && next - endOf(l) > 6000) out.push(rest(endOf(l) + 400));
  });
  return out;
}
function show(v: Lyrics | undefined) {
  const was = words.view, tuned = !!was && !!v && was.song === v.song && was.lines.length === v.lines.length && was.lines.every((l, i) => l.text === v.lines[i].text);
  words.view = v ?? null;
  verses = v ? (v.sync === "none" ? v.lines.filter((l) => l.text) : rests(v.lines)).map((l) => cutLine(l, v.language)) : [];
  if (!tuned) { words.line = -1; edition++; return; }
  // La misma letra con los tiempos afinados: sigue por donde iba, sin volver a entrar.
  const t = lyricTime() + 120;
  words.line = verses.findLastIndex((x) => x.start != null && x.start <= t);
}

/** Se llama una vez, desde App. */
export function followLyrics() {
  const song = $derived(app.player?.song?.id);
  let last: number | undefined;
  $effect(() => {
    app.lyrics;
    const id = song;
    if (id !== last) show(undefined);
    last = id;
    if (!id) return;
    words.busy = true;
    api<Lyrics>("lyrics", { song: id }).then((v) => { if (id === song) { show(v); words.busy = false; } });
  });
  const device = $derived(app.player?.device ?? null);
  $effect(() => { api<number>("device_delay", { device }).then((d) => (words.delay = d ?? 0)); });
}
/** Hasta cuándo dura lo que empieza en ese verso. */
export const until = (i: number) => verses[i + 1]?.start ?? app.player?.duration_ms ?? (verses[i]?.start ?? 0) + 8000;
/** Con «solo romanización», el verso ya no es japonés ni coreano: lleva la letra normal. */
export const langOf = (v: Verse) => (prefs.roman === "sola" && v.line.reading ? undefined : v.lang);
/** El momento de la letra que toca ahora. */
export const lyricTime = (p = position()) => p - (words.view?.offset_ms ?? 0) - words.delay;
export function follow(p: number) {
  if (!lyric.timed) return;
  const t = lyricTime(p) + 120;
  let i = words.line;
  // El reloj se corrige a veces unas milésimas hacia atrás: eso no devuelve al verso anterior.
  if (i >= 0 && (verses[i].start ?? 0) > t + 250) i = -1;
  while (i + 1 < verses.length && (verses[i + 1].start ?? 0) <= t) i++;
  if (i !== words.line) words.line = i;
}
/** Hasta qué letra de la línea se ha cantado ya. */
export function sung(v: Verse, t: number) {
  let at = 0;
  for (const w of v.line.words) {
    if (t < w.start_ms) return at;
    if (t < w.end_ms) return at + (w.text.length * (t - w.start_ms)) / (w.end_ms - w.start_ms);
    at += w.text.length;
  }
  return at;
}
export const seekVerse = (v: Verse) => v.start != null && api("seek", { ms: Math.max(0, Math.round(v.start + (words.view?.offset_ms ?? 0) + words.delay)) });

/* ---- cambiarla ---- */
export async function change(cmd: "choose_lyrics" | "write_lyrics" | "reset_lyrics" | "fix_reading", args: Record<string, unknown>, said: string) {
  const song = app.player?.song?.id, v = await api<Lyrics>(cmd, { song, ...args });
  if (!v) return false;
  if (song === app.player?.song?.id) show(v);
  toast(said);
  return true;
}
export async function shift(by: number) {
  const v = words.view;
  if (!v) return;
  v.offset_ms = Math.max(-20000, Math.min(20000, v.offset_ms + by));
  await api("lyrics_offset", { song: v.song, ms: v.offset_ms });
}
/** «Ahora empieza un verso». Un toque solo puede ser de varios versos: vale el desfase en el que encajan todos los toques y, si empatan, el más parecido al que había. */
let taps: number[] = [], tapped = { song: 0, at: 0, from: 0 };
/** Aparte y sin estado, para poder probarlo. `starts`: cuándo empieza cada verso. */
export function fitTaps(starts: number[], taps: number[], from: number) {
  const off = (p: number, o: number) => starts.reduce((m, s) => (Math.abs(p - s - o) < Math.abs(m) ? p - s - o : m), Infinity);
  let best: number | null = null, cost = Infinity;
  for (const p of taps) for (const s of starts) {
    const o = p - s;
    if (Math.abs(o - from) > 8000) continue;
    const c = taps.reduce((n, q) => n + Math.min(900, Math.abs(off(q, o))), 0) / taps.length + Math.abs(o - from) * 0.03;
    if (c < cost) [best, cost] = [o, c];
  }
  if (best == null) return null;
  // Cada toque se adelanta o se atrasa un poco: vale el del medio.
  const left = taps.map((p) => off(p, best!)).filter((d) => Math.abs(d) < 500).sort((a, b) => a - b);
  return Math.round(best + (left[left.length >> 1] ?? 0));
}
export async function tapVerse() {
  const v = words.view, p = position() - words.delay, now = Date.now();
  if (!v) return;
  if (tapped.song !== v.song || now - tapped.at > 30000) [taps, tapped] = [[], { song: v.song, at: now, from: v.offset_ms }];
  tapped.at = now;
  taps = [...taps, p].slice(-8);
  const to = fitTaps(verses.filter((x) => x.line.text && x.start != null).map((x) => x.start!), taps, tapped.from);
  if (to == null) { taps.pop(); return toast("No hay ningún verso cerca de este momento", { icon: "info" }); }
  await shift(to - v.offset_ms);
}
export async function setDelay(ms: number) {
  words.delay = ms;
  await api("set_device_delay", { device: app.player?.device ?? null, ms });
}
