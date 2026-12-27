//! Teclas multimedia y ficha de «sonando ahora» de Windows. Tiene su propia ventana oculta: funciona aunque
//! la de la app esté cerrada.

use std::{sync::mpsc::channel, thread::JoinHandle, time::Duration};
use windows::{
    Foundation::{TimeSpan, TypedEventHandler, Uri},
    Media::{
        MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs, SystemMediaTransportControls,
        SystemMediaTransportControlsButton as Button, SystemMediaTransportControlsButtonPressedEventArgs,
        SystemMediaTransportControlsTimelineProperties,
    },
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            Threading::GetCurrentThreadId,
            WinRT::{ISystemMediaTransportControlsInterop, RO_INIT_MULTITHREADED, RoInitialize},
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, MSG, PostThreadMessageW,
            RegisterClassW, WINDOW_EX_STYLE, WM_QUIT, WNDCLASSW, WS_OVERLAPPED,
        },
    },
    core::{HSTRING, Result, factory, w},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Play,
    Pause,
    Next,
    Previous,
    Stop,
    Seek(u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Cover {
    #[default]
    None,
    Url(String),
    Image(Vec<u8>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Cover,
    pub has_next: bool,
}

pub struct MediaKeys {
    controls: SystemMediaTransportControls,
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: se pasan tal cual los argumentos que da Windows.
    unsafe { DefWindowProcW(h, m, w, l) }
}

impl MediaKeys {
    pub fn new(on_key: impl Fn(Key) + Send + Sync + 'static) -> Result<Self> {
        let (tx, rx) = channel();
        let thread = std::thread::Builder::new().name("teclas".into()).spawn(move || {
            // SAFETY: la ventana se crea, atiende y destruye en este mismo hilo.
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
                let made = (|| {
                    let module = GetModuleHandleW(None)?.into();
                    let class = w!("reproductor-teclas");
                    RegisterClassW(&WNDCLASSW {
                        lpfnWndProc: Some(proc),
                        hInstance: module,
                        lpszClassName: class,
                        ..Default::default()
                    });
                    let window = CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        class,
                        w!(""),
                        WS_OVERLAPPED,
                        0,
                        0,
                        0,
                        0,
                        None,
                        None,
                        Some(module),
                        None,
                    )?;
                    let c: SystemMediaTransportControls =
                        factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?.GetForWindow(window)?;
                    Ok::<_, windows::core::Error>((window, c))
                })();
                let window = made.as_ref().ok().map(|m| m.0);
                let _ = tx.send((made.map(|m| m.1), GetCurrentThreadId()));
                if let Some(w) = window {
                    let mut m = MSG::default();
                    while GetMessageW(&mut m, None, 0, 0).as_bool() {
                        DispatchMessageW(&m);
                    }
                    let _ = DestroyWindow(w);
                }
            }
        });
        let fail = |m: &str| windows::core::Error::new(windows::core::HRESULT(0x80004005u32 as i32), m);
        let thread = thread.map_err(|e| fail(&e.to_string()))?;
        let (controls, thread_id) = rx.recv_timeout(Duration::from_secs(5)).map_err(|_| fail("sin respuesta"))?;
        let me = Self { controls: controls?, thread_id, thread: Some(thread) };
        let c = &me.controls;
        c.SetIsEnabled(false)?;
        c.SetIsPlayEnabled(true)?;
        c.SetIsPauseEnabled(true)?;
        c.SetIsStopEnabled(true)?;
        c.SetIsPreviousEnabled(true)?;
        let on_key = std::sync::Arc::new(on_key);
        let k = on_key.clone();
        c.ButtonPressed(&TypedEventHandler::<_, SystemMediaTransportControlsButtonPressedEventArgs>::new(move |_, a| {
            if let Some(a) = a.as_ref() {
                let key = match a.Button()? {
                    Button::Play => Key::Play,
                    Button::Pause => Key::Pause,
                    Button::Next => Key::Next,
                    Button::Previous => Key::Previous,
                    Button::Stop => Key::Stop,
                    _ => return Ok(()),
                };
                k(key);
            }
            Ok(())
        }))?;
        c.PlaybackPositionChangeRequested(&TypedEventHandler::<_, PlaybackPositionChangeRequestedEventArgs>::new(
            move |_, a| {
                if let Some(a) = a.as_ref() {
                    on_key(Key::Seek((a.RequestedPlaybackPosition()?.duration / 10_000).max(0) as u32));
                }
                Ok(())
            },
        ))?;
        Ok(me)
    }

    /// Cambia la ficha. `None` la quita de Windows.
    pub fn card(&self, card: Option<&Card>) -> Result<()> {
        let c = &self.controls;
        let Some(card) = card else {
            c.DisplayUpdater()?.ClearAll()?;
            return c.SetIsEnabled(false);
        };
        c.SetIsEnabled(true)?;
        c.SetIsNextEnabled(card.has_next)?;
        let u = c.DisplayUpdater()?;
        u.SetType(MediaPlaybackType::Music)?;
        let m = u.MusicProperties()?;
        m.SetTitle(&HSTRING::from(&card.title))?;
        m.SetArtist(&HSTRING::from(&card.artist))?;
        m.SetAlbumTitle(&HSTRING::from(&card.album))?;
        let cover = match &card.cover {
            Cover::None => None,
            Cover::Url(s) => Uri::CreateUri(&HSTRING::from(s)).and_then(|u| RandomAccessStreamReference::CreateFromUri(&u)).ok(),
            Cover::Image(b) => image(b).ok(),
        };
        u.SetThumbnail(cover.as_ref())?;
        u.Update()
    }

    pub fn playback(&self, playing: bool, position_ms: u32, duration_ms: u32) -> Result<()> {
        let c = &self.controls;
        c.SetPlaybackStatus(if playing { MediaPlaybackStatus::Playing } else { MediaPlaybackStatus::Paused })?;
        let t = |ms: u32| TimeSpan { duration: i64::from(ms) * 10_000 };
        let p = SystemMediaTransportControlsTimelineProperties::new()?;
        p.SetStartTime(t(0))?;
        p.SetMinSeekTime(t(0))?;
        p.SetEndTime(t(duration_ms))?;
        p.SetMaxSeekTime(t(duration_ms))?;
        p.SetPosition(t(position_ms.min(duration_ms)))?;
        c.UpdateTimelineProperties(&p)
    }
}

