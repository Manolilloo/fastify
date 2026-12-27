//! Red detrás de un contrato, para poder grabar respuestas, repetirlas sin conexión y provocar fallos.

use mp_core::{ErrorKind, SourceError};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

#[derive(Clone, Debug)]
pub struct Request {
    pub url: String,
    pub headers: Vec<(String, String)>,
    /// Con cuerpo es POST; sin él, GET.
    pub body: Option<Vec<u8>>,
    pub timeout: Duration,
}

impl Request {
    pub fn get(url: impl Into<String>) -> Self {
        Self { url: url.into(), headers: Vec::new(), body: None, timeout: Duration::from_secs(12) }
    }
    pub fn post(url: impl Into<String>, body: Vec<u8>) -> Self {
        Self { body: Some(body), ..Self::get(url) }
    }
    pub fn header(mut self, k: &str, v: impl Into<String>) -> Self {
        self.headers.push((k.into(), v.into()));
        self
    }
    pub fn timeout(mut self, t: Duration) -> Self {
        self.timeout = t;
        self
    }
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Box<dyn Read + Send>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    pub fn bytes(mut self) -> Result<Vec<u8>, SourceError> {
        let mut v = Vec::new();
        self.body
            .by_ref()
            .take(64 << 20)
            .read_to_end(&mut v)
            .map_err(|e| SourceError::new(ErrorKind::Transient, format!("respuesta cortada: {e}")))?;
        Ok(v)
    }
}

pub trait Http: Send + Sync {
    /// Devuelve la respuesta sea cual sea el código. Solo es error no haber podido hablar con el servidor.
    fn open(&self, r: &Request) -> Result<Response, SourceError>;
}

/// Pide y exige un 2xx, traduciendo el resto a algo que la app sepa tratar.
pub fn fetch(http: &dyn Http, r: &Request) -> Result<Vec<u8>, SourceError> {
    let resp = http.open(r)?;
    check_status(resp.status)?;
    resp.bytes()
}

pub fn check_status(status: u16) -> Result<(), SourceError> {
    let kind = match status {
        200..=299 => return Ok(()),
        404 | 410 => ErrorKind::Unavailable,
        429 => ErrorKind::RateLimited,
        408 | 500..=599 => ErrorKind::Transient,
        _ => ErrorKind::Fatal,
    };
    Err(SourceError::new(kind, format!("el servidor ha respondido {status}")))
}

pub struct RealHttp {
    agent: ureq::Agent,
}

impl Default for RealHttp {
    fn default() -> Self {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(6)))
            .max_idle_connections(4)
            .build()
            .into();
        Self { agent }
    }
}

impl Http for RealHttp {
    fn open(&self, r: &Request) -> Result<Response, SourceError> {
        let resp = match &r.body {
            None => {
                let mut b = self.agent.get(&r.url).config().timeout_global(Some(r.timeout)).build();
                for (k, v) in &r.headers {
                    b = b.header(k, v);
                }
                b.call()
            }
            Some(body) => {
                let mut b = self.agent.post(&r.url).config().timeout_global(Some(r.timeout)).build();
                for (k, v) in &r.headers {
                    b = b.header(k, v);
                }
                b.send(&body[..])
            }
        }
        .map_err(net_error)?;
        let (parts, body) = resp.into_parts();
        let headers =
            parts.headers.iter().map(|(k, v)| (k.to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned())).collect();
        Ok(Response { status: parts.status.as_u16(), headers, body: Box::new(body.into_reader()) })
    }
}

