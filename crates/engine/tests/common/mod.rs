//! Un YouTube, un reproductor y un catálogo de mentira que fallan cuando se les dice.
#![allow(dead_code)]

use mp_audio::{
    AudioCache,
    eq::Gains,
    player::{Clock, Device, Listener, Media, MediaKind, Player, PlayerEvent, Sound},
};
use mp_core::{ArtistRef, ErrorKind, SourceError, SourceRef, Track};
use mp_engine::{Command, Deps, Engine, Event, PlayerState, Status, Timing};
use mp_engine::{
    app::{App, Parts},
    engine::Offline,
};
use mp_library::{Library, Opened};
use mp_lyrics::lrclib::LrcLib;
use mp_sources::{
    AlbumHit, AlbumPage, ArtistPage, Catalog, Names, Playable, PlaylistPage, Resolver, SearchKind, SearchResults, TimedLine,
    http::{Http, Request, Response},
};
use mp_sources::{gate::Gate, http::FakeHttp};
use std::{
    collections::HashMap,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const SIZE: usize = 700_000;

#[derive(Default)]
pub struct Net {
    pub offline: Mutex<bool>,
    /// Cuánto tarda en saberse el enlace.
    pub slow: Mutex<Duration>,
    pub broken: Mutex<HashMap<String, ErrorKind>>,
    pub resolved: Mutex<Vec<String>>,
    pub catalog: Mutex<Vec<Track>>,
    pub searches: Mutex<u32>,
    pub updates: Mutex<Vec<Result<Option<String>, SourceError>>>,
    pub update_calls: Mutex<u32>,
    /// Trozos de audio pedidos: vídeo y por dónde empieza.
    pub ranges: Mutex<Vec<(String, usize)>>,
    /// Trozos que se sirven antes de quedarse sin red.
    pub left: Mutex<Option<u32>>,
    /// Bytes tras los que se corta cada trozo.
    pub cut: Mutex<Option<usize>>,
    /// Cuánto tarda cada trozo.
    pub drip: Mutex<Duration>,
    pub free: Mutex<Option<u64>>,
    /// Nombre del artista en su idioma.
    pub native: Mutex<Option<String>>,
    pub native_calls: Mutex<u32>,
    /// Relacionadas de cada canción, y las que se han pedido.
    pub related: Mutex<HashMap<String, Vec<Track>>>,
    pub related_calls: Mutex<Vec<String>>,
    /// Páginas que no son audio, por un trozo de su dirección.
    pub pages: Mutex<HashMap<String, Vec<u8>>>,
    pub artist: Mutex<Option<ArtistPage>>,
    /// Por identificador; si no está, vale `artist`.
    pub artists: Mutex<HashMap<String, ArtistPage>>,
    pub artist_calls: Mutex<Vec<String>>,
    pub popular: Mutex<Vec<Track>>,
    /// La letra que da YouTube.
    pub lyrics: Mutex<Option<Vec<TimedLine>>>,
    /// Portada que sirve la red, y las que se han pedido.
    pub image: Mutex<Option<Vec<u8>>>,
    pub images: Mutex<Vec<String>>,
}

/// Lo que trae el audio de mentira en cada posición.
pub fn audio(from: usize, to: usize) -> Vec<u8> {
    (from..to).map(|i| (i % 251) as u8).collect()
}

pub struct NoDownloads;
impl Offline for NoDownloads {
    fn file(&self, _: i64) -> Option<String> {
        None
    }
    fn broken(&self, _: i64) {}
}

impl Resolver for Net {
    fn resolve(&self, id: &str) -> Result<Playable, SourceError> {
        self.resolved.lock().unwrap().push(id.into());
        std::thread::sleep(*self.slow.lock().unwrap());
        self.check()?;
        if let Some(k) = self.broken.lock().unwrap().get(id) {
            return Err(SourceError::new(*k, "provocado"));
        }
        Ok(Playable {
            url: format!("http://x/{id}"),
            headers: vec![],
            size: Some(SIZE as u64),
            duration_ms: None,
            ext: "webm".into(),
            codec: "opus".into(),
            bitrate: None,
            available_at: None,
        })
    }
}
impl Net {
    pub fn check(&self) -> Result<(), SourceError> {
        if *self.offline.lock().unwrap() { Err(SourceError::new(ErrorKind::Offline, "sin red")) } else { Ok(()) }
    }
    pub fn break_id(&self, id: &str, k: Option<ErrorKind>) {
        let mut b = self.broken.lock().unwrap();
        match k {
            Some(k) => b.insert(id.into(), k),
            None => b.remove(id),
        };
    }
}
impl Http for Net {
    fn open(&self, r: &Request) -> Result<Response, SourceError> {
        if let Some((_, page)) = self.pages.lock().unwrap().iter().find(|(k, _)| r.url.contains(k.as_str())) {
            return Ok(Response { status: 200, headers: Vec::new(), body: Box::new(Cursor::new(page.clone())) });
        }
        self.check()?;
        let Some((_, range)) = r.headers.iter().find(|h| h.0 == "Range") else {
            self.images.lock().unwrap().push(r.url.clone());
            let body = self.image.lock().unwrap().clone().unwrap_or_else(|| b"\x89PNG portada".to_vec());
            return Ok(Response { status: 200, headers: vec![], body: Box::new(Cursor::new(body)) });
        };
        let (a, b) = range.trim_start_matches("bytes=").split_once('-').unwrap();
        let (a, b): (usize, usize) = (a.parse().unwrap(), b.parse::<usize>().unwrap().min(SIZE - 1));
        self.ranges.lock().unwrap().push((r.url.trim_start_matches("http://x/").into(), a));
        std::thread::sleep(*self.drip.lock().unwrap());
        if let Some(n) = self.left.lock().unwrap().as_mut() {
            if *n == 0 {
                *self.offline.lock().unwrap() = true;
                return Err(SourceError::new(ErrorKind::Offline, "sin red"));
            }
            *n -= 1;
        }
        let end = self.cut.lock().unwrap().map_or(b + 1, |c| (a + c).min(b + 1));
        Ok(Response {
            status: 206,
            headers: vec![("Content-Range".into(), format!("bytes {a}-{b}/{SIZE}"))],
            body: Box::new(Cursor::new(audio(a, end))),
        })
    }
}
impl Catalog for Net {
    fn search(&self, _: &str, k: SearchKind) -> Result<SearchResults, SourceError> {
        *self.searches.lock().unwrap() += 1;
        self.check()?;
        let tracks = if k == SearchKind::Songs { self.catalog.lock().unwrap().clone() } else { vec![] };
        Ok(SearchResults { tracks, ..Default::default() })
    }
    fn names(&self, _: &str, _: &str) -> Result<Option<Names>, SourceError> {
        *self.native_calls.lock().unwrap() += 1;
        std::thread::sleep(*self.slow.lock().unwrap());
        self.check()?;
        Ok(self.native.lock().unwrap().clone().map(|a| Names { title: "Canción a".into(), artists: vec![a] }))
    }
    fn lyrics(&self, _: &str) -> Result<Option<Vec<TimedLine>>, SourceError> {
        self.check()?;
        Ok(self.lyrics.lock().unwrap().clone())
    }
    fn album(&self, id: &str) -> Result<AlbumPage, SourceError> {
        self.check()?;
        let album = AlbumHit { id: id.into(), title: "Disco".into(), artist: "Varios".into(), ..Default::default() };
        Ok(AlbumPage { album, tracks: self.catalog.lock().unwrap().clone() })
    }
    fn related(&self, id: &str) -> Result<Vec<Track>, SourceError> {
        self.related_calls.lock().unwrap().push(id.into());
        std::thread::sleep(*self.slow.lock().unwrap());
        self.check()?;
        let r = self.related.lock().unwrap().get(id).cloned();
        r.ok_or_else(|| SourceError::new(ErrorKind::Unavailable, "no tiene relacionadas"))
    }
    fn popular(&self) -> Result<Vec<Track>, SourceError> {
        self.check()?;
        Ok(self.popular.lock().unwrap().clone())
    }
    fn artist(&self, id: &str) -> Result<ArtistPage, SourceError> {
        self.artist_calls.lock().unwrap().push(id.into());
        self.check()?;
        if let Some(p) = self.artists.lock().unwrap().get(id) {
            return Ok(p.clone());
        }
        self.artist.lock().unwrap().clone().ok_or_else(|| SourceError::new(ErrorKind::Unavailable, "no hay"))
    }
    fn playlist(&self, id: &str) -> Result<PlaylistPage, SourceError> {
        self.check()?;
        let tracks = self.catalog.lock().unwrap().clone();
        Ok(PlaylistPage { id: id.into(), title: "Pública".into(), tracks, unavailable: 1, cover: None })
    }
}

/// Lee de verdad de la caché; el tiempo corre, pero solo acaba cuando se le dice.
pub struct FakePlayer {
    inner: Arc<Inner>,
}
struct Inner {
    events: Listener,
    cache: Arc<AudioCache>,
    st: Mutex<St>,
}
#[derive(Default)]
struct St {
    now: Option<Media>,
    next: Option<Media>,
    paused: bool,
    volume: f32,
    eq: Option<Gains>,
    direct: bool,
    sound: Option<Sound>,
    device: Option<String>,
    devices: Vec<Device>,
    clock: Clock,
    log: Vec<String>,
}

impl Inner {
    fn begin(self: &Arc<Self>, m: Media, start: u32) {
        let me = self.clone();
        std::thread::spawn(move || {
            let alive = |s: &St| s.now.as_ref().is_some_and(|n| n.token == m.token);
            let r = match &m.kind {
                MediaKind::File(p) => std::fs::metadata(p).map(|_| ()).map_err(|e| e.to_string()),
                MediaKind::Cached(id) => {
                    let mut r = me.cache.open(id);
                    // Como mpv: suena con lo primero y sigue leyendo.
                    let mut b = [0u8; 4096];
                    match r.read_exact(&mut b) {
                        Ok(()) => {
                            me.started(&m, start);
                            std::io::copy(&mut r, &mut std::io::sink()).map(|_| ()).map_err(|e| e.to_string())
                        }
                        Err(e) => Err(e.to_string()),
                    }
                }
            };
            if !alive(&me.st.lock().unwrap()) {
                return;
            }
            match r {
                Ok(()) if matches!(m.kind, MediaKind::File(_)) => me.started(&m, start),
                Ok(()) => {}
                Err(message) => (me.events)(PlayerEvent::Failed { token: m.token, message }),
            }
        });
    }
    fn started(&self, m: &Media, start: u32) {
        let c = {
            let mut s = self.st.lock().unwrap();
            if s.now.as_ref().is_none_or(|n| n.token != m.token) {
                return;
            }
            s.log.push(match &m.kind {
                MediaKind::File(p) => format!("suena {}", p.rsplit(['/', '\\']).next().unwrap()),
                MediaKind::Cached(i) => format!("suena {i}"),
            });
            s.clock = Clock { position_ms: start.into(), at_ms: Clock::now_ms(), rate: if s.paused { 0.0 } else { 1.0 } };
            s.clock
        };
        (self.events)(PlayerEvent::Started { token: m.token, duration_ms: None });
        (self.events)(PlayerEvent::Clock(c));
    }
}

impl Player for FakePlayer {
    fn load(&self, m: &Media, start_ms: u32, paused: bool) {
        let mut s = self.inner.st.lock().unwrap();
        (s.now, s.next, s.paused) = (Some(m.clone()), None, paused);
        drop(s);
        self.inner.begin(m.clone(), start_ms);
    }
    fn prepare(&self, n: Option<&Media>) {
        self.inner.st.lock().unwrap().next = n.cloned();
    }
    fn pause(&self, p: bool) {
        let mut s = self.inner.st.lock().unwrap();
        s.paused = p;
        if s.now.is_some() && s.clock.at_ms > 0.0 {
            let now = Clock::now_ms();
            s.clock = Clock { position_ms: s.clock.at(now), at_ms: now, rate: if p { 0.0 } else { 1.0 } };
            let c = s.clock;
            drop(s);
            (self.inner.events)(PlayerEvent::Clock(c));
        }
    }
    fn seek(&self, ms: u32) {
        let mut s = self.inner.st.lock().unwrap();
        s.clock = Clock { position_ms: ms.into(), at_ms: Clock::now_ms(), ..s.clock };
        let c = s.clock;
        drop(s);
        (self.inner.events)(PlayerEvent::Clock(c));
    }
    fn equalizer(&self, g: Option<Gains>) {
        self.inner.st.lock().unwrap().eq = g;
    }
    fn direct(&self, on: bool) {
        self.inner.st.lock().unwrap().direct = on;
    }
    fn sound(&self) -> Option<Sound> {
        self.inner.st.lock().unwrap().sound.clone()
    }
    fn volume(&self, v: f32) {
        self.inner.st.lock().unwrap().volume = v;
    }
    fn stop(&self) {
        let mut s = self.inner.st.lock().unwrap();
        (s.now, s.next, s.clock) = (None, None, Clock::default());
    }
    fn devices(&self) -> Vec<Device> {
        self.inner.st.lock().unwrap().devices.clone()
    }
    fn set_device(&self, id: Option<&str>) {
        self.inner.st.lock().unwrap().device = id.map(Into::into);
    }
    fn clock(&self) -> Clock {
        self.inner.st.lock().unwrap().clock
    }
}

impl FakePlayer {
    pub fn new(events: Listener, cache: Arc<AudioCache>) -> Self {
        Self { inner: Arc::new(Inner { events, cache, st: Mutex::default() }) }
    }
    /// La canción llega a su final.
    pub fn end(&self) {
        let (old, next) = {
            let mut s = self.inner.st.lock().unwrap();
            let old = s.now.take().expect("no suena nada");
            s.now = s.next.take();
            (old, s.now.clone())
        };
        (self.inner.events)(PlayerEvent::Finished { token: old.token });
        if let Some(n) = next {
            self.inner.st.lock().unwrap().log.push("encadenada".into());
            self.inner.begin(n, 0);
        }
    }
    pub fn prepared(&self) -> Option<MediaKind> {
        self.inner.st.lock().unwrap().next.clone().map(|m| m.kind)
    }
    pub fn log(&self) -> Vec<String> {
        self.inner.st.lock().unwrap().log.clone()
    }
    pub fn eq_now(&self) -> Option<Gains> {
        self.inner.st.lock().unwrap().eq
    }
    pub fn direct_now(&self) -> bool {
        self.inner.st.lock().unwrap().direct
    }
    /// Cambia lo que lleva la canción, con su aviso.
    pub fn sounds(&self, s: Sound) {
        self.inner.st.lock().unwrap().sound = Some(s);
        (self.inner.events)(PlayerEvent::Sound);
    }
    pub fn volume_now(&self) -> f32 {
        self.inner.st.lock().unwrap().volume
    }
    pub fn device_now(&self) -> Option<String> {
        self.inner.st.lock().unwrap().device.clone()
    }
    pub fn plug(&self, d: &[&str]) {
        let d: Vec<Device> = d.iter().map(|x| Device { id: (*x).into(), name: (*x).into() }).collect();
        self.inner.st.lock().unwrap().devices = d.clone();
        (self.inner.events)(PlayerEvent::Devices(d));
    }
    /// Lo que suena falla a mitad.
    pub fn fail(&self, message: &str) {
        let token = self.inner.st.lock().unwrap().now.as_ref().expect("no suena nada").token;
        (self.inner.events)(PlayerEvent::Failed { token, message: message.into() });
    }
    pub fn event(&self, e: PlayerEvent) {
        (self.inner.events)(e);
    }
}

pub struct Rig {
    pub net: Arc<Net>,
    pub lib: Arc<Library>,
    pub player: Arc<FakePlayer>,
    pub engine: Engine,
    pub cache: Arc<AudioCache>,
    pub events: Arc<Mutex<Vec<Event>>>,
    pub dir: PathBuf,
}

pub fn fast() -> Timing {
    let ms = Duration::from_millis;
    Timing {
        skipping: ms(60),
        prepare: ms(30),
        similar: ms(20),
        retry: ms(80),
        save: ms(20),
        save_playing: ms(100),
        update: Duration::from_secs(600),
        check: Duration::ZERO,
    }
}

pub fn track(id: &str, title: &str) -> Track {
    Track {
        title: title.into(),
        artists: vec![ArtistRef { name: "Artista de prueba".into(), id: None }],
        album: None,
        duration_ms: Some(200_000),
        isrc: None,
        cover: None,
        source: SourceRef::youtube(id),
        video: false,
    }
}

impl Rig {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mp-motor-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self::with(dir, Arc::new(Library::in_memory().unwrap()), Arc::default(), fast())
    }
    pub fn with(dir: PathBuf, lib: Arc<Library>, net: Arc<Net>, timing: Timing) -> Self {
        // Aquí se prueba la cola tal cual; seguir con música parecida se prueba en `radio.rs`.
        lib.set_setting("settings", &serde_json::json!({"autoplay": false})).unwrap();
        let cache = Arc::new(
            AudioCache::new(dir.join("audio"), 1 << 30, net.clone(), net.clone()).unwrap().with_beat(Duration::from_millis(5)),
        );
        let events: Arc<Mutex<Vec<Event>>> = Arc::default();
        let (e, n) = (events.clone(), net.clone());
        let deps = Deps {
            library: lib.clone(),
            cache: cache.clone(),
            catalog: net.clone(),
            offline: Arc::new(NoDownloads),
            update: Arc::new(move || {
                *n.update_calls.lock().unwrap() += 1;
                n.updates.lock().unwrap().pop().unwrap_or(Ok(None)).inspect(|v| {
                    if v.is_some() {
                        n.broken.lock().unwrap().retain(|_, k| *k != ErrorKind::Outdated);
                    }
                })
            }),
            blocked: Arc::new(|| None),
            emit: Arc::new(move |x| e.lock().unwrap().push(x)),
            timing,
        };
        let mut p = None;
        let c = cache.clone();
        let engine = Engine::new(deps, |events| {
            let f = Arc::new(FakePlayer::new(events, c));
            p = Some(f.clone());
            f
        });
        Self { net, lib, player: p.unwrap(), engine, cache, events, dir }
    }
    /// Da de alta canciones con esos identificadores.
    pub fn songs(&self, ids: &[&str]) -> Vec<i64> {
        ids.iter().map(|i| self.lib.upsert(&track(i, &format!("Canción {i}"))).unwrap()).collect()
    }
    pub fn play(&self, ids: &[&str]) -> Vec<i64> {
        let songs = self.songs(ids);
        self.engine.send(Command::Play { songs: songs.clone(), start: Some(0), from: None });
        songs
    }
    pub fn wait(&self, what: &str, f: impl Fn(&PlayerState) -> bool) -> PlayerState {
        let t = Instant::now();
        loop {
            let s = self.engine.state();
            if f(&s) {
                return s;
            }
            assert!(t.elapsed() < Duration::from_secs(5), "no llega: {what}\n{s:?}\n{:?}", self.player.log());
            std::thread::sleep(Duration::from_millis(3));
        }
    }
    pub fn playing(&self, id: &str) -> PlayerState {
        let title = format!("Canción {id}");
        self.wait(&format!("que suene {id}"), |s| {
            s.status == Status::Playing && s.song.as_ref().is_some_and(|x| x.title == title)
        })
    }
    pub fn prepared(&self, id: &str) {
        self.wait(&format!("preparar {id}"), |_| self.player.prepared() == Some(MediaKind::Cached(id.into())));
    }
    pub fn notices(&self) -> Vec<&'static str> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| if let Event::Notice { code, .. } = e { Some(*code) } else { None })
            .collect()
    }
}

