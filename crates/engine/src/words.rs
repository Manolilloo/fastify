//! La letra de cada canción: la guardada, la del archivo, la de LRCLIB o la de YouTube Music, con su lectura.

use crate::engine::wanted;
use mp_core::{ErrorKind, SourceError};
use mp_library::{Library, Song, StoredLyrics, files};
use mp_lyrics::{
    Line, Lyrics, Sync,
    format::{parse_lrc, parse_lyricsfile, to_lrc},
    lrclib::{Candidate, LrcLib},
    pace::spread,
    reading::{LineReading, read_line},
};
use mp_sources::Catalog;
use serde::Serialize;
use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Condvar, Mutex},
};

/// Si no había letra, se vuelve a mirar a las dos semanas.
const TRY_AGAIN: i64 = 14 * 24 * 3600;
/// Si LRCLIB no contestaba y se puso la de YouTube, al día siguiente se vuelve a mirar si la hay mejor.
const PROVISIONAL: i64 = 24 * 3600;
/// Marca de que ya se ha mirado en todas partes.
const EVERYWHERE: &str = "todas";
const OFFICIAL: &str = "youtube:";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ViewLine {
    #[serde(flatten)]
    pub line: Line,
    /// Solo en japonés y coreano.
    pub reading: Option<LineReading>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct LyricsView {
    pub song: i64,
    /// `lrclib`, `youtube`, `archivo` o `mano`. Vacío: no hay letra.
    pub source: Option<String>,
    pub sync: Sync,
    /// Los tiempos por palabra son un cálculo nuestro: la letra solo trae los de cada línea.
    pub guessed: bool,
    pub language: Option<String>,
    pub instrumental: bool,
    pub lines: Vec<ViewLine>,
    /// Se suma a los tiempos de la letra. Positivo: la letra sale más tarde.
    pub offset_ms: i32,
    /// La ha elegido o escrito el usuario.
    pub chosen: bool,
}

pub struct Words {
    lib: Arc<Library>,
    lrclib: LrcLib,
    catalog: Arc<dyn Catalog>,
    /// Las que se están buscando: si la misma la piden a la vez la interfaz y la precarga, se busca una sola vez.
    busy: Mutex<HashSet<i64>>,
    free: Condvar,
}

/// Mientras vive, nadie más busca la letra de esa canción. Las demás no esperan.
struct Turn<'a>(&'a Words, i64);

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        self.0.busy.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.1);
        self.0.free.notify_all();
    }
}

impl Words {
    pub fn new(lib: Arc<Library>, lrclib: LrcLib, catalog: Arc<dyn Catalog>) -> Self {
        Self { lib, lrclib, catalog, busy: Mutex::default(), free: Condvar::new() }
    }

    fn known(&self, song: i64) -> Result<Option<StoredLyrics>, SourceError> {
        let now = mp_audio::player::Clock::now_ms() as i64 / 1000;
        let s = self.lib.lyrics(song)?;
        let age = |s: &StoredLyrics| now - s.fetched_at;
        Ok(s.filter(|s| {
            s.chosen
                || match (&s.lyrics, &s.ext_id) {
                    (Some(_), None) if s.source == "youtube" => age(s) < PROVISIONAL,
                    (Some(_), _) => true,
                    // Las que se dieron por perdidas antes de mirar también en YouTube se vuelven a buscar.
                    (None, ext) => ext.as_deref() == Some(EVERYWHERE) && age(s) < TRY_AGAIN,
                }
        }))
    }

    fn song(&self, id: i64) -> Result<Song, SourceError> {
        self.lib.song(id)?.ok_or_else(|| SourceError::new(ErrorKind::Fatal, "no existe esa canción"))
    }

    /// La letra, buscándola si hace falta.
    pub fn get(&self, id: i64) -> Result<LyricsView, SourceError> {
        if self.known(id)?.is_none() {
            let _turn = self.turn(id);
            if self.known(id)?.is_none() {
                self.fetch(id)?;
            }
        }
        self.view(id)
    }

