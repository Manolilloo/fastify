//! Actualizaciones: mira si hay versión nueva, la descarga y deja lista la instalación.
//!
//! Solo se acepta lo que lleva la firma del autor y es más nuevo que lo que hay. No se envía ningún dato:
//! son descargas normales de archivos públicos.
//!
//! En Windows abre el instalador. En Android deja el archivo comprobado y lo instala la app (`Version.kt`).

use mp_core::{ErrorKind, SourceError};
use mp_sources::http::{Http, Request, check_status, fetch};
use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// Los archivos de cada sistema. Fijos: lo que diga la ficha nunca decide un nombre de archivo.
#[derive(Clone, Copy, Debug)]
pub struct Names {
    pub card: &'static str,
    pub signature: &'static str,
    pub setup: &'static str,
}
pub const WINDOWS: Names = Names { card: "fastify.json", signature: "fastify.json.sig", setup: "Fastify-Setup.exe" };
pub const ANDROID: Names =
    Names { card: "fastify-android.json", signature: "fastify-android.json.sig", setup: "Fastify-Android.apk" };
const TRIES: &str = "intentos.txt";
/// Con dos fallos seguidos deja de ponerla sola.
const MAX_TRIES: u32 = 2;
const MAX_SIZE: u64 = 400 << 20;
const CUTS: u32 = 4;

pub type Key = [u8; 64];

