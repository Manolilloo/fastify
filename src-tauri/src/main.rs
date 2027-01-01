//! La ventana, la bandeja y las teclas multimedia. Nada de lógica: todo se pide a `mp-engine`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod folder;
mod memory;

use mp_core::{ErrorKind, SourceError};
use mp_discord::{Listening, Presence};
use mp_engine::{App, Command, Event, Paths, PlayerState, Status};
use mp_friends::Friends;
use mp_jam::Jams;
use mp_keys::{Card, Cover, Key, MediaKeys};
use mp_sources::http::RealHttp;
use mp_update::{Order, Updater};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, RunEvent, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
    http::Response,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    window::Color,
};

type Shared = Arc<OnceLock<App>>;
type Updates = Arc<OnceLock<Updater>>;
type Circle = Arc<OnceLock<Friends>>;

/// Única puerta de la interfaz: una orden de la lista cerrada de `docs/API.md`.
#[tauri::command]
async fn api(app: State<'_, Shared>, request: serde_json::Value) -> Result<tauri::ipc::Response, SourceError> {
    let app = app.inner().clone();
    let run = move || match app.get() {
        // Ya viene como texto JSON: la interfaz lo recibe leído, igual que antes.
        Some(a) => a.answer(request).map(tauri::ipc::Response::new),
        None => Err(SourceError::new(ErrorKind::Transient, "la app aún está abriendo")),
    };
    tauri::async_runtime::spawn_blocking(run).await.unwrap_or_else(|e| Err(SourceError::new(ErrorKind::Fatal, e.to_string())))
}

/// Las piezas que acompañan a la app, dónde guarda lo suyo y dónde pone las versiones nuevas de yt-dlp.
/// Compilada desde el proyecto, todo vive en su carpeta.
#[cfg(not(feature = "instalada"))]
fn places(_: &AppHandle) -> tauri::Result<[PathBuf; 3]> {
    let home =
        std::env::var_os("MP_HOME").map_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/..")), PathBuf::from);
    let tools = home.join("herramientas");
    Ok([tools.clone(), home.join("datos"), tools.join("yt-dlp-app")])
}

/// Instalada, las piezas van junto al programa y lo demás en la carpeta de datos del usuario: actualizar no lo toca.
#[cfg(feature = "instalada")]
fn places(h: &AppHandle) -> tauri::Result<[PathBuf; 3]> {
    let own = h.path().app_local_data_dir()?;
    Ok([h.path().resource_dir()?.join("herramientas"), own.join("datos"), own.join("yt-dlp")])
}

fn paths(h: &AppHandle) -> tauri::Result<Paths> {
    let [with_app, data, updates] = places(h)?;
    Ok(Paths {
        data: std::env::var_os("MP_DATA").map_or(data, PathBuf::from),
        tools: updates,
        ytdlp: [with_app.join("yt-dlp/yt-dlp.exe")].into_iter().chain(mp_engine::system_ytdlp()).collect(),
        libmpv: vec![with_app.join("libmpv/libmpv-2.dll")],
        ear: Some(with_app.join("oido/fastify-oido.exe")).filter(|f| f.is_file()),
        silent: std::env::var_os("MP_SILENT").is_some(),
        no_update: std::env::var_os("MP_NO_UPDATE").is_some(),
    })
}

/// Lo que hacen los botones de la ventana, que no lleva el marco de Windows.
#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum WindowAction {
    Minimize,
    Maximize,
    Close,
    /// Sigue al ratón hasta que se suelta.
    Drag,
    Fill,
    Unfill,
}

