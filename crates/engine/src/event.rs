//! Lo que la lógica cuenta hacia fuera. Todo se puede volver a preguntar: perder un aviso no rompe nada.

use crate::queue::Repeat;
use mp_audio::player::{Clock, Device};
use mp_core::{ErrorKind, SourceError};
use mp_library::Song;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// No hay nada puesto.
    #[default]
    Stopped,
    /// Abriendo la canción o buscándole un repuesto.
    Loading,
    Playing,
    Paused,
    /// Parada por un fallo pasajero. Seguirá sola.
    Waiting,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub kind: ErrorKind,
    pub message: String,
}

impl From<SourceError> for Problem {
    fn from(e: SourceError) -> Self {
        Self { kind: e.kind, message: e.message }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PlayerState {
    pub status: Status,
    pub uid: Option<u64>,
    pub song: Option<Song>,
    pub clock: Clock,
    pub duration_ms: Option<u32>,
    /// De 0 a 1.
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub has_next: bool,
    /// `None`: el que Windows tenga por defecto.
    pub device: Option<String>,
    /// El elegido no está conectado y suena por el predeterminado.
    pub device_missing: bool,
    /// Por qué se ha parado o a qué está esperando.
    pub problem: Option<Problem>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Player {
        state: Box<PlayerState>,
    },
    /// La cola ha cambiado: se pide con `queue`.
    Queue,
    Devices {
        devices: Vec<Device>,
    },
    /// Han cambiado los canales, el Dolby Atmos o la forma de salir: se pide con `sound`.
    Sound,
    /// Algo que conviene contar, aunque la app siga: una canción saltada, un repuesto encontrado.
    Notice {
        code: &'static str,
        title: String,
        message: String,
    },
    /// Han cambiado canciones, listas o historial.
    Library,
    /// Ha cambiado la cola de descargas: se pide con `downloads`.
    Downloads,
    /// Avanza una descarga.
    Download {
        song: i64,
        bytes: u64,
        size: u64,
    },
    /// Avanza la importación de una lista.
    Import {
        playlist: i64,
    },
    /// Sugerencias o búsquedas nuevas: se pide con `home`.
    Home,
    /// Colores de portadas recién calculados, por dirección o `song:<id>`.
    Colors {
        colors: std::collections::HashMap<String, String>,
    },
    /// Ha llegado algo más de la pantalla de esta canción: se pide con `song_page`.
    SongPage {
        song: i64,
    },
    /// Ha cambiado cómo va el oído de las letras: se pide con `ear`.
    Ear,
    /// Ya está, o ha cambiado, la letra de esta canción.
    Lyrics {
        song: i64,
    },
}
