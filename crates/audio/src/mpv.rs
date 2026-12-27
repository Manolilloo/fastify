//! Reproductor sobre libmpv, cargada al arrancar desde la carpeta de la app.
//! Todo el audio, también el del disco, entra por un protocolo propio (`mp://<token>`) que lee de la caché.

use crate::{
    cache::{AudioCache, Canceller},
    player::{Clock, Device, Media, MediaKind, Player, PlayerEvent},
};
use mp_core::{ErrorKind, SourceError};
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char, c_int, c_void},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    ptr,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread::JoinHandle,
};

type Handle = *mut c_void;
type OpenFn = unsafe extern "C" fn(*mut c_void, *mut c_char, *mut StreamInfo) -> c_int;

#[repr(C)]
struct StreamInfo {
    cookie: *mut c_void,
    read: Option<unsafe extern "C" fn(*mut c_void, *mut c_char, u64) -> i64>,
    seek: Option<unsafe extern "C" fn(*mut c_void, i64) -> i64>,
    size: Option<unsafe extern "C" fn(*mut c_void) -> i64>,
    close: Option<unsafe extern "C" fn(*mut c_void)>,
    cancel: Option<unsafe extern "C" fn(*mut c_void)>,
}
#[repr(C)]
struct Event {
    id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}
#[repr(C)]
struct StartFile {
    entry: i64,
}
#[repr(C)]
struct EndFile {
    reason: c_int,
    error: c_int,
    entry: i64,
}

const ERR_LOADING: c_int = -13;
const ERR_UNSUPPORTED: i64 = -18;
const ERR_GENERIC: i64 = -20;
const FORMAT_FLAG: c_int = 3;
const FORMAT_DOUBLE: c_int = 5;
const EV_SHUTDOWN: c_int = 1;
const EV_START_FILE: c_int = 6;
const EV_END_FILE: c_int = 7;
const EV_FILE_LOADED: c_int = 8;
const EV_SEEK: c_int = 20;
const EV_RESTART: c_int = 21;
const EV_PROPERTY: c_int = 22;
const END_EOF: c_int = 0;
const END_ERROR: c_int = 4;

macro_rules! api {
    ($($field:ident = $name:literal : fn($($t:ty),*) $(-> $r:ty)?;)*) => {
        struct Api { $($field: unsafe extern "C" fn($($t),*) $(-> $r)?,)* _lib: libloading::Library }
        impl Api {
            unsafe fn load(path: &Path) -> Result<Self, libloading::Error> {
                // SAFETY: el llamador garantiza que es libmpv; las firmas son las de client.h y stream_cb.h.
                unsafe {
                    let lib = libloading::Library::new(path)?;
                    Ok(Self { $($field: *lib.get(concat!($name, "\0").as_bytes())?,)* _lib: lib })
                }
            }
        }
    };
}
api! {
    create = "mpv_create": fn() -> Handle;
    initialize = "mpv_initialize": fn(Handle) -> c_int;
    destroy = "mpv_terminate_destroy": fn(Handle);
    set_option = "mpv_set_option_string": fn(Handle, *const c_char, *const c_char) -> c_int;
    set_property = "mpv_set_property_string": fn(Handle, *const c_char, *const c_char) -> c_int;
    get_string = "mpv_get_property_string": fn(Handle, *const c_char) -> *mut c_char;
    get_property = "mpv_get_property": fn(Handle, *const c_char, c_int, *mut c_void) -> c_int;
    free = "mpv_free": fn(*mut c_void);
    command = "mpv_command": fn(Handle, *mut *const c_char) -> c_int;
    observe = "mpv_observe_property": fn(Handle, u64, *const c_char, c_int) -> c_int;
    wait_event = "mpv_wait_event": fn(Handle, f64) -> *mut Event;
    wakeup = "mpv_wakeup": fn(Handle);
    error_string = "mpv_error_string": fn(c_int) -> *const c_char;
    add_protocol = "mpv_stream_cb_add_ro": fn(Handle, *const c_char, *mut c_void, OpenFn) -> c_int;
}

/// Lo que comparten el hilo de avisos, las llamadas de fuera y las lecturas de mpv.
struct Shared {
    api: Api,
    handle: Handle,
    cache: Arc<AudioCache>,
    media: Mutex<HashMap<u64, MediaKind>>,
    /// Lecturas que han fallado. Para mpv, un error a mitad es solo «fin del archivo».
    broken: Mutex<HashMap<u64, String>>,
    clock: Mutex<Clock>,
    /// Lo que quiere el usuario, para reponerlo si hace falta.
    next: Mutex<Option<u64>>,
    quit: AtomicBool,
}
// SAFETY: la API de libmpv se puede llamar desde cualquier hilo; `wait_event` solo lo llama uno.
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

