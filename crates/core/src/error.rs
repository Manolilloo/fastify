use serde::Serialize;
use std::fmt;

/// Qué puede hacer el resto de la app ante un fallo de una fuente.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// Sin conexión con nadie: no es culpa de la fuente. Se espera y se reintenta.
    Offline,
    /// Fallo puntual del servidor. Se reintenta.
    Transient,
    /// Nos piden ir más despacio.
    RateLimited,
    /// Esta canción concreta no se puede reproducir: borrada, privada o bloqueada en el país.
    Unavailable,
    /// La herramienta que habla con la fuente se ha quedado vieja o la fuente ha cambiado.
    Outdated,
    /// Falta un programa o un archivo necesario.
    Missing,
    /// No queda sitio en el disco.
    NoSpace,
    /// No se puede seguir sin arreglar algo.
    Fatal,
}

impl ErrorKind {
    pub fn retryable(self) -> bool {
        matches!(self, Self::Offline | Self::Transient | Self::RateLimited)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SourceError {
    pub kind: ErrorKind,
    pub message: String,
}

impl SourceError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            ErrorKind::Offline => "sin conexión",
            ErrorKind::Transient => "fallo temporal",
            ErrorKind::RateLimited => "demasiadas peticiones",
            ErrorKind::Unavailable => "no disponible",
            ErrorKind::Outdated => "herramienta desactualizada",
            ErrorKind::Missing => "falta un componente",
            ErrorKind::NoSpace => "disco lleno",
            ErrorKind::Fatal => "fallo",
        };
        write!(f, "{what}: {}", self.message)
    }
}

impl std::error::Error for SourceError {}
