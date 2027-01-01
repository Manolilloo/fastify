//! La caché de audio contra un servidor de mentira que falla de todas las maneras vistas en el de verdad.

use mp_audio::{AudioCache, CacheEvent};
use mp_core::{ErrorKind, SourceError};
use mp_sources::{
    Playable, Resolver,
    http::{Http, Request, Response},
};
use std::{
    fs,
    io::{Cursor, Read, Seek, SeekFrom},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering::SeqCst},
        mpsc,
    },
    time::{Duration, Instant},
};

const MB: usize = 1 << 20;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Ok,
    Offline,
    Forbidden,
    /// Corta cada respuesta a mitad.
    Cut,
    Server(u16),
    /// Otro archivo distinto con el enlace nuevo.
    OtherSize,
}

struct Server {
    data: Vec<u8>,
    mode: Mutex<Mode>,
    /// Peticiones que quedan antes de volver a la normalidad; 0 es siempre.
    left: AtomicU32,
    requests: AtomicU32,
    resolves: AtomicU32,
    resolve_error: Mutex<Option<ErrorKind>>,
    /// Solo vale el enlace dado en esta tanda.
    valid_link: AtomicU32,
    /// Hasta este, los enlaces solo dan el principio.
    capped: AtomicU32,
    slow: Mutex<Duration>,
    /// Lo que tarda en cerrarse cada respuesta ya leída.
    slow_end: Mutex<Duration>,
}

struct Body(Cursor<Vec<u8>>, Duration);
impl Read for Body {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(b)
    }
}
impl Drop for Body {
    fn drop(&mut self) {
        std::thread::sleep(self.1);
    }
}

impl Server {
    fn new(size: usize) -> Arc<Self> {
        Arc::new(Self {
            data: (0..size).map(|i| (i as u32).wrapping_mul(2654435761).to_le_bytes()[3]).collect(),
            mode: Mutex::new(Mode::Ok),
            left: AtomicU32::new(0),
            requests: AtomicU32::new(0),
            resolves: AtomicU32::new(0),
            resolve_error: Mutex::new(None),
            valid_link: AtomicU32::new(0),
            capped: AtomicU32::new(0),
            slow: Mutex::new(Duration::ZERO),
            slow_end: Mutex::new(Duration::ZERO),
        })
    }
    fn fail(&self, m: Mode, times: u32) {
        *self.mode.lock().unwrap() = m;
        self.left.store(times, SeqCst);
    }
}

impl Http for Server {
    fn open(&self, r: &Request) -> Result<Response, SourceError> {
        self.requests.fetch_add(1, SeqCst);
        std::thread::sleep(*self.slow.lock().unwrap());
        let mode = {
            let mut m = self.mode.lock().unwrap();
            let now = *m;
            if self.left.load(SeqCst) > 0 && self.left.fetch_sub(1, SeqCst) == 1 {
                *m = Mode::Ok;
            }
            now
        };
        let end = *self.slow_end.lock().unwrap();
        let reply =
            |status, headers, body: Vec<u8>| Ok(Response { status, headers, body: Box::new(Body(Cursor::new(body), end)) });
        let link: u32 = r.url.rsplit('/').next().unwrap().parse().unwrap();
        if link < self.valid_link.load(SeqCst) {
            return reply(403, vec![], vec![]);
        }
        let range = r.headers.iter().find(|h| h.0 == "Range").unwrap().1.trim_start_matches("bytes=").to_string();
        let (a, b) = range.split_once('-').unwrap();
        if link <= self.capped.load(SeqCst) && a != "0" {
            return reply(403, vec![], vec![]);
        }
        let (a, b) = (a.parse::<usize>().unwrap(), (b.parse::<usize>().unwrap() + 1).min(self.data.len()));
        let mut body = self.data[a..b].to_vec();
        let mut total = self.data.len();
        match mode {
            Mode::Offline => return Err(SourceError::new(ErrorKind::Offline, "sin red")),
            Mode::Forbidden => return reply(403, vec![], vec![]),
            Mode::Server(s) => return reply(s, vec![], vec![]),
            Mode::Cut => body.truncate(body.len() / 2 + 1),
            Mode::OtherSize => total += 5,
            Mode::Ok => {}
        }
        reply(206, vec![("content-range".into(), format!("bytes {a}-{}/{total}", b - 1))], body)
    }
}

