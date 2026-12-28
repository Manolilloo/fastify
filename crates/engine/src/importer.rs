//! Busca en segundo plano las canciones de las listas importadas. Lo pendiente vive en la biblioteca:
//! si se cierra la app o se va la red, sigue por donde iba.

use crate::event::Event;
use mp_core::{ArtistRef, ErrorKind, SourceError, SourceRef, Track, matching::Verdict};
use mp_library::{Library, PendingEntry, files};
use mp_sources::{
    Catalog, SearchKind,
    import::{ArtistIds, Disc, Tried, deep, quick},
};
use std::{
    collections::{HashMap, VecDeque},
    path::Path,
    sync::{Arc, Condvar, Mutex},
    thread::JoinHandle,
    time::Duration,
};

type Emit = Arc<dyn Fn(Event) + Send + Sync>;
type Blocked = Arc<dyn Fn() -> Option<Duration> + Send + Sync>;
/// En qué disco está una canción de Spotify.
pub type DiscOf = Box<dyn Fn(&str) -> Option<Disc> + Send + Sync>;

#[derive(Default)]
struct Bell {
    state: Mutex<(bool, bool)>, // (hay trabajo, cerrar)
    ring: Condvar,
}

pub struct Importer {
    bell: Arc<Bell>,
    thread: Option<JoinHandle<()>>,
}

impl Importer {
    /// `catalog` tiene que ser el que va al ritmo de las listas.
    pub fn new(
        lib: Arc<Library>,
        catalog: Arc<dyn Catalog>,
        disc: DiscOf,
        blocked: Blocked,
        emit: Emit,
        retry: Duration,
    ) -> Self {
        let bell: Arc<Bell> = Arc::default();
        let b = bell.clone();
        let thread = std::thread::Builder::new()
            .name("importar".into())
            .spawn(move || run(&lib, &*catalog, &disc, &blocked, &emit, retry, &b))
            .ok();
        Self { bell, thread }
    }

    /// Hay canciones nuevas que buscar.
    pub fn wake(&self) {
        self.bell.state.lock().unwrap_or_else(|e| e.into_inner()).0 = true;
        self.bell.ring.notify_all();
    }
}

impl Drop for Importer {
    fn drop(&mut self) {
        self.bell.state.lock().unwrap_or_else(|e| e.into_inner()).1 = true;
        self.bell.ring.notify_all();
        // No se espera al hilo: puede estar en mitad de una petición, y lo pendiente ya está guardado.
        drop(self.thread.take());
    }
}

impl Bell {
    /// Duerme hasta que haya trabajo o pase el plazo. Falso si hay que cerrar.
    fn wait(&self, limit: Option<Duration>) -> bool {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !s.0 && !s.1 {
            s = match limit {
                Some(d) => self.ring.wait_timeout(s, d).unwrap_or_else(|e| e.into_inner()).0,
                None => self.ring.wait_while(s, |s| !s.0 && !s.1).unwrap_or_else(|e| e.into_inner()),
            };
        }
        s.0 = false;
        !s.1
    }
    fn closing(&self) -> bool {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).1
    }
}

/// Las que se buscan a la vez.
const TOGETHER: usize = 4;

struct Work<'a> {
    lib: &'a Library,
    cat: &'a dyn Catalog,
    ids: ArtistIds,
    disc: &'a DiscOf,
}

