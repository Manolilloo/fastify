//! El buzón: lleva un aviso de fallo o una idea a quien hace la app. El servicio está en otro proyecto y lo usan todas.

use mp_core::{ErrorKind, SourceError};
use mp_sources::http::{Http, Request};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// No es una clave: es su dirección pública.
const MAILBOX: &str = "https://buzon-apps.fastify-amigos.workers.dev/";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Letter {
    /// Lo pone la pantalla y no cambia al reintentar: así no llega dos veces.
    pub id: String,
    pub kind: String,
    pub text: String,
    #[serde(default)]
    pub name: String,
    pub version: String,
    pub system: String,
}

#[derive(Serialize)]
struct Sealed<'a> {
    app: &'static str,
    #[serde(flatten)]
    letter: &'a Letter,
}

#[derive(Deserialize)]
struct Refusal {
    message: String,
}

/// `Transient` es que no se ha podido y vale la pena probar luego; lo demás, que así no lo quieren.
pub fn send(http: &dyn Http, letter: &Letter) -> Result<(), SourceError> {
    let later = || SourceError::new(ErrorKind::Transient, "no se puede hablar con el buzón");
    let body =
        serde_json::to_vec(&Sealed { app: "fastify", letter }).map_err(|e| SourceError::new(ErrorKind::Fatal, e.to_string()))?;
    let r = Request::post(MAILBOX, body).header("Content-Type", "application/json").timeout(Duration::from_secs(12));
    let r = http.open(&r).map_err(|_| later())?;
    let status = r.status;
    if (200..300).contains(&status) {
        return Ok(());
    }
    let no: Refusal = serde_json::from_slice(&r.bytes()?).map_err(|_| later())?;
    let kind = match status {
        429 => ErrorKind::RateLimited,
        500.. => ErrorKind::Transient,
        _ => ErrorKind::Fatal,
    };
    Err(SourceError::new(kind, no.message))
}