impl Resolver for Server {
    fn resolve(&self, _: &str) -> Result<Playable, SourceError> {
        let n = self.resolves.fetch_add(1, SeqCst) + 1;
        if let Some(k) = *self.resolve_error.lock().unwrap() {
            return Err(SourceError::new(k, "provocado"));
        }
        Ok(Playable {
            url: format!("https://audio.test/{n}"),
            headers: vec![],
            size: Some(self.data.len() as u64),
            duration_ms: None,
            ext: "webm".into(),
            codec: "opus".into(),
            bitrate: None,
            available_at: None,
        })
    }
}

fn dir_of(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mp-cache-{name}-{}", std::process::id()))
}
fn dir(name: &str) -> PathBuf {
    let d = dir_of(name);
    let _ = fs::remove_dir_all(&d);
    d
}
fn cache(name: &str, s: &Arc<Server>, max: u64) -> (AudioCache, mpsc::Receiver<CacheEvent>) {
    let c = AudioCache::new(dir(name), max, s.clone(), s.clone()).unwrap().with_beat(Duration::from_millis(10));
    let (tx, rx) = mpsc::channel();
    c.on_event(move |e| {
        let _ = tx.send(e);
    });
    (c, rx)
}
fn all(c: &AudioCache, id: &str) -> Vec<u8> {
    let mut v = Vec::new();
    c.open(id).read_to_end(&mut v).unwrap();
    v
}
fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(5), "no llega: {what}");
        std::thread::sleep(Duration::from_millis(3));
    }
}

#[test]
fn whole_file_then_from_disk() {
    let s = Server::new(3 * MB + 777);
    let (c, _rx) = cache("entero", &s, u64::MAX);
    assert!(all(&c, "a") == s.data);
    until("guardada", || c.is_cached("a"));
    let n = s.requests.load(SeqCst);
    assert!(all(&c, "a") == s.data);
    assert_eq!((s.requests.load(SeqCst), s.resolves.load(SeqCst)), (n, 1), "la segunda vez no usa la red");
}

#[test]
fn going_back_to_a_skipped_song_does_not_ask_again() {
    let s = Server::new(20 * MB);
    *s.slow.lock().unwrap() = Duration::from_millis(10);
    let (c, _rx) = cache("volver", &s, u64::MAX);
    let skip = || {
        c.open("a").read_exact(&mut [0u8; 10]).unwrap();
        // Hasta que la suelta del todo.
        until("dejarla", || fs::read_dir(dir_of("volver")).unwrap().count() == 0);
    };
    skip();
    skip();
    assert_eq!(s.resolves.load(SeqCst), 1);
    // Si el enlace ya no vale, se pide otro sin esperar ni molestar.
    s.valid_link.store(2, SeqCst);
    assert!(all(&c, "a") == s.data);
    assert_eq!(s.resolves.load(SeqCst), 2);
}

#[test]
fn seeks_do_not_wait_for_the_rest() {
    let s = Server::new(20 * MB);
    *s.slow.lock().unwrap() = Duration::from_millis(25);
    let (c, _rx) = cache("saltos", &s, u64::MAX);
    let mut r = c.open("a");
    let mut b = [0u8; 1000];
    r.read_exact(&mut b).unwrap();
    for at in [19 * MB, 5 * MB + 3, 12 * MB, 10] {
        let n = s.requests.load(SeqCst);
        r.seek(SeekFrom::Start(at as u64)).unwrap();
        r.read_exact(&mut b).unwrap();
        assert!(b[..] == s.data[at..at + 1000]);
        assert!(s.requests.load(SeqCst) - n <= 3, "salta directo al sitio");
    }
    r.seek(SeekFrom::End(-1000)).unwrap();
    r.read_exact(&mut b).unwrap();
    assert!(b[..] == s.data[20 * MB - 1000..]);
}

