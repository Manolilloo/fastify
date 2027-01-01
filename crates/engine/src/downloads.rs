//! Descargas para escuchar sin conexión. De una en una y despacio. Lo pendiente vive en la biblioteca, así que
//! sobrevive a un cierre. Un archivo solo cambia de `.part` a `.audio` cuando está entero.

use crate::{
    engine::{self, Offline},
    event::{Event, Problem},
    words::Words,
};
use mp_audio::AudioCache;
use mp_core::{ErrorKind, SourceError, SourceRef};
use mp_library::{DbError, Download, DownloadState, Library, OWN_COVER, Song};
use mp_sources::{
    Catalog, MAX_REFUSED, Playable, Resolver,
    http::{Http, Request, check_status, fetch},
    import::ArtistIds,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const CHUNK: u64 = 512 << 10;
/// Lo que se deja siempre libre en el disco.
const MARGIN: u64 = 1 << 30;
/// Audio de YouTube Music: unos 131 kb/s, con algo de holgura. Solo para calcular si va a caber.
const BYTES_PER_SECOND: u64 = 18_000;

pub struct Deps {
    pub library: Arc<Library>,
    pub cache: Arc<AudioCache>,
    pub catalog: Arc<dyn Catalog>,
    pub resolver: Arc<dyn Resolver>,
    pub http: Arc<dyn Http>,
    pub words: Arc<Words>,
    pub blocked: Arc<dyn Fn() -> Option<Duration> + Send + Sync>,
    pub emit: Arc<dyn Fn(Event) + Send + Sync>,
    pub free: Free,
    /// Mínimo entre dos canciones pedidas a YouTube, y entre reintentos.
    pub gap: Duration,
    pub retry: Duration,
}

/// Bytes libres en el disco de una carpeta.
pub type Free = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

#[derive(Clone, Debug, Serialize)]
pub struct DownloadItem {
    pub song: Song,
    pub state: DownloadState,
    pub bytes: u64,
    pub size: Option<u64>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DownloadsView {
    pub paused: bool,
    /// Por qué está parada la cola. Seguirá sola.
    pub problem: Option<Problem>,
    /// Lo que ocupa todo lo descargado.
    pub used_bytes: u64,
    pub free_bytes: Option<u64>,
    pub items: Vec<DownloadItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Asked {
    /// Falso: no cabe, y no se ha apuntado ninguna. Se puede insistir con `force`.
    pub fits: bool,
    pub added: u32,
    /// Ya descargadas, ya en la cola o archivos propios.
    pub already: u32,
    pub estimated_bytes: u64,
    pub free_bytes: Option<u64>,
}

#[derive(Default)]
struct Bell {
    state: Mutex<Flags>,
    ring: Condvar,
    /// Hay que soltar lo que se esté bajando y volver a mirar la cola.
    interrupt: AtomicBool,
}
#[derive(Default)]
struct Flags {
    work: bool,
    close: bool,
}

struct Inner {
    d: Deps,
    dir: PathBuf,
    bell: Bell,
    problem: Mutex<Option<Problem>>,
}

pub struct Downloads {
    inner: Arc<Inner>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn hash(p: &Path) -> io::Result<String> {
    let mut h = Sha256::new();
    io::copy(&mut File::open(p)?, &mut h)?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
fn disk(e: io::Error) -> SourceError {
    let kind = if e.kind() == io::ErrorKind::StorageFull { ErrorKind::NoSpace } else { ErrorKind::Fatal };
    SourceError::new(kind, format!("no se puede guardar la descarga: {e}"))
}

impl Downloads {
    pub fn new(dir: PathBuf, d: Deps) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        let inner = Arc::new(Inner { d, dir, bell: Bell::default(), problem: Mutex::default() });
        inner.check();
        let me = inner.clone();
        let thread = std::thread::Builder::new().name("descargas".into()).spawn(move || me.run())?;
        Ok(Self { inner, thread: Mutex::new(Some(thread)) })
    }

    pub fn ask(&self, songs: &[i64], force: bool) -> Result<Asked, SourceError> {
        let lib = &self.inner.d.library;
        let (mut new, mut need) = (Vec::new(), 0);
        for id in songs {
            let Some(s) = lib.song(*id)? else { continue };
            let known = lib.download(*id)?.is_some_and(|d| d.state != DownloadState::Failed);
            let own = s.sources.iter().any(|s| s.source == "local" && Path::new(&s.id).is_file());
            if !known && !own && !new.contains(id) {
                new.push(*id);
                need += u64::from(s.duration_ms.unwrap_or(240_000)) / 1000 * BYTES_PER_SECOND;
            }
        }
        let free = (self.inner.d.free)(&self.inner.dir);
        // Lo que ya está en la cola también va a ocupar.
        let queued: u64 = lib
            .downloads()?
            .iter()
            .filter(|(d, _)| d.state == DownloadState::Queued)
            .map(|(d, s)| {
                d.size.unwrap_or(u64::from(s.duration_ms.unwrap_or(240_000)) / 1000 * BYTES_PER_SECOND).saturating_sub(d.bytes)
            })
            .sum();
        let fits = free.is_none_or(|f| need + queued + MARGIN <= f);
        let already = songs.len() as u32 - new.len() as u32;
        let added = if fits || force { lib.queue_downloads(&new)? } else { 0 };
        if added > 0 {
            self.wake(false);
            self.inner.changed();
        }
        Ok(Asked { fits, added, already, estimated_bytes: need, free_bytes: free })
    }

    pub fn view(&self) -> Result<DownloadsView, SourceError> {
        let rows = self.inner.d.library.downloads()?;
        Ok(DownloadsView {
            paused: self.inner.paused(),
            problem: lock(&self.inner.problem).clone(),
            used_bytes: rows
                .iter()
                .map(|(d, _)| if d.state == DownloadState::Done { d.size.unwrap_or(d.bytes) } else { d.bytes })
                .sum(),
            free_bytes: (self.inner.d.free)(&self.inner.dir),
            items: rows
                .into_iter()
                .map(|(d, song)| DownloadItem { song, state: d.state, bytes: d.bytes, size: d.size, error: d.error })
                .collect(),
        })
    }

    pub fn pause(&self, on: bool) -> Result<(), SourceError> {
        self.inner.d.library.set_setting("downloads_paused", &on)?;
        self.wake(true);
        self.inner.changed();
        Ok(())
    }

    /// Quita de la cola lo que no esté descargado. Sin `songs`, todo. Lo descargado no se toca.
    pub fn cancel(&self, songs: Option<&[i64]>) -> Result<(), SourceError> {
        self.remove(songs, false)
    }

    /// Borra del disco canciones descargadas.
    pub fn delete(&self, songs: &[i64]) -> Result<(), SourceError> {
        self.remove(Some(songs), true)
    }

    fn remove(&self, songs: Option<&[i64]>, done: bool) -> Result<(), SourceError> {
        for (d, s) in self.inner.d.library.downloads()? {
            if (d.state == DownloadState::Done) == done && songs.is_none_or(|l| l.contains(&s.id)) {
                self.inner.d.library.remove_download(d.id)?;
                self.inner.erase(&d);
            }
        }
        self.wake(true);
        self.inner.changed();
        Ok(())
    }

    /// `drop_current`: que suelte lo que esté bajando y vuelva a mirar.
    fn wake(&self, drop_current: bool) {
        if drop_current {
            self.inner.bell.interrupt.store(true, Ordering::Release);
        }
        lock(&self.inner.bell.state).work = true;
        self.inner.bell.ring.notify_all();
    }

    /// Portada guardada con la descarga, con su tipo.
    pub fn cover(&self, song: i64) -> Option<(Vec<u8>, String)> {
        let d = self.inner.d.library.download(song).ok()??;
        let b = fs::read(self.inner.path(d.ext_id.as_deref()?, "img")).ok()?;
        let kind = match b.get(..4)? {
            [0x89, b'P', b'N', b'G'] => "image/png",
            [b'R', b'I', b'F', b'F'] => "image/webp",
            _ => "image/jpeg",
        };
        Some((b, kind.into()))
    }

    pub fn offline(&self) -> Arc<dyn Offline> {
        self.inner.clone()
    }

    pub fn close(&self) {
        lock(&self.inner.bell.state).close = true;
        self.wake(true);
        // No se espera: puede estar en mitad de una petición, y lo que ya está en el disco está apuntado.
        drop(lock(&self.thread).take());
    }
}

impl Drop for Downloads {
    fn drop(&mut self) {
        self.close();
    }
}

impl Offline for Inner {
    fn file(&self, song: i64) -> Option<String> {
        let d = self.d.library.download(song).ok()??;
        if d.state != DownloadState::Done {
            return None;
        }
        let p = self.path(d.ext_id.as_deref()?, "audio");
        if fs::metadata(&p).is_ok_and(|m| Some(m.len()) == d.size) {
            return Some(p.to_string_lossy().into_owned());
        }
        self.again(d, "el archivo falta o está incompleto");
        None
    }

    fn broken(&self, song: i64) {
        if let Ok(Some(d)) = self.d.library.download(song) {
            // Que no suene puede ser culpa de otra cosa, como la salida de audio: solo se tira si ha cambiado.
            let now = d.ext_id.as_deref().and_then(|id| hash(&self.path(id, "audio")).ok());
            if d.state == DownloadState::Done && now != d.hash {
                self.again(d, "el archivo está dañado");
            }
        }
    }
}

enum Stop {
    /// La han pausado, cancelado o cerrado.
    Dropped,
    Failed(SourceError),
}
impl From<SourceError> for Stop {
    fn from(e: SourceError) -> Self {
        Self::Failed(e)
    }
}
impl From<DbError> for Stop {
    fn from(e: DbError) -> Self {
        Self::Failed(e.into())
    }
}

impl Inner {
    fn path(&self, id: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("{id}.{ext}"))
    }
    fn paused(&self) -> bool {
        self.d.library.setting("downloads_paused").unwrap_or(false)
    }
    fn changed(&self) {
        (self.d.emit)(Event::Downloads);
    }
    fn dropped(&self) -> bool {
        self.bell.interrupt.load(Ordering::Acquire)
    }
    fn erase(&self, d: &Download) {
        if let Some(id) = &d.ext_id {
            let gone = |ext| matches!(fs::remove_file(self.path(id, ext)), Err(e) if e.kind() != io::ErrorKind::NotFound);
            // Otro programa puede tenerlo abierto: se borrará al volver a abrir la app.
            if ["part", "audio", "img"].map(gone).contains(&true) {
                let mut l: Vec<String> = self.d.library.setting("downloads_trash").unwrap_or_default();
                l.push(id.clone());
                let _ = self.d.library.set_setting("downloads_trash", &l);
            }
        }
    }

    /// Un archivo que ya no vale se vuelve a pedir: el usuario quería tenerla.
    fn again(&self, mut d: Download, why: &str) {
        self.erase(&d);
        (d.state, d.bytes, d.size, d.hash) = (DownloadState::Queued, 0, None, None);
        let _ = self.d.library.update_download(&d);
        let title = self.d.library.song(d.song).ok().flatten().map(|s| s.title).unwrap_or_default();
        (self.d.emit)(Event::Notice { code: "download_lost", title, message: format!("{why}: se descargará otra vez") });
        lock(&self.bell.state).work = true;
        self.bell.ring.notify_all();
        self.changed();
    }

    /// Al abrir: lo que consta como descargado tiene que estar, y los trozos sueltos sobran.
    fn check(&self) {
        // Sin poder leer la lista no se toca ningún archivo.
        let Ok(rows) = self.d.library.downloads() else { return };
        let trash: Vec<String> = self.d.library.setting("downloads_trash").unwrap_or_default();
        if !trash.is_empty() {
            let _ = self.d.library.set_setting("downloads_trash", &Vec::<String>::new());
        }
        for id in trash.iter().filter(|t| !rows.iter().any(|(d, _)| d.ext_id.as_ref() == Some(t))) {
            for ext in ["part", "audio", "img"] {
                let _ = fs::remove_file(self.path(id, ext));
            }
        }
        for f in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let p = f.path();
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
            if p.extension().is_some_and(|e| e == "part") && !rows.iter().any(|(d, _)| d.ext_id.as_deref() == Some(stem)) {
                let _ = fs::remove_file(&p);
            }
        }
        for (d, _) in rows {
            if d.state == DownloadState::Done {
                let _ = self.file(d.song);
            }
        }
    }

    /// Duerme hasta que haya algo nuevo o pase el plazo. Falso si hay que cerrar.
    fn wait(&self, limit: Option<Duration>) -> bool {
        let mut s = lock(&self.bell.state);
        if !s.work && !s.close {
            s = match limit {
                Some(d) => self.bell.ring.wait_timeout(s, d).unwrap_or_else(|e| e.into_inner()).0,
                None => self.bell.ring.wait_while(s, |s| !s.work && !s.close).unwrap_or_else(|e| e.into_inner()),
            };
        }
        s.work = false;
        !s.close
    }

    fn run(&self) {
        let ids = ArtistIds::default();
        let mut asked: Option<Instant> = None;
        let mut odd = 0;
        loop {
            self.bell.interrupt.store(false, Ordering::Release);
            if lock(&self.bell.state).close {
                return;
            }
            let next = if self.paused() { None } else { self.d.library.next_download().ok().flatten() };
            let Some(row) = next else {
                *lock(&self.problem) = None;
                // Con la cola vacía se completan portadas y letras que faltaran.
                let limit = if self.paused() || self.extras() { None } else { Some(self.d.retry * 15) };
                if !self.wait(limit) {
                    return;
                }
                continue;
            };
            match self.one(&row, &ids, &mut asked) {
                Ok(()) => {
                    odd = 0;
                    *lock(&self.problem) = None;
                    self.changed();
                    (self.d.emit)(Event::Library);
                    // Si no se puede ahora, se intenta otra vez con la cola vacía.
                    self.extras();
                }
                Err(Stop::Dropped) => {}
                Err(Stop::Failed(e)) => {
                    odd += u32::from(e.kind == ErrorKind::Transient);
                    let wait = match e.kind {
                        ErrorKind::Offline | ErrorKind::RateLimited => Some(self.d.retry),
                        ErrorKind::Transient if odd < 5 => Some(self.d.retry),
                        // Esperan a que alguien haga sitio o a que haya herramienta nueva.
                        ErrorKind::NoSpace | ErrorKind::Outdated | ErrorKind::Missing => Some(self.d.retry * 15),
                        _ => None,
                    };
                    match wait {
                        Some(w) => {
                            *lock(&self.problem) = Some(e.into());
                            self.changed();
                            if !self.wait(Some((self.d.blocked)().unwrap_or(w).max(w))) {
                                return;
                            }
                        }
                        None => {
                            odd = 0;
                            if let Ok(Some(mut d)) = self.d.library.download(row.song)
                                && d.id == row.id
                            {
                                (d.state, d.error) = (DownloadState::Failed, Some(e.to_string()));
                                let _ = self.d.library.update_download(&d);
                            }
                            self.changed();
                        }
                    }
                }
            }
        }
    }

    fn one(&self, row: &Download, ids: &ArtistIds, asked: &mut Option<Instant>) -> Result<(), Stop> {
        let mut d = row.clone();
        let song =
            self.d.library.song(d.song)?.ok_or_else(|| SourceError::new(ErrorKind::Fatal, "ya no está en la biblioteca"))?;
        let mut tried: Vec<SourceRef> = Vec::new();
        loop {
            // Primero la que se dejó a medias.
            let mut from: Vec<SourceRef> = song.sources.iter().filter(|s| s.source == "youtube").cloned().collect();
            from.sort_by_key(|s| Some(&s.id) != d.ext_id.as_ref());
            let source = match from.into_iter().find(|s| !tried.contains(s)) {
                Some(s) => s,
                None => {
                    let known: Vec<SourceRef> = song.sources.iter().chain(&tried).cloned().collect();
                    let s = engine::replacement(&*self.d.catalog, ids, &song, &known)?
                        .ok_or_else(|| SourceError::new(ErrorKind::Unavailable, "ya no está disponible y no hay otra igual"))?;
                    self.d.library.add_source(d.song, &s)?;
                    s
                }
            };
            if d.ext_id.as_ref() != Some(&source.id) {
                self.erase(&d);
                (d.ext_id, d.bytes, d.size) = (Some(source.id.clone()), 0, None);
                self.note(&d)?;
            }
            match self.get(&mut d, &source.id, asked) {
                Err(Stop::Dropped) => {
                    // Cancelada: pudo escribir algo después de que se borraran sus archivos.
                    if self.d.library.download(d.song)?.is_none_or(|x| x.id != d.id) {
                        self.erase(&d);
                    }
                    return Err(Stop::Dropped);
                }
                Err(Stop::Failed(e)) if e.kind == ErrorKind::Unavailable && tried.len() < 3 => {
                    self.d.library.set_available(&source, false)?;
                    tried.push(source);
                }
                r => return r,
            }
        }
    }

    /// Apunta por dónde va, y para si la han quitado entretanto.
    fn note(&self, d: &Download) -> Result<(), Stop> {
        if self.d.library.update_download(d)? && !self.dropped() { Ok(()) } else { Err(Stop::Dropped) }
    }

    fn get(&self, d: &mut Download, id: &str, asked: &mut Option<Instant>) -> Result<(), Stop> {
        let (part, whole) = (self.path(id, "part"), self.path(id, "audio"));
        // El cierre pudo llegar justo entre terminar el archivo y apuntarlo.
        if let Ok(m) = fs::metadata(&whole) {
            return self.finish(d, m.len(), &whole);
        }
        if let Some(c) = self.d.cache.file(id) {
            // Ya está entera en la caché: no se pide otra vez.
            let size = fs::metadata(&c).map_err(disk)?.len();
            self.room(size)?;
            fs::copy(&c, &part).map_err(disk)?;
            File::options().write(true).open(&part).and_then(|f| f.sync_all()).map_err(disk)?;
            fs::rename(&part, &whole).map_err(disk)?;
            return self.finish(d, size, &whole);
        }
        let mut f = OpenOptions::new().create(true).read(true).write(true).truncate(false).open(&part).map_err(disk)?;
        // Tras un corte de luz, el final del archivo puede ser basura: solo vale lo que se apuntó ya escrito.
        if f.metadata().map_err(disk)?.len() < d.bytes {
            d.bytes = 0;
        }
        f.set_len(d.bytes).map_err(disk)?;

        let mut link = self.link(id, asked, 0)?;
        let (mut refused, mut changed) = (0, 0);
        loop {
            if let Some(size) = d.size.filter(|s| d.bytes >= *s) {
                f.sync_all().map_err(disk)?;
                drop(f);
                fs::rename(&part, &whole).map_err(disk)?;
                return self.finish(d, size, &whole);
            }
            let to = (d.bytes + CHUNK).min(d.size.unwrap_or(u64::MAX));
            let mut r =
                Request::get(&link.url).timeout(Duration::from_secs(45)).header("Range", format!("bytes={}-{}", d.bytes, to - 1));
            r.headers.extend(link.headers.iter().cloned());
            let mut resp = self.d.http.open(&r)?;
            match resp.status {
                206 => refused = 0,
                200 if d.bytes == 0 => {}
                401 | 403 | 404 | 410 => {
                    refused += 1;
                    if refused >= MAX_REFUSED {
                        return Err(SourceError::new(ErrorKind::Transient, "YouTube rechaza el audio de esta canción").into());
                    }
                    link = self.link(id, asked, refused)?;
                    continue;
                }
                s => check_status(s).and(Err(SourceError::new(ErrorKind::Transient, format!("el audio ha respondido {s}"))))?,
            }
            let total = resp
                .header("Content-Range")
                .and_then(|h| h.rsplit('/').next()?.parse::<u64>().ok())
                .or(link.size)
                .filter(|t| *t > 0)
                .ok_or_else(|| SourceError::new(ErrorKind::Transient, "el audio no dice cuánto ocupa"))?;
            if d.size.is_some_and(|s| s != total) {
                // YouTube da ahora otro archivo: mezclarlo con lo que había sonaría roto.
                changed += 1;
                if changed > 2 {
                    return Err(SourceError::new(ErrorKind::Transient, "el audio cambia mientras se descarga").into());
                }
                (d.bytes, d.size) = (0, None);
                f.set_len(0).map_err(disk)?;
                self.note(d)?;
                continue;
            }
            d.size = Some(total);
            self.room(total - d.bytes)?;
            f.seek(SeekFrom::Start(d.bytes)).map_err(disk)?;
            let end = to.min(total);
            let mut buf = vec![0u8; 32 << 10];
            let mut at = d.bytes;
            while at < end {
                let max = buf.len().min((end - at) as usize);
                let n = resp
                    .body
                    .read(&mut buf[..max])
                    .map_err(|_| SourceError::new(ErrorKind::Transient, "se ha cortado la descarga"))?;
                if n == 0 {
                    return Err(SourceError::new(ErrorKind::Transient, "se ha cortado la descarga").into());
                }
                f.write_all(&buf[..n]).map_err(disk)?;
                at += n as u64;
                if self.dropped() {
                    return Err(Stop::Dropped);
                }
            }
            // Primero a salvo en el disco y después apuntado, nunca al revés.
            f.sync_data().map_err(disk)?;
            d.bytes = at;
            self.note(d)?;
            (self.d.emit)(Event::Download { song: d.song, bytes: at, size: total });
        }
    }

    fn finish(&self, d: &mut Download, size: u64, whole: &Path) -> Result<(), Stop> {
        d.hash = Some(hash(whole).map_err(disk)?);
        (d.state, d.bytes, d.size, d.error) = (DownloadState::Done, size, Some(size), None);
        if !self.d.library.update_download(d)? {
            // La han cancelado en el último momento.
            self.erase(d);
            return Err(Stop::Dropped);
        }
        Ok(())
    }

    fn room(&self, need: u64) -> Result<(), SourceError> {
        match (self.d.free)(&self.dir) {
            Some(f) if f < need + MARGIN => {
                Err(SourceError::new(ErrorKind::NoSpace, "queda menos de 1 GB libre: las descargas esperan a que haya sitio"))
            }
            _ => Ok(()),
        }
    }

    /// Pide el enlace, sin acercarse demasiado a la petición anterior.
    fn link(&self, id: &str, asked: &mut Option<Instant>, refused: u32) -> Result<Playable, Stop> {
        if let Some(t) = *asked {
            self.pause_for(self.d.gap.saturating_sub(t.elapsed()))?;
        }
        *asked = Some(Instant::now());
        let l = if refused == 0 { self.d.resolver.resolve(id)? } else { self.d.resolver.another(id, refused)? };
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        self.pause_for(Duration::from_secs(l.available_at.unwrap_or(0).saturating_sub(now).min(8)))?;
        Ok(l)
    }

    fn pause_for(&self, t: Duration) -> Result<(), Stop> {
        let end = Instant::now() + t;
        let mut s = lock(&self.bell.state);
        while !self.dropped() && Instant::now() < end {
            let left = end.saturating_duration_since(Instant::now());
            s = self.bell.ring.wait_timeout(s, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        if self.dropped() { Err(Stop::Dropped) } else { Ok(()) }
    }

    /// Portada y letra de lo ya descargado. Falso si algo ha fallado y hay que volver a intentarlo.
    fn extras(&self) -> bool {
        while let Ok(Some(d)) = self.d.library.download_without_extras() {
            let Ok(Some(song)) = self.d.library.song(d.song) else { return true };
            if let (Some(url), Some(id)) = (song.cover.as_ref().filter(|u| !u.starts_with(OWN_COVER)), &d.ext_id) {
                match fetch(&*self.d.http, &Request::get(url).timeout(Duration::from_secs(20))) {
                    Ok(b) => {
                        let tmp = self.path(id, "img.part");
                        if fs::write(&tmp, b).and_then(|()| fs::rename(&tmp, self.path(id, "img"))).is_err() {
                            return false;
                        }
                    }
                    Err(e) if e.kind.retryable() => return false,
                    // Sin portada se vive.
                    Err(_) => {}
                }
            }
            if self.d.words.get(d.song).is_err_and(|e| e.kind.retryable()) {
                return false;
            }
            let _ = self.d.library.extras_done(d.id);
            if self.dropped() || !matches!(self.d.library.next_download(), Ok(None)) {
                // Ha llegado trabajo: el bucle lo coge enseguida.
                lock(&self.bell.state).work = true;
                return true;
            }
        }
        true
    }
}

/// Espacio libre de verdad, según Android.
#[cfg(unix)]
pub fn free_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let dir = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: la ruta acaba en cero y `s` vive durante la llamada.
    (unsafe { libc::statvfs(dir.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
}

/// Espacio libre de verdad, según Windows.
#[cfg(windows)]
pub fn free_space(dir: &Path) -> Option<u64> {
    use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::HSTRING};
    let mut free = 0u64;
    // SAFETY: la ruta y el número viven durante la llamada.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(dir.as_os_str()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}
