//! La letra de cada canción: la guardada, la del archivo o la de LRCLIB, con su lectura.

use crate::engine::wanted;
use mp_core::{ErrorKind, SourceError};
use mp_library::{DbError, Library, Song, StoredLyrics, files};
use mp_lyrics::{
    Line, Lyrics, Sync,
    format::{parse_lrc, parse_lyricsfile, to_lrc},
    lrclib::{Candidate, LrcLib},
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
    /// `lrclib`, `archivo` o `mano`. Vacío: no hay letra.
    pub source: Option<String>,
    pub sync: Sync,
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

fn db(e: DbError) -> SourceError {
    SourceError::new(ErrorKind::Fatal, e.0)
}

impl Words {
    pub fn new(lib: Arc<Library>, lrclib: LrcLib, catalog: Arc<dyn Catalog>) -> Self {
        Self { lib, lrclib, catalog, busy: Mutex::default(), free: Condvar::new() }
    }

    fn known(&self, song: i64) -> Result<Option<StoredLyrics>, SourceError> {
        let now = mp_audio::player::Clock::now_ms() as i64 / 1000;
        let s = self.lib.lyrics(song).map_err(db)?;
        Ok(s.filter(|s| s.chosen || s.lyrics.is_some() || now - s.fetched_at < TRY_AGAIN))
    }

    fn song(&self, id: i64) -> Result<Song, SourceError> {
        self.lib.song(id).map_err(db)?.ok_or_else(|| SourceError::new(ErrorKind::Fatal, "no existe esa canción"))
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
                return self.lib.set_lyrics(id, "archivo", None, Some(&l), false).map_err(db);
            }
        }
        let found = self.find(&song, true)?;
        match found.iter().find(|c| c.trusted) {
            Some(c) => self.lib.set_lyrics(id, "lrclib", Some(&c.id), Some(&c.lyrics), false),
            None => self.lib.set_lyrics(id, "ninguna", None, None, false),
        }
        .map_err(db)
    }

    /// `strict`: si no se puede preguntar el nombre original, falla en vez de dar la canción por «sin letra».
    fn find(&self, song: &Song, strict: bool) -> Result<Vec<Candidate>, SourceError> {
        let artist = song.artists.first();
        let aliases = artist.map(|a| self.lib.aliases(a)).transpose().map_err(db)?.unwrap_or_default();
        let video = song.sources.iter().find(|s| s.source == "youtube").map(|s| s.id.as_str());
        self.lrclib.find_with(&wanted(song), &aliases, &mut |lang| {
            let Some(id) = video else { return Ok(None) };
            match self.catalog.names(id, lang) {
                Ok(n) => {
                    if let (Some(a), Some(name)) = (artist, n.as_ref().and_then(|n| n.artists.first())) {
                        self.lib.add_alias(a, name).map_err(db)?;
                    }
                    Ok(n)
                }
                Err(e) if strict && e.kind.retryable() => Err(e),
                Err(_) => Ok(None),
            }
        })
    }

    fn view(&self, id: i64) -> Result<LyricsView, SourceError> {
        let offset_ms = self.lib.lyrics_offset(id).map_err(db)?;
        let stored = self.lib.lyrics(id).map_err(db)?;
        let Some((s, l)) = stored.and_then(|mut s| s.lyrics.take().map(|l| (s, l))) else {
            return Ok(LyricsView { song: id, offset_ms, ..Default::default() });
        };
        let fixes = self.lib.reading_fixes(id).map_err(db)?;
        let lines =
            l.lines.into_iter().map(|line| ViewLine { reading: read_line(&line.text, l.language.as_deref(), &fixes), line });
        Ok(LyricsView {
            song: id,
            source: Some(s.source),
            sync: l.sync,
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
            return self.find(&song, false);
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
        self.lib.set_lyrics(id, "lrclib", Some(&c.id), Some(&c.lyrics), true).map_err(db)?;
        self.view(id)
    }

    /// Letra escrita o pegada por el usuario, en LRC o sin tiempos. Vacía: que no salga ninguna.
    pub fn write(&self, id: i64, text: &str) -> Result<LyricsView, SourceError> {
        let l = Some(read_text(text)).filter(|l| !l.lines.is_empty());
        self.lib.set_lyrics(id, "mano", None, l.as_ref(), true).map_err(db)?;
        self.view(id)
    }

    /// La letra actual en LRC, para corregirla.
    pub fn text(&self, id: i64) -> Result<String, SourceError> {
        Ok(self.lib.lyrics(id).map_err(db)?.and_then(|s| s.lyrics).map(|l| to_lrc(&l)).unwrap_or_default())
    }

    /// Vuelve a la automática y la busca de nuevo.
    pub fn reset(&self, id: i64) -> Result<LyricsView, SourceError> {
        self.lib.forget_lyrics(id).map_err(db)?;
        self.get(id)
    }

    pub fn offset(&self, id: i64, ms: i32) -> Result<(), SourceError> {
        self.lib.set_lyrics_offset(id, ms.clamp(-60_000, 60_000)).map_err(db)
    }

    pub fn fix_reading(&self, id: i64, text: &str, reading: &str) -> Result<LyricsView, SourceError> {
        self.lib.fix_reading(id, text, reading).map_err(db)?;
        self.view(id)
    }
}

fn read_text(t: &str) -> Lyrics {
    parse_lyricsfile(t).unwrap_or_else(|| parse_lrc(t)).finish()
}
