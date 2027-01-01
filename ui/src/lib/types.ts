// Lo que viaja entre la interfaz y la lógica. Está descrito en docs/API.md.
export type Source = { source: string; id: string };
export type Ref = { name: string; id?: string | null };
/** Una ficha viene de fuera y no tiene número. */
export type Track = {
  title: string; artists: Ref[]; album: Ref | null; duration_ms: number | null; isrc: string | null;
  cover: string | null; source: Source; video: boolean;
};
/** Una canción ya está en la biblioteca. */
export type Song = Omit<Track, "source"> & {
  id: number; liked: boolean; saved: boolean; sources: Source[]; unavailable: boolean; offline: boolean; color: string | null;
};
export type Item = Song | Track;
export type Origin = { type: "album"; id: string } | { type: "playlist"; id: number };
/** Una fila: `key` la distingue aunque la misma canción salga dos veces. */
export type Row = { key: string | number; t: Item };

export type Kind = "offline" | "transient" | "rate_limited" | "unavailable" | "outdated" | "missing" | "fatal";
export type Problem = { kind: Kind; message: string };
export type Clock = { position_ms: number; at_ms: number; rate: number };
export type Player = {
  status: "stopped" | "loading" | "playing" | "paused" | "waiting";
  uid: number | null; song: Song | null; clock: Clock; duration_ms: number | null; volume: number; muted: boolean;
  shuffle: boolean; repeat: "off" | "all" | "one"; has_next: boolean; device: string | null; device_missing: boolean;
  problem: Problem | null;
};
export type Device = { id: string; name: string };
export type Queue = { index: number | null; items: { uid: number; song: Song; auto?: boolean }[]; searching?: boolean };
export type Playlist = { id: number; name: string; count: number; duration_ms: number; cover: string | null; color: string | null; origin: string | null; to_review: number };
export type Entry = { item: number; song: Song };
export type AlbumHit = { id: string; title: string; artist: string; kind: string; year: string | null; cover: string | null };
export type ArtistHit = { id: string; name: string; cover: string | null };
export type SongPage = { song: Song; plays: number; album: AlbumHit | null; album_tracks: Track[]; artists: ArtistHit[]; artist_songs: Track[]; artist_albums: AlbumHit[]; similar: Track[]; loading: boolean; problem: Problem | null };
export type Results = { tracks: Track[]; albums: AlbumHit[]; artists: ArtistHit[]; playlists?: OnlineList[] };
export type ArtistPage = { artist: ArtistHit; top: Track[]; all_songs: string | null; albums: AlbumHit[]; singles: AlbumHit[]; videos?: Track[]; listeners?: string | null; about?: string | null };
export type AlbumCard = { id: string; name: string; artist: string; cover: string | null };
export type Heard = { at: number } & ({ type: "song"; song: Song } | { type: "album"; album: AlbumCard } | { type: "playlist"; playlist: Playlist });
export type Search = { id: number; query: string; song: Song | null; at: number };
export type Suggestion = { track: Track; because: { id: number; title: string; artist: string } | null; color: string | null };
export type Home = { searches: Search[]; heard: Heard[]; most_heard: Song[]; groups: Group[]; suggestions: Suggestion[]; suggested_at: number | null; refreshing: boolean };
export type Mix = { id: string; title: string; subtitle: string; covers: string[]; tracks: Track[] };
export type GroupCard = { type: "track"; track: Track } | { type: "song"; song: Song } | { type: "album"; album: AlbumHit } | { type: "artist"; artist: ArtistHit } | { type: "mix"; mix: Mix };
export type Group = { kind: "mixes" | "because" | "artists" | "again" | "albums" | "from_artists" | "new_albums" | "popular"; title: string; because: { id: number; title: string; artist: string } | null; items: GroupCard[] };
export type OnlineList = { id: string; title: string; author: string | null; views: string | null; cover: string | null };
/** Una lista que no es del usuario. Las mezclas ya traen sus canciones. */
export type Outside = { title: string; cover: string | null; covers?: string[]; by: string; tracks?: Track[] };
export type DownloadItem = { song: Song; state: "queued" | "done" | "failed"; bytes: number; size: number | null; error: string | null };
export type Downloads = { paused: boolean; problem: Problem | null; used_bytes: number; free_bytes: number | null; items: DownloadItem[] };
export type Settings = { cache_mb: number; close_to_tray: boolean; prefetch_lyrics: boolean; autoplay?: boolean; atmos_direct?: boolean; surround?: "off" | "soft" | "wide"; max_volume?: number; even?: boolean; discord?: boolean; updates?: boolean };
export type Spatial = "off" | "atmos_headphones" | "atmos_home_theater" | "atmos_speakers" | "dts" | "windows_sonic" | "other" | "unknown";
export type Sound = { playing: { codec: string; channels: number; layout: string; atmos: boolean; direct: boolean; out_channels: number | null } | null; spatial: Spatial };
export type Info = { version: string; ytdlp: { Ok?: string; Err?: string }; audio: { Ok?: string; Err?: string }; cache_bytes: number; blocked_s: number | null; library: string };

export type Word = { text: string; start_ms: number; end_ms: number };
export type Piece = { text: string; latin: string; ruby: { base: string; reading: string | null }[]; corrected: boolean };
export type Line = { start_ms: number | null; end_ms: number | null; text: string; words: Word[]; extra: string | null; reading: { pieces: Piece[]; latin: string } | null };
export type Lyrics = { song: number; source: string | null; sync: "none" | "line" | "phrase" | "word" | "syllable"; guessed: boolean; heard?: boolean; language: string | null; instrumental: boolean; lines: Line[]; offset_ms: number; chosen: boolean };
export type Ear = { available: boolean; on: boolean; state: "off" | "downloading" | "ready" | "failed"; percent: number; problem: string | null; fine: FineEar };
/** «Máxima precisión». `song`: la que está preparando. */
export type FineEar = { available: boolean; gpu: string; gpu_gb: number; on: boolean; state: Ear["state"]; percent: number; problem: string | null; size_mb: number; kept_mb: number; song: number | null; waiting: boolean };
export type LyricsOption = { id: string; title: string; artist: string; album: string | null; duration_ms: number | null; trusted: boolean; lyrics: { sync: Lyrics["sync"]; lines: Line[] } };

export type Progress = { playlist: number; name: string; total: number; pending: number; added: number; review: number; missing: number };
export type Imported = { playlist: number; name: string; total: number; skipped: number; capped?: boolean };
export type Review = { id: number; playlist: number; playlist_name: string; entry: { wanted: { title: string; artists: string[]; duration_ms: number | null } }; candidates: { track: Track; score: number; reasons: string[] }[] };
