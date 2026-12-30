//! La letra de cada canción: la guardada, la del archivo, la de LRCLIB o la de YouTube Music, con su lectura.

use crate::engine::wanted;
use mp_core::{ErrorKind, SourceError};
use mp_library::{Library, Song, StoredLyrics, files};
use mp_lyrics::{
    Line, Lyrics, Sync,
    align::disagreement,
    format::{parse_lrc, parse_lyricsfile, to_lrc},
    lrclib::{Candidate, LrcLib},
    pace::spread,
    reading::{LineReading, read_line},
};
use mp_sources::Catalog;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Condvar, Mutex, MutexGuard},
};

/// Si no había letra, se vuelve a mirar a las dos semanas.
const TRY_AGAIN: i64 = 14 * 24 * 3600;
/// Si LRCLIB no contestaba y se puso la de YouTube, al día siguiente se vuelve a mirar si la hay mejor.
const PROVISIONAL: i64 = 24 * 3600;
/// Marca de que ya se ha mirado en todas partes.
const EVERYWHERE: &str = "todas";
/// Ajuste: escuchar las canciones para clavar la letra.
pub const EAR: &str = "ear";
/// Además, con la voz apartada de la música: «Máxima precisión».
pub const FINE: &str = "ear_fine";
/// Tiempos por palabra que se separan más de lo oído: alguien los calculó, no los midió.
const MADE_UP: f32 = 125.0;
/// Desde aquí se nota que una letra va corrida.
const OUT: i32 = 60;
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
    /// Los tiempos por palabra salen de escuchar la canción en este ordenador.
    pub heard: bool,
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
    /// Las que se están escuchando y ya se sabe cuánto van corridas, con la letra de la que se ha sacado.
    leans: Mutex<HashMap<i64, (String, i32)>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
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
        Self { lib, lrclib, catalog, busy: Mutex::default(), free: Condvar::new(), leans: Mutex::default() }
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
        let on = self.lib.setting(EAR).unwrap_or(false);
        let heard = if on { self.lib.lyrics_heard(id, &print(&l))? } else { None };
        // Lo más fino, si está encendido y ha mejorado algo.
        let fine = on && self.lib.setting(FINE).unwrap_or(false);
        let fine = if fine { self.lib.lyrics_fine(id, &fine_print(&l))?.flatten() } else { None };
        let heard = match fine.map(|f| Some(Some(f))).unwrap_or(heard) {
            Some(h) => h.map(|h| l = h).is_some(),
            None => {
                let lean = lock(&self.leans).get(&id).filter(|(p, _)| on && *p == print(&l)).map(|x| x.1);
                if let Some(by) = lean {
                    l = moved(l, by);
                }
                false
            }
        };
        let guessed = spread(&mut l);
        let lines =
            l.lines.into_iter().map(|line| ViewLine { reading: read_line(&line.text, l.language.as_deref(), &fixes), line });
        Ok(LyricsView {
            song: id,
            source: Some(s.source),
            sync: l.sync,
            guessed,
            heard,
            language: l.language.clone(),
            instrumental: l.instrumental,
            lines: lines.collect(),
            offset_ms,
            chosen: s.chosen,
        })
    }

    /// La letra que ganaría si se escuchara la canción, con lo que la ha corrido el usuario. `None` si no hay nada que
    /// ganar: sin tiempos, instrumental, escrita a mano o ya escuchada.
    pub fn to_hear(&self, id: i64) -> Result<Option<(Lyrics, i32)>, SourceError> {
        let Some(s) = self.lib.lyrics(id)? else { return Ok(None) };
        let Some(l) = s.lyrics.filter(|l| l.sync > Sync::None && !l.instrumental && s.source != "mano") else { return Ok(None) };
        if self.lib.lyrics_heard(id, &print(&l))?.is_some() {
            return Ok(None);
        }
        Ok(Some((l, self.lib.lyrics_offset(id)?)))
    }

    /// Lo primero que se sabe al escuchar una canción: que su letra `l` va corrida `by` ms. Se usa mientras se acaba.
    /// Verdadero si se nota.
    pub fn leans(&self, id: i64, l: &Lyrics, by: i32) -> bool {
        let far = by.abs() >= OUT;
        if far {
            lock(&self.leans).insert(id, (print(l), by));
        }
        far
    }

    /// Guarda lo que ha salido de escuchar la canción con la letra `l`. Verdadero si cambia lo que se ve.
    pub fn heard(&self, id: i64, l: &Lyrics, ears: Option<Lyrics>, offset: i32) -> Result<bool, SourceError> {
        let leaned = lock(&self.leans).remove(&id).is_some();
        let better = settle(l, ears, offset);
        self.lib.set_lyrics_heard(id, &print(l), better.as_ref())?;
        Ok(better.is_some() || leaned)
    }

    /// La letra que se puede afinar más, ya escuchada: la de siempre, lo que la ha corrido el usuario y lo que se oyó.
    pub fn to_refine(&self, id: i64) -> Result<Option<(Lyrics, i32, Option<Lyrics>)>, SourceError> {
        let Some(s) = self.lib.lyrics(id)? else { return Ok(None) };
        let Some(l) = s.lyrics.filter(|l| l.sync > Sync::None && !l.instrumental && s.source != "mano") else { return Ok(None) };
        let Some(heard) = self.lib.lyrics_heard(id, &print(&l))? else { return Ok(None) };
        // Tiempos por palabra que ya estaban bien, o que no casan: aquí no se gana nada.
        if self.lib.lyrics_fine(id, &fine_print(&l))?.is_some() || heard.is_none() && l.sync > Sync::Phrase {
            return Ok(None);
        }
        let offset = self.lib.lyrics_offset(id)?;
        Ok(Some((l, offset, heard.map(|h| moved(h, offset)))))
    }

    /// Guarda lo afinado de la letra `l`. Verdadero si cambia lo que se ve.
    pub fn refined(&self, id: i64, l: &Lyrics, fine: Option<Lyrics>, offset: i32) -> Result<bool, SourceError> {
        let better = settle(l, fine, offset);
        self.lib.set_lyrics_fine(id, &fine_print(l), better.as_ref())?;
        Ok(better.is_some())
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

/// La misma letra, `by` ms después.
fn moved(mut l: Lyrics, by: i32) -> Lyrics {
    let there = |ms: u32| (i64::from(ms) + i64::from(by)).max(0) as u32;
    for x in &mut l.lines {
        (x.start_ms, x.end_ms) = (x.start_ms.map(there), x.end_ms.map(there));
        x.words.iter_mut().for_each(|w| (w.start_ms, w.end_ms) = (there(w.start_ms), there(w.end_ms)));
    }
    l
}

/// De qué letra salió lo escuchado. El número cambia si se mejora la forma de escuchar, para volver a hacerlo.
/// Lo que se guarda de lo oído con la letra `l`. `None`: no la mejora.
fn settle(l: &Lyrics, ears: Option<Lyrics>, offset: i32) -> Option<Lyrics> {
    let e = ears?;
    // Las que ya traen los tiempos medidos por alguien se quedan con ellos, pero en su sitio: pueden ser de otra copia
    // de la canción. Lo que el usuario haya corrido la letra se suma al enseñarla: se descuenta para no contarlo dos veces.
    match disagreement(l, &e).filter(|_| l.sync > Sync::Phrase) {
        Some((lag, apart)) if apart <= MADE_UP => {
            let by = lag as i32 - offset;
            (by.abs() >= OUT).then(|| moved(l.clone(), by))
        }
        None if l.sync > Sync::Phrase => None,
        _ => Some(moved(e, -offset)),
    }
}

/// La de lo afinado cambia por su cuenta: al mejorarlo no se pierde lo del oído ligero.
fn fine_print(l: &Lyrics) -> String {
    format!("1/{}", print(l))
}

fn print(l: &Lyrics) -> String {
    let text = serde_json::to_vec(l).unwrap_or_default();
    Sha256::digest(&text).iter().take(12).fold("2:".to_string(), |s, b| s + &format!("{b:02x}"))
}

fn read_text(t: &str) -> Lyrics {
    parse_lyricsfile(t).unwrap_or_else(|| parse_lrc(t)).finish()
}