pub struct Mpv {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Mpv {
    /// `silent` descarta el sonido sin tocar ningún dispositivo: para pruebas.
    pub fn new(dll: &Path, cache: Arc<AudioCache>, events: Sender<PlayerEvent>, silent: bool) -> Result<Self, SourceError> {
        let missing = |m: String| SourceError::new(ErrorKind::Missing, m);
        // SAFETY: la ruta la pone la app y apunta a la libmpv que comprobó el instalador.
        let api = unsafe { Api::load(dll) }.map_err(|e| missing(format!("no se puede cargar {}: {e}", dll.display())))?;
        // SAFETY: llamadas en el orden que pide client.h: crear, opciones, protocolo, iniciar.
        let shared = unsafe {
            let handle = (api.create)();
            if handle.is_null() {
                return Err(missing("libmpv no se ha podido crear".into()));
            }
            let options = [
                ("config", "no"),
                ("terminal", "no"),
                ("load-scripts", "no"),
                ("ytdl", "no"),
                ("osc", "no"),
                ("input-default-bindings", "no"),
                ("vid", "no"),
                ("sid", "no"),
                ("audio-display", "no"),
                ("vo", "null"),
                ("idle", "yes"),
                ("audio-client-name", "musicplayer-propio"),
                // La caché ya guarda la canción en disco: aquí basta con un colchón corto.
                ("cache", "yes"),
                ("demuxer-max-bytes", "6MiB"),
                ("demuxer-max-back-bytes", "2MiB"),
                ("demuxer-readahead-secs", "20"),
                ("cache-pause-wait", "0.3"),
                ("gapless-audio", "weak"),
                ("prefetch-playlist", "yes"),
                ("volume-max", "100"),
                // Si se queda sin salida de audio, la canción sigue en silencio hasta que aparezca otra.
                ("audio-fallback-to-null", "yes"),
                ("ao", if silent { "null" } else { "wasapi" }),
            ];
            for (k, v) in options {
                let r = (api.set_option)(handle, c(k).as_ptr(), c(v).as_ptr());
                if r < 0 && k != "osc" && k != "ytdl" && k != "load-scripts" {
                    // Otra compilación de libmpv puede no traer alguna opción: se sigue sin ella.
                    eprintln!("libmpv no acepta {k}={v}");
                }
            }
            Arc::new(Shared {
                api,
                handle,
                cache,
                media: Mutex::default(),
                broken: Mutex::default(),
                clock: Mutex::default(),
                next: Mutex::default(),
                quit: AtomicBool::new(false),
            })
        };
        // SAFETY: `shared` vive hasta después de `destroy`, que se llama en `drop`.
        unsafe {
            let s = &shared;
            let user = Arc::as_ptr(&shared) as *mut c_void;
            let ok =
                (s.api.add_protocol)(s.handle, c("mp").as_ptr(), user, open_stream) >= 0 && (s.api.initialize)(s.handle) >= 0;
            if !ok {
                (s.api.destroy)(s.handle);
                return Err(missing("libmpv no arranca".into()));
            }
            for (i, (name, f)) in
                [("pause", FORMAT_FLAG), ("paused-for-cache", FORMAT_FLAG), ("audio-device-list", 0)].into_iter().enumerate()
            {
                (s.api.observe)(s.handle, i as u64 + 1, c(name).as_ptr(), f);
            }
        }
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name("reproductor".into())
            .spawn(move || pump(&s, &events))
            .map_err(|e| SourceError::new(ErrorKind::Fatal, e.to_string()))?;
        Ok(Self { shared, thread: Some(thread) })
    }

    /// Salida de audio en uso: `wasapi`, o `null` si no hay ninguna.
    pub fn output(&self) -> Option<String> {
        self.shared.string("current-ao")
    }

    pub fn version(&self) -> Option<String> {
        self.shared.string("mpv-version")
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::Release);
        // SAFETY: el hilo de avisos sale antes de destruir; `destroy` cierra las lecturas pendientes.
        unsafe {
            (self.shared.api.wakeup)(self.shared.handle);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
            (self.shared.api.destroy)(self.shared.handle);
        }
    }
}