/// La parte pública de la clave, en hexadecimal. Vacía mientras el autor no la haya creado.
pub fn key(text: &str) -> Option<Key> {
    let t = text.trim();
    if t.len() != 128 || !t.is_ascii() {
        return None;
    }
    let mut k = [0; 64];
    for (i, b) in k.iter_mut().enumerate() {
        *b = u8::from_str_radix(&t[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(k)
}

fn version(s: &str) -> Option<[u32; 3]> {
    let mut n = s.split('.').map(|p| p.parse::<u32>().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit())));
    let v = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(v)
}

#[derive(Clone, Debug, Deserialize)]
struct Release {
    version: String,
    size: u64,
    sha256: String,
}

impl Release {
    fn read(text: &[u8], signature: &[u8], key: &Key) -> Result<Self, String> {
        let mut point = vec![4];
        point.extend(key);
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point)
            .verify(text, signature)
            .map_err(|_| "La versión publicada no lleva la firma de Fastify.")?;
        let odd = "La ficha de la versión no se entiende.";
        let r: Self = serde_json::from_slice(text).map_err(|_| odd)?;
        // La versión forma parte de una dirección: solo números.
        version(&r.version).filter(|_| r.size > 0 && r.size <= MAX_SIZE).ok_or(odd)?;
        Ok(r)
    }
    fn newer_than(&self, now: &str) -> bool {
        matches!((version(&self.version), version(now)), (Some(a), Some(b)) if a > b)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Todavía no hay de dónde: falta la clave con la que se firman.
    Off,
    #[default]
    Idle,
    Checking,
    Current,
    /// Hay una nueva, pero se está gastando la tarifa: espera al wifi o a que se pida.
    Waiting,
    Downloading,
    /// Descargada y comprobada.
    Ready,
    /// El instalador ya está abierto.
    Installing,
    /// Hay versión nueva, pero esta copia no se instala sola.
    Manual,
    Error,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Status {
    pub phase: Phase,
    pub current: String,
    /// La nueva, si la hay.
    pub version: String,
    pub done: u64,
    pub total: u64,
    pub message: String,
}

pub struct Order {
    /// Dirección de las versiones publicadas.
    pub source: String,
    pub key: Option<Key>,
    /// Carpeta de trabajo: solo contiene la descarga.
    pub work: PathBuf,
    pub now: String,
    /// Falso si la app no está instalada, sino compilada desde el proyecto.
    pub installed: bool,
    pub every: Duration,
    pub first: Duration,
    pub after_error: Duration,
    pub names: Names,
    /// ¿Se puede bajar ahora sin preguntar? En el móvil, solo con wifi.
    pub free: Box<dyn Fn() -> bool + Send + Sync>,
}

impl Order {
    pub fn new(source: &str, key: Option<Key>, work: PathBuf, now: &str, installed: bool) -> Self {
        let (first, every, after_error) = (Duration::from_secs(15), Duration::from_secs(6 * 3600), Duration::from_secs(1800));
        Self {
            source: source.into(),
            key,
            work,
            now: now.into(),
            installed,
            every,
            first,
            after_error,
            names: WINDOWS,
            free: Box::new(|| true),
        }
    }
}

#[derive(Default)]
struct State {
    status: Status,
    asked: bool,
    stop: bool,
}

type Notify = Box<dyn Fn(&Status) + Send + Sync>;

struct Inner {
    order: Order,
    http: Arc<dyn Http>,
    /// ¿Quiere la persona que se busquen solas?
    auto: Box<dyn Fn() -> bool + Send + Sync>,
    notify: Notify,
    state: Mutex<State>,
    wake: Condvar,
}

pub struct Updater(Arc<Inner>);

impl Updater {
    /// Mira de vez en cuando en un hilo aparte, casi siempre dormido.
    pub fn start(
        order: Order,
        http: Arc<dyn Http>,
        auto: impl Fn() -> bool + Send + Sync + 'static,
        notify: impl Fn(&Status) + Send + Sync + 'static,
    ) -> Self {
        let phase = if order.key.is_some() { Phase::Idle } else { Phase::Off };
        let status = Status { phase, current: order.now.clone(), ..Status::default() };
        let inner = Arc::new(Inner {
            order,
            http,
            auto: Box::new(auto),
            notify: Box::new(notify),
            state: Mutex::new(State { status, ..State::default() }),
            wake: Condvar::new(),
        });
        if phase != Phase::Off {
            let i = inner.clone();
            let _ = std::thread::Builder::new().name("actualizar".into()).spawn(move || i.run());
        }
        Self(inner)
    }

    pub fn status(&self) -> Status {
        self.0.lock().status.clone()
    }

    /// Mira ahora mismo, aunque estén apagadas las automáticas.
    pub fn check_now(&self) {
        self.0.lock().asked = true;
        self.0.wake.notify_all();
    }

    /// ¿Se puede poner sola al cerrar? No, si ya ha fallado varias veces con esta versión.
    pub fn may_install_alone(&self) -> bool {
        let s = self.status();
        s.phase == Phase::Ready && (self.0.auto)() && tries(&self.0.order.work, &s.version) < MAX_TRIES
    }

    /// Comprueba otra vez la descarga y dice dónde está, para que la instale el sistema.
    pub fn checked(&self) -> Result<PathBuf, String> {
        let r = self.0.checked_setup(&self.status());
        match &r {
            Ok(_) => self.0.set(|s| (s.phase, s.message) = (Phase::Installing, String::new())),
            Err(message) => self.0.set(|s| (s.phase, s.message) = (Phase::Error, message.clone())),
        }
        r.map(|_| self.0.order.work.join(self.0.order.names.setup))
    }

    /// Al final no se ha instalado: sigue lista para otro momento. Sin mensaje si lo ha decidido la persona.
    pub fn not_installed(&self, message: &str) {
        if self.status().phase == Phase::Installing {
            self.0.set(|s| (s.phase, s.message) = (Phase::Ready, message.into()));
        }
    }

    /// Abre el instalador, que espera a que la app se cierre. `reopen`: la vuelve a abrir al acabar.
    #[cfg(windows)]
    pub fn install(&self, reopen: bool) -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        let (o, s) = (&self.0.order, self.status());
        let r = self.0.checked_setup(&s).and_then(|held| {
            let n = tries(&o.work, &s.version) + 1;
            let _ = fs::write(o.work.join(TRIES), format!("{} {n}", s.version));
            let mut c = std::process::Command::new(o.work.join(o.names.setup));
            c.args(["/S", "/UPDATE"]).current_dir(&o.work);
            if reopen {
                c.arg("/R");
            }
            const DETACHED: u32 = 0x0000_0008;
            let r = c.creation_flags(DETACHED).spawn().map(drop).map_err(|e| format!("No se ha podido abrir el instalador: {e}"));
            drop(held);
            r
        });
        match &r {
            Ok(()) => self.0.lock().status.phase = Phase::Installing,
            Err(message) => self.0.set(|s| (s.phase, s.message) = (Phase::Error, message.clone())),
        }
        r
    }
}

impl Drop for Updater {
    fn drop(&mut self) {
        self.0.lock().stop = true;
        self.0.wake.notify_all();
    }
}

fn tries(work: &Path, version: &str) -> u32 {
    let t = fs::read_to_string(work.join(TRIES)).unwrap_or_default();
    t.split_once(' ').filter(|(v, _)| *v == version).and_then(|(_, n)| n.trim().parse().ok()).unwrap_or(0)
}

/// Abierto sin dejar que nadie lo cambie: lo que se comprueba es lo que se ejecuta.
#[cfg(windows)]
fn hold(p: &Path) -> std::io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ: u32 = 1;
    fs::OpenOptions::new().read(true).share_mode(SHARE_READ).open(p)
}
/// En Android la carpeta es solo de la app, y el sistema comprueba además que el APK lleve la firma de siempre.
#[cfg(not(windows))]
fn hold(p: &Path) -> std::io::Result<File> {
    File::open(p)
}

