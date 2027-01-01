//! Sonido: la caché que descarga por tramos y el reproductor.

pub mod cache;
pub mod eq;
pub mod loud;
pub mod mpv;
pub mod player;
pub mod pulse;
pub mod shape;
pub mod spatial;
pub mod surround;

pub use cache::{AudioCache, CacheEvent, Reader};
pub use mpv::Mpv;
pub use player::{Clock, Device, Media, Player, PlayerEvent};
pub use surround::Surround;
