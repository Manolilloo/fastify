//! La ventana, la bandeja y las teclas multimedia. Nada de lógica: todo se pide a `mp-engine`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod folder;

use mp_core::{ErrorKind, SourceError};
use mp_engine::{App, Command, Event, Paths, PlayerState, Status};
use mp_keys::{Card, Cover, Key, MediaKeys};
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
}

#[tauri::command]
fn window(w: WebviewWindow, action: WindowAction) -> tauri::Result<()> {
    match action {
        WindowAction::Minimize => w.minimize(),
        WindowAction::Maximize if w.is_maximized()? => w.unmaximize(),
        WindowAction::Maximize => w.maximize(),
        WindowAction::Close => w.close(),
        WindowAction::Drag => w.start_dragging(),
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

fn setup(h: &AppHandle, shared: &Shared) -> Result<(), Box<dyn std::error::Error>> {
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
    let app = App::open(&paths(h)?, move |e| {
        if let (Event::Player { state }, Some(shown)) = (&e, &shown) {
            let mut w = shown.lock().unwrap_or_else(|e| e.into_inner());
            w.update(state, |id| s.get()?.file_cover(id).map(|c| c.0));
        }
        let _ = out.emit("mp", &e);
    })
    .map_err(|e| e.to_string())?;
    let _ = shared.set(app);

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
    let (s, c) = (shared.clone(), shared.clone());
    let mut context = tauri::generate_context!();
    // Con otros datos es otra app: puede estar abierta a la vez que la normal.
    if std::env::var_os("MP_DATA").is_some() {
        context.config_mut().identifier += ".prueba";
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
        .invoke_handler(tauri::generate_handler![api, window, mini, pick_folder])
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
                done.respond(r.body(body).unwrap_or_default());
            });
        })
        .on_window_event({
            let s = shared.clone();
            move |w, e| {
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
        .setup(move |a| setup(a.handle(), &s))
        .build(context)
        .expect("no se puede arrancar")
        .run(move |_, e| match e {
            // Sin ventanas la app sigue en la bandeja; solo se sale al pedirlo.
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            RunEvent::Exit => {
                if let Some(a) = shared.get() {
                    a.close();
                }
            }
            _ => {}
        });
}