fn is(mut f: &File, r: &Release) -> bool {
    let mut h = Sha256::new();
    f.metadata().is_ok_and(|m| m.len() == r.size)
        && std::io::copy(&mut f, &mut h).is_ok()
        && h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>().eq_ignore_ascii_case(&r.sha256)
}

fn told(e: &SourceError) -> String {
    match e.kind {
        ErrorKind::Offline => "No hay conexión.".into(),
        ErrorKind::Unavailable => "Todavía no hay ninguna versión publicada.".into(),
        _ => "GitHub no ha respondido bien. Se vuelve a probar en un rato.".into(),
    }
}
fn disk(e: std::io::Error) -> String {
    format!("No se ha podido guardar la descarga: {e}")
}

impl Inner {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set(&self, f: impl FnOnce(&mut Status)) {
        let s = {
            let mut l = self.lock();
            f(&mut l.status);
            l.status.clone()
        };
        (self.notify)(&s);
    }

    fn run(&self) {
        let mut next = Instant::now() + self.order.first;
        loop {
            let mut s = self.lock();
            loop {
                if s.stop {
                    return;
                }
                if s.asked || Instant::now() >= next {
                    break;
                }
                s = self.wake.wait_timeout(s, next - Instant::now()).unwrap_or_else(|e| e.into_inner()).0;
            }
            let asked = std::mem::take(&mut s.asked);
            let ready = matches!(s.status.phase, Phase::Ready | Phase::Installing);
            // Ya se sabe que la hay y se vuelve a pedir: es un sí a bajarla con datos.
            let anyway = asked && s.status.phase == Phase::Waiting;
            drop(s);
            next = Instant::now() + self.order.every;
            if ready || !(asked || (self.auto)()) {
                continue;
            }
            let r = self.look(anyway);
            if r.is_err() || self.lock().status.phase == Phase::Waiting {
                next = Instant::now() + self.order.after_error;
            }
            if let Err(message) = r {
                self.set(|s| *s = Status { phase: Phase::Error, message, current: s.current.clone(), ..Status::default() });
            }
        }
    }