#[test]
fn network_comes_and_goes() {
    let s = Server::new(4 * MB);
    let (c, rx) = cache("red", &s, u64::MAX);
    let mut r = c.open("a");
    s.fail(Mode::Offline, 9);
    let mut v = Vec::new();
    r.read_to_end(&mut v).unwrap();
    assert!(v == s.data);
    let e: Vec<_> = rx.try_iter().collect();
    assert!(e.contains(&CacheEvent::Stalled { id: "a".into(), kind: ErrorKind::Offline }));
    assert!(e.contains(&CacheEvent::Resumed { id: "a".into() }));
    assert_eq!(e.iter().filter(|e| matches!(e, CacheEvent::Stalled { .. })).count(), 1, "un aviso, no uno por intento");
}

#[test]
fn cuts_errors_and_expired_links() {
    let s = Server::new(4 * MB);
    let (c, _rx) = cache("cortes", &s, u64::MAX);
    s.fail(Mode::Cut, 5);
    assert!(all(&c, "a") == s.data);
    s.fail(Mode::Server(503), 3);
    assert!(all(&c, "b") == s.data);
    // Un 403 suelto se arregla esperando, sin pedir otro enlace.
    let n = s.resolves.load(SeqCst);
    s.fail(Mode::Forbidden, 1);
    assert!(all(&c, "c") == s.data);
    assert_eq!(s.resolves.load(SeqCst), n + 1);
    // El enlace caduca a mitad de la canción.
    *s.slow.lock().unwrap() = Duration::from_millis(5);
    let mut r = c.open("d");
    let mut b = vec![0u8; 1000];
    r.read_exact(&mut b).unwrap();
    s.valid_link.store(s.resolves.load(SeqCst) + 1, SeqCst);
    let mut v = Vec::new();
    r.read_to_end(&mut v).unwrap();
    assert!(v[..] == s.data[1000..]);
}

#[test]
fn capped_links_are_swapped_without_waiting() {
    let s = Server::new(3 * MB);
    let (c, rx) = cache("capados", &s, u64::MAX);
    s.capped.store(5, SeqCst);
    assert!(all(&c, "a") == s.data);
    assert_eq!(s.resolves.load(SeqCst), 6, "uno por cada capado, sin insistir con el mismo");
    assert!(!rx.try_iter().any(|e| matches!(e, CacheEvent::Failed { .. } | CacheEvent::Stalled { .. })));
    s.capped.store(u32::MAX, SeqCst);
    assert!(c.open("b").read_to_end(&mut Vec::new()).is_err(), "si lo están todos, se acaba");
}

#[test]
fn hopeless_cases_end_with_a_reason() {
    let s = Server::new(MB);
    let (c, rx) = cache("sin-remedio", &s, u64::MAX);
    let fails = |id: &str| {
        let mut v = Vec::new();
        assert!(c.open(id).read_to_end(&mut v).is_err());
        loop {
            if let CacheEvent::Failed { id: i, error } = rx.recv_timeout(Duration::from_secs(5)).unwrap()
                && i == id
            {
                return error.kind;
            }
        }
    };
    s.fail(Mode::Forbidden, 0);
    assert_eq!(fails("a"), ErrorKind::Outdated);
    s.fail(Mode::Server(500), 0);
    assert_eq!(fails("b"), ErrorKind::Transient);
    s.fail(Mode::Server(429), 0);
    assert_eq!(fails("c"), ErrorKind::RateLimited);
    s.fail(Mode::Ok, 0);
    for k in [ErrorKind::Unavailable, ErrorKind::Missing, ErrorKind::Outdated] {
        *s.resolve_error.lock().unwrap() = Some(k);
        assert_eq!(fails("d"), k);
    }
    // Después de fallar se puede volver a intentar, y no quedan restos.
    *s.resolve_error.lock().unwrap() = None;
    assert!(all(&c, "d") == s.data);
    let parts = fs::read_dir(std::env::temp_dir().join(format!("mp-cache-sin-remedio-{}", std::process::id()))).unwrap();
    until("sin restos", || true);
    assert_eq!(parts.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "part")).count(), 0);
}