#[tauri::command]
fn window(w: WebviewWindow, action: WindowAction) -> tauri::Result<()> {
    match action {
        WindowAction::Minimize => w.minimize(),
        WindowAction::Maximize if w.is_maximized()? => w.unmaximize(),
        WindowAction::Maximize => w.maximize(),
        WindowAction::Close => w.close(),
        WindowAction::Drag => w.start_dragging(),
        WindowAction::Fill => w.set_fullscreen(true),
        WindowAction::Unfill => w.set_fullscreen(false),
    }
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mini {
    Square,
    Thin,
}

/// Cómo estaba la ventana antes de encogerla.
#[derive(Default)]
struct Big(Mutex<Option<(PhysicalPosition<i32>, PhysicalSize<u32>, bool)>>);

/// La ventana pequeña es la misma, encogida y siempre encima. Sin forma, vuelve a como estaba.
#[tauri::command]
fn mini(w: WebviewWindow, big: State<'_, Big>, shape: Option<Mini>) -> tauri::Result<()> {
    let mut big = big.0.lock().unwrap_or_else(|e| e.into_inner());
    let Some(shape) = shape else {
        let Some((at, size, max)) = big.take() else { return Ok(()) };
        w.set_always_on_top(false)?;
        w.set_resizable(true)?;
        w.set_min_size(Some(MIN))?;
        w.set_size(size)?;
        w.set_position(at)?;
        return if max { w.maximize() } else { Ok(()) };
    };
    let first = big.is_none();
    if first {
        let max = w.is_maximized()?;
        if max {
            w.unmaximize()?;
        }
        *big = Some((w.outer_position()?, w.inner_size()?, max));
    }
    let k = w.scale_factor()?;
    let size = match shape {
        Mini::Square => LogicalSize::new(330.0, 330.0),
        Mini::Thin => LogicalSize::new(380.0, 88.0),
    }
    .to_physical::<i32>(k);
    // La primera vez, abajo a la derecha; al cambiar de forma, no se mueve su esquina de abajo.
    let (outer, inner) = (w.outer_size()?, w.inner_size()?);
    let frame = ((outer.width - inner.width) as i32, (outer.height - inner.height) as i32);
    let (right, bottom) = if first {
        let Some(m) = w.current_monitor()? else { return Ok(()) };
        let (a, gap) = (m.work_area(), (8.0 * k) as i32);
        (a.position.x + a.size.width as i32 - gap, a.position.y + a.size.height as i32 - gap)
    } else {
        let p = w.outer_position()?;
        (p.x + outer.width as i32, p.y + outer.height as i32)
    };
    w.set_min_size(None::<LogicalSize<f64>>)?;
    w.set_resizable(false)?;
    w.set_size(PhysicalSize::new(size.width as u32, size.height as u32))?;
    w.set_position(PhysicalPosition::new(right - size.width - frame.0, bottom - size.height - frame.1))?;
    w.set_always_on_top(true)
}

/// El selector de carpetas de Windows. Vacío si se cancela.
#[tauri::command]
async fn pick_folder(w: WebviewWindow) -> Option<String> {
    let owner = w.hwnd().ok()?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || folder::pick(owner)).await.ok()?
}

const MIN: LogicalSize<f64> = LogicalSize::new(560.0, 440.0);

/// El nombre de la app se cambia en tauri.conf.json.
fn name(h: &AppHandle) -> &str {
    h.config().product_name.as_deref().unwrap_or_default()
}

fn open_window(h: &AppHandle) {
    if let Some(w) = h.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let Ok(paths) = paths(h) else { return };
    let made = WebviewWindowBuilder::new(h, "main", WebviewUrl::default())
        .title(name(h))
        .inner_size(1280.0, 800.0)
        .min_inner_size(MIN.width, MIN.height)
        .decorations(false)
        .background_color(Color(17, 17, 17, 255))
        // Sin esto la página no recibe los archivos que se sueltan en ella.
        .disable_drag_drop_handler()
        .data_directory(paths.data.join("webview"))
        .additional_browser_args(memory::BROWSER)
        .build();
    if let Err(e) = made {
        eprintln!("no se puede abrir la ventana: {e}");
    }
}

/// Lleva a Windows lo que suena, sin repetir lo que no ha cambiado.
struct Shown {
    keys: MediaKeys,
    card: Option<Card>,
}

impl Shown {
    fn update(&mut self, s: &PlayerState, cover: impl Fn(i64) -> Option<Vec<u8>>) {
        let card = s.song.as_ref().filter(|_| s.status != Status::Stopped).map(|x| Card {
            title: x.title.clone(),
            artist: x.artist_line(),
            album: x.album.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
            cover: match &x.cover {
                // Los archivos propios llevan la suya dentro.
                Some(u)
                    if (x.offline || !u.starts_with("https://"))
                        && let Some(b) = cover(x.id) =>
                {
                    Cover::Image(b)
                }
                Some(u) if u.starts_with("https://") => Cover::Url(u.clone()),
                Some(_) => Cover::None,
                None => cover(x.id).map_or(Cover::None, Cover::Image),
            },
            has_next: s.has_next,
        });
        if card != self.card {
            let _ = self.keys.card(card.as_ref());
            self.card = card;
        }
        if self.card.is_some() {
            let playing = matches!(s.status, Status::Playing | Status::Loading | Status::Waiting);
            let _ = self.keys.playback(playing, s.clock.position() as u32, s.duration_ms.unwrap_or(0));
        }
    }
}

