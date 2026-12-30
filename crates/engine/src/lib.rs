//! El cerebro de la app: junta fuentes, sonido, biblioteca y letras. No sabe nada de ventanas.

pub mod api;
pub mod app;
pub mod clips;
pub mod color;
pub mod downloads;
pub mod ear;
pub mod engine;
pub mod equalizer;
pub mod event;
pub mod groups;
pub mod home;
pub mod importer;
mod machine;
mod pack;
pub mod painter;
pub mod queue;
pub mod radio;
mod recent;
pub mod song_page;
pub mod words;

pub use app::{App, Leader, Paths};
pub use engine::{Command, Deps, Engine, Moment, Shared, Tell, Timing};
pub use event::{Event, PlayerState, Problem, Status};
pub use mp_sources::ytdlp::find_in_path as system_ytdlp;