#[test]
fn a_different_file_is_never_mixed_in() {
    let s = Server::new(4 * MB);
    *s.slow.lock().unwrap() = Duration::from_millis(10);
    let (c, _rx) = cache("mezcla", &s, u64::MAX);
    let mut r = c.open("a");
    r.read_exact(&mut [0u8; 100]).unwrap();
    s.fail(Mode::OtherSize, 0);
    assert!(r.read_to_end(&mut Vec::new()).is_err());
}

#[test]
fn cancel_wakes_a_blocked_read() {
    let s = Server::new(MB);
    s.fail(Mode::Offline, 0);
    let (c, _rx) = cache("cancelar", &s, u64::MAX);
    let mut r = c.open("a");
    let stop = r.canceller();
    let h = std::thread::spawn(move || r.read(&mut [0u8; 10]).is_err());
    std::thread::sleep(Duration::from_millis(30));
    let t = Instant::now();
    stop.cancel();
    assert!(h.join().unwrap());
    assert!(t.elapsed() < Duration::from_millis(200));
    // Sin lectores, deja de molestar a la red.
    std::thread::sleep(Duration::from_millis(250));
    let n = s.requests.load(SeqCst);
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(s.requests.load(SeqCst), n);
}

#[test]
fn next_song_is_ready_before_it_is_needed() {
    let s = Server::new(2 * MB);
    let (c, _rx) = cache("siguiente", &s, u64::MAX);
    c.prepare(Some("b"));
    until("preparada", || c.is_cached("b"));
    let n = s.requests.load(SeqCst);
    assert!(all(&c, "b") == s.data);
    assert_eq!(s.requests.load(SeqCst), n);
    // Cambiar de idea abandona la anterior.
    s.fail(Mode::Offline, 0);
    c.prepare(Some("x"));
    c.prepare(None);
    std::thread::sleep(Duration::from_millis(200));
    let n = s.requests.load(SeqCst);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(s.requests.load(SeqCst), n);
}

/// Quien lee puede acabar y soltarla justo antes de que se cierre el archivo.
#[test]
fn a_finished_song_is_never_thrown_away() {
    let s = Server::new(1000);
    *s.slow_end.lock().unwrap() = Duration::from_millis(60);
    let (c, _rx) = cache("justo", &s, u64::MAX);
    assert!(all(&c, "a") == s.data);
    until("guardada", || c.is_cached("a"));
}

#[test]
fn stays_within_its_limit() {
    let s = Server::new(MB);
    let (c, _rx) = cache("limite", &s, 3 * MB as u64 + 10);
    for id in ["a", "b", "c", "d", "e"] {
        all(&c, id);
        until(id, || c.is_cached(id));
        std::thread::sleep(Duration::from_millis(15));
    }
    until("limpieza", || c.used_bytes() <= 3 * MB as u64 + 10);
    assert!(!c.is_cached("a") && c.is_cached("e"));
    c.clear();
    assert_eq!(c.used_bytes(), 0);
}

#[test]
fn many_readers_at_once() {
    let s = Server::new(6 * MB + 5);
    let (c, _rx) = cache("muchos", &s, u64::MAX);
    std::thread::scope(|t| {
        for i in 0..8u64 {
            let (c, s) = (&c, &s);
            t.spawn(move || {
                let mut r = c.open("a");
                let at = i * 700_001;
                r.seek(SeekFrom::Start(at)).unwrap();
                let mut v = Vec::new();
                r.read_to_end(&mut v).unwrap();
                assert!(v[..] == s.data[at as usize..]);
            });
        }
    });
    assert_eq!(s.resolves.load(SeqCst), 1);
}