impl Shared {
    fn command(&self, args: &[&str]) -> c_int {
        let owned: Vec<CString> = args.iter().map(|a| c(a)).collect();
        let mut p: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).chain([ptr::null()]).collect();
        // SAFETY: lista de cadenas acabada en nulo, viva durante la llamada.
        unsafe { (self.api.command)(self.handle, p.as_mut_ptr()) }
    }
    fn set(&self, k: &str, v: &str) {
        // SAFETY: cadenas válidas durante la llamada.
        unsafe { (self.api.set_property)(self.handle, c(k).as_ptr(), c(v).as_ptr()) };
    }
    fn string(&self, k: &str) -> Option<String> {
        // SAFETY: mpv devuelve una cadena suya que hay que liberar con `mpv_free`.
        unsafe {
            let p = (self.api.get_string)(self.handle, c(k).as_ptr());
            if p.is_null() {
                return None;
            }
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            (self.api.free)(p.cast());
            Some(s)
        }
    }
    fn number(&self, k: &str) -> Option<f64> {
        let mut v = 0f64;
        // SAFETY: con FORMAT_DOUBLE, mpv escribe un f64.
        let r = unsafe { (self.api.get_property)(self.handle, c(k).as_ptr(), FORMAT_DOUBLE, (&raw mut v).cast()) };
        (r >= 0).then_some(v)
    }
    fn flag(&self, k: &str) -> bool {
        let mut v: c_int = 0;
        // SAFETY: con FORMAT_FLAG, mpv escribe un int.
        let r = unsafe { (self.api.get_property)(self.handle, c(k).as_ptr(), FORMAT_FLAG, (&raw mut v).cast()) };
        r >= 0 && v != 0
    }
    fn devices(&self) -> Vec<Device> {
        self.string("audio-device-list").map(|s| parse_devices(&s)).unwrap_or_default()
    }
    fn uri(&self, m: &Media) -> String {
        lock(&self.media).insert(m.token, m.kind.clone());
        format!("mp://{}", m.token)
    }
    fn sample(&self) -> Clock {
        let playing = !self.flag("pause") && !self.flag("paused-for-cache") && !self.flag("core-idle");
        let position = self.number("audio-pts").or_else(|| self.number("time-pos")).unwrap_or(0.0).max(0.0);
        Clock { position_ms: position * 1000.0, at_ms: Clock::now_ms(), rate: if playing { 1.0 } else { 0.0 } }
    }
}

/// `[{"name":"wasapi/{…}","description":"Altavoces"}]`, sin traer un lector de JSON solo para esto.
fn parse_devices(json: &str) -> Vec<Device> {
    let field = |o: &str, k: &str| {
        let rest = o.split_once(&format!("\"{k}\":\""))?.1;
        let (mut out, mut esc) = (String::new(), false);
        for ch in rest.chars() {
            match (esc, ch) {
                (true, 'n') => out.push('\n'),
                (true, x) => out.push(x),
                (false, '\\') => {
                    esc = true;
                    continue;
                }
                (false, '"') => return Some(out),
                (false, x) => out.push(x),
            }
            esc = false;
        }
        None
    };
    json.split("},")
        .filter_map(|o| Some(Device { id: field(o, "name")?, name: field(o, "description")? }))
        .filter(|d| d.id.starts_with("wasapi/"))
        .collect()
}

impl Player for Mpv {
    fn load(&self, m: &Media, start_ms: u32, paused: bool) {
        let s = &self.shared;
        *lock(&s.next) = None;
        let uri = s.uri(m);
        s.set("pause", if paused { "yes" } else { "no" });
        let start = format!("start={:.3}", start_ms as f64 / 1000.0);
        s.command(&["loadfile", &uri, "replace", "-1", &start]);
    }

    fn prepare(&self, next: Option<&Media>) {
        let s = &self.shared;
        let mut now = lock(&s.next);
        if *now == next.map(|m| m.token) {
            return;
        }
        // Quita todo menos lo que suena, y añade la nueva detrás.
        s.command(&["playlist-clear"]);
        *now = next.map(|m| m.token);
        if let Some(m) = next {
            let uri = s.uri(m);
            s.command(&["loadfile", &uri, "append", "-1", "start=0"]);
        }
    }

    fn pause(&self, paused: bool) {
        self.shared.set("pause", if paused { "yes" } else { "no" });
    }
    fn seek(&self, ms: u32) {
        self.shared.command(&["seek", &format!("{:.3}", ms as f64 / 1000.0), "absolute+exact"]);
    }
    fn volume(&self, v: f32) {
        self.shared.set("volume", &format!("{:.1}", v.clamp(0.0, 1.0) * 100.0));
    }
    fn stop(&self) {
        *lock(&self.shared.next) = None;
        self.shared.command(&["stop"]);
    }
    fn devices(&self) -> Vec<Device> {
        self.shared.devices()
    }
    fn set_device(&self, id: Option<&str>) {
        self.shared.set("audio-device", id.unwrap_or("auto"));
    }
    fn clock(&self) -> Clock {
        *lock(&self.shared.clock)
    }
}

