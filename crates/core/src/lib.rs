//! Tipos y contratos comunes. Sin red, sin disco y sin interfaz.

pub mod error;
pub mod matching;
pub mod text;
pub mod track;

pub use error::{ErrorKind, SourceError};
pub use track::{AlbumRef, ArtistRef, SourceRef, Track, format_ms};
