//! Qué suena después: música del mismo estilo que lo que se ha puesto, sin otras versiones ni títulos iguales.

use crate::engine::replacement;
use mp_core::{ErrorKind, SourceError, Track, matching::parse_title, text::fold};
use mp_library::{Library, Song, home::name_key};
use mp_sources::{Catalog, import::ArtistIds};
use std::collections::{HashMap, HashSet, VecDeque};

/// Cuántas se añaden cada vez: algo más de una hora de música por petición.
pub const BATCH: usize = 20;
/// De lo suyo, cuando no hay de dónde sacar parecidas.
const FALLBACK: usize = 10;
/// Las últimas que han sonado no vuelven.
const RECENT: u32 = 60;
const PER_ARTIST: usize = 3;
/// Canciones de otros entre dos del mismo artista.
const APART: usize = 3;
/// Cosas que no son una canción: cortes de unos segundos y sesiones de una hora.
const LENGTH: std::ops::RangeInclusive<u32> = 60_000..=600_000;

/// Quién hace versiones y no canciones.
const COPIES: &[&str] =
    &["karaoke", "tribute", "tributo", "cover", "covers", "lullaby", "8 bit", "instrumental", "nightcore", "lyrics", "lyricsfm"];

/// Lo que ya no se puede repetir, por nombre, y la fila de artistas que van sonando.
#[derive(Default)]
pub struct Mix {
    keys: HashSet<String>,
    titles: HashSet<String>,
    last: VecDeque<String>,
    count: HashMap<String, usize>,
}

impl Mix {
    /// Está en la cola: ni ella ni otra que se llame igual.
    pub fn queued(&mut self, title: &str, artist: &str) {
        self.titles.extend(parse_title(title).names);
        self.keys.insert(name_key(title, artist));
        self.passed(&fold(artist));
    }
    /// Ha sonado hace poco.
    fn heard(&mut self, title: &str, artist: &str) {
        self.keys.insert(name_key(title, artist));
    }
    fn passed(&mut self, artist: &str) {
        self.last.push_back(artist.into());
        if self.last.len() > APART {
            self.last.pop_front();
        }
    }

    fn fits(&self, title: &str, artist: &str) -> bool {
        let t = parse_title(title);
        let who = format!(" {} ", fold(artist));
        t.tags.is_empty()
            && !self.keys.contains(&name_key(title, artist))
            && !t.names.iter().any(|n| self.titles.contains(n))
            && !COPIES.iter().any(|c| who.contains(&format!(" {c} ")))
    }

    /// Elige hasta `n`, en su orden salvo para separar a un mismo artista.
    pub fn choose<T>(&mut self, from: Vec<T>, n: usize, name: impl Fn(&T) -> (&str, &str)) -> Vec<T> {
        let mut left: VecDeque<T> = from.into();
        let mut out = Vec::new();
        while out.len() < n {
            left.retain(|t| {
                let (title, artist) = name(t);
                self.fits(title, artist) && self.count.get(&fold(artist)).is_none_or(|c| *c < PER_ARTIST)
            });
            // Si solo quedan los que acaban de sonar, el que hace más que no suena.
            let far = |t: &T| {
                let a = fold(name(t).1);
                self.last.iter().rev().position(|x| *x == a).unwrap_or(APART)
            };
            let Some(best) = left.iter().map(far).max().filter(|d| *d > 0 || out.is_empty()) else { break };
            let Some(t) = left.iter().position(|t| far(t) == best).and_then(|i| left.remove(i)) else { break };
            let (title, artist) = name(&t);
            let artist_key = fold(artist);
            self.queued(title, artist);
            *self.count.entry(artist_key).or_default() += 1;
            out.push(t);
        }
        out
    }
}

pub fn of_song(s: &Song) -> (&str, &str) {
    (&s.title, s.artists.first().map_or("", |a| a.name.as_str()))
}
pub fn of_track(t: &Track) -> (&str, &str) {
    (&t.title, t.artists.first().map_or("", |a| a.name.as_str()))
}