fn image(b: &[u8]) -> Result<RandomAccessStreamReference> {
    let s = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&s)?;
    w.WriteBytes(b)?;
    w.StoreAsync()?.join()?;
    w.DetachStream()?;
    s.Seek(0)?;
    RandomAccessStreamReference::CreateFromStream(&s)
}

impl Drop for MediaKeys {
    fn drop(&mut self) {
        let _ = self.controls.SetIsEnabled(false);
        // SAFETY: el hilo sigue vivo hasta recibir este mensaje.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;

    /// Windows ve la ficha y sus botones llegan a la app, igual que al pulsar las teclas.
    #[test]
    fn windows_sees_the_card_and_sends_keys() {
        let (tx, rx) = channel();
        let k = MediaKeys::new(move |key| {
            let _ = tx.send(key);
        })
        .unwrap();
        let title = format!("Prueba {}", std::process::id());
        k.card(Some(&Card { title: title.clone(), artist: "Nadie".into(), has_next: true, ..Default::default() })).unwrap();
        k.playback(true, 10_000, 60_000).unwrap();
        let m = Manager::RequestAsync().unwrap().join().unwrap();
        let t = Instant::now();
        let session = loop {
            let found = m.GetSessions().unwrap().into_iter().find(|s| {
                s.TryGetMediaPropertiesAsync()
                    .and_then(|p| p.join())
                    .and_then(|p| p.Title())
                    .is_ok_and(|x| x == title.as_str())
            });
            if let Some(s) = found {
                break s;
            }
            assert!(t.elapsed() < Duration::from_secs(5), "Windows no ve la ficha");
            std::thread::sleep(Duration::from_millis(50));
        };
        assert_eq!(session.GetTimelineProperties().unwrap().EndTime().unwrap().duration, 600_000_000);
        let next = || rx.recv_timeout(Duration::from_secs(3));
        assert!(session.TryPauseAsync().unwrap().join().unwrap());
        assert_eq!(next(), Ok(Key::Pause));
        assert!(session.TrySkipNextAsync().unwrap().join().unwrap());
        assert_eq!(next(), Ok(Key::Next));
        assert!(session.TryChangePlaybackPositionAsync(300_000_000).unwrap().join().unwrap());
        assert_eq!(next(), Ok(Key::Seek(30_000)));
    }
}
