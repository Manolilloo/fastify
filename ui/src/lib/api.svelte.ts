// La puerta a la lógica: órdenes, eventos y lo que comparten varias pantallas.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toast } from "./toast.svelte";
import type { Device, Downloads, Info, Item, Kind, Player, Playlist, Problem, Queue, Song, Sound } from "./types";

type Ev = {
  type: string; state?: Player; devices?: Device[]; code?: string; title?: string; message?: string;
  song?: number; bytes?: number; size?: number; colors?: Record<string, string>;
};

export const app = $state({
  ready: false,
  player: null as Player | null,
  devices: [] as Device[],
  queue: { index: null, items: [] } as Queue,
  lists: [] as Playlist[],
  downloads: null as Downloads | null,
  /** Bytes ya bajados, por canción. */
  progress: {} as Record<number, { bytes: number; size: number }>,
  colors: {} as Record<string, string>,
  /** Me gusta cambiados aquí, hasta que lleguen los datos nuevos. */
  liked: {} as Record<string, boolean>,
  /** Lo que le pasa a la red o a YouTube, si algo va mal. */
  trouble: null as Problem | null,
  /** Cómo sale el sonido. Si falta, la lógica no lo dice. */
  sound: null as Sound | null,
  blocked: 0,
  // Suben cuando toca volver a pedir los datos.
  library: 0, imports: 0, lyrics: 0, ear: 0, home: 0, retry: 0,
  /** Ha llegado algo más de la pantalla de una canción. */
  page: { n: 0, song: 0 },
  /** Listas borradas que aún se pueden recuperar. */
  gone: [] as number[],
  /** Lo mismo con las descargas quitadas. */
  dropping: [] as number[],
});

/** Pide algo. El fallo sale como excepción (`Problem`). */
export async function call<T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    const r = await invoke<T>("api", { request: args ? { cmd, args } : { cmd } });
    if (ONLINE.has(cmd)) setTrouble(null);
    return r;
  } catch (e) {
    const p: Problem = { kind: (e as Problem).kind ?? "fatal", message: (e as Problem).message ?? String(e) };
    if (["offline", "rate_limited", "missing", "outdated"].includes(p.kind)) setTrouble(p);
    throw p;
  }
}
/** Pide algo y, si falla, lo cuenta en un aviso y devuelve `undefined`. */
export async function api<T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T | undefined> {
  try {
    return await call<T>(cmd, args);
  } catch (e) {
    toast(sentence((e as Problem).message), { icon: iconOf((e as Problem).kind), bad: true });
  }
}
/** Si estas contestan, es que hay red y YouTube atiende. */
const ONLINE = new Set(["search", "album", "artist", "online_playlist", "import_link", "play_track"]);
export const iconOf = (k: Kind) => (k === "offline" ? "sinred" : k === "rate_limited" ? "reloj" : "alerta");
export const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

function setTrouble(p: Problem | null) {
  if (p?.kind === app.trouble?.kind) return;
  app.trouble = p;
  app.blocked = 0;
  if (p?.kind === "rate_limited") call<Info>("info").then((i) => (app.blocked = i.blocked_s ?? 0)).catch(() => {});
}
export const offline = () => app.trouble?.kind === "offline";

/* ---- datos que se ven en varios sitios ---- */
export const loadLists = async () => { app.lists = (await api<Playlist[]>("playlists")) ?? app.lists; };
export const loadDownloads = async () => { app.downloads = (await api<Downloads>("downloads")) ?? app.downloads; };
export const loadSound = () => call<Sound>("sound").then((s) => { app.sound = s; }, () => {});
export const loadQueue = async () => { app.queue = (await api<Queue>("queue")) ?? app.queue; };
/** Muchos avisos seguidos, una sola petición. */
const soon = (f: () => void, ms = 120) => {
  let t = 0;
  return () => { clearTimeout(t); t = window.setTimeout(f, ms); };
};
const lists = soon(loadLists), downloads = soon(loadDownloads), queue = soon(loadQueue, 30);
const library = soon(() => app.library++), imports = soon(() => app.imports++, 250), home = soon(() => app.home++, 200);