/// Las parecidas de una canción de la biblioteca, en el orden de la fuente.
pub fn related(cat: &dyn Catalog, ids: &ArtistIds, lib: &Library, s: &Song) -> Result<Vec<Track>, SourceError> {
    let nothing = || SourceError::new(ErrorKind::Unavailable, "esa canción no tiene relacionadas");
    let video = match s.sources.iter().find(|x| x.source == "youtube") {
        Some(v) => v.clone(),
        None => {
            // Un archivo propio: se busca la misma en internet, y queda apuntada como otra fuente suya.
            let v = replacement(cat, ids, s, &s.sources)?.ok_or_else(nothing)?;
            let _ = lib.add_source(s.id, &v);
            v
        }
    };
    cat.related(&video.id)
}

/// Se turnan las listas: una de cada una.
fn turns<T>(lists: Vec<Vec<T>>) -> Vec<T> {
    let mut lists: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    let mut out = Vec::new();
    loop {
        let n = out.len();
        out.extend(lists.iter_mut().filter_map(Iterator::next));
        if out.len() == n {
            return out;
        }
    }
}

/// Lo que sigue a una cola. `seeds`: de qué partir. `queue`: lo que ya hay, en orden. `ready` dice si una canción
/// suena sin pedir nada. `offline`: ya se sabe que no hay red. Nunca falla: sin red o sin parecidas, sale de su biblioteca, o vacío.
pub fn follow(
    cat: &dyn Catalog,
    ids: &ArtistIds,
    lib: &Library,
    seeds: &[i64],
    queue: &[i64],
    ready: &dyn Fn(&Song) -> bool,
    mut offline: bool,
) -> Vec<i64> {
    let songs = lib.songs_by_id(queue.iter().chain(seeds).copied()).unwrap_or_default();
    let recent = lib.recent(RECENT).unwrap_or_default();
    let mix = |recent: &[Song]| {
        let mut m = Mix::default();
        for s in queue.iter().filter_map(|i| songs.get(i)) {
            let (t, a) = of_song(s);
            m.queued(t, a);
        }
        recent.iter().map(of_song).for_each(|(t, a)| m.heard(t, a));
        m
    };
    let mut lists = Vec::new();
    let ask = if offline { &[] } else { seeds };
    for s in ask.iter().filter_map(|i| songs.get(i)) {
        match related(cat, ids, lib, s) {
            Ok(v) => lists.push(v),
            // Insistir con otra no serviría de nada.
            Err(e) if e.kind.retryable() => {
                offline = true;
                break;
            }
            Err(_) => {}
        }
    }
    let mut found = turns(lists);
    found.retain(|t| t.duration_ms.is_none_or(|d| LENGTH.contains(&d)));
    // La canción antes que su videoclip.
    let clips: Vec<Track> = found.extract_if(.., |t| t.video).collect();
    let mut m = mix(&recent);
    let mut out = m.choose(found, BATCH, of_track);
    if out.len() < BATCH / 2 {
        out.extend(m.choose(clips, BATCH / 2 - out.len(), of_track));
    }
    let new: Vec<i64> = out.iter().filter_map(|t| lib.upsert(t).ok()).collect();
    if !new.is_empty() {
        return new;
    }

    // Lo suyo: primero del mismo artista, luego lo que le gusta.
    let artist = |s: &Song| s.artists.first().map(|a| fold(&a.name));
    let same: HashSet<_> = seeds.iter().filter_map(|i| songs.get(i)).filter_map(artist).collect();
    let mut own = lib.songs("", true, 300, 0).unwrap_or_default();
    own.extend(lib.songs("", false, 300, 0).unwrap_or_default());
    own.retain(|s| !s.unavailable && (!offline || ready(s)));
    own.sort_by_key(|s| (artist(s).is_none_or(|a| !same.contains(&a)), !ready(s)));
    let mut seen = HashSet::new();
    own.retain(|s| seen.insert(s.id));
    let mut out = mix(&recent).choose(own.clone(), FALLBACK, of_song);
    if out.is_empty() {
        // Una biblioteca pequeña: mejor repetir algo de hace un rato que el silencio.
        out = mix(&recent[..recent.len().min(3)]).choose(own, FALLBACK, of_song);
    }
    out.into_iter().map(|s| s.id).collect()
}