fn run(lib: &Library, cat: &dyn Catalog, disc: &DiscOf, blocked: &Blocked, emit: &Emit, retry: Duration, bell: &Bell) {
    let work = Work { lib, cat, ids: ArtistIds::remembering(), disc };
    let mut odd: HashMap<i64, u32> = HashMap::new(); // fallos raros con cada canción
    // Las que no salen a la primera esperan al final: así la lista se llena enseguida.
    let mut later: VecDeque<(PendingEntry, Tried)> = VecDeque::new();
    while !bell.closing() {
        let skip: Vec<i64> = later.iter().map(|l| l.0.id).collect();
        let fresh = lib.next_imports(TOGETHER, &skip).unwrap_or_default();
        let jobs: Vec<(PendingEntry, Option<Tried>)> = if fresh.is_empty() {
            let some = later.len().min(TOGETHER);
            let some = later.drain(..some).filter(|l| lib.import_pending(l.0.id).unwrap_or(false));
            some.map(|(i, t)| (i, Some(t))).collect()
        } else {
            fresh.into_iter().map(|i| (i, None)).collect()
        };
        if jobs.is_empty() {
            if later.is_empty() && !bell.wait(None) {
                return;
            }
            continue;
        }
        let done: Vec<(PendingEntry, Result<Option<Tried>, SourceError>)> = std::thread::scope(|s| {
            let all: Vec<_> = jobs
                .into_iter()
                .map(|(i, tried)| {
                    let work = &work;
                    s.spawn(move || {
                        let r = one(work, &i, tried);
                        if matches!(r, Ok(None)) {
                            emit(Event::Import { playlist: i.playlist });
                        }
                        (i, r)
                    })
                })
                .collect();
            all.into_iter().filter_map(|t| t.join().ok()).collect()
        });
        let mut pause: Option<Duration> = None;
        for (item, r) in done {
            let give_up = match r {
                Ok(None) => false,
                Ok(Some(tried)) => {
                    later.push_back((item, tried));
                    continue;
                }
                Err(e) if e.kind.retryable() || e.kind == ErrorKind::Outdated => {
                    // Con YouTube cambiado no sirve insistir: se deja para otro rato.
                    let wait = if e.kind == ErrorKind::Outdated { retry * 60 } else { retry };
                    pause = pause.max(Some(blocked().unwrap_or(wait).max(wait)));
                    let n = odd.entry(item.id).or_default();
                    *n += u32::from(e.kind == ErrorKind::Transient);
                    *n >= 5
                }
                Err(_) => true,
            };
            if give_up {
                let _ = lib.doubt_import(item.id, &[]);
                emit(Event::Import { playlist: item.playlist });
            }
        }
        if let Some(p) = pause
            && !bell.wait(Some(p))
        {
            return;
        }
    }
}

/// Una canción. `tried`: ya se buscó por encima y no bastó.
fn one(w: &Work, i: &PendingEntry, tried: Option<Tried>) -> Result<Option<Tried>, SourceError> {
    let (lib, cat) = (w.lib, w.cat);
    let db = |e: mp_library::DbError| SourceError::new(ErrorKind::Fatal, e.0);
    let want = &i.entry.wanted;
    match &i.entry.direct {
        Some(s) if s.source == "local" => {
            if let Some(t) = files::read_track(Path::new(&s.id)) {
                lib.accept_import(i.id, &t).map_err(db)?;
                return Ok(None);
            }
        }
        // Es un enlace: solo falta saber cómo se llama.
        Some(s) => {
            let t = by_id(cat, s)?.unwrap_or_else(|| Track {
                title: want.title.clone(),
                artists: want.artists.iter().map(|n| ArtistRef { name: n.clone(), id: None }).collect(),
                album: None,
                duration_ms: want.duration_ms,
                isrc: None,
                cover: None,
                source: s.clone(),
                video: true,
            });
            lib.accept_import(i.id, &t).map_err(db)?;
            return Ok(None);
        }
        None => {}
    }
    let tried = match tried {
        Some(t) => t,
        None => {
            let t = quick(cat, want, &w.ids)?;
            if !t.sure() {
                return Ok(Some(t));
            }
            t
        }
    };
    let f = if tried.sure() {
        tried.finish()
    } else {
        let disc = i.entry.spotify.as_deref().and_then(|s| (w.disc)(s));
        deep(cat, want, &w.ids, disc.as_ref(), tried)?
    };
    match (f.verdict, f.candidates.first()) {
        (Verdict::Sure, Some(c)) => lib.accept_import(i.id, &c.track).map(|_| None).map_err(db),
        _ => lib.doubt_import(i.id, &f.candidates).map(|()| None).map_err(db),
    }
}

/// Ficha de un vídeo a partir de su identificador.
pub fn by_id(cat: &dyn Catalog, s: &SourceRef) -> Result<Option<Track>, SourceError> {
    for kind in [SearchKind::Songs, SearchKind::Videos] {
        if let Some(t) = cat.search(&s.id, kind)?.tracks.into_iter().find(|t| t.source == *s) {
            return Ok(Some(t));
        }
    }
    Ok(None)
}