fn pump(s: &Shared, out: &Sender<PlayerEvent>) {
    let mut entries: HashMap<i64, u64> = HashMap::new();
    let mut current: Option<u64> = None;
    let mut buffering = false;
    let mut devices = Vec::new();
    loop {
        let playing = lock(&s.clock).rate > 0.0;
        // En pausa no hay nada que mirar: se duerme hasta el próximo aviso.
        // SAFETY: solo este hilo llama a `wait_event`; el aviso vale hasta la llamada siguiente.
        let e = unsafe { &*(s.api.wait_event)(s.handle, if playing { 1.0 } else { -1.0 }) };
        if s.quit.load(Ordering::Acquire) {
            return;
        }
        let mut force = false;
        match e.id {
            EV_SHUTDOWN => {
                let _ = out.send(PlayerEvent::Dead);
                return;
            }
            EV_START_FILE => {
                // SAFETY: el dato de este aviso es un StartFile.
                let entry = unsafe { (*e.data.cast::<StartFile>()).entry };
                if let Some(t) = s.string("path").and_then(|p| p.strip_prefix("mp://")?.parse().ok()) {
                    entries.insert(entry, t);
                    let mut next = lock(&s.next);
                    if *next == Some(t) {
                        *next = None;
                    }
                }
            }
            EV_FILE_LOADED => {
                let token = s.string("path").and_then(|p| p.strip_prefix("mp://")?.parse().ok());
                current = token;
                if let Some(token) = token {
                    let duration_ms = s.number("duration").filter(|d| *d > 0.0).map(|d| (d * 1000.0) as u32);
                    let _ = out.send(PlayerEvent::Started { token, duration_ms });
                }
                force = true;
            }
            EV_END_FILE => {
                // SAFETY: el dato de este aviso es un EndFile.
                let end = unsafe { &*e.data.cast::<EndFile>() };
                if let Some(token) = entries.remove(&end.entry) {
                    let broken = lock(&s.broken).remove(&token);
                    lock(&s.media).remove(&token);
                    current = current.filter(|c| *c != token);
                    let ev = match (end.reason, broken) {
                        (END_EOF | END_ERROR, Some(message)) => Some(PlayerEvent::Failed { token, message }),
                        (END_EOF, None) => Some(PlayerEvent::Finished { token }),
                        (END_ERROR, None) => {
                            // SAFETY: cadena estática de mpv.
                            let m = unsafe { CStr::from_ptr((s.api.error_string)(end.error)) }.to_string_lossy().into_owned();
                            Some(PlayerEvent::Failed { token, message: m })
                        }
                        _ => None,
                    };
                    if let Some(ev) = ev {
                        let _ = out.send(ev);
                    }
                }
                force = true;
            }
            EV_SEEK | EV_RESTART => force = true,
            EV_PROPERTY if e.userdata == 3 => {
                let now = s.devices();
                if now != devices {
                    // Se había quedado sin salida y ahora hay: se vuelve a abrir.
                    if !devices.is_empty() && s.string("current-ao").as_deref() == Some("null") && !now.is_empty() {
                        s.command(&["ao-reload"]);
                    }
                    devices = now.clone();
                    let _ = out.send(PlayerEvent::Devices(now));
                }
            }
            _ => {}
        }
        let b = current.is_some() && s.flag("paused-for-cache");
        if b != buffering {
            buffering = b;
            let _ = out.send(PlayerEvent::Buffering(b));
        }
        let now = if current.is_some() { s.sample() } else { Clock { at_ms: Clock::now_ms(), ..Default::default() } };
        let mut last = lock(&s.clock);
        // Solo se avisa si quien calcule por su cuenta se habría desviado.
        let drift = (last.at(now.at_ms) - now.position_ms).abs();
        if force || now.rate != last.rate || drift > 25.0 {
            *last = now;
            drop(last);
            let _ = out.send(PlayerEvent::Clock(now));
        }
    }
}

// ---- protocolo mp:// ----

trait Source: Read + Seek + Send {}
impl<T: Read + Seek + Send> Source for T {}

