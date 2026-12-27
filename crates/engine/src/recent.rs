//! Recuerda un rato lo último que se ha visto de YouTube: volver atrás, o poner el álbum que ya está en pantalla,
//! no gasta otra petición.

use mp_core::SourceError;
use mp_sources::{AlbumPage, ArtistPage, Catalog, SearchKind, SearchResults};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const LIFE: Duration = Duration::from_secs(10 * 60);
const KEEP: usize = 20;

/// Lo más nuevo, al final.
struct Memory<K, V>(Mutex<VecDeque<(K, Instant, V)>>);

impl<K: PartialEq, V: Clone> Memory<K, V> {
    /// Los fallos no se recuerdan.
    fn get(&self, key: K, ask: impl FnOnce() -> Result<V, SourceError>) -> Result<V, SourceError> {
        let lock = || self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = lock().iter().find(|x| x.0 == key && x.1.elapsed() < LIFE) {
            return Ok(x.2.clone());
        }
        let v = ask()?;
        let mut m = lock();
        m.retain(|x| x.0 != key);
        m.push_back((key, Instant::now(), v.clone()));
        if m.len() > KEEP {
            m.pop_front();
        }
        Ok(v)
    }
}

pub struct Recent {
    catalog: Arc<dyn Catalog>,
    searches: Memory<(String, SearchKind), SearchResults>,
    albums: Memory<String, AlbumPage>,
    artists: Memory<String, ArtistPage>,
}

impl Recent {
    pub fn new(catalog: Arc<dyn Catalog>) -> Self {
        let (searches, albums, artists) = (Memory(Mutex::default()), Memory(Mutex::default()), Memory(Mutex::default()));
        Self { catalog, searches, albums, artists }
    }
    pub fn search(&self, query: &str, kind: SearchKind) -> Result<SearchResults, SourceError> {
        self.searches.get((query.into(), kind), || self.catalog.search(query, kind))
    }
    pub fn album(&self, id: &str) -> Result<AlbumPage, SourceError> {
        self.albums.get(id.into(), || self.catalog.album(id))
    }
    pub fn artist(&self, id: &str) -> Result<ArtistPage, SourceError> {
        self.artists.get(id.into(), || self.catalog.artist(id))
    }
}
