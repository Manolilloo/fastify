//! El cerebro de la app: junta fuentes, sonido, biblioteca y letras. No sabe nada de ventanas.

pub mod engine;
pub mod event;
pub mod queue;

pub use engine::{Command, Deps, Engine, Timing};
pub use event::{Event, PlayerState, Problem, Status};
