//! Sonido: la caché que descarga por tramos y el reproductor.

pub mod cache;
pub mod eq;
pub mod mpv;
pub mod player;
pub mod spatial;

pub use cache::{AudioCache, CacheEvent, Reader};
pub use mpv::Mpv;
pub use player::{Clock, Device, Media, Player, PlayerEvent};
