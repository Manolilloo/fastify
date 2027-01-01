//! Contrato del reproductor. La cola y las letras solo conocen esto, no libmpv.

use crate::{eq::Gains, loud::Book, surround::Surround};
use serde::{Deserialize, Serialize};
use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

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
    /// Un archivo a este ritmo, en bytes por segundo: como si sonara de verdad.
    #[cfg(test)]
    Paced(String, u32),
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

/// Qué lleva de verdad lo que suena y cómo sale.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Sound {
    /// `opus`, `flac`, `eac3`…
    pub codec: String,
    /// Canales del archivo y su disposición: `stereo`, `5.1`, `7.1`.
    pub channels: u32,
    pub layout: String,
    /// El propio archivo dice que lleva Dolby Atmos.
    pub atmos: bool,
    /// Va sin tocar hacia un equipo que lo descodifica: ni ecualizador ni volumen.
    pub direct: bool,
    /// Canales que se entregan a Windows. `None` si no hay salida o si va directo.
    pub out_channels: Option<u32>,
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
    /// Ha cambiado lo que dice `sound`.
    Sound,
    /// No hay motor de sonido con el que seguir.
    Dead {
        message: String,
    },
}

pub type Listener = Box<dyn Fn(PlayerEvent) + Send + Sync>;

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
    /// `None` lo quita del todo. Entra, cambia y sale sin cortes.
    fn equalizer(&self, _: Option<Gains>) {}
    /// Mandar sin tocar los archivos propios con Dolby Atmos, desde la próxima canción. Si el equipo no puede, suenan normal.
    fn direct(&self, _: bool) {}
    /// Reparte lo que está en estéreo. Lo que ya trae más canales no se toca.
    fn surround(&self, _: Surround) {}
    /// Cuánto suena con el volumen al máximo, de 0 a 1.
    fn ceiling(&self, _: f32) {}
    /// Dónde se apunta lo fuerte que suena cada canción. Sin esto no se igualan.
    fn book(&self, _: Arc<dyn Book>) {}
    /// Que todas las canciones suenen igual de fuerte.
    fn even(&self, _: bool) {}
    /// `None` si no suena nada.
    fn sound(&self) -> Option<Sound> {
        None
    }
    fn clock(&self) -> Clock;
}

/// Ocupa el sitio del reproductor cuando falta libmpv: la biblioteca y las letras siguen funcionando.
pub struct NoPlayer {
    pub message: String,
    pub events: Listener,
}

impl Player for NoPlayer {
    fn load(&self, _: &Media, _: u32, _: bool) {
        (self.events)(PlayerEvent::Dead { message: self.message.clone() });
    }
    fn prepare(&self, _: Option<&Media>) {}
    fn pause(&self, _: bool) {}
    fn seek(&self, _: u32) {}
    fn volume(&self, _: f32) {}
    fn stop(&self) {}
    fn devices(&self) -> Vec<Device> {
        Vec::new()
    }
    fn set_device(&self, _: Option<&str>) {}
    fn clock(&self) -> Clock {
        Clock::default()
    }
}
