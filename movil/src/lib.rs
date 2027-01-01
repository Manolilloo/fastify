//! Fastify en Android: el mismo motor y la misma interfaz. Cambian dos piezas: quien abre las canciones
//! (yt-dlp dentro de la app, con Python) y por dónde sale el sonido. Todo lo de Java está en `Puente.kt`.
#![cfg(target_os = "android")]

mod discord;

use jni::{
    JNIEnv, JavaVM,
    objects::{GlobalRef, JClass, JObject, JString, JValue},
    sys::jlong,
};
use mp_audio::{Mpv, mpv::Output, player::NoPlayer};
use mp_core::{ErrorKind, SourceError};
use mp_discord::{Listening, Presence, Timing};
use mp_engine::{App, Command, Event, PlayerState, Status, app::Settings};
use mp_friends::Friends;
use mp_jam::Jams;
use mp_sources::{
    Playable, Resolver,
    gate::{Gate, Pace},
    http::{Http, RealHttp},
    youtube::YouTube,
    ytdlp,
};
use mp_update::{Order, Updater};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, http::Response};

type Shared = Arc<OnceLock<App>>;
type Circle = Arc<OnceLock<Friends>>;

/// El motor vive con el proceso, no con la pantalla: la música sigue aunque Android cierre la ventana.
static ENGINE: OnceLock<Shared> = OnceLock::new();
static CIRCLE: OnceLock<Circle> = OnceLock::new();
static PAGE: Mutex<Option<AppHandle>> = Mutex::new(None);
static JAVA: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

const FRIENDS: &str = "https://fastify-amigos.fastify-amigos.workers.dev";

fn fatal(m: impl ToString) -> SourceError {
    SourceError::new(ErrorKind::Fatal, m.to_string())
}