/// El número público de «Fastify» en discord.com/developers. No es una clave.
const DISCORD_APP: &str = "1586925928217575470";
fn discord_app() -> Option<String> {
    let id = std::env::var("MP_DISCORD_APP").unwrap_or_else(|_| DISCORD_APP.into());
    (!id.is_empty() && std::env::var_os("MP_NO_KEYS").is_none()).then_some(id)
}

/// Sin número no se puede enseñar nada, y el ajuste no sale.
#[tauri::command]
fn has_discord() -> bool {
    discord_app().is_some()
}

static PRESENCE: OnceLock<Presence> = OnceLock::new();
/// Si Discord contesta, y con qué cuenta.
#[tauri::command]
async fn discord_who() -> serde_json::Value {
    let run = || PRESENCE.get().map_or(serde_json::Value::Null, Presence::who);
    tauri::async_runtime::spawn_blocking(run).await.unwrap_or_default()
}

/// De dónde salen las versiones nuevas. Tiene que ser público: la app no lleva ninguna contraseña.
const RELEASES: &str = "https://github.com/Manolilloo/fastify/releases";
/// La parte pública de la clave que las firma. La crea `scripts/firma.ps1`; vacía, no hay actualizaciones.
const SIGNER: &str = include_str!("../firma.pub");

fn order(p: &Paths) -> Order {
    let installed = cfg!(feature = "instalada");
    let mut o = Order::new(RELEASES, mp_update::key(SIGNER), p.data.join("actualizacion"), env!("CARGO_PKG_VERSION"), installed);
    // Para probarlas desde el proyecto, con otro sitio y otra clave. La instalada no lo mira.
    if !installed && let (Ok(from), Ok(key)) = (std::env::var("MP_UPDATE_SOURCE"), std::env::var("MP_UPDATE_KEY")) {
        (o.source, o.key, o.installed) = (from, mp_update::key(&key), true);
        o.first = std::time::Duration::from_secs(4);
    } else if p.no_update {
        o.key = None;
    }
    o
}

#[tauri::command]
fn update_state(u: State<'_, Updates>) -> Option<mp_update::Status> {
    u.get().map(Updater::status)
}
#[tauri::command]
fn update_check(u: State<'_, Updates>) {
    if let Some(u) = u.get() {
        u.check_now();
    }
}
/// Abre el instalador y se cierra; él vuelve a abrir la app.
#[tauri::command]
async fn update_restart(h: AppHandle, u: State<'_, Updates>) -> Result<(), String> {
    let u = u.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || u.get().ok_or("La app aún está abriendo.")?.install(true));
    r.await.map_err(|e| e.to_string())??;
    h.exit(0);
    Ok(())
}

/// El servicio de perfiles y amigos (`servicio/`). No es una clave: es su dirección pública. Vacío, la app no los enseña.
const FRIENDS: &str = "https://fastify-amigos.fastify-amigos.workers.dev";

fn friends_at() -> String {
    // Para probarlo desde el proyecto con el servicio en local. La instalada no lo mira.
    let other = std::env::var("MP_FRIENDS").ok().filter(|_| cfg!(not(feature = "instalada")));
    other.unwrap_or_else(|| FRIENDS.into())
}

#[tauri::command]
async fn report(letter: mp_friends::mail::Letter) -> Result<(), SourceError> {
    let run = move || mp_friends::mail::send(&RealHttp::default(), &letter);
    tauri::async_runtime::spawn_blocking(run).await.unwrap_or_else(|e| Err(SourceError::new(ErrorKind::Fatal, e.to_string())))
}

#[tauri::command]
async fn friends(c: State<'_, Circle>, j: State<'_, Jams>, request: mp_friends::Ask) -> Result<serde_json::Value, SourceError> {
    let (c, j) = (c.inner().clone(), j.inner().clone());
    let run = move || match c.get() {
        Some(f) => {
            // Sin perfil no se puede estar en una jam.
            if matches!(request, mp_friends::Ask::Erase) {
                j.leave();
            }
            f.answer(request)
        }
        None => Err(SourceError::new(ErrorKind::Transient, "la app aún está abriendo")),
    };
    tauri::async_runtime::spawn_blocking(run).await.unwrap_or_else(|e| Err(SourceError::new(ErrorKind::Fatal, e.to_string())))
}

