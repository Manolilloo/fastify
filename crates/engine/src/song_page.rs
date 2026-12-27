//! La pantalla de una canción: se contesta con lo guardado y lo que falte llega por detrás.

use crate::{
    event::{Event, Problem},
    radio::{self, Mix, of_song},
    recent::Kept,
};
use mp_core::{SourceError, Track};
use mp_library::{Library, Song, home::track_key};
use mp_sources::{AlbumHit, Catalog, import::ArtistIds};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicI64, Ordering},
    },
    time::{Duration, Instant},
};

const SIMILAR: usize = 20;
const ALBUMS: usize = 20;
/// Tras un fallo no se insiste cada vez que se pinta.
const RETRY: Duration = Duration::from_secs(60);
/// Lo que YouTube no tiene (canciones sin parecidas, por ejemplo) no va a aparecer enseguida.
const ENOUGH: Duration = Duration::from_secs(3600);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SongAlbum {
    /// Sin él, no se puede abrir.
    pub id: Option<String>,
    pub title: String,
    pub artist: String,
    /// «Album», «Single», «EP» o vacío si aún no se sabe.
    pub kind: String,
    pub year: Option<String>,
    pub cover: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SongArtist {
    pub id: Option<String>,
    pub name: String,
    pub cover: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SongPage {
    pub song: Song,
    pub plays: u32,
    pub album: Option<SongAlbum>,
    /// El álbum entero, con ella dentro.
    pub album_tracks: Vec<Track>,
    pub artists: Vec<SongArtist>,
    /// Lo más escuchado de su primer artista, sin ella.
    pub artist_songs: Vec<Track>,
    pub artist_albums: Vec<AlbumHit>,
    pub similar: Vec<Track>,
    /// Falta algo y se está pidiendo: al llegar cada parte sale el evento `song_page`.
    pub loading: bool,
    pub problem: Option<Problem>,
}

struct Inner {
    lib: Arc<Library>,
    catalog: Arc<dyn Catalog>,
    emit: Arc<dyn Fn(Event) + Send + Sync>,
    ids: ArtistIds,
    busy: Mutex<HashSet<i64>>,
    tried: Mutex<HashMap<i64, (Instant, Option<SourceError>)>>,
    /// La última abierta: lo que falte de las anteriores deja de hacer falta.
    open: AtomicI64,
}

pub struct SongPages(Arc<Inner>);

impl SongPages {
    pub fn new(lib: Arc<Library>, catalog: Arc<dyn Catalog>, emit: Arc<dyn Fn(Event) + Send + Sync>) -> Self {
        let (busy, tried, open) = (Mutex::default(), Mutex::default(), AtomicI64::new(0));
        Self(Arc::new(Inner { lib, catalog, emit, ids: ArtistIds::default(), busy, tried, open }))
    }

    /// Nunca espera a la red.
    pub fn view(&self, song: Song) -> Result<SongPage, SourceError> {
        let me = &self.0;
        me.open.store(song.id, Ordering::SeqCst);
        let kept = Kept(&me.lib);
        let album = song.album.as_ref().and_then(|a| kept.album(a.id.as_deref()?));
        let artist = song.artists.first().and_then(|a| kept.artist(a.id.as_deref()?));
        let related = video(&song).and_then(|v| kept.related(v));
        // Un disco o un artista sin enlace no se pueden pedir: no es que falten.
        let missing = (album.as_ref().is_none_or(|a| !a.1) && song.album.as_ref().is_some_and(|a| a.id.is_some()))
            || (artist.as_ref().is_none_or(|a| !a.1) && song.artists.first().is_some_and(|a| a.id.is_some()))
            || related.as_ref().is_none_or(|r| !r.1);
        let failed =
            lock(&me.tried).get(&song.id).filter(|t| t.0.elapsed() < if t.1.is_some() { RETRY } else { ENOUGH }).cloned();
        if missing && failed.is_none() {
            self.fetch(&song);
        }

        let (title, by) = of_song(&song);
        let mut mix = Mix::default();
        mix.queued(title, by);
        let similar = mix.choose(related.map(|r| r.0).unwrap_or_default(), SIMILAR, radio::of_track);
        let me_key = mp_library::home::name_key(title, by);
        let (album_hit, album_tracks) = album.map(|a| (a.0.album, a.0.tracks)).unzip();
        let artist = artist.map(|a| a.0);
        let artists = song.artists.iter().enumerate().map(|(i, a)| SongArtist {
            id: a.id.clone(),
            name: a.name.clone(),
            cover: artist.as_ref().filter(|_| i == 0).and_then(|p| p.artist.cover.clone()),
        });
        Ok(SongPage {
            plays: me.lib.plays(song.id)?,
            album: match (album_hit, &song.album) {
                (Some(AlbumHit { id, title, artist, kind, year, cover }), _) => {
                    Some(SongAlbum { id: Some(id), title, artist, kind, year, cover })
                }
                (None, Some(a)) => Some(SongAlbum {
                    id: a.id.clone(),
                    title: a.name.clone(),
                    artist: by.into(),
                    kind: String::new(),
                    year: None,
                    cover: song.cover.clone(),
                }),
                _ => None,
            },
            album_tracks: album_tracks.unwrap_or_default(),
            artists: artists.collect(),
            artist_songs: artist.iter().flat_map(|p| p.top.iter().filter(|t| track_key(t) != me_key).cloned()).collect(),
            artist_albums: artist.iter().flat_map(|p| p.albums.iter().chain(&p.singles).take(ALBUMS).cloned()).collect(),
            similar,
            loading: lock(&me.busy).contains(&song.id),
            problem: failed.and_then(|f| f.1).map(Into::into),
            song,
        })
    }

    fn fetch(&self, song: &Song) {
        let me = self.0.clone();
        if !lock(&me.busy).insert(song.id) {
            return;
        }
        let (s, inner) = (song.clone(), me.clone());
        let run = move || {
            let r = inner.ask(&s);
            // Si se ha dejado a medias por abrir otra, la próxima vez se sigue.
            if let Some(r) = r {
                lock(&inner.tried).insert(s.id, (Instant::now(), r.err()));
            }
            lock(&inner.busy).remove(&s.id);
            (inner.emit)(Event::SongPage { song: s.id });
        };
        if std::thread::Builder::new().name("canción".into()).spawn(run).is_err() {
            lock(&me.busy).remove(&song.id);
        }
    }
}

impl Inner {
    /// Pide lo que falte, una cosa detrás de otra. `None`: se ha abierto otra canción.
    fn ask(&self, s: &Song) -> Option<Result<(), SourceError>> {
        let parts: [&dyn Fn() -> Result<(), SourceError>; 3] = [
            &|| radio::related(&*self.catalog, &self.ids, &self.lib, s).map(|_| ()),
            &|| s.artists.first().and_then(|a| a.id.as_deref()).map_or(Ok(()), |id| self.catalog.artist(id).map(|_| ())),
            &|| {
                let Some(id) = s.album.as_ref().and_then(|a| a.id.as_deref()) else { return Ok(()) };
                let a = self.catalog.album(id)?.album;
                self.lib.keep_album(&a.id, &a.title, &a.artist, a.cover.as_deref()).map_err(Into::into)
            },
        ];
        let mut worst = Ok(());
        for (i, part) in parts.iter().enumerate() {
            if self.open.load(Ordering::SeqCst) != s.id {
                return None;
            }
            match part() {
                Ok(()) if i + 1 < parts.len() => (self.emit)(Event::SongPage { song: s.id }),
                Ok(()) => {}
                // Sin red o frenados, lo demás fallaría igual. Que no tenga parecidas no es un fallo.
                Err(e) if e.kind.retryable() => return Some(Err(e)),
                Err(e) if e.kind == mp_core::ErrorKind::Unavailable => {}
                Err(e) => worst = Err(e),
            }
        }
        Some(worst)
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn video(s: &Song) -> Option<&str> {
    s.sources.iter().find(|x| x.source == "youtube").map(|x| x.id.as_str())
}
