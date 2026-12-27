//! El cerebro de la app: junta fuentes, sonido, biblioteca y letras. No sabe nada de ventanas.

pub mod api;
pub mod app;
pub mod downloads;
pub mod engine;
pub mod event;
pub mod importer;
pub mod queue;
pub mod words;

pub use app::{App, Paths};
pub use engine::{Command, Deps, Engine, Timing};
pub use event::{Event, PlayerState, Problem, Status};
pub use mp_sources::ytdlp::find_in_path as system_ytdlp;