/// Escuchar lo mismo a la vez. Contesta con cómo queda la jam.
#[tauri::command]
async fn jam(j: State<'_, Jams>, request: mp_jam::Ask) -> Result<mp_jam::View, SourceError> {
    let j = j.inner().clone();
    let run = move || j.answer(request);
    tauri::async_runtime::spawn_blocking(run).await.unwrap_or_else(|e| Err(SourceError::new(ErrorKind::Fatal, e.to_string())))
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

fn setup(h: &AppHandle, shared: &Shared, updates: &Updates, circle: &Circle) -> Result<(), Box<dyn std::error::Error>> {
    let k = shared.clone();
    // En una copia de prueba las teclas siguen siendo de la app de verdad.
    let wanted = std::env::var_os("MP_NO_KEYS").is_none();
    let keys = wanted.then(|| {
        MediaKeys::new(move |key| {
            let Some(app) = k.get() else { return };
            app.send(match key {
                Key::Play => Command::Resume,
                Key::Pause | Key::Stop => Command::Pause,
                Key::Next => Command::Next,
                Key::Previous => Command::Previous,
                Key::Seek(ms) => Command::Seek(ms),
            });
        })
    });
    let shown = keys.and_then(Result::ok).map(|keys| Mutex::new(Shown { keys, card: None }));
    let (out, s) = (h.clone(), shared.clone());
    let discord = discord_app().map(|id| PRESENCE.get_or_init(|| Presence::new(&id)));
    let places = paths(h)?;
    let app = App::open(&places, move |e| {
        if let (Event::Player { state }, Some(shown)) = (&e, &shown) {
            let mut w = shown.lock().unwrap_or_else(|e| e.into_inner());
            w.update(state, |id| s.get()?.file_cover(id).map(|c| c.0));
        }
        if let (Event::Player { state }, Some(d), Some(a)) = (&e, discord, s.get()) {
            d.show(listening(state).filter(|_| a.settings().discord));
        }
        let _ = out.emit("mp", &e);
    })
    .map_err(|e| e.to_string())?;
    let _ = shared.set(app);
    let (s, out) = (shared.clone(), h.clone());
    let wanted = move || s.get().is_some_and(|a| a.settings().updates);
    let updater = Updater::start(order(&places), Arc::new(RealHttp::default()), wanted, move |st| drop(out.emit("update", st)));
    let _ = updates.set(updater);
    let _ = circle.set(Friends::open(&friends_at(), Arc::new(RealHttp::default()), places.data.join("amigos.json")));

    let item = |id: &str, t: &str| MenuItem::with_id(h, id, t, true, None::<&str>);
    let menu = Menu::with_items(
        h,
        &[&item("open", "Abrir")?, &item("toggle", "Reproducir o pausar")?, &item("next", "Siguiente")?, &item("quit", "Salir")?],
    )?;
    let s = shared.clone();
    let mut tray = TrayIconBuilder::new().menu(&menu).show_menu_on_left_click(false).tooltip(name(h));
    if let Some(i) = h.default_window_icon() {
        tray = tray.icon(i.clone());
    }
    tray.on_menu_event(move |h, e| match e.id.as_ref() {
        "open" => open_window(h),
        "toggle" => send(&s, Command::Toggle),
        "next" => send(&s, Command::Next),
        _ => h.exit(0),
    })
    .on_tray_icon_event(|t, e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            open_window(t.app_handle());
        }
    })
    .build(h)?;
    if std::env::var_os("MP_TRAY").is_none() {
        open_window(h);
    }
    Ok(())
}

fn send(s: &Shared, c: Command) {
    if let Some(a) = s.get() {
        a.send(c);
    }
}

