//! La lista cerrada de órdenes, en JSON: `{"cmd": "search", "args": {…}}`. Está descrita en `docs/API.md`.

use crate::{
    app::{App, Settings},
    engine::Command,
    equalizer::Change,
    queue::{Origin, Repeat},
};
use mp_core::{ErrorKind, SourceError, Track};
use mp_lyrics::lrclib::Candidate;
use mp_sources::SearchKind;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", content = "args", rename_all = "snake_case", rename_all_fields = "snake_case", deny_unknown_fields)]
pub enum Request {
    // Inicio
    Home,
    /// Se ha buscado algo y, si `track` no es nulo, se ha elegido esa canción.
    Searched {
        query: String,
        track: Option<Track>,
    },
    /// `null`: todas.
    ForgetSearch {
        id: Option<i64>,
    },
    Heard {
        limit: u32,
    },
    Colors {
        covers: Vec<String>,
    },
    // Buscar
    Search {
        query: String,
        kind: SearchKind,
    },
    Album {
        id: String,
    },
    Artist {
        id: String,
    },
    /// Una de la biblioteca, por su número, o una de fuera, por su ficha.
    SongPage {
        song: Option<i64>,
        track: Option<Track>,
    },
    /// Su videoclip, sin sonido, o `null`.
    Clip {
        song: i64,
    },
    /// La silueta de una canción, para su línea de tiempo.
    Shape {
        song: i64,
    },
    /// Sus golpes, para que la pantalla se mueva con ellos.
    Pulse {
        song: i64,
    },
    OnlinePlaylist {
        link: String,
    },
    Remember {
        tracks: Vec<Track>,
    },
    // Sonar
    Player,
    Queue,
    Play {
        songs: Vec<i64>,
        start: Option<usize>,
        from: Option<Origin>,
    },
    PlayTracks {
        tracks: Vec<Track>,
        start: Option<usize>,
        from: Option<Origin>,
    },
    /// Una canción suelta, y detrás música parecida.
    PlayTrack {
        track: Track,
    },
    Enqueue {
        songs: Vec<i64>,
        next: bool,
    },
    EnqueueTracks {
        tracks: Vec<Track>,
        next: bool,
    },
    Toggle,
    Pause,
    Resume,
    Next,
    Previous,
    Stop,
    Seek {
        ms: u32,
    },
    Volume {
        value: f32,
    },
    Mute {
        on: bool,
    },
    Shuffle {
        on: bool,
    },
    Repeat {
        mode: Repeat,
    },
    Jump {
        uid: u64,
    },
    RemoveFromQueue {
        uid: u64,
    },
    MoveInQueue {
        uid: u64,
        to: usize,
    },
    ClearUpcoming,
    Devices,
    SetDevice {
        id: Option<String>,
    },
    // Biblioteca
    Songs {
        text: String,
        liked: bool,
        limit: u32,
        offset: u32,
    },
    Song {
        id: i64,
    },
    Like {
        id: i64,
        on: bool,
    },
    Save {
        id: i64,
        on: bool,
    },
    Correct {
        id: i64,
        field: String,
        value: String,
    },
    Recent {
        limit: u32,
    },
    ClearHistory,
    // Listas
    Playlists,
    Playlist {
        id: i64,
    },
    CreatePlaylist {
        name: String,
    },
    RenamePlaylist {
        id: i64,
        name: String,
    },
    DeletePlaylist {
        id: i64,
    },
    AddToPlaylist {
        id: i64,
        songs: Vec<i64>,
    },
    RemoveFromPlaylist {
        item: i64,
    },
    MoveInPlaylist {
        item: i64,
        to: usize,
    },
    // Importar
    /// `data`: el archivo en base64.
    ImportFile {
        name: String,
        data: String,
    },
    ImportLink {
        link: String,
    },
    ImportProgress {
        playlist: i64,
    },
    RetryImport {
        playlist: i64,
    },
    CancelImport {
        playlist: i64,
    },
    Review,
    AcceptReview {
        item: i64,
        track: Track,
    },
    DismissReview {
        item: i64,
    },
    // Descargas
    Downloads,
    Download {
        songs: Vec<i64>,
        force: bool,
    },
    PauseDownloads {
        on: bool,
    },
    /// `null`: todas las pendientes.
    CancelDownloads {
        songs: Option<Vec<i64>>,
    },
    DeleteDownloads {
        songs: Vec<i64>,
    },
    // Archivos propios
    Folders,
    AddFolder {
        path: String,
    },
    RemoveFolder {
        path: String,
    },
    // Letras
    Lyrics {
        song: i64,
    },
    LyricsOptions {
        song: i64,
        title: Option<String>,
        artist: Option<String>,
    },
    ChooseLyrics {
        song: i64,
        option: Candidate,
    },
    LyricsText {
        song: i64,
    },
    WriteLyrics {
        song: i64,
        text: String,
    },
    ResetLyrics {
        song: i64,
    },
    LyricsOffset {
        song: i64,
        ms: i32,
    },
    FixReading {
        song: i64,
        text: String,
        reading: String,
    },
    /// Escuchar las canciones para saber cuándo empieza cada palabra. Solo en ordenadores.
    Ear,
    SetEar {
        on: bool,
    },
    /// Apartar antes la voz de la música, en la gráfica: «Máxima precisión».
    SetEarFine {
        on: bool,
    },
    ForgetEarFine,
    DeviceDelay {
        device: Option<String>,
    },
    SetDeviceDelay {
        device: Option<String>,
        ms: i32,
    },
    // Ecualizador
    Equalizer,
    /// Solo lo que cambia.
    SetEqualizer {
        enabled: Option<bool>,
        preset: Option<String>,
        preamp: Option<f64>,
        bands: Option<[f64; 10]>,
    },
    SaveEqualizerPreset {
        name: String,
        id: Option<String>,
    },
    RenameEqualizerPreset {
        id: String,
        name: String,
    },
    DeleteEqualizerPreset {
        id: String,
    },
    /// Qué lleva lo que suena y cómo sale.
    Sound,
    // Ajustes
    Settings,
    SetSettings {
        settings: Settings,
    },
    ClearCache,
    Info,
}

