//! Reproductor sobre libmpv, cargada al arrancar desde la carpeta de la app.
//! Todo el audio, también el del disco, entra por un protocolo propio (`mp://<token>`) que lee de la caché.

use crate::{
    cache::{AudioCache, Canceller},
    eq::{self, Gains},
    loud::{self, Book, Loud},
    player::{Clock, Device, Listener, Media, MediaKind, Player, PlayerEvent, Sound},
    spatial::{Spatial, spatial},
    surround::Surround,
};
use mp_core::{ErrorKind, SourceError};
use std::{
    collections::HashMap,
    ffi::{CStr, CString, c_char, c_int, c_void},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    ptr,
    sync::{
        Arc, Mutex, MutexGuard, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread::JoinHandle,
    time::Duration,
};

pub(crate) type Handle = *mut c_void;
pub(crate) type OpenFn = unsafe extern "C" fn(*mut c_void, *mut c_char, *mut StreamInfo) -> c_int;

#[repr(C)]
pub(crate) struct StreamInfo {
    cookie: *mut c_void,
    read: Option<unsafe extern "C" fn(*mut c_void, *mut c_char, u64) -> i64>,
    seek: Option<unsafe extern "C" fn(*mut c_void, i64) -> i64>,
    size: Option<unsafe extern "C" fn(*mut c_void) -> i64>,
    close: Option<unsafe extern "C" fn(*mut c_void)>,
    cancel: Option<unsafe extern "C" fn(*mut c_void)>,
}
#[repr(C)]
pub(crate) struct Event {
    pub(crate) id: c_int,
    error: c_int,
    userdata: u64,
    data: *mut c_void,
}
#[repr(C)]
struct HookEvent {
    name: *const c_char,
    id: u64,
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
const EV_AUDIO_RECONFIG: c_int = 18;
const EV_SEEK: c_int = 20;
const EV_RESTART: c_int = 21;
const EV_PROPERTY: c_int = 22;
const EV_HOOK: c_int = 25;
/// Antes de abrir una canción.
const BEFORE: u64 = 0;
/// Con ella abierta, pero sin descodificar.
const OPENED: u64 = 1;
/// Lo que se espera a saber qué lleva un archivo.
const PROBE: Duration = Duration::from_secs(2);
const END_EOF: c_int = 0;
const END_ERROR: c_int = 4;
/// Pasos que se espera con el ecualizador recién puesto.
const EQ_SETTLE: u32 = 50;
/// Entre paso y paso del ecualizador.
const EQ_PACE: Duration = Duration::from_millis(5);
/// Cada cuánto se mira si ya ha llegado entera la canción que falta por medir.
const LOOK: Duration = Duration::from_millis(250);

macro_rules! api {
    ($($field:ident = $name:literal : fn($($t:ty),*) $(-> $r:ty)?;)*) => {
        pub(crate) struct Api { $(pub(crate) $field: unsafe extern "C" fn($($t),*) $(-> $r)?,)* _lib: libloading::Library }
        impl Api {
            pub(crate) unsafe fn load(path: &Path) -> Result<Self, libloading::Error> {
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
    hook_add = "mpv_hook_add": fn(Handle, u64, *const c_char, c_int) -> c_int;
    hook_continue = "mpv_hook_continue": fn(Handle, u64) -> c_int;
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
    eq: Mutex<Equalizer>,
    /// Los archivos con Dolby Atmos, sin tocar hacia el equipo.
    direct: AtomicBool,
    surround: Mutex<Surround>,
    /// Suena por Windows: solo entonces importa si le pone sonido espacial.
    windows: bool,
    /// Todas igual de fuertes, y lo que ya se ha medido.
    even: AtomicBool,
    book: OnceLock<Arc<dyn Book>>,
    dll: PathBuf,
    /// El volumen que quiere el usuario y cuánto es el máximo.
    level: Mutex<(f32, f32)>,
    /// Un filtro más, al final: para medir.
    #[cfg(test)]
    tail: Mutex<Option<String>>,
}

/// Dónde están los filtros y a dónde van.
#[derive(Default)]
struct Equalizer {
    /// `None`: fuera de la cadena.
    now: Option<Gains>,
    target: Option<Gains>,
    /// El que parte el sonido en trozos está puesto. Guarda unas muestras: solo se quita donde ya hay un corte.
    cut: bool,
    /// Con qué valores se puso la cadena: con ellos vuelve si mpv la rehace por su cuenta.
    base: Option<Gains>,
    /// Lo que suena va directo al equipo: sin filtros, que no lo entenderían.
    bypass: bool,
    /// El sonido envolvente, listo para poner, y el que hay puesto.
    round: Option<String>,
    put: Option<String>,
    /// Lo que se sube o baja esta canción, en dB, y con cuánto se puso la cadena. `None`: no se iguala.
    norm: Option<f64>,
    norm_put: Option<f64>,
    /// Lo que suena ya trae más de dos canales: no hay nada que repartir.
    many: bool,
    /// Pasos que faltan para empezar a moverlos.
    wait: u32,
    /// Hay un hilo moviéndolos.
    moving: bool,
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

/// A dónde va el sonido.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    /// Por Windows, en modo compartido.
    Windows,
    /// Por Android.
    Android,
    /// Se descarta sin tocar ningún dispositivo.
    Silent,
    /// A un WAV, tan deprisa como se pueda. Para medir.
    File(String),
}

impl Output {
    fn driver(&self) -> &str {
        match self {
            Self::Windows => "wasapi",
            Self::Android => "audiotrack,aaudio,opensles",
            Self::Silent => "null",
            Self::File(_) => "pcm",
        }
    }
    fn file(&self) -> &str {
        if let Self::File(f) = self { f } else { "" }
    }
}

pub struct Mpv {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    /// El último que movió el ecualizador: hay que esperarlo antes de cerrar mpv.
    eq_thread: Mutex<Option<JoinHandle<()>>>,
    /// A quién decirle que mida una canción, y el que las mide.
    scale: Mutex<Option<Sender<u64>>>,
    scale_thread: Mutex<Option<JoinHandle<()>>>,
}

impl Mpv {
    pub fn new(dll: &Path, cache: Arc<AudioCache>, events: Listener, out: Output) -> Result<Self, SourceError> {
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
                // Son para ver vídeo y cada uno gasta un hilo y memoria.
                ("load-stats-overlay", "no"),
                ("load-console", "no"),
                ("load-commands", "no"),
                ("load-auto-profiles", "no"),
                ("load-select", "no"),
                ("load-context-menu", "no"),
                ("load-positioning", "no"),
                ("ytdl", "no"),
                ("osc", "no"),
                ("input-default-bindings", "no"),
                ("vid", "no"),
                ("sid", "no"),
                ("audio-display", "no"),
                ("vo", "null"),
                ("idle", "yes"),
                ("audio-client-name", "Fastify"),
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
                ("ao", out.driver()),
                ("ao-pcm-file", out.file()),
            ];
            for (k, v) in options.into_iter().filter(|o| !o.1.is_empty()) {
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
                eq: Mutex::default(),
                direct: AtomicBool::new(false),
                surround: Mutex::default(),
                windows: out == Output::Windows,
                even: AtomicBool::new(false),
                book: OnceLock::new(),
                dll: dll.into(),
                level: Mutex::new((1.0, 1.0)),
                #[cfg(test)]
                tail: Mutex::default(),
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
            // Justo antes de abrir cada canción, con la anterior ya fuera: su cadena nace con los valores de ahora.
            (s.api.hook_add)(s.handle, BEFORE, c("on_load").as_ptr(), 0);
            (s.api.hook_add)(s.handle, OPENED, c("on_preloaded").as_ptr(), 0);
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
        Ok(Self {
            shared,
            thread: Some(thread),
            eq_thread: Mutex::default(),
            scale: Mutex::default(),
            scale_thread: Mutex::default(),
        })
    }

    /// Que se mida, si hace falta.
    fn weigh(&self, token: u64) {
        if let Some(tx) = lock(&self.scale).as_ref().filter(|_| self.shared.even.load(Ordering::Acquire)) {
            let _ = tx.send(token);
        }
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
            drop(lock(&self.scale).take());
            let others = [&self.eq_thread, &self.scale_thread].map(|t| lock(t).take());
            for t in [self.thread.take()].into_iter().chain(others).flatten() {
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
    /// Lo que suena, según el archivo abierto y la salida que hay de verdad.
    fn sound(&self) -> Option<Sound> {
        let track = |k: &str| self.string(&format!("current-tracks/audio/{k}"));
        let direct = self.goes_direct();
        let silent = self.string("current-ao").as_deref() == Some("null");
        Some(Sound {
            codec: track("codec")?,
            channels: self.number("current-tracks/audio/demux-channel-count").unwrap_or(0.0) as u32,
            layout: track("demux-channels").unwrap_or_default(),
            atmos: track("codec-profile").is_some_and(|p| is_atmos(&p)),
            direct,
            out_channels: self.number("audio-out-params/channel-count").map(|n| n as u32).filter(|_| !direct && !silent),
        })
    }
    fn goes_direct(&self) -> bool {
        self.string("audio-out-params/format").is_some_and(|f| f.starts_with("spdif"))
    }

    /// Vuelve a leer desde donde está sonando.
    fn again(&self) {
        let at = self.number("time-pos").unwrap_or(0.0).max(0.0);
        self.command(&["seek", &format!("{at:.3}"), "absolute+exact"]);
    }
    /// Con la canción abierta y antes de descodificar: es cuando se decide si va sin tocar.
    fn opened(&self) {
        // La portada de dentro del archivo también cuenta como pista: hay que buscar la de sonido.
        let track = |i: u32, k: &str| self.string(&format!("track-list/{i}/{k}"));
        let count = self.number("track-list/count").unwrap_or(0.0) as u32;
        let audio = (0..count).find(|&i| track(i, "type").as_deref() == Some("audio"));
        let channels = audio.and_then(|i| self.number(&format!("track-list/{i}/demux-channel-count")));
        if channels.is_some_and(|n| n > 2.0) {
            let mut e = lock(&self.eq);
            e.many = true;
            if e.put.is_some() {
                self.chain(&mut e);
            }
        }
        if !self.direct.load(Ordering::Acquire) {
            return;
        }
        let token = self.string("path").and_then(|p| p.strip_prefix("mp://")?.parse::<u64>().ok());
        let file = match token.and_then(|t| lock(&self.media).get(&t).cloned()) {
            Some(MediaKind::File(p)) => p,
            _ => return,
        };
        let codec = audio.and_then(|i| track(i, "codec"));
        if !matches!(codec.as_deref(), Some("eac3" | "truehd")) || !self.profile(&file).is_some_and(|p| is_atmos(&p)) {
            return;
        }
        let mut e = lock(&self.eq);
        e.bypass = true;
        self.chain(&mut e);
        // Solo para este archivo. Si el equipo no lo acepta, `reconfigured` lo devuelve a lo normal.
        self.set("file-local-options/audio-spdif", "eac3,truehd");
    }

    /// Un `.m4a` o un `.mka` no dicen si llevan Atmos hasta que se descodifica un trozo. Se hace aparte y sin sonido:
    /// cambiar de idea con la canción ya empezada se comería el principio.
    fn profile(&self, file: &str) -> Option<String> {
        // SAFETY: otra libmpv, solo para esto: se crea, se usa y se destruye aquí.
        unsafe {
            let h = (self.api.create)();
            if h.is_null() {
                return None;
            }
            for (k, v) in
                [("config", "no"), ("load-scripts", "no"), ("ytdl", "no"), ("vid", "no"), ("ao", "null"), ("volume", "0")]
            {
                (self.api.set_option)(h, c(k).as_ptr(), c(v).as_ptr());
            }
            let mut found = None;
            if (self.api.initialize)(h) >= 0 {
                let args = [c("loadfile"), c(file)];
                let mut p = [args[0].as_ptr(), args[1].as_ptr(), ptr::null()];
                (self.api.command)(h, p.as_mut_ptr());
                let from = std::time::Instant::now();
                while from.elapsed() < PROBE && !self.quit.load(Ordering::Acquire) {
                    let id = (*(self.api.wait_event)(h, 0.1)).id;
                    if id == EV_RESTART {
                        let s = (self.api.get_string)(h, c("current-tracks/audio/codec-profile").as_ptr());
                        if !s.is_null() {
                            found = Some(CStr::from_ptr(s).to_string_lossy().into_owned());
                            (self.api.free)(s.cast());
                        }
                    }
                    if matches!(id, EV_RESTART | EV_END_FILE | EV_SHUTDOWN) {
                        break;
                    }
                }
            }
            (self.api.destroy)(h);
            found
        }
    }

    fn sample(&self) -> Clock {
        let playing = !self.flag("pause") && !self.flag("paused-for-cache") && !self.flag("core-idle");
        let position = self.number("audio-pts").or_else(|| self.number("time-pos")).unwrap_or(0.0).max(0.0);
        Clock { position_ms: position * 1000.0, at_ms: Clock::now_ms(), rate: if playing { 1.0 } else { 0.0 } }
    }
}

/// Lo pone FFmpeg al leer la marca del propio archivo: «Dolby TrueHD + Dolby Atmos», «Dolby Digital Plus + Dolby Atmos».
fn is_atmos(profile: &str) -> bool {
    profile.contains("Dolby Atmos")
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

// El ecualizador. Con su cerrojo cogido se habla con mpv: así ninguna canción empieza con valores a medio poner.
impl Shared {
    fn chain(&self, e: &mut Equalizer) {
        if e.bypass {
            (e.cut, e.base, e.put, e.norm_put) = (false, None, None, None);
            self.set("af", "");
            return;
        }
        e.cut |= e.now.is_some();
        e.put = e.round.clone().filter(|_| !e.many);
        let parts = [e.cut.then(|| eq::CUT.to_string()), e.now.map(|g| g.chain()), e.norm.map(loud::chain), e.put.clone()];
        let af: Vec<String> = parts.into_iter().flatten().collect();
        #[cfg(test)]
        let af: Vec<String> = af.into_iter().chain(lock(&self.tail).clone()).collect();
        self.set("af", &af.join(","));
        (e.base, e.norm_put) = (e.now, e.norm);
    }

    /// Pone la cadena con los valores de ahora si nació con otros. Se oye si está sonando: solo cuando ya hay un corte.
    fn refresh(&self) {
        let mut e = lock(&self.eq);
        let round = e.round.as_ref().filter(|_| !e.many) != e.put.as_ref();
        let norm = e.norm != e.norm_put && !e.bypass;
        if e.now != e.base || e.cut && e.now.is_none() || round && !e.bypass || norm {
            e.cut = false;
            self.chain(&mut e);
        }
    }

    /// Prepara el sonido envolvente para la salida de ahora. Se mira en cada canción: Windows no avisa si lo cambian.
    fn place(&self) {
        let s = *lock(&self.surround);
        let device = self.string("audio-device").filter(|d| d != "auto");
        // Preguntar a Windows cuesta un poco: solo si va a servir.
        let by = if s != Surround::Off && self.windows { spatial(device.as_deref()) } else { Spatial::Off };
        lock(&self.eq).round = s.chain(by);
    }
    fn level(&self) {
        let (v, max) = *lock(&self.level);
        self.set("volume", &format!("{:.2}", (v * max).clamp(0.0, 1.0) * 100.0));
    }

    /// El de lo que mpv está abriendo o tocando.
    fn token(&self) -> Option<u64> {
        self.string("path")?.strip_prefix("mp://")?.parse().ok()
    }
    /// Cuánto se sube o baja la canción que entra. Si aún no se ha medido, como una corriente.
    fn norm(&self, token: Option<u64>) -> Option<f64> {
        let book = self.book.get().filter(|_| self.even.load(Ordering::Acquire))?;
        let kind = token.and_then(|t| lock(&self.media).get(&t).cloned())?;
        Some(book.read(kind.key()).map_or(loud::USUAL, |l| l.gain()))
    }
    /// Ya se sabe lo fuerte que es: si está sonando, llega a su sitio poco a poco.
    fn slide(&self, token: u64, to: f64) {
        let mut e = lock(&self.eq);
        // Todavía no ha entrado, o ya ha salido: lo lee al entrar.
        if self.token() != Some(token) || e.bypass {
            return;
        }
        let Some(from) = e.norm.replace(to).filter(|f| (f - to).abs() > 0.05) else { return };
        if self.command(&["af-command", loud::LABEL, "volume", &loud::slide(from, to), "volume@n"]) < 0 {
            self.chain(&mut e);
        }
    }

    /// De qué largo son los trozos.
    fn cut(&self, n: &str) {
        self.command(&["af-command", "cut", "n", n]);
    }

    fn send(&self, from: &Gains, g: &Gains) -> bool {
        let cmd = |what: &str, v: &str, to: &str| self.command(&["af-command", eq::LABEL, what, v, to]) >= 0;
        for (i, b) in g.bands.iter().enumerate() {
            cmd("gain", &format!("{b:.4}"), &format!("equalizer@b{i}"));
        }
        cmd("volume", &eq::glide(from.volume, g.volume), "volume@pre")
    }

    /// Un paso. `false`: ya ha llegado.
    fn move_eq(&self) -> bool {
        let mut e = lock(&self.eq);
        if e.bypass || self.flag("idle-active") {
            // No suena nada, o nada que se pueda cambiar: se pone directamente.
            e.now = e.target;
            e.cut = false;
            self.chain(&mut e);
        }
        if e.now == e.target {
            e.moving = false;
            self.cut(eq::STILL);
            return false;
        }
        if e.wait > 0 {
            e.wait -= 1;
            if e.wait == EQ_SETTLE / 2 {
                self.cut(eq::MOVING);
            }
            return true;
        }
        match e.now {
            None => {
                e.now = Some(Gains::default());
                self.chain(&mut e);
                // Los primeros trozos aún pasan de golpe: planos, no se notan.
                e.wait = EQ_SETTLE;
            }
            Some(g) if e.target.is_none() && g == Gains::default() => {
                e.now = None;
                self.chain(&mut e);
            }
            Some(from) => {
                let g = from.step(e.target.unwrap_or_default());
                e.now = Some(g);
                if !self.send(&from, &g) {
                    // Aún no ha pasado sonido por ella: se pone otra.
                    self.chain(&mut e);
                }
            }
        }
        true
    }

    /// mpv ha rehecho la salida o los filtros. Si la cadena sigue viva, repetir los valores no cambia nada.
    fn reconfigured(&self) {
        let mut e = lock(&self.eq);
        let spdif = |k: &str| self.string(k).map(|f| f.starts_with("spdif"));
        match (spdif("audio-params/format"), spdif("audio-out-params/format")) {
            // El equipo no lo acepta. mpv vuelve entonces a descodificar, pero se queda esperando: un salto al mismo sitio
            // lo pone en marcha.
            (Some(true), None) => {
                e.bypass = false;
                self.chain(&mut e);
                self.again();
                return;
            }
            // Ha cambiado de salida y esta sí lo acepta, o al revés.
            (Some(now), Some(_)) if now != e.bypass => {
                e.bypass = now;
                self.chain(&mut e);
                return;
            }
            _ if e.bypass => return,
            _ => {}
        }
        if let Some(g) = e.now.filter(|_| e.now != e.base)
            && !self.send(&g, &g)
        {
            self.chain(&mut e);
        }
        if let Some(n) = e.norm.filter(|_| e.norm != e.norm_put) {
            self.command(&["af-command", loud::LABEL, "volume", &loud::slide(n, n), "volume@n"]);
        }
    }
}

impl MediaKind {
    /// Con qué nombre se apunta lo que se sabe de ella.
    fn key(&self) -> &str {
        match self {
            Self::Cached(id) | Self::File(id) => id,
            #[cfg(test)]
            Self::Paced(p, _) => p,
        }
    }
}

/// Mide las canciones que entran, de una en una y en cuanto están enteras en el disco.
fn weigh(s: &Shared, rx: &Receiver<u64>) {
    let mut waiting: Vec<u64> = Vec::new();
    loop {
        let got = if waiting.is_empty() { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(LOOK) };
        match got {
            Ok(t) => {
                // La que suena y la siguiente: las demás ya no importan.
                waiting.retain(|w| *w != t);
                waiting.push(t);
                let old = waiting.len().saturating_sub(2);
                waiting.drain(..old);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let Some(book) = s.book.get() else { return };
        let stop = || s.quit.load(Ordering::Acquire);
        waiting.retain(|t| {
            let Some(kind) = lock(&s.media).get(t).cloned().filter(|_| !stop()) else { return false };
            let key = kind.key();
            let known = book.read(key).or_else(|| {
                let file = if let MediaKind::Cached(id) = &kind { s.cache.file(id)? } else { PathBuf::from(key) };
                match loud::measure(&s.dll, &file, &stop) {
                    Some(l) => book.write(key, l),
                    // Un silencio, o no se puede leer: se queda como está.
                    None => return Some(Loud { lufs: f64::NEG_INFINITY, peak: 0.0 }),
                }
                book.read(key)
            });
            let Some(l) = known else { return true };
            s.slide(*t, l.gain());
            false
        });
    }
}

impl Player for Mpv {
    fn load(&self, m: &Media, start_ms: u32, paused: bool) {
        let s = &self.shared;
        *lock(&s.next) = None;
        let uri = s.uri(m);
        s.set("pause", if paused { "yes" } else { "no" });
        let start = format!("start={:.3}", start_ms as f64 / 1000.0);
        s.command(&["loadfile", &uri, "replace", "-1", &start]);
        self.weigh(m.token);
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
            self.weigh(m.token);
        }
    }

    fn pause(&self, paused: bool) {
        self.shared.set("pause", if paused { "yes" } else { "no" });
    }
    fn seek(&self, ms: u32) {
        self.shared.refresh();
        self.shared.command(&["seek", &format!("{:.3}", ms as f64 / 1000.0), "absolute+exact"]);
    }
    fn volume(&self, v: f32) {
        lock(&self.shared.level).0 = v.clamp(0.0, 1.0);
        self.shared.level();
    }
    fn ceiling(&self, max: f32) {
        lock(&self.shared.level).1 = max.clamp(0.0, 1.0);
        self.shared.level();
    }
    fn book(&self, b: Arc<dyn Book>) {
        if self.shared.book.set(b).is_err() {
            return;
        }
        let (tx, rx) = channel();
        let s = self.shared.clone();
        if let Ok(t) = std::thread::Builder::new().name("nivel".into()).spawn(move || weigh(&s, &rx)) {
            (*lock(&self.scale), *lock(&self.scale_thread)) = (Some(tx), Some(t));
        }
    }
    fn even(&self, on: bool) {
        let s = &self.shared;
        if s.even.swap(on, Ordering::AcqRel) == on {
            return;
        }
        let token = s.token();
        {
            let mut e = lock(&s.eq);
            e.norm = s.norm(token);
        }
        s.refresh();
        if let Some(t) = token {
            self.weigh(t);
        }
    }
    fn surround(&self, s: Surround) {
        if std::mem::replace(&mut *lock(&self.shared.surround), s) != s {
            self.shared.place();
            self.shared.refresh();
        }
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
        self.shared.place();
        self.shared.refresh();
    }
    fn equalizer(&self, g: Option<Gains>) {
        let mut e = lock(&self.shared.eq);
        e.target = g;
        if e.moving || e.now == g {
            return;
        }
        let s = self.shared.clone();
        let run = move || {
            while !s.quit.load(Ordering::Acquire) && s.move_eq() {
                std::thread::sleep(EQ_PACE);
            }
        };
        let r = std::thread::Builder::new().name("ecualizador".into()).spawn(run);
        e.moving = r.is_ok();
        if e.now.is_some() {
            self.shared.cut(eq::MOVING);
        }
        if let Ok(t) = r {
            *lock(&self.eq_thread) = Some(t);
        }
    }
    fn direct(&self, on: bool) {
        self.shared.direct.store(on, Ordering::Release);
    }
    fn sound(&self) -> Option<Sound> {
        self.shared.sound()
    }
    fn clock(&self) -> Clock {
        *lock(&self.shared.clock)
    }
}

fn pump(s: &Shared, out: &Listener) {
    let mut entries: HashMap<i64, u64> = HashMap::new();
    let mut current: Option<u64> = None;
    let mut buffering = false;
    let mut devices = Vec::new();
    let mut sound = None;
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
                out(PlayerEvent::Dead { message: "el motor de sonido se ha cerrado".into() });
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
                    out(PlayerEvent::Started { token, duration_ms });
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
                        out(ev);
                    }
                }
                force = true;
            }
            EV_HOOK => {
                // SAFETY: el dato de este aviso es un HookEvent; mpv espera a que se le conteste.
                let id = unsafe { (*e.data.cast::<HookEvent>()).id };
                if e.userdata == OPENED {
                    s.opened();
                } else {
                    {
                        let mut e = lock(&s.eq);
                        // Con el cerrojo cogido: si se acaba de medir, o se lee aquí o lo pone quien la midió.
                        let norm = s.norm(s.token());
                        (e.bypass, e.many, e.norm) = (false, false, norm);
                    }
                    s.place();
                    s.refresh();
                }
                // SAFETY: se contesta una vez a cada aviso.
                unsafe { (s.api.hook_continue)(s.handle, id) };
            }
            EV_AUDIO_RECONFIG => {
                s.reconfigured();
                let now = s.sound();
                // A medio cambiar aún no hay salida: el aviso bueno es el siguiente.
                if now != sound {
                    sound = now;
                    out(PlayerEvent::Sound);
                }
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
                    out(PlayerEvent::Devices(now));
                }
            }
            _ => {}
        }
        let b = current.is_some() && s.flag("paused-for-cache");
        if b != buffering {
            buffering = b;
            out(PlayerEvent::Buffering(b));
        }
        let now = if current.is_some() { s.sample() } else { Clock { at_ms: Clock::now_ms(), ..Default::default() } };
        let mut last = lock(&s.clock);
        // Solo se avisa si quien calcule por su cuenta se habría desviado.
        let drift = (last.at(now.at_ms) - now.position_ms).abs();
        if force || now.rate != last.rate || drift > 25.0 {
            *last = now;
            drop(last);
            out(PlayerEvent::Clock(now));
        }
    }
}

// ---- protocolo mp:// ----

trait Source: Read + Seek + Send {}
impl<T: Read + Seek + Send> Source for T {}

struct Stream {
    source: Mutex<Box<dyn Source>>,
    size: Box<dyn Fn() -> i64 + Send + Sync>,
    cancel: Vec<Canceller>,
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
                let (r, sized) = (s.cache.open(&id), s.cache.open(&id));
                Stream {
                    // Preguntar el tamaño también puede tener que esperar, así que se cancela igual.
                    cancel: vec![r.canceller(), sized.canceller()],
                    source: Mutex::new(Box::new(r)),
                    size: Box::new(move || sized.size().map_or(ERR_UNSUPPORTED, |s| s as i64)),
                    token,
                    shared,
                }
            }
            #[cfg(test)]
            MediaKind::Paced(p, rate) => {
                let n = std::fs::metadata(&p).map_or(0, |m| m.len());
                let source = Mutex::new(Box::new(measure::Paced::new(&p, rate)) as Box<dyn Source>);
                Stream { source, size: Box::new(move || n as i64), cancel: Vec::new(), token, shared }
            }
            MediaKind::File(p) => match File::open(&p).and_then(|f| Ok((f.metadata()?.len(), f))) {
                Ok((n, f)) => Stream {
                    source: Mutex::new(Box::new(f)),
                    size: Box::new(move || n as i64),
                    cancel: Vec::new(),
                    token,
                    shared,
                },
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
    for c in &unsafe { &*cookie.cast::<Stream>() }.cancel {
        c.cancel();
    }
}

#[cfg(test)]
#[path = "atmos_measure.rs"]
mod atmos;
#[cfg(test)]
#[path = "eq_measure.rs"]
pub(crate) mod measure;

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