    /// Mira si hay algo nuevo y lo deja descargado y comprobado.
    fn look(&self, anyway: bool) -> Result<(), String> {
        let o = &self.order;
        let key = o.key.as_ref().ok_or("Falta la clave de las actualizaciones.")?;
        self.set(|s| *s = Status { phase: Phase::Checking, current: s.current.clone(), ..Status::default() });
        let get = |name: &str| fetch(&*self.http, &Request::get(format!("{}/latest/download/{name}", o.source)));
        let text = get(o.names.card).map_err(|e| told(&e))?;
        let signature = get(o.names.signature).map_err(|e| told(&e))?;
        let r = Release::read(&text, &signature, key)?;
        if !r.newer_than(&o.now) {
            // Lo que quede es de una actualización ya hecha.
            let _ = fs::remove_dir_all(&o.work);
            self.set(|s| s.phase = Phase::Current);
            return Ok(());
        }
        if !o.installed {
            self.set(|s| (s.phase, s.version) = (Phase::Manual, r.version.clone()));
            return Ok(());
        }
        fs::create_dir_all(&o.work).map_err(disk)?;
        let file = o.work.join(o.names.setup);
        if !hold(&file).is_ok_and(|f| is(&f, &r)) {
            if !anyway && !(o.free)() {
                self.set(|s| (s.phase, s.version, s.total) = (Phase::Waiting, r.version.clone(), r.size));
                return Ok(());
            }
            self.set(|s| (s.phase, s.version, s.total) = (Phase::Downloading, r.version.clone(), r.size));
            self.download(&r, &file)?;
            if !hold(&file).is_ok_and(|f| is(&f, &r)) {
                let _ = fs::remove_file(&file);
                return Err("La descarga no coincide con lo publicado. Se vuelve a probar en un rato.".into());
            }
        }
        fs::write(o.work.join(o.names.card), &text).map_err(disk)?;
        fs::write(o.work.join(o.names.signature), &signature).map_err(disk)?;
        self.set(|s| (s.phase, s.version, s.done, s.total) = (Phase::Ready, r.version.clone(), r.size, r.size));
        Ok(())
    }

    /// Si se corta, sigue por donde iba.
    fn download(&self, r: &Release, file: &Path) -> Result<(), String> {
        let url = format!("{}/download/v{}/{}", self.order.source, r.version, self.order.names.setup);
        let mut out = File::create(file).map_err(disk)?;
        let (mut at, mut cuts, mut told_at) = (0u64, 0, Instant::now());
        let mut buf = vec![0; 128 << 10];
        while at < r.size {
            let mut q = Request::get(&url).timeout(Duration::from_secs(1800));
            if at > 0 {
                q = q.header("Range", format!("bytes={at}-"));
            }
            let got = self.http.open(&q).and_then(|a| check_status(a.status).map(|()| a));
            let before = at;
            match got {
                Ok(mut a) => {
                    if a.status != 206 && at > 0 {
                        at = 0;
                        out.seek(SeekFrom::Start(0)).map_err(disk)?;
                    }
                    while let Ok(n) = a.body.read(&mut buf) {
                        if n == 0 || self.lock().stop {
                            break;
                        }
                        out.write_all(&buf[..n]).map_err(disk)?;
                        at += n as u64;
                        if at > r.size {
                            return Err("La descarga es más grande de lo que dice su ficha.".into());
                        }
                        if told_at.elapsed() > Duration::from_millis(200) {
                            told_at = Instant::now();
                            self.set(|s| s.done = at);
                        }
                    }
                }
                Err(e) if matches!(e.kind, ErrorKind::Unavailable | ErrorKind::Fatal) => return Err(told(&e)),
                Err(e) if cuts + 1 >= CUTS => return Err(told(&e)),
                Err(_) => {}
            }
            if self.lock().stop {
                return Err("La app se cierra.".into());
            }
            if at < r.size {
                cuts = if at > before { 1 } else { cuts + 1 };
                if cuts >= CUTS {
                    return Err("La conexión se corta una y otra vez.".into());
                }
                std::thread::sleep(self.order.first.min(Duration::from_secs(1)) * cuts);
            }
        }
        out.sync_all().map_err(disk)
    }

    /// Comprueba otra vez la firma y el archivo, justo antes de usarlo.
    fn checked_setup(&self, s: &Status) -> Result<File, String> {
        let (o, gone) = (&self.order, "No hay ninguna versión lista.");
        let key = o.key.as_ref().filter(|_| s.phase == Phase::Ready).ok_or(gone)?;
        let read = |n: &str| fs::read(o.work.join(n)).map_err(|_| gone);
        let r = Release::read(&read(o.names.card)?, &read(o.names.signature)?, key)?;
        let f = hold(&o.work.join(o.names.setup)).map_err(|_| gone)?;
        if !r.newer_than(&o.now) || !is(&f, &r) {
            return Err("La descarga ha cambiado: no se instala.".into());
        }
        Ok(f)
    }
}

#[cfg(test)]
mod tests;