/// Llama a un método de `Puente` que recibe y devuelve texto.
fn java(method: &str, args: &[&str]) -> Result<String, SourceError> {
    let (vm, class) = JAVA.get().ok_or_else(|| fatal("Android aún está abriendo"))?;
    let mut env = vm.attach_current_thread().map_err(fatal)?;
    let r = env.with_local_frame(8, |env| -> jni::errors::Result<String> {
        let texts = args.iter().map(|a| env.new_string(a)).collect::<Result<Vec<_>, _>>()?;
        let values: Vec<JValue> = texts.iter().map(|t| JValue::Object(t)).collect();
        let sig = format!("({})Ljava/lang/String;", "Ljava/lang/String;".repeat(args.len()));
        let class: &JClass = class.as_obj().into();
        let out = JString::from(env.call_static_method(class, method, sig, &values)?.l()?);
        Ok(env.get_string(&out)?.into())
    });
    if r.is_err() {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    r.map_err(fatal)
}

/// yt-dlp, dentro de la app.
struct Inside(&'static str);
impl Resolver for Inside {
    fn resolve(&self, id: &str) -> Result<Playable, SourceError> {
        if id.len() != 11 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(SourceError::new(ErrorKind::Unavailable, "identificador de vídeo no válido"));
        }
        let r = java("abrir", &[id, self.0])?;
        if r.starts_with('{') { ytdlp::parse(r.as_bytes()) } else { Err(ytdlp::classify(&r)) }
    }
}

/// Todo lo que toca YouTube pasa por el mismo control de ritmo.
struct Gated(Arc<Gate>, Pace, &'static str);
impl Resolver for Gated {
    fn resolve(&self, id: &str) -> Result<Playable, SourceError> {
        self.0.enter(self.1)?;
        let r = Inside(self.2).resolve(id);
        self.0.report(&r);
        r
    }
}

fn open(own: PathBuf) -> Result<App, SourceError> {
    let data = own.join("datos");
    std::fs::create_dir_all(&data).map_err(fatal)?;
    let (library, opened) = mp_library::Library::open(data.join("biblioteca.db"))?;
    let http: Arc<dyn Http> = Arc::new(RealHttp::default());
    let gate: Arc<Gate> = Arc::default();
    let yt = YouTube::new(http.clone(), gate.clone());
    let parts = mp_engine::app::Parts {
        library,
        opened,
        lrclib: mp_lyrics::lrclib::LrcLib::new(http.clone()),
        http,
        resolver: Arc::new(Gated(gate.clone(), Pace::Interactive, ytdlp::AUDIO)),
        slow_resolver: Arc::new(Gated(gate.clone(), Pace::Background, ytdlp::AUDIO)),
        pictures: Arc::new(Gated(gate.clone(), Pace::Interactive, ytdlp::PICTURE)),
        free: Arc::new(mp_engine::downloads::free_space),
        download_gap: Duration::from_secs(15),
        slow_catalog: Arc::new(yt.background()),
        batch_catalog: Arc::new(yt.batch()),
        catalog: Arc::new(yt),
        gate,
        update: Arc::new(|| Ok(None)),
        tool_version: Box::new(|| java("version", &[])),
        audio_dir: data.join("audio"),
        downloads_dir: data.join("descargas"),
        timing: mp_engine::engine::Timing::default(),
    };
    // Sin ruta: las librerías se quedan dentro del APK y Android las busca por su nombre.
    let lib = PathBuf::from("libmpv.so");
    let told = Mutex::new(String::new());
    let timing = Timing { retry: Duration::from_secs(60), ..Default::default() };
    let card = has_discord().then(|| PRESENCE.get_or_init(|| Presence::over(discord::open, timing)));
    let app = App::with(
        parts,
        move |e| {
            if let Event::Player { state } = &e {
                let now = told_to_android(state);
                let mut last = told.lock().unwrap_or_else(|e| e.into_inner());
                if *last != now {
                    let _ = java("estado", &[&now]);
                    *last = now;
                }
                if let (Some(d), Some(a)) = (card, ENGINE.get().and_then(|e| e.get())) {
                    d.show(listening(state).filter(|_| a.settings().discord));
                }
            }
            if let Some(h) = &*PAGE.lock().unwrap_or_else(|e| e.into_inner()) {
                let _ = h.emit("mp", &e);
            }
        },
        |events, cache| {
            let events = Arc::new(events);
            let e = events.clone();
            match Mpv::new(&lib, cache.clone(), Box::new(move |x| e(x)), Output::Android) {
                Ok(m) => Arc::new(m) as Arc<dyn mp_audio::player::Player>,
                Err(e) => Arc::new(NoPlayer { message: e.to_string(), events: Box::new(move |x| events(x)) }),
            }
        },
    )?;
    // En un móvil el volumen lo llevan sus botones: la app va siempre al máximo.
    let own = app.settings();
    if own.max_volume < 1.0 {
        app.set_settings(&Settings { max_volume: 1.0, ..own }).map_err(fatal)?;
    }
    app.send(Command::Volume(1.0));
    // Aquí lo que suena no se enseña hasta que se pide: el ajuste nace apagado.
    let asked = data.join("discord-visto");
    if !asked.exists() {
        app.set_settings(&Settings { discord: false, ..app.settings() }).map_err(fatal)?;
        std::fs::write(&asked, "").map_err(fatal)?;
    }
    Ok(app.measuring(lib.clone()))
}

/// Como Spotify: en pausa no se está escuchando nada.
fn listening(s: &PlayerState) -> Option<Listening> {
    let x = s.song.as_ref().filter(|_| matches!(s.status, Status::Playing | Status::Loading))?;
    Some(Listening {
        title: x.title.clone(),
        artist: x.artist_line(),
        album: x.album.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
        cover: x.cover.clone(),
        position_ms: s.clock.position() as u32,
        duration_ms: s.duration_ms.or(x.duration_ms),
    })
}

/// Lo que sale en la pantalla de bloqueo.
fn told_to_android(s: &PlayerState) -> String {
    let song = s.song.as_ref();
    serde_json::json!({
        "suena": matches!(s.status, Status::Playing | Status::Loading | Status::Waiting),
        "parado": s.status == Status::Stopped,
        "titulo": song.map(|x| x.title.clone()),
        "artista": song.map(|x| x.artist_line()),
        "portada": song.and_then(|x| x.cover.clone()),
        "en": s.clock.position() as i64,
        "dura": s.duration_ms.or(song.and_then(|x| x.duration_ms)),
        "siguiente": s.has_next,
    })
    .to_string()
}

/// ffmpeg necesita la máquina de Java para llegar al sonido de Android.
fn lend_java(vm: &JavaVM) -> Result<(), libloading::Error> {
    // SAFETY: es la libavcodec que acompaña a la app, y se queda cargada para siempre.
    unsafe {
        let lib = libloading::Library::new("libavcodec.so")?;
        let set: libloading::Symbol<unsafe extern "C" fn(*mut std::ffi::c_void, *mut std::ffi::c_void) -> i32> =
            lib.get(b"av_jni_set_java_vm\0")?;
        set(vm.get_java_vm_pointer().cast(), std::ptr::null_mut());
        std::mem::forget(lib);
    }
    Ok(())
}

/// Se llama una vez, al nacer el proceso.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_fastify_Puente_arranca(mut env: JNIEnv, class: JClass, own: JString) {
    let Ok(own) = env.get_string(&own).map(|t| PathBuf::from(String::from(t))) else { return };
    let (Ok(vm), Ok(class)) = (env.get_java_vm(), env.new_global_ref(JObject::from(class))) else { return };
    let mut lent = None;
    if let Err(e) = lend_java(&vm) {
        lent = Some(e);
    }
    let _ = JAVA.set((vm, class));
    if let Some(e) = lent {
        let _ = java("registra", &[&format!("ffmpeg no ha recibido Java: {e}")]);
    }
    let (shared, circle) = (ENGINE.get_or_init(Default::default).clone(), CIRCLE.get_or_init(Default::default).clone());
    let _ = circle.set(Friends::open(FRIENDS, Arc::new(RealHttp::default()), own.join("datos/amigos.json")));
    follow_updates(&own.join("datos"));
    std::thread::spawn(move || match open(own) {
        Ok(a) => drop(shared.set(a)),
        Err(e) => drop(java("registra", &[&format!("el motor no abre: {e}")])),
    });
}

/// Lo que se pide desde la pantalla de bloqueo, los auriculares o el propio Android.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_fastify_Puente_manda(mut env: JNIEnv, _: JClass, order: JString, ms: jlong) {
    let Ok(order) = env.get_string(&order).map(String::from) else { return };
    let Some(app) = ENGINE.get().and_then(|e| e.get()) else { return };
    app.send(match order.as_str() {
        "sigue" => Command::Resume,
        "pausa" => Command::Pause,
        "siguiente" => Command::Next,
        "anterior" => Command::Previous,
        "salta" => Command::Seek(ms.max(0) as u32),
        _ => return,
    });
}

