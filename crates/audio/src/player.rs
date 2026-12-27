//! Contrato del reproductor. La cola y las letras solo conocen esto, no libmpv.

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// Qué hay que hacer sonar. `token` lo identifica en los avisos: la misma canción puede sonar dos veces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Media {
    pub token: u64,
    pub kind: MediaKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaKind {
    /// Identificador en la caché de audio.
    Cached(String),
    File(String),
}

/// Ancla del reloj. La interfaz calcula la posición sola: `position_ms + (ahora − at_ms) × rate`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Clock {
    pub position_ms: f64,
    /// Milisegundos Unix en los que se tomó.
    pub at_ms: f64,
    /// 0 en pausa o esperando datos.
    pub rate: f64,
}

impl Clock {
    pub fn now_ms() -> f64 {
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() * 1000.0
    }
    pub fn at(&self, now_ms: f64) -> f64 {
        self.position_ms + (now_ms - self.at_ms) * self.rate
    }
    pub fn position(&self) -> f64 {
        self.at(Self::now_ms()).max(0.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerEvent {
    /// Ha empezado a sonar esta, sea por orden nuestra o por encadenar la siguiente.
    Started {
        token: u64,
        duration_ms: Option<u32>,
    },
    /// Ha terminado entera.
    Finished {
        token: u64,
    },
    /// No se ha podido abrir o se ha roto a mitad.
    Failed {
        token: u64,
        message: String,
    },
    Clock(Clock),
    /// Esperando datos.
    Buffering(bool),
    Devices(Vec<Device>),
    /// El motor de sonido ha muerto: no se puede seguir con él.
    Dead,
}

pub trait Player: Send + Sync {
    /// Corta lo que suene y empieza esta.
    fn load(&self, m: &Media, start_ms: u32, paused: bool);
    /// La que irá detrás sin hueco. `None` quita la que hubiera.
    fn prepare(&self, next: Option<&Media>);
    fn pause(&self, paused: bool);
    fn seek(&self, ms: u32);
    /// De 0 a 1, tal como lo ve el usuario.
    fn volume(&self, v: f32);
    fn stop(&self);
    fn devices(&self) -> Vec<Device>;
    /// `None` sigue al dispositivo predeterminado de Windows.
    fn set_device(&self, id: Option<&str>);
    fn clock(&self) -> Clock;
}
