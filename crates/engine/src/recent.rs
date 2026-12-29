//! Recuerda lo que ya se ha visto de YouTube, para no pedirlo dos veces: las búsquedas, un rato y en memoria;
//! los álbumes, artistas, listas y parecidas, en la biblioteca. Sin red vale también lo guardado hace tiempo.

use mp_core::{SourceError, Track};
use mp_library::Library;
use mp_sources::{AlbumPage, ArtistPage, Catalog, Names, PlaylistPage, SearchKind, SearchResults, TimedLine};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const SEARCH_LIFE: Duration = Duration::from_secs(10 * 60);
const SEARCHES: usize = 20;
const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

const ALBUM: i64 = 30 * DAY;
const ARTIST: i64 = DAY;
const RELATED: i64 = DAY;

type Search = ((String, SearchKind), Instant, SearchResults);

pub struct Recent {
    catalog: Arc<dyn Catalog>,
    lib: Arc<Library>,
    /// Lo más nuevo, al final.
    searches: Mutex<VecDeque<Search>>,
}

impl Recent {
    pub fn new(catalog: Arc<dyn Catalog>, lib: Arc<Library>) -> Self {
        Self { catalog, lib, searches: Mutex::default() }
    }

    fn page<T: Serialize + DeserializeOwned>(
        &self,
        key: &str,
        life: i64,
        ask: impl FnOnce() -> Result<T, SourceError>,
    ) -> Result<T, SourceError> {
        let kept = self.lib.page::<T>(key);
        let old = match kept {
            Some((v, age)) if age < life => return Ok(v),
            old => old,
        };
        match (ask(), old) {
            (Ok(v), _) => {
                let _ = self.lib.keep_page(key, &v);
                Ok(v)
            }
            // Mejor lo de hace días que nada; si ya no existe, se dice.
            (Err(e), Some((v, _))) if e.kind.retryable() => Ok(v),
            (Err(e), _) => Err(e),
        }
    }
}

/// Lo guardado, sin salir a la red, y si sigue siendo reciente.
pub struct Kept<'a>(pub &'a Library);

impl Kept<'_> {
    fn page<T: DeserializeOwned>(&self, key: &str, life: i64) -> Option<(T, bool)> {
        self.0.page(key).map(|(v, age)| (v, age < life))
    }
    pub fn album(&self, id: &str) -> Option<(AlbumPage, bool)> {
        self.page(&format!("disco:{id}"), ALBUM)
    }
    pub fn artist(&self, id: &str) -> Option<(ArtistPage, bool)> {
        self.page(&format!("artista:{id}"), ARTIST)
    }
    pub fn related(&self, id: &str) -> Option<(Vec<Track>, bool)> {
        self.page(&format!("related:{id}"), RELATED)
    }
}

impl Catalog for Recent {
    fn search(&self, query: &str, kind: SearchKind) -> Result<SearchResults, SourceError> {
        let lock = || self.searches.lock().unwrap_or_else(|e| e.into_inner());
        let key = (query.to_string(), kind);
        if let Some(x) = lock().iter().find(|x| x.0 == key && x.1.elapsed() < SEARCH_LIFE) {
            return Ok(x.2.clone());
        }
        let v = self.catalog.search(query, kind)?;
        let mut m = lock();
        m.retain(|x| x.0 != key);
        m.push_back((key, Instant::now(), v.clone()));
        if m.len() > SEARCHES {
            m.pop_front();
        }
        Ok(v)
    }
    fn album(&self, id: &str) -> Result<AlbumPage, SourceError> {
        self.page(&format!("disco:{id}"), ALBUM, || self.catalog.album(id))
    }
    fn artist(&self, id: &str) -> Result<ArtistPage, SourceError> {
        self.page(&format!("artista:{id}"), ARTIST, || self.catalog.artist(id))
    }
    fn playlist(&self, id: &str) -> Result<PlaylistPage, SourceError> {
        self.page(&format!("lista:{id}"), HOUR, || self.catalog.playlist(id))
    }
    fn related(&self, id: &str) -> Result<Vec<Track>, SourceError> {
        self.page(&format!("related:{id}"), RELATED, || self.catalog.related(id))
    }
    fn names(&self, id: &str, lang: &str) -> Result<Option<Names>, SourceError> {
        self.catalog.names(id, lang)
    }
    fn lyrics(&self, id: &str) -> Result<Option<Vec<TimedLine>>, SourceError> {
        // La guarda quien la pide, en la biblioteca.
        self.catalog.lyrics(id)
    }
    fn popular(&self) -> Result<Vec<Track>, SourceError> {
        self.page("popular", DAY, || self.catalog.popular())
    }
}
