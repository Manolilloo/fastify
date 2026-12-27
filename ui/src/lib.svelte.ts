import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Source = { source: string; id: string };
export type Ref = { name: string; id?: string | null };
export type Track = {
  title: string; artists: Ref[]; album: Ref | null; duration_ms: number | null; isrc: string | null;
  cover: string | null; source: Source; video: boolean;
};
export type Song = Omit<Track, "source"> & { id: number; liked: boolean; saved: boolean; sources: Source[]; unavailable: boolean; offline: boolean; color: string | null };
export type Problem = { kind: string; message: string };
export type Clock = { position_ms: number; at_ms: number; rate: number };
export type Player = {
  status: "stopped" | "loading" | "playing" | "paused" | "waiting";
  uid: number | null; song: Song | null; clock: Clock; duration_ms: number | null; volume: number; muted: boolean;
  shuffle: boolean; repeat: "off" | "all" | "one"; has_next: boolean; device: string | null; device_missing: boolean;
  problem: Problem | null;
};
export type Device = { id: string; name: string };

type Ev = { type: string; state?: Player; devices?: Device[]; code?: string; title?: string; message?: string; playlist?: number; song?: number; bytes?: number };

/** Lo que se comparte entre pantallas. Los contadores suben cuando toca volver a pedir los datos. */
export const app = $state({
  player: null as Player | null,
  devices: [] as Device[],
  now: 0,
  queue: 0,
  library: 0,
  imports: 0,
  lyrics: 0,
  downloads: 0,
  home: 0,
  /** Bytes ya bajados, por canción. */
  progress: {} as Record<number, number>,
  notes: [] as string[],
  error: "",
});

/** Pide algo a la lógica. Los fallos se enseñan arriba y devuelven `undefined`. */
export async function api<T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T | undefined> {
  try {
    const r = await invoke<T>("api", { request: args ? { cmd, args } : { cmd } });
    app.error = "";
    return r;
  } catch (e) {
    app.error = `${(e as Problem).kind ?? ""}: ${(e as Problem).message ?? e}`;
  }
}

export const time = (ms: number | null | undefined) => {
  if (ms == null) return "";
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
};
export const artists = (t: { artists: Ref[] }) => t.artists.map((a) => a.name).join(", ");
export const position = () => {
  const c = app.player?.clock;
  return c ? c.position_ms + (c.rate ? (Date.now() - c.at_ms) * c.rate : 0) : 0;
};
/** Descarga canciones, avisando antes si no caben. */
export async function download(songs: number[]) {
  type Asked = { fits: boolean; added: number; already: number; estimated_bytes: number; free_bytes: number };
  const gb = (n: number) => `${(n / 2 ** 30).toFixed(1)} GB`;
  let r = await api<Asked>("download", { songs, force: false });
  if (r && !r.fits) {
    if (!confirm(`Ocuparían unos ${gb(r.estimated_bytes)} y quedan ${gb(r.free_bytes)} libres. ¿Descargar hasta donde quepa?`)) return;
    r = await api<Asked>("download", { songs, force: true });
  }
  if (r) app.notes = [`descargas · ${r.added} apuntadas, ${r.already} ya estaban`, ...app.notes].slice(0, 5);
}

export const cover = (s: { cover: string | null; id?: number; sources?: Source[]; offline?: boolean }) =>
  s.offline ? `http://cover.localhost/${s.id}` : s.cover?.replace(/=w\d+-h\d+/, "=w64-h64") ?? (s.sources?.some((x) => x.source === "local") ? `http://cover.localhost/${s.id}` : null);

export async function start() {
  await listen<Ev>("mp", ({ payload: e }) => {
    if (e.type === "player") app.player = e.state!;
    else if (e.type === "queue") app.queue++;
    else if (e.type === "devices") app.devices = e.devices!;
    else if (e.type === "library") app.library++;
    else if (e.type === "home" || e.type === "colors") app.home++;
    else if (e.type === "import") app.imports++;
    else if (e.type === "lyrics") app.lyrics++;
    else if (e.type === "downloads") app.downloads++;
    else if (e.type === "download") app.progress[e.song!] = e.bytes!;
    else if (e.type === "notice") app.notes = [`${e.code} · ${e.title}: ${e.message}`, ...app.notes].slice(0, 5);
  });
  app.player = (await api<Player>("player")) ?? null;
  app.devices = (await api<Device[]>("devices")) ?? [];
  // Solo se refresca la barra mientras suena y se ve.
  setInterval(() => {
    if (!document.hidden && app.player?.clock.rate) app.now = Date.now();
  }, 250);
}
