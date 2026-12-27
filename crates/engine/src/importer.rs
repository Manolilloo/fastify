//! Busca en segundo plano las canciones de las listas importadas. Lo pendiente vive en la biblioteca:
//! si se cierra la app o se va la red, sigue por donde iba.

use crate::event::Event;
use mp_core::{ArtistRef, ErrorKind, SourceError, SourceRef, Track, matching::Verdict};
use mp_library::{Library, PendingEntry, files};
use mp_sources::{
    Catalog, SearchKind,
    import::{ArtistIds, find},
};
use std::{
    path::Path,
    sync::{Arc, Condvar, Mutex},
    thread::JoinHandle,
    time::Duration,
};

type Emit = Arc<dyn Fn(Event) + Send + Sync>;
type Blocked = Arc<dyn Fn() -> Option<Duration> + Send + Sync>;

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
    /// `catalog` tiene que ser el de ritmo lento.
    pub fn new(lib: Arc<Library>, catalog: Arc<dyn Catalog>, blocked: Blocked, emit: Emit, retry: Duration) -> Self {
        let bell: Arc<Bell> = Arc::default();
        let b = bell.clone();
        let thread = std::thread::Builder::new()
            .name("importar".into())
            .spawn(move || run(&lib, &*catalog, &blocked, &emit, retry, &b))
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

fn run(lib: &Library, cat: &dyn Catalog, blocked: &Blocked, emit: &Emit, retry: Duration, bell: &Bell) {
    let ids = ArtistIds::default();
    let mut odd = 0; // fallos raros seguidos con la misma canción
    while !bell.closing() {
        let item = match lib.next_import() {
            Ok(Some(i)) => i,
            _ => {
                if !bell.wait(None) {
                    return;
                }
                continue;
            }
        };
        match one(lib, cat, &ids, &item) {
            Ok(()) => odd = 0,
            Err(e) if e.kind.retryable() || e.kind == ErrorKind::Outdated => {
                odd += u32::from(e.kind == ErrorKind::Transient);
                if odd >= 5 {
                    let _ = lib.doubt_import(item.id, &[]);
                    odd = 0;
                }
                // Con YouTube cambiado no sirve insistir: se deja para otro rato.
                let wait = if e.kind == ErrorKind::Outdated { retry * 60 } else { retry };
                if !bell.wait(Some(blocked().unwrap_or(wait).max(wait))) {
                    return;
                }
                continue;
            }
            Err(_) => {
                let _ = lib.doubt_import(item.id, &[]);
            }
        }
        emit(Event::Import { playlist: item.playlist });
    }
}

fn one(lib: &Library, cat: &dyn Catalog, ids: &ArtistIds, i: &PendingEntry) -> Result<(), SourceError> {
    let db = |e: mp_library::DbError| SourceError::new(ErrorKind::Fatal, e.0);
    let w = &i.entry.wanted;
    match &i.entry.direct {
        Some(s) if s.source == "local" => {
            if let Some(t) = files::read_track(Path::new(&s.id)) {
                lib.accept_import(i.id, &t).map_err(db)?;
                return Ok(());
            }
        }
        // Es un enlace: solo falta saber cómo se llama.
        Some(s) => {
            let t = by_id(cat, s)?.unwrap_or_else(|| Track {
                title: w.title.clone(),
                artists: w.artists.iter().map(|n| ArtistRef { name: n.clone(), id: None }).collect(),
                album: None,
                duration_ms: w.duration_ms,
                isrc: None,
                cover: None,
                source: s.clone(),
                video: true,
            });
            lib.accept_import(i.id, &t).map_err(db)?;
            return Ok(());
        }
        None => {}
    }
    let f = find(cat, w, ids)?;
    match (f.verdict, f.candidates.first()) {
        (Verdict::Sure, Some(c)) => lib.accept_import(i.id, &c.track).map(|_| ()).map_err(db),
        _ => lib.doubt_import(i.id, &f.candidates).map_err(db),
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
