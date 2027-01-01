//! Perfil y amigos: habla con el servicio de `servicio/` y recuerda lo último que dijo, para verlo también sin conexión.
//!
//! No hay contraseña: la app inventa una clave al crear el perfil y solo la tiene este ordenador.

pub mod mail;

use mp_core::{ErrorKind, SourceError};
use mp_sources::http::{Http, Request};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::json;
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Me {
    pub code: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub code: String,
    pub name: String,
    /// Desde cuándo sois amigos o cuándo se pidió, en milisegundos Unix.
    pub at: i64,
    /// Tiene una jam abierta.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub jam: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub me: Option<Me>,
    #[serde(default)]
    pub friends: Vec<Person>,
    #[serde(default)]
    pub received: Vec<Person>,
    #[serde(default)]
    pub sent: Vec<Person>,
}

/// Lo que se puede pedir. `code` admite «K7M2P», «#K7M2P» y «Nombre#K7M2P».
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "cmd", content = "args", rename_all = "snake_case")]
pub enum Ask {
    /// Lo último que se sabe, sin red. `null` si esta copia no tiene servicio.
    State,
    Refresh,
    Create {
        name: String,
    },
    Rename {
        name: String,
    },
    Find {
        code: String,
    },
    Add {
        code: String,
    },
    Accept {
        code: String,
    },
    Decline {
        code: String,
    },
    Cancel {
        code: String,
    },
    Remove {
        code: String,
    },
    Erase,
}

/// Lo que queda en el disco.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Saved {
    /// De qué servicio es la clave: nunca se manda a otro.
    service: String,
    secret: String,
    view: View,
}

#[derive(Deserialize)]
struct Refusal {
    error: String,
    message: String,
}

pub struct Friends {
    /// Sin dirección no hay amigos, y la interfaz no los enseña.
    service: Option<String>,
    http: Arc<dyn Http>,
    file: PathBuf,
    saved: Mutex<Saved>,
    /// Una petición detrás de otra: la respuesta que queda es siempre la última.
    turn: Mutex<()>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn fatal(m: &str) -> SourceError {
    SourceError::new(ErrorKind::Fatal, m)
}

impl Friends {
    pub fn open(service: &str, http: Arc<dyn Http>, file: PathBuf) -> Self {
        let s = service.trim_end_matches('/');
        // La clave viaja en cada petición: solo por una conexión segura, o dentro del propio ordenador al probar.
        let service = (s.starts_with("https://") || s.starts_with("http://127.0.0.1:")).then(|| s.to_owned());
        let saved = fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Saved>(&b).ok());
        let saved = saved.filter(|x| Some(&x.service) == service.as_ref()).unwrap_or_default();
        Self { service, http, file, saved: Mutex::new(saved), turn: Mutex::default() }
    }

    /// Con qué se entra en una jam: el servicio, la clave y el código propio. Nada sin perfil.
    pub fn pass(&self) -> Option<(String, String, String)> {
        let s = held(&self.saved);
        Some((self.service.clone()?, s.secret.clone(), s.view.me.as_ref()?.code.clone()))
    }

    pub fn answer(&self, ask: Ask) -> Result<serde_json::Value, SourceError> {
        let Some(service) = &self.service else { return Ok(serde_json::Value::Null) };
        if matches!(ask, Ask::State) {
            return Ok(json!(held(&self.saved).view));
        }
        let _turn = held(&self.turn);
        let (op, args) = match &ask {
            Ask::State | Ask::Refresh => ("state", json!({})),
            Ask::Create { name } => ("create", json!({ "name": name })),
            Ask::Rename { name } => ("rename", json!({ "name": name })),
            Ask::Find { code } => ("find", json!({ "code": code })),
            Ask::Add { code } => ("ask", json!({ "code": code })),
            Ask::Accept { code } => ("accept", json!({ "code": code })),
            Ask::Decline { code } => ("decline", json!({ "code": code })),
            Ask::Cancel { code } => ("cancel", json!({ "code": code })),
            Ask::Remove { code } => ("remove", json!({ "code": code })),
            Ask::Erase => ("erase", json!({})),
        };
        let secret = match &ask {
            Ask::Create { .. } => self.new_secret(service)?,
            _ => held(&self.saved).secret.clone(),
        };
        if secret.is_empty() {
            return Err(fatal("todavía no tienes perfil"));
        }
        let body = self.call(service, op, &secret, &args)?;
        match ask {
            Ask::Find { .. } => read::<serde_json::Value>(&body),
            Ask::Erase => {
                *held(&self.saved) = Saved::default();
                match fs::remove_file(&self.file) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                        Err(fatal("el perfil se ha borrado, pero no su archivo"))
                    }
                    _ => Ok(json!(View::default())),
                }
            }
            _ => {
                let view: View = read(&body)?;
                self.keep(|s| s.view = view.clone())?;
                Ok(json!(view))
            }
        }
    }

    /// Se guarda antes de pedir nada: si la respuesta se pierde, la siguiente vez sale el mismo perfil.
    fn new_secret(&self, service: &str) -> Result<String, SourceError> {
        let now = held(&self.saved).secret.clone();
        if !now.is_empty() {
            return Ok(now);
        }
        let mut b = [0; 32];
        SystemRandom::new().fill(&mut b).map_err(|_| fatal("Windows no ha podido crear la clave"))?;
        let secret: String = b.iter().map(|x| format!("{x:02x}")).collect();
        self.keep(|s| (s.service, s.secret) = (service.into(), secret.clone()))?;
        Ok(secret)
    }

    fn keep(&self, change: impl FnOnce(&mut Saved)) -> Result<(), SourceError> {
        let mut s = held(&self.saved);
        let mut next = s.clone();
        change(&mut next);
        let half = self.file.with_extension("nuevo");
        let done = serde_json::to_vec_pretty(&next).map_err(std::io::Error::from).and_then(|b| fs::write(&half, b));
        done.and_then(|()| fs::rename(&half, &self.file)).map_err(|_| fatal("no se puede guardar tu perfil en el disco"))?;
        *s = next;
        Ok(())
    }

    fn call(&self, service: &str, op: &str, secret: &str, args: &serde_json::Value) -> Result<Vec<u8>, SourceError> {
        let r = Request::post(format!("{service}/v1/{op}"), args.to_string().into_bytes())
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {secret}"))
            .timeout(Duration::from_secs(10));
        let r = self.http.open(&r).map_err(|e| SourceError::new(e.kind, "no se puede hablar con el servicio de amigos"))?;
        let (status, body) = (r.status, r.bytes()?);
        if (200..300).contains(&status) {
            return Ok(body);
        }
        // Lo que no viene del servicio (un corte, un portal de wifi) se cuenta sin repetir lo que diga.
        let Ok(no) = serde_json::from_slice::<Refusal>(&body) else {
            return Err(SourceError::new(ErrorKind::Transient, "el servicio de amigos no responde: prueba en un momento"));
        };
        if no.error == "unknown" {
            // La clave se queda: con ella, crear el perfil otra vez es seguro.
            self.keep(|s| s.view = View::default())?;
        }
        let kind = match status {
            401 | 404 => ErrorKind::Unavailable,
            429 => ErrorKind::RateLimited,
            500.. => ErrorKind::Transient,
            _ => ErrorKind::Fatal,
        };
        Err(SourceError::new(kind, no.message))
    }
}

fn read<T: DeserializeOwned>(body: &[u8]) -> Result<T, SourceError> {
    serde_json::from_slice(body)
        .map_err(|_| SourceError::new(ErrorKind::Transient, "el servicio de amigos ha contestado algo que no se entiende"))
}

#[cfg(test)]
mod tests;