struct Stream {
    source: Mutex<Box<dyn Source>>,
    size: Box<dyn Fn() -> i64 + Send + Sync>,
    cancel: Option<Canceller>,
    token: u64,
    shared: *const Shared,
}

impl Stream {
    fn failed(&self, e: &std::io::Error) {
        if e.kind() != std::io::ErrorKind::Interrupted {
            // SAFETY: `Shared` sobrevive a todas las lecturas: mpv las cierra en `destroy`.
            lock(unsafe { &(*self.shared).broken }).entry(self.token).or_insert_with(|| e.to_string());
        }
    }
}

unsafe extern "C" fn open_stream(user: *mut c_void, uri: *mut c_char, info: *mut StreamInfo) -> c_int {
    // SAFETY: `user` es el Shared que se registró; `uri` e `info` son válidos durante la llamada.
    unsafe {
        let shared = user as *const Shared;
        let s = &*shared;
        let Some(token) = CStr::from_ptr(uri).to_str().ok().and_then(|u| u.strip_prefix("mp://")?.parse::<u64>().ok()) else {
            return ERR_LOADING;
        };
        let Some(kind) = lock(&s.media).get(&token).cloned() else { return ERR_LOADING };
        let stream = match kind {
            MediaKind::Cached(id) => {
                let r = s.cache.open(&id);
                let cancel = r.canceller();
                let sized = s.cache.open(&id);
                // El tamaño puede tardar: se cancela igual que una lectura.
                let stop = sized.canceller();
                Stream {
                    source: Mutex::new(Box::new(r)),
                    size: Box::new(move || {
                        let _keep = &stop;
                        sized.size().map_or(ERR_UNSUPPORTED, |s| s as i64)
                    }),
                    cancel: Some(cancel),
                    token,
                    shared,
                }
            }
            MediaKind::File(p) => match File::open(&p).and_then(|f| Ok((f.metadata()?.len(), f))) {
                Ok((n, f)) => {
                    Stream { source: Mutex::new(Box::new(f)), size: Box::new(move || n as i64), cancel: None, token, shared }
                }
                Err(e) => {
                    lock(&s.broken).insert(token, format!("no se puede abrir el archivo: {e}"));
                    return ERR_LOADING;
                }
            },
        };
        *info = StreamInfo {
            cookie: Box::into_raw(Box::new(stream)).cast(),
            read: Some(read_stream),
            seek: Some(seek_stream),
            size: Some(size_stream),
            close: Some(close_stream),
            cancel: Some(cancel_stream),
        };
        0
    }
}

// SAFETY de las cinco siguientes: `cookie` es el Stream creado en `open_stream` y mpv no lo usa tras cerrar.
unsafe extern "C" fn read_stream(cookie: *mut c_void, buf: *mut c_char, n: u64) -> i64 {
    let s = unsafe { &*cookie.cast::<Stream>() };
    let b = unsafe { std::slice::from_raw_parts_mut(buf.cast::<u8>(), n.min(1 << 30) as usize) };
    match lock(&s.source).read(b) {
        Ok(n) => n as i64,
        Err(e) => {
            s.failed(&e);
            -1
        }
    }
}
unsafe extern "C" fn seek_stream(cookie: *mut c_void, at: i64) -> i64 {
    let s = unsafe { &*cookie.cast::<Stream>() };
    let Ok(at) = u64::try_from(at) else { return ERR_GENERIC };
    lock(&s.source).seek(SeekFrom::Start(at)).map_or(ERR_GENERIC, |p| p as i64)
}
unsafe extern "C" fn size_stream(cookie: *mut c_void) -> i64 {
    (unsafe { &*cookie.cast::<Stream>() }.size)()
}
unsafe extern "C" fn close_stream(cookie: *mut c_void) {
    drop(unsafe { Box::from_raw(cookie.cast::<Stream>()) });
}
unsafe extern "C" fn cancel_stream(cookie: *mut c_void) {
    if let Some(c) = &unsafe { &*cookie.cast::<Stream>() }.cancel {
        c.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_list() {
        let j = r#"[{"name":"auto","description":"Autoselect device"},{"name":"wasapi/{0.0.0.00000000}.{ab-1}","description":"Altavoces (\"Realtek\" {x})"},{"name":"openal","description":"Default (openal)"}]"#;
        assert_eq!(
            parse_devices(j),
            [Device { id: "wasapi/{0.0.0.00000000}.{ab-1}".into(), name: "Altavoces (\"Realtek\" {x})".into() }]
        );
        assert!(parse_devices("").is_empty());
    }
}