fn main() {
    let shared: Shared = Arc::default();
    let (s, c, v) = (shared.clone(), shared.clone(), shared.clone());
    let updates: Updates = Arc::default();
    let circle: Circle = Arc::default();
    let mut context = tauri::generate_context!();
    // Con otros datos es otra app: puede estar abierta a la vez que la normal.
    if std::env::var_os("MP_DATA").is_some() {
        context.config_mut().identifier += &format!(".prueba{}", std::env::var("MP_COPY").unwrap_or_default());
    }
    // El mismo nombre que lleva su acceso directo: así Windows sabe cómo se llama lo que suena.
    #[cfg(feature = "instalada")]
    unsafe {
        let id = windows::core::HSTRING::from(&context.config().identifier);
        let _ = windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&id);
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|h, _, _| open_window(h)))
        .manage(shared.clone())
        .manage(Big::default())
        .manage(updates.clone())
        .manage(circle.clone())
        .invoke_handler(tauri::generate_handler![
            api,
            window,
            mini,
            pick_folder,
            has_discord,
            discord_who,
            update_state,
            update_check,
            update_restart,
            friends,
            report,
            jam
        ])
        // Portadas incrustadas en archivos propios: http://cover.localhost/<número de canción>
        .register_asynchronous_uri_scheme_protocol("cover", move |_, r, done| {
            let (c, id) = (c.clone(), r.uri().path().trim_matches('/').parse::<i64>());
            tauri::async_runtime::spawn_blocking(move || {
                let found = id.ok().and_then(|id| c.get()?.file_cover(id));
                let (status, kind, body) = match found {
                    Some((b, t)) => (200, t, b),
                    None => (404, "text/plain".into(), Vec::new()),
                };
                let r = Response::builder().status(status).header("Content-Type", kind).header("Cache-Control", "max-age=86400");
                // Para poder leer sus colores: solo la propia ventana llega hasta aquí.
                let r = r.header("Access-Control-Allow-Origin", "*");
                done.respond(r.body(body).unwrap_or_default());
            });
        })
        // El videoclip mudo de una canción, a trozos: http://clip.localhost/<número de canción>
        .register_asynchronous_uri_scheme_protocol("clip", move |_, r, done| {
            let (v, id) = (v.clone(), r.uri().path().trim_matches('/').parse::<i64>());
            let range =
                r.headers().get("Range").and_then(|h| h.to_str().ok()?.strip_prefix("bytes=")?.split('-').next()?.parse().ok());
            tauri::async_runtime::spawn_blocking(move || {
                let Some(p) = id.ok().and_then(|id| v.get()?.clip_part(id, range.unwrap_or(0))) else {
                    return done.respond(Response::builder().status(404).body(Vec::new()).unwrap_or_default());
                };
                let to = p.from + p.bytes.len() as u64;
                let r = Response::builder().status(206).header("Content-Type", p.kind).header("Accept-Ranges", "bytes");
                // Para poder leer sus colores: solo la propia ventana llega hasta aquí.
                let r = r.header("Access-Control-Allow-Origin", "*");
                let r = r.header("Content-Range", format!("bytes {}-{}/{}", p.from, to.saturating_sub(1), p.total));
                done.respond(r.header("Content-Length", p.bytes.len()).body(p.bytes).unwrap_or_default());
            });
        })
        .on_window_event({
            let s = shared.clone();
            move |w, e| {
                if let WindowEvent::Resized(_) = e {
                    memory::follow(w);
                }
                // Cerrar destruye la página entera: en la bandeja no se paga por ella.
                if let WindowEvent::Destroyed = e {
                    *w.state::<Big>().0.lock().unwrap_or_else(|e| e.into_inner()) = None;
                }
                if let WindowEvent::Destroyed = e
                    && !s.get().is_some_and(|a| a.settings().close_to_tray)
                {
                    w.app_handle().exit(0);
                }
            }
        })
        .setup({
            let u = updates.clone();
            move |a| {
                let h = a.handle().clone();
                a.manage(Jams::new(s.clone(), circle.clone(), move |e| drop(h.emit("jam", e))));
                setup(a.handle(), &s, &u, &circle)
            }
        })
        .build(context)
        .expect("no se puede arrancar")
        .run(move |h, e| match e {
            // Sin ventanas la app sigue en la bandeja; solo se sale al pedirlo.
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            RunEvent::Exit => {
                // Que los demás lo sepan ya, y que quede guardada la cola propia.
                if let Some(j) = h.try_state::<Jams>() {
                    j.leave();
                }
                if let Some(a) = shared.get() {
                    a.close();
                }
                // Lo descargado se pone ahora, que no molesta. Si ya se ha pedido con el botón, no se repite.
                if let Some(u) = updates.get().filter(|u| u.may_install_alone()) {
                    let _ = u.install(false);
                }
            }
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La interfaz sabe por ahí qué versión es: si no coincide, no enseñaría las novedades.
    #[test]
    fn the_news_are_about_this_version() {
        let news: serde_json::Value = serde_json::from_str(include_str!("../../ui/src/novedades.json")).unwrap();
        assert_eq!(news[0]["version"], env!("CARGO_PKG_VERSION"));
        for n in news.as_array().unwrap().iter().flat_map(|e| e["items"].as_array().unwrap()) {
            assert!(matches!(n["kind"].as_str(), Some("new" | "better" | "fixed" | "gone")), "{n}");
        }
        assert!(SIGNER.trim().is_empty() || mp_update::key(SIGNER).is_some());
    }
}