const NOTICE: Record<string, (t: string, m: string) => [string, string]> = {
  skipped: (t, m) => [`Me salto «${t}»: ${m}`, "alerta"],
  replaced: (t) => [`«${t}» ya no estaba: suena otra subida igual`, "otra"],
  tool_updated: (_, m) => [`La pieza de YouTube se ha puesto al día (${m})`, "ok"],
  download_lost: (t) => [`La descarga de «${t}» estaba dañada: se bajará otra vez`, "baja"],
};

export async function start() {
  await listen<Ev>("mp", ({ payload: e }) => {
    if (e.type === "player") setPlayer(e.state!);
    else if (e.type === "queue") queue();
    else if (e.type === "devices") app.devices = e.devices!;
    else if (e.type === "library") { library(); lists(); }
    else if (e.type === "home") home();
    else if (e.type === "song_page") app.page = { n: app.page.n + 1, song: e.song! };
    else if (e.type === "colors") Object.assign(app.colors, e.colors);
    else if (e.type === "import") { imports(); lists(); }
    else if (e.type === "lyrics") app.lyrics++;
    else if (e.type === "ear") app.ear++;
    else if (e.type === "sound") loadSound();
    else if (e.type === "downloads") { downloads(); library(); }
    else if (e.type === "download") app.progress[e.song!] = { bytes: e.bytes!, size: e.size! };
    else if (e.type === "notice") {
      const [t, icon] = NOTICE[e.code!]?.(cut(e.title!), e.message!) ?? [`${e.title}: ${e.message}`, "alerta"];
      toast(t, { icon, bad: e.code === "skipped", ms: 7000 });
    }
  });
  // La lógica puede tardar un momento en abrir la biblioteca.
  for (let i = 0; i < 40; i++) {
    try { setPlayer(await call<Player>("player")); break; } catch { await new Promise((r) => setTimeout(r, 100)); }
  }
  addEventListener("online", () => { if (offline()) setTrouble(null); });
  addEventListener("offline", () => setTrouble({ kind: "offline", message: "sin conexión" }));
  if (!navigator.onLine) setTrouble({ kind: "offline", message: "sin conexión" });
  await Promise.all([loadLists(), loadSound(), loadDownloads(), loadQueue(), api<Device[]>("devices").then((d) => (app.devices = d ?? []))]);
  app.ready = true;
}
function setPlayer(p: Player) {
  app.player = p;
  if (p.problem && ["offline", "rate_limited", "missing", "outdated"].includes(p.problem.kind)) setTrouble(p.problem);
  else if (p.status === "playing" && offline() && p.song && !hasFile(p.song) && navigator.onLine) setTrouble(null);
}

/* ---- la canción que suena ---- */
export const position = () => {
  const c = app.player?.clock;
  return c ? Math.max(0, Math.min(duration() || Infinity, c.position_ms + (c.rate ? (Date.now() - c.at_ms) * c.rate : 0))) : 0;
};
export const duration = () => app.player?.duration_ms ?? app.player?.song?.duration_ms ?? 0;
export const playing = () => !!app.player && ["playing", "loading", "waiting"].includes(app.player.status);
export const now = () => app.player?.song ?? null;

/* ---- canciones y fichas ---- */
export const isSong = (t: Item): t is Song => "id" in t;
export const keyOf = (t: Item) => (isSong(t) ? `s${t.id}` : `${t.source.source}:${t.source.id}`);
export const sourcesOf = (t: Item) => (isSong(t) ? t.sources : [t.source]);
export const same = (a: Item | null, b: Item) =>
  !!a && (isSong(a) && isSong(b) ? a.id === b.id : sourcesOf(a).some((x) => sourcesOf(b).some((y) => x.source === y.source && x.id === y.id)));