fn net_error(e: ureq::Error) -> SourceError {
    use ureq::Error as E;
    let kind = match &e {
        E::HostNotFound | E::ConnectionFailed => ErrorKind::Offline,
        E::Io(io) => match io.kind() {
            std::io::ErrorKind::ConnectionRefused
            | std::io::ErrorKind::NetworkUnreachable
            | std::io::ErrorKind::HostUnreachable
            | std::io::ErrorKind::NetworkDown => ErrorKind::Offline,
            _ => ErrorKind::Transient,
        },
        E::Timeout(ureq::Timeout::Resolve | ureq::Timeout::Connect) => ErrorKind::Offline,
        _ => ErrorKind::Transient,
    };
    // El detalle técnico viene en inglés y puede llevar el enlace entero: basta con decir qué ha pasado.
    let what = match (&e, kind) {
        (_, ErrorKind::Offline) => "no hay conexión",
        (E::Timeout(_), _) => "el servidor tarda demasiado en responder",
        _ => "se ha cortado la conexión",
    };
    SourceError::new(kind, what)
}

fn key(r: &Request) -> String {
    let mut h = Sha256::new();
    h.update(r.url.as_bytes());
    h.update([0]);
    h.update(r.body.as_deref().unwrap_or_default());
    h.finalize().iter().take(10).map(|b| format!("{b:02x}")).collect()
}

/// Guarda en disco lo que responde la red de verdad.
pub struct RecordingHttp<H> {
    pub inner: H,
    pub dir: PathBuf,
}

impl<H: Http> Http for RecordingHttp<H> {
    fn open(&self, r: &Request) -> Result<Response, SourceError> {
        let path = self.dir.join(key(r));
        if let Ok(v) = fs::read(&path) {
            return Ok(from_file(v));
        }
        let resp = self.inner.open(r)?;
        let (status, headers) = (resp.status, resp.headers.clone());
        let body = resp.bytes()?;
        if status == 200 {
            let _ = fs::create_dir_all(&self.dir);
            let mut v = format!("{status}\n").into_bytes();
            v.extend(&body);
            let _ = fs::write(path, v);
        }
        Ok(Response { status, headers, body: Box::new(std::io::Cursor::new(body)) })
    }
}

fn from_file(v: Vec<u8>) -> Response {
    let cut = v.iter().position(|b| *b == b'\n').unwrap_or(0);
    let status = std::str::from_utf8(&v[..cut]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(200);
    Response { status, headers: Vec::new(), body: Box::new(std::io::Cursor::new(v[cut + 1..].to_vec())) }
}

/// Respuestas preparadas para las pruebas, por orden de reglas: la primera cuyo texto esté en la dirección
/// o en el cuerpo. Lo que no esté previsto se comporta como si no hubiera red.
#[derive(Default)]
pub struct FakeHttp {
    rules: Mutex<Vec<(String, Fake)>>,
    pub calls: AtomicU64,
}

#[derive(Clone)]
pub enum Fake {
    Reply(u16, Vec<u8>),
    Fail(ErrorKind),
}

impl FakeHttp {
    pub fn on(self, contains: &str, reply: Fake) -> Self {
        self.set(contains, reply);
        self
    }
    /// Añade o cambia una regla, para simular que la red se cae y vuelve.
    pub fn set(&self, contains: &str, reply: Fake) {
        let mut r = self.rules.lock().unwrap();
        r.retain(|(c, _)| c != contains);
        r.push((contains.into(), reply));
    }
    pub fn file(self, contains: &str, path: impl AsRef<Path>) -> Self {
        let p = path.as_ref();
        let v = fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        self.on(contains, Fake::Reply(200, v))
    }
}

impl Http for FakeHttp {
    fn open(&self, r: &Request) -> Result<Response, SourceError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let body = String::from_utf8_lossy(r.body.as_deref().unwrap_or_default()).into_owned();
        let rules = self.rules.lock().unwrap();
        match rules.iter().find(|(c, _)| r.url.contains(c.as_str()) || body.contains(c.as_str())) {
            Some((_, Fake::Reply(s, b))) => {
                Ok(Response { status: *s, headers: Vec::new(), body: Box::new(std::io::Cursor::new(b.clone())) })
            }
            Some((_, Fake::Fail(k))) => Err(SourceError::new(*k, "fallo provocado")),
            None => Err(SourceError::new(ErrorKind::Offline, "sin respuesta preparada")),
        }
    }
}
