//! Letras: encontrarlas, medir de verdad la calidad de sus tiempos y leer japonés y coreano.

pub mod align;
pub mod fine;
pub mod format;
pub mod japanese;
pub mod korean;
pub mod lrclib;
pub mod model;
pub mod pace;
pub mod reading;

pub use model::{Line, Lyrics, Sync, Word};