async fn away<T: Send + 'static>(f: impl FnOnce() -> Result<T, SourceError> + Send + 'static) -> Result<T, SourceError> {
    tauri::async_runtime::spawn_blocking(f).await.unwrap_or_else(|e| Err(fatal(e)))
}
fn opening<T>() -> Result<T, SourceError> {
    Err(SourceError::new(ErrorKind::Transient, "la app aún está abriendo"))
}

#[tauri::command]
async fn api(app: State<'_, Shared>, request: serde_json::Value) -> Result<tauri::ipc::Response, SourceError> {
    let app = app.inner().clone();
    away(move || app.get().map_or_else(opening, |a| a.answer(request).map(tauri::ipc::Response::new))).await
}
#[tauri::command]
async fn report(letter: mp_friends::mail::Letter) -> Result<(), SourceError> {
    let run = move || mp_friends::mail::send(&RealHttp::default(), &letter);
    away(run).await
}

#[tauri::command]
async fn friends(c: State<'_, Circle>, request: mp_friends::Ask) -> Result<serde_json::Value, SourceError> {
    let c = c.inner().clone();
    away(move || c.get().map_or_else(opening, |f| f.answer(request))).await
}
#[tauri::command]
async fn jam(j: State<'_, Jams>, request: mp_jam::Ask) -> Result<mp_jam::View, SourceError> {
    let j = j.inner().clone();
    away(move || j.answer(request)).await
}
/// Si la app se ha compilado con la pieza de Discord. Sin ella, el ajuste no sale.
#[tauri::command]
fn has_discord() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| java("discord", &["hay"]).is_ok_and(|r| r == "si"))
}

/// De dónde salen las versiones nuevas, y la parte pública de la clave que las firma: las mismas que en el PC.
const RELEASES: &str = "https://github.com/Manolilloo/fastify/releases";
const SIGNER: &str = include_str!("../../src-tauri/firma.pub");
static UPDATES: OnceLock<Updater> = OnceLock::new();

fn follow_updates(data: &std::path::Path) {
    // Para probarlas con otro sitio y otra clave, puestos al compilar.
    let (from, signer) =
        (option_env!("FASTIFY_PRUEBA_ORIGEN").unwrap_or(RELEASES), option_env!("FASTIFY_PRUEBA_CLAVE").unwrap_or(SIGNER));
    let mut o = Order::new(from, mp_update::key(signer), data.join("actualizacion"), env!("CARGO_PKG_VERSION"), true);
    (o.names, o.free) = (mp_update::ANDROID, Box::new(|| java("sin_tarifa", &[]).is_ok_and(|r| r == "si")));
    let wanted = || ENGINE.get().and_then(|e| e.get()).is_some_and(|a| a.settings().updates);
    UPDATES.get_or_init(|| {
        Updater::start(o, Arc::new(RealHttp::default()), wanted, |st| {
            if let Some(h) = &*PAGE.lock().unwrap_or_else(|e| e.into_inner()) {
                let _ = h.emit("update", st);
            }
        })
    });
}