export const isLiked = (t: Item) => app.liked[keyOf(t)] ?? (isSong(t) && t.liked);
/** Está en el disco: suena sin conexión. */
export const hasFile = (t: Item) => (isSong(t) && t.offline && !app.dropping.includes(t.id)) || sourcesOf(t).some((s) => s.source === "local") || downloadOf(t)?.state === "done";
const byKey = $derived.by(() => {
  const m = new Map<string, NonNullable<typeof app.downloads>["items"][number]>();
  for (const d of app.downloads?.items ?? []) {
    if (app.dropping.includes(d.song.id)) continue;
    m.set(`s${d.song.id}`, d);
    for (const s of d.song.sources) m.set(`${s.source}:${s.id}`, d);
  }
  return m;
});
export const downloadOf = (t: Item) => byKey.get(keyOf(t)) ?? (isSong(t) ? undefined : byKey.get(`${t.source.source}:${t.source.id}`));
export const artists = (t: { artists: { name: string }[] }) => t.artists.map((a) => a.name).join(", ");
/** Con comas, y sin lo que falte. */
export const commas = (...parts: string[]) => parts.filter(Boolean).join(", ");
export const colorOf = (t: Song) => t.color ?? app.colors[t.cover ?? `song:${t.id}`] ?? null;

/** Dirección de una portada, al tamaño justo. */
/** `archivo:`: mezclas guardadas antes de que la lógica diera la dirección. */
export const sized = (url: string | null, big: boolean) => (url?.startsWith("archivo:") ? null : url)?.replace(/=w\d+-h\d+[^/]*$/, big ? "=w544-h544-l90-rj" : "=w120-h120-l90-rj") ?? null;
/** Para una ficha: con la grande, una pantalla llena de portadas gasta el triple de memoria. */
export const middle = (url: string | null) => url?.replace("=w544-h544", devicePixelRatio > 1.25 ? "=w360-h360" : "=w240-h240") ?? null;
export const coverOf = (t: Item, big = false) =>
  isSong(t) && t.offline ? `http://cover.localhost/${t.id}` : sized(t.cover, big);

/* ---- textos ---- */
export const cut = (t: string, n = 46) => (t.length > n ? `${t.slice(0, n - 2).trim()}…` : t);
export const time = (ms: number | null | undefined) => {
  if (ms == null) return "";
  const s = Math.max(0, Math.floor(ms / 1000)), h = Math.floor(s / 3600);
  return `${h ? `${h}:${String(Math.floor(s / 60) % 60).padStart(2, "0")}` : Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};
export const hours = (ms: number) => {
  const m = Math.round(ms / 60000);
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ""}`;
};
export const many = (n: number, one = "canción", more = "canciones") => `${n.toLocaleString("es")} ${n === 1 ? one : more}`;
export const bytes = (n: number) => {
  const [v, u] = n >= 2 ** 30 ? [n / 2 ** 30, "GB"] : [n / 2 ** 20, "MB"];
  return `${v.toLocaleString("es", { maximumFractionDigits: v < 100 ? 1 : 0 })} ${u}`;
};
/** Cuándo fue, como se diría de palabra. */
export const ago = (unix: number) => {
  const d = new Date(unix * 1000), day = (x: Date) => Math.floor((x.getTime() - x.getTimezoneOffset() * 60000) / 864e5), n = day(new Date()) - day(d);
  if (n <= 0) return "hoy";
  if (n === 1) return d.getHours() >= 20 ? "anoche" : "ayer";
  if (n < 7) return `el ${d.toLocaleDateString("es", { weekday: "long" })}`;
  if (n < 14) return "la semana pasada";
  if (n < 45) return `hace ${Math.round(n / 7)} semanas`;
  return `en ${d.toLocaleDateString("es", { month: "long" })}`;
};
export const since = (unix: number) => {
  const m = Math.max(0, (Date.now() / 1000 - unix) / 60);
  return m < 5 ? "de ahora mismo" : m < 60 ? `de hace ${Math.round(m)} minutos` : m < 90 ? "de hace una hora" : m < 1440 ? `de hace ${Math.round(m / 60)} horas` : `de hace ${Math.round(m / 1440)} días`;
};
/** Idioma de un texto suelto, para darle la letra que le toca. */
export const lang = (t: string) => (/[ぁ-んァ-ヶ]/.test(t) || /^[一-龠々]+$/.test(t) ? "ja" : /[가-힣]/.test(t) ? "ko" : undefined);
