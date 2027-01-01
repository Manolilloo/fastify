//! Todo lo que habla con el exterior para encontrar y abrir música.
//! YouTube vive entero en `youtube` y `ytdlp`: si un día falla, se cambian esas dos piezas y nada más.

pub mod gate;
pub mod http;
pub mod import;
pub mod spotify;
pub mod youtube;
pub mod ytdlp;

use mp_core::{SourceError, Track};
use serde::{Deserialize, Serialize};

/// Un audio listo para sonar. El enlace caduca: nunca se guarda en disco.
#[derive(Clone, Debug, PartialEq)]
pub struct Playable {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub size: Option<u64>,
    pub duration_ms: Option<u32>,
    /// Contenedor: `webm`, `m4a`…
    pub ext: String,
    pub codec: String,
    pub bitrate: Option<u32>,
    /// Segundo (Unix) a partir del cual YouTube acepta el enlace. Pedirlo antes da un 403.
    pub available_at: Option<u64>,
}

/// Convierte una referencia en un audio que se puede abrir.
pub trait Resolver: Send + Sync {
    fn resolve(&self, id: &str) -> Result<Playable, SourceError>;
    /// Otro enlace para la misma canción, cuando YouTube ya ha rechazado `refused` seguidos.
    fn another(&self, id: &str, _refused: u32) -> Result<Playable, SourceError> {
        self.resolve(id)
    }
}

/// Enlaces seguidos que se aguantan antes de dar una canción por rechazada. Medido el 1-1-2027: 3 de cada 10 salen capados
/// (dan los primeros 30 segundos y luego un 403), al azar, y el siguiente suele estar bien.
pub const MAX_REFUSED: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchKind {
    Songs,
    Videos,
    Albums,
    Artists,
    /// Listas públicas, de quien sea.
    Playlists,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumHit {
    pub id: String,
    pub title: String,
    pub artist: String,
    /// «Album», «Single» o «EP», tal como lo da la fuente.
    pub kind: String,
    pub year: Option<String>,
    pub cover: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtistHit {
    pub id: String,
    pub name: String,
    pub cover: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistHit {
    pub id: String,
    pub title: String,
    pub author: String,
    /// Visitas tal como las da la fuente, «2.8M».
    pub views: Option<String>,
    pub cover: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SearchResults {
    pub tracks: Vec<Track>,
    pub albums: Vec<AlbumHit>,
    pub artists: Vec<ArtistHit>,
    #[serde(default)]
    pub playlists: Vec<PlaylistHit>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AlbumPage {
    pub album: AlbumHit,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ArtistPage {
    pub artist: ArtistHit,
    pub top: Vec<Track>,
    /// Lista con todas sus canciones, si la fuente la ofrece.
    pub all_songs: Option<String>,
    pub albums: Vec<AlbumHit>,
    pub singles: Vec<AlbumHit>,
    /// Sus videoclips.
    #[serde(default)]
    pub videos: Vec<Track>,
    /// Oyentes al mes tal como los da la fuente, «32.8M».
    #[serde(default)]
    pub listeners: Option<String>,
    #[serde(default)]
    pub about: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlaylistPage {
    pub id: String,
    pub title: String,
    pub tracks: Vec<Track>,
    /// Entradas borradas, privadas o bloqueadas: se cuentan para no callarlas.
    pub unavailable: usize,
    #[serde(default)]
    pub cover: Option<String>,
}

/// Catálogo donde buscar y explorar.
pub trait Catalog: Send + Sync {
    fn search(&self, query: &str, kind: SearchKind) -> Result<SearchResults, SourceError>;
    fn album(&self, id: &str) -> Result<AlbumPage, SourceError>;
    fn artist(&self, id: &str) -> Result<ArtistPage, SourceError>;
    fn playlist(&self, id: &str) -> Result<PlaylistPage, SourceError>;
    /// Título y artistas de una canción tal como se escriben en un idioma (`ja`, `ko`, `zh-TW`).
    fn names(&self, _id: &str, _lang: &str) -> Result<Option<Names>, SourceError> {
        Ok(None)
    }
    /// La letra de esa misma grabación, con el tiempo de cada línea. `None`: no la tiene o no trae tiempos.
    fn lyrics(&self, _id: &str) -> Result<Option<Vec<TimedLine>>, SourceError> {
        Ok(None)
    }
    /// Canciones que pegan con otra, sin contarla a ella.
    fn related(&self, _id: &str) -> Result<Vec<Track>, SourceError> {
        Ok(Vec::new())
    }
    /// Lo más escuchado ahora.
    fn popular(&self) -> Result<Vec<Track>, SourceError> {
        Ok(Vec::new())
    }
}

/// Un verso. Vacío: de ahí al siguiente no canta nadie.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TimedLine {
    pub start_ms: u32,
    pub end_ms: u32,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    pub title: String,
    pub artists: Vec<String>,
}
