//! La ventana, la bandeja y las teclas multimedia. Nada de lógica: todo se pide a `mp-engine`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use mp_core::{ErrorKind, SourceError};
use mp_engine::{App, Command, Event, Paths, PlayerState, Status};
use mp_keys::{Card, Cover, Key, MediaKeys};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
    http::Response,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

type Shared = Arc<OnceLock<App>>;

/// Única puerta de la interfaz: una orden de la lista cerrada de `docs/API.md`.
#[tauri::command]
async fn api(app: State<'_, Shared>, request: serde_json::Value) -> Result<serde_json::Value, SourceError> {
    let app = app.inner().clone();
    let run = move || match app.get() {
        Some(a) => a.call(request),
        None => Err(SourceError::new(ErrorKind::Transient, "la app aún está abriendo")),
    };
    tauri::async_runtime::spawn_blocking(run).await.unwrap_or_else(|e| Err(SourceError::new(ErrorKind::Fatal, e.to_string())))
}

/// Carpeta de trabajo: mientras no haya instalador, la del proyecto.
fn home() -> PathBuf {
    std::env::var_os("MP_HOME").map_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/..")), PathBuf::from)
}

fn paths() -> Paths {
    let home = home();
    let tools = home.join("herramientas");
    Paths {
        data: std::env::var_os("MP_DATA").map_or_else(|| home.join("datos"), PathBuf::from),
        tools: tools.join("yt-dlp-app"),
        ytdlp: [tools.join("yt-dlp/yt-dlp.exe")].into_iter().chain(mp_engine::system_ytdlp()).collect(),
        libmpv: vec![tools.join("libmpv/libmpv-2.dll")],
        silent: std::env::var_os("MP_SILENT").is_some(),
        no_update: std::env::var_os("MP_NO_UPDATE").is_some(),
    }
}

fn open_window(h: &AppHandle) {
    if let Some(w) = h.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let made = WebviewWindowBuilder::new(h, "main", WebviewUrl::default())
        .title("musicplayer-propio (interfaz de trabajo)")
        .inner_size(1100.0, 760.0)
        .min_inner_size(480.0, 360.0)
        .data_directory(paths().data.join("webview"))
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
                Some(_)
                    if x.offline
                        && let Some(b) = cover(x.id) =>
                {
                    Cover::Image(b)
                }
                Some(u) => Cover::Url(u.clone()),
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
    let app = App::open(&paths(), move |e| {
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
    let mut tray = TrayIconBuilder::new().menu(&menu).show_menu_on_left_click(false).tooltip("musicplayer-propio");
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
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|h, _, _| open_window(h)))
        .manage(shared.clone())
        .invoke_handler(tauri::generate_handler![api])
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