#[tauri::command]
fn update_state() -> Option<mp_update::Status> {
    UPDATES.get().map(Updater::status)
}
#[tauri::command]
fn update_check() {
    if let Some(u) = UPDATES.get() {
        u.check_now();
    }
}
/// Se la da a Android, que pregunta si hace falta y la pone. Al ponerla, cierra la app.
#[tauri::command]
async fn update_restart() -> Result<(), String> {
    let run = || {
        let u = UPDATES.get().ok_or("La app aún está abriendo.")?;
        let file = u.checked()?;
        match java("instala", &[&file.to_string_lossy()]) {
            Ok(m) if m.is_empty() => Ok(()),
            Ok(m) => Err(m),
            Err(e) => Err(e.message),
        }
        .inspect_err(|_| u.not_installed(""))
    };
    tauri::async_runtime::spawn_blocking(run).await.map_err(|e| e.to_string())?
}
/// Android dice que no la ha puesto. Sin mensaje, porque alguien ha dicho que no.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_fastify_Puente_noInstalada(mut env: JNIEnv, _: JClass, why: JString) {
    let why = env.get_string(&why).map(String::from).unwrap_or_default();
    if let Some(u) = UPDATES.get() {
        u.not_installed(&why);
    }
}

static PRESENCE: OnceLock<Presence> = OnceLock::new();
/// Si Discord contesta, y con qué cuenta.
#[tauri::command]
async fn discord_who() -> serde_json::Value {
    let run = || PRESENCE.get().map_or(serde_json::Value::Null, Presence::who);
    tauri::async_runtime::spawn_blocking(run).await.unwrap_or_default()
}

#[tauri::mobile_entry_point]
fn main() {
    let (shared, circle) = (ENGINE.get_or_init(Default::default).clone(), CIRCLE.get_or_init(Default::default).clone());
    let (s, c, v) = (shared.clone(), shared.clone(), shared.clone());
    tauri::Builder::default()
        .manage(shared)
        .manage(circle.clone())
        .invoke_handler(tauri::generate_handler![
            api,
            friends,
            report,
            jam,
            has_discord,
            discord_who,
            update_state,
            update_check,
            update_restart
        ])
        .register_asynchronous_uri_scheme_protocol("cover", move |_, r, done| {
            let (c, id) = (c.clone(), r.uri().path().trim_matches('/').parse::<i64>());
            tauri::async_runtime::spawn_blocking(move || {
                let found = id.ok().and_then(|id| c.get()?.file_cover(id));
                let (status, kind, body) = found.map_or((404, "text/plain".into(), Vec::new()), |(b, t)| (200, t, b));
                let r = Response::builder()
                    .status(status)
                    .header("Content-Type", kind)
                    .header("Cache-Control", "max-age=86400")
                    .header("Access-Control-Allow-Origin", "*");
                done.respond(r.body(body).unwrap_or_default());
            });
        })
        .register_asynchronous_uri_scheme_protocol("clip", move |_, r, done| {
            let (v, id) = (v.clone(), r.uri().path().trim_matches('/').parse::<i64>());
            let from =
                r.headers().get("Range").and_then(|h| h.to_str().ok()?.strip_prefix("bytes=")?.split('-').next()?.parse().ok());
            tauri::async_runtime::spawn_blocking(move || {
                let Some(p) = id.ok().and_then(|id| v.get()?.clip_part(id, from.unwrap_or(0))) else {
                    return done.respond(Response::builder().status(404).body(Vec::new()).unwrap_or_default());
                };
                let to = p.from + p.bytes.len() as u64;
                let r = Response::builder().status(206).header("Content-Type", p.kind).header("Accept-Ranges", "bytes");
                let r = r.header("Access-Control-Allow-Origin", "*");
                let r = r.header("Content-Range", format!("bytes {}-{}/{}", p.from, to.saturating_sub(1), p.total));
                done.respond(r.header("Content-Length", p.bytes.len()).body(p.bytes).unwrap_or_default());
            });
        })
        .setup(move |a| {
            let h = a.handle().clone();
            a.manage(Jams::new(s.clone(), circle.clone(), move |e| drop(h.emit("jam", e))));
            *PAGE.lock().unwrap_or_else(|e| e.into_inner()) = Some(a.handle().clone());
            WebviewWindowBuilder::new(a, "main", WebviewUrl::default()).build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("no se puede arrancar");
}