// ---- la app entera ----

pub struct T {
    pub app: App,
    pub net: Arc<Net>,
    pub web: Arc<FakeHttp>,
    pub events: Arc<Mutex<Vec<Event>>>,
    pub player: Arc<FakePlayer>,
}

pub fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mp-app-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

pub fn open(d: &Path, net: Arc<Net>) -> T {
    let web = Arc::new(FakeHttp::default());
    let events: Arc<Mutex<Vec<Event>>> = Arc::default();
    let e = events.clone();
    let (library, opened) = Library::open(d.join("b.db")).unwrap();
    assert!(matches!(opened, Opened::Normal));
    let parts = Parts {
        library,
        opened,
        http: net.clone(),
        resolver: net.clone(),
        catalog: net.clone(),
        slow_catalog: net.clone(),
        batch_catalog: net.clone(),
        lrclib: LrcLib::new(web.clone()).without_waiting(),
        gate: Arc::new(Gate::open()),
        update: Arc::new(|| Ok(None)),
        tool_version: Box::new(|| Ok("prueba".into())),
        slow_resolver: net.clone(),
        pictures: net.clone(),
        free: {
            let n = net.clone();
            Arc::new(move |_| *n.free.lock().unwrap())
        },
        download_gap: Duration::from_millis(2),
        audio_dir: d.join("audio"),
        downloads_dir: d.join("descargas"),
        timing: fast(),
    };
    let mut player = None;
    let app = App::with(
        parts,
        move |x| e.lock().unwrap().push(x),
        |events, cache| {
            let f = Arc::new(FakePlayer::new(events, cache.clone()));
            player = Some(f.clone());
            f
        },
    )
    .unwrap();
    T { app, net, web, events, player: player.unwrap() }
}

impl T {
    pub fn new(name: &str) -> Self {
        open(&dir(name), Arc::default())
    }
    pub fn until(&self, what: &str, f: impl Fn(&App) -> bool) {
        let t = Instant::now();
        while !f(&self.app) {
            assert!(t.elapsed() < Duration::from_secs(5), "no llega: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