    fn turn(&self, id: i64) -> Turn<'_> {
        let busy = self.busy.lock().unwrap_or_else(|e| e.into_inner());
        self.free.wait_while(busy, |b| b.contains(&id)).unwrap_or_else(|e| e.into_inner()).insert(id);
        Turn(self, id)
    }

    /// ¿Hay que salir a buscarla?
    pub fn missing(&self, id: i64) -> bool {
        matches!(self.known(id), Ok(None))
    }

    fn fetch(&self, id: i64) -> Result<(), SourceError> {
        let song = self.song(id)?;
        for s in song.sources.iter().filter(|s| s.source == "local") {
            if let Some(l) = files::lyrics_text(Path::new(&s.id)).map(|t| read_text(&t)).filter(|l| !l.lines.is_empty()) {
                return self.lib.set_lyrics(id, "archivo", None, Some(&l), false).map_err(Into::into);
            }
        }
        let found = self.find(&song, true);
        let best = found.as_ref().ok().and_then(|f| f.iter().find(|c| c.trusted));
        let good = best.is_some_and(|c| c.lyrics.sync > Sync::None || c.lyrics.instrumental);
        // Lo de YouTube no trae tiempos por palabra, pero está hecho para esta misma grabación.
        let official = if good { Ok(None) } else { self.official(&song) };
        if let Ok(Some((video, l))) = &official {
            return self.lib.set_lyrics(id, "youtube", found.is_ok().then_some(video), Some(l), false).map_err(Into::into);
        }
        if let Some(c) = best {
            return self.lib.set_lyrics(id, "lrclib", Some(&c.id), Some(&c.lyrics), false).map_err(Into::into);
        }
        found?;
        // Sin poder preguntar no se da por «sin letra».
        if let Err(e) = official
            && e.kind.retryable()
        {
            return Err(e);
        }
        self.lib.set_lyrics(id, "ninguna", Some(EVERYWHERE), None, false).map_err(Into::into)
    }

    /// La letra que da YouTube Music para ese vídeo, si la tiene con tiempos.
    fn official(&self, song: &Song) -> Result<Option<(String, Lyrics)>, SourceError> {
        let Some(video) = song.sources.iter().find(|s| s.source == "youtube").map(|s| s.id.clone()) else { return Ok(None) };
        let Some(lines) = self.catalog.lyrics(&video)? else { return Ok(None) };
        let line = |l: mp_sources::TimedLine| Line {
            start_ms: Some(l.start_ms),
            end_ms: Some(l.end_ms),
            text: l.text,
            ..Default::default()
        };
        let l = Lyrics { lines: lines.into_iter().map(line).collect(), ..Default::default() }.finish();
        Ok(Some((video, l)).filter(|(_, l)| l.sync > Sync::None))
    }

    /// `strict`: si no se puede preguntar el nombre original, falla en vez de dar la canción por «sin letra».
    fn find(&self, song: &Song, strict: bool) -> Result<Vec<Candidate>, SourceError> {
        let artist = song.artists.first();
        let aliases = artist.map(|a| self.lib.aliases(a)).transpose()?.unwrap_or_default();
        let video = song.sources.iter().find(|s| s.source == "youtube").map(|s| s.id.as_str());
        self.lrclib.find_with(&wanted(song), &aliases, &mut |lang| {
            let Some(id) = video else { return Ok(None) };
            match self.catalog.names(id, lang) {
                Ok(n) => {
                    if let (Some(a), Some(name)) = (artist, n.as_ref().and_then(|n| n.artists.first())) {
                        self.lib.add_alias(a, name)?;
                    }
                    Ok(n)
                }
                Err(e) if strict && e.kind.retryable() => Err(e),
                Err(_) => Ok(None),
            }
        })
    }

    fn view(&self, id: i64) -> Result<LyricsView, SourceError> {
        let offset_ms = self.lib.lyrics_offset(id)?;
        let stored = self.lib.lyrics(id)?;
        let Some((s, mut l)) = stored.and_then(|mut s| s.lyrics.take().map(|l| (s, l))) else {
            return Ok(LyricsView { song: id, offset_ms, ..Default::default() });
        };
        let fixes = self.lib.reading_fixes(id)?;
        let guessed = spread(&mut l);
        let lines =
            l.lines.into_iter().map(|line| ViewLine { reading: read_line(&line.text, l.language.as_deref(), &fixes), line });
        Ok(LyricsView {
            song: id,
            source: Some(s.source),
            sync: l.sync,
            guessed,
            language: l.language.clone(),
            instrumental: l.instrumental,
            lines: lines.collect(),
            offset_ms,
            chosen: s.chosen,
        })
    }

    /// Todas las que podrían ser, para elegir otra. Con `title` o `artist` se busca justo eso; un artista vacío
    /// busca solo por título.
    pub fn options(&self, id: i64, title: Option<&str>, artist: Option<&str>) -> Result<Vec<Candidate>, SourceError> {
        let song = self.song(id)?;
        if title.is_none() && artist.is_none() {
            let found = self.find(&song, false);
            // La de YouTube va detrás de las seguras. Si no se puede preguntar, no pasa nada: solo es una opción más.
            let Ok(Some((video, lyrics))) = self.official(&song) else { return found };
            let mut all = found.unwrap_or_default();
            let at = all.iter().position(|c| !c.trusted).unwrap_or(all.len());
            let artist = song.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
            all.insert(
                at,
                Candidate {
                    id: format!("{OFFICIAL}{video}"),
                    title: song.title.clone(),
                    artist,
                    album: None,
                    duration_ms: song.duration_ms,
                    score: 1.0,
                    trusted: true,
                    lyrics,
                },
            );
            return Ok(all);
        }
        let mut w = wanted(&song);
        if let Some(t) = title.filter(|t| !t.trim().is_empty()) {
            w.title = t.trim().into();
        }
        if let Some(a) = artist {
            w.artists = Some(a.trim().to_string()).filter(|a| !a.is_empty()).into_iter().collect();
        }
        self.lrclib.by_hand(&w)
    }

    pub fn choose(&self, id: i64, c: &Candidate) -> Result<LyricsView, SourceError> {
        let (source, ext) = c.id.strip_prefix(OFFICIAL).map_or(("lrclib", c.id.as_str()), |v| ("youtube", v));
        self.lib.set_lyrics(id, source, Some(ext), Some(&c.lyrics), true)?;
        self.view(id)
    }

    /// Letra escrita o pegada por el usuario, en LRC o sin tiempos. Vacía: que no salga ninguna.
    pub fn write(&self, id: i64, text: &str) -> Result<LyricsView, SourceError> {
        let l = Some(read_text(text)).filter(|l| !l.lines.is_empty());
        self.lib.set_lyrics(id, "mano", None, l.as_ref(), true)?;
        self.view(id)
    }

    /// La letra actual en LRC, para corregirla.
    pub fn text(&self, id: i64) -> Result<String, SourceError> {
        Ok(self.lib.lyrics(id)?.and_then(|s| s.lyrics).map(|l| to_lrc(&l)).unwrap_or_default())
    }

    /// Vuelve a la automática y la busca de nuevo.
    pub fn reset(&self, id: i64) -> Result<LyricsView, SourceError> {
        self.lib.forget_lyrics(id)?;
        self.get(id)
    }

    pub fn offset(&self, id: i64, ms: i32) -> Result<(), SourceError> {
        self.lib.set_lyrics_offset(id, ms.clamp(-60_000, 60_000)).map_err(Into::into)
    }

    pub fn fix_reading(&self, id: i64, text: &str, reading: &str) -> Result<LyricsView, SourceError> {
        self.lib.fix_reading(id, text, reading)?;
        self.view(id)
    }
}

fn read_text(t: &str) -> Lyrics {
    parse_lyricsfile(t).unwrap_or_else(|| parse_lrc(t)).finish()
}