/// La respuesta sale ya como texto: pasar por `Value` triplicaba lo que cuesta una lista larga.
type R = Result<String, SourceError>;

fn json(v: impl Serialize) -> R {
    serde_json::to_string(&v).map_err(|e| SourceError::new(ErrorKind::Fatal, e.to_string()))
}

impl App {
    /// Atiende una orden y contesta en JSON. Puede tardar (red, disco): no se llama desde el hilo de una ventana.
    pub fn answer(&self, request: Value) -> R {
        let r =
            serde_json::from_value(request).map_err(|e| SourceError::new(ErrorKind::Fatal, format!("orden no válida: {e}")))?;
        self.handle(r)
    }

    /// Lo mismo, con la respuesta ya leída.
    pub fn call(&self, request: Value) -> Result<Value, SourceError> {
        serde_json::from_str(&self.answer(request)?).map_err(|e| SourceError::new(ErrorKind::Fatal, e.to_string()))
    }

    pub fn handle(&self, r: Request) -> R {
        use Request as Q;
        let send = |c: Command| {
            self.order(c)?;
            json(())
        };
        match r {
            Q::Home => json(self.home()?),
            Q::Searched { query, track } => json(self.searched(&query, track.as_ref())?),
            Q::ForgetSearch { id } => json(self.forget_search(id)?),
            Q::Heard { limit } => json(self.heard(limit)?),
            Q::Colors { covers } => json(self.colors(&covers)),

            Q::Search { query, kind } => json(self.search(&query, kind)?),
            Q::Album { id } => json(self.album(&id)?),
            Q::Artist { id } => json(self.artist(&id)?),
            Q::SongPage { song, track } => {
                let id = match (song, track) {
                    (Some(id), None) => id,
                    (None, Some(t)) => self.remember(std::slice::from_ref(&t))?[0],
                    _ => return Err(SourceError::new(ErrorKind::Fatal, "hace falta `song` o `track`")),
                };
                json(self.song_page(id)?)
            }
            Q::Clip { song } => json(self.clip(song)?),
            Q::Shape { song } => json(self.shape(song)?),
            Q::Pulse { song } => json(self.pulse(song)?),
            Q::OnlinePlaylist { link } => json(self.online_playlist(&link)?),
            Q::Remember { tracks } => json(self.remember(&tracks)?),

            Q::Player => json(self.player()),
            Q::Queue => json(self.queue()),
            Q::Play { songs, start, from } => send(Command::Play { songs, start, from }),
            Q::PlayTracks { tracks, start, from } => send(Command::Play { songs: self.remember(&tracks)?, start, from }),
            Q::PlayTrack { track } => json(self.play_track(&track)?),
            Q::Enqueue { songs, next } => {
                self.enqueue(songs, next)?;
                json(())
            }
            Q::EnqueueTracks { tracks, next } => {
                self.enqueue(self.remember(&tracks)?, next)?;
                json(())
            }
            Q::Toggle => send(Command::Toggle),
            Q::Pause => send(Command::Pause),
            Q::Resume => send(Command::Resume),
            Q::Next => send(Command::Next),
            Q::Previous => send(Command::Previous),
            Q::Stop => send(Command::Stop),
            Q::Seek { ms } => send(Command::Seek(ms)),
            Q::Volume { value } => send(Command::Volume(value)),
            Q::Mute { on } => send(Command::Mute(on)),
            Q::Shuffle { on } => send(Command::Shuffle(on)),
            Q::Repeat { mode } => send(Command::Repeat(mode)),
            Q::Jump { uid } => send(Command::Jump(uid)),
            Q::RemoveFromQueue { uid } => send(Command::Remove(uid)),
            Q::MoveInQueue { uid, to } => send(Command::Move { uid, to }),
            Q::ClearUpcoming => send(Command::ClearUpcoming),
            Q::Devices => json(self.devices()),
            Q::SetDevice { id } => send(Command::Device(id)),

            Q::Songs { text, liked, limit, offset } => json(self.songs(&text, liked, limit, offset)?),
            Q::Song { id } => json(self.song(id)?),
            Q::Like { id, on } => json(self.like(id, on)?),
            Q::Save { id, on } => json(self.save(id, on)?),
            Q::Correct { id, field, value } => json(self.correct(id, &field, &value)?),
            Q::Recent { limit } => json(self.recent(limit)?),
            Q::ClearHistory => json(self.clear_history()?),

            Q::Playlists => json(self.playlists()?),
            Q::Playlist { id } => json(self.playlist(id)?),
            Q::CreatePlaylist { name } => json(self.create_playlist(&name)?),
            Q::RenamePlaylist { id, name } => json(self.rename_playlist(id, &name)?),
            Q::DeletePlaylist { id } => json(self.delete_playlist(id)?),
            Q::AddToPlaylist { id, songs } => json(self.add_to_playlist(id, &songs)?),
            Q::RemoveFromPlaylist { item } => json(self.remove_from_playlist(item)?),
            Q::MoveInPlaylist { item, to } => json(self.move_in_playlist(item, to)?),

            Q::ImportFile { name, data } => {
                let b = base64(&data).ok_or_else(|| SourceError::new(ErrorKind::Fatal, "el archivo no ha llegado bien"))?;
                json(self.import_file(&name, &b)?)
            }
            Q::ImportLink { link } => json(self.import_link(&link)?),
            Q::ImportProgress { playlist } => json(self.import_progress(playlist)?),
            Q::RetryImport { playlist } => json(self.retry_import(playlist)?),
            Q::CancelImport { playlist } => json(self.cancel_import(playlist)?),
            Q::Review => json(self.review()?),
            Q::AcceptReview { item, track } => json(self.accept_review(item, &track)?),
            Q::DismissReview { item } => json(self.dismiss_review(item)?),

            Q::Downloads => json(self.downloads()?),
            Q::Download { songs, force } => json(self.download(&songs, force)?),
            Q::PauseDownloads { on } => {
                self.pause_downloads(on)?;
                json(())
            }
            Q::CancelDownloads { songs } => {
                self.cancel_downloads(songs.as_deref())?;
                json(())
            }
            Q::DeleteDownloads { songs } => {
                self.delete_downloads(&songs)?;
                json(())
            }

            Q::Folders => json(self.folders()),
            Q::AddFolder { path } => json(self.add_folder(&path)?),
            Q::RemoveFolder { path } => json(self.remove_folder(&path)?),

            Q::Lyrics { song } => json(self.lyrics(song)?),
            Q::LyricsOptions { song, title, artist } => json(self.lyrics_options(song, title.as_deref(), artist.as_deref())?),
            Q::ChooseLyrics { song, option } => json(self.choose_lyrics(song, &option)?),
            Q::LyricsText { song } => json(self.lyrics_text(song)?),
            Q::WriteLyrics { song, text } => json(self.write_lyrics(song, &text)?),
            Q::ResetLyrics { song } => json(self.reset_lyrics(song)?),
            Q::Ear => json(self.ear()),
            Q::SetEar { on } => json(self.set_ear(on)?),
            Q::SetEarFine { on } => json(self.set_ear_fine(on)?),
            Q::ForgetEarFine => json(self.forget_ear_fine()?),
            Q::LyricsOffset { song, ms } => json(self.lyrics_offset(song, ms)?),
            Q::FixReading { song, text, reading } => json(self.fix_reading(song, &text, &reading)?),
            Q::DeviceDelay { device } => json(self.device_delay(device.as_deref())),
            Q::SetDeviceDelay { device, ms } => json(self.set_device_delay(device.as_deref(), ms)?),

            Q::Equalizer => json(self.equalizer().view()),
            Q::SetEqualizer { enabled, preset, preamp, bands } => {
                json(self.equalizer().change(Change { enabled, preset, preamp, bands })?)
            }
            Q::SaveEqualizerPreset { name, id } => json(self.equalizer().save_preset(&name, id.as_deref())?),
            Q::RenameEqualizerPreset { id, name } => json(self.equalizer().rename_preset(&id, &name)?),
            Q::DeleteEqualizerPreset { id } => json(self.equalizer().delete_preset(&id)?),
            Q::Sound => json(self.sound()),
            Q::Settings => json(self.settings()),
            Q::SetSettings { settings } => json(self.set_settings(&settings)?),
            Q::ClearCache => {
                self.clear_cache();
                json(())
            }
            Q::Info => json(self.info()),
        }
    }
}

fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0);
    for b in s.trim_end_matches('=').bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = acc << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64() {
        for (a, b) in [("", ""), ("YQ==", "a"), ("YWI=", "ab"), ("YWJj", "abc"), ("w7E=", "ñ")] {
            assert_eq!(super::base64(a).unwrap(), b.as_bytes());
        }
        assert!(super::base64("a b").is_none());
    }
}
