//! Descarga el audio por tramos a un archivo y lo sirve mientras llega.
//!
//! Medido el 27-12-2026: pidiendo tramos, 1 MB llega en 0,1 s; pidiendo el archivo de una vez, YouTube lo frena
//! a 32 KB/s. Además así se sobrevive a un corte de red o a un enlace caducado sin que se note, y volver a poner
//! una canción reciente no gasta red.

use mp_core::{ErrorKind, SourceError};
use mp_sources::{
    MAX_REFUSED, Playable, Resolver,
    http::{Http, Request},
};
use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Condvar, Mutex, MutexGuard, Weak,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const CHUNK: u64 = 256 << 10;
/// Tramos por petición: pocos al principio, para que suene cuanto antes.
const FIRST: u64 = 2;
const MANY: u64 = 8;
/// Cuánto vale un enlace que se dejó a medias. Caducan a las 6 horas; nunca salen de la memoria.
const LINK_LIFE: Duration = Duration::from_secs(3600);
/// Cada descarga usa su propio archivo: una que se abandona no pisa a la que empieza.
static SERIAL: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheEvent {
    /// La descarga se ha parado y se está reintentando.
    Stalled {
        id: String,
        kind: ErrorKind,
    },
    Resumed {
        id: String,
    },
    Failed {
        id: String,
        error: SourceError,
    },
    Done {
        id: String,
    },
}

type Listener = Box<dyn Fn(CacheEvent) + Send>;

pub struct AudioCache {
    inner: Arc<Inner>,
}

struct Inner {
    dir: PathBuf,
    max_bytes: AtomicU64,
    http: Arc<dyn Http>,
    resolver: Arc<dyn Resolver>,
    active: Mutex<HashMap<String, Weak<Download>>>,
    /// La siguiente canción, que se baja aunque nadie la lea todavía.
    held: Mutex<Option<Arc<Download>>>,
    events: Mutex<Option<Listener>>,
    /// Enlaces de canciones que se saltaron antes de acabar de bajarlas: al volver a ellas no se piden otra vez.
    links: Mutex<HashMap<String, (Instant, Playable)>>,
    /// Unidad de espera entre reintentos; las pruebas la acortan.
    beat: Duration,
}

struct Download {
    id: String,
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    size: Option<u64>,
    have: Vec<bool>,
    missing: usize,
    /// Tramo que alguien está esperando.
    want: u64,
    readers: u32,
    held: bool,
    complete: bool,
    failed: Option<SourceError>,
    abandoned: bool,
    stalled: Option<ErrorKind>,
    path: PathBuf,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AudioCache {
    pub fn new(dir: impl Into<PathBuf>, max_bytes: u64, http: Arc<dyn Http>, resolver: Arc<dyn Resolver>) -> io::Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        // Restos de un cierre brusco: están a medias.
        for f in fs::read_dir(&dir)?.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "part")) {
            let _ = fs::remove_file(f.path());
        }
        let c = Self {
            inner: Arc::new(Inner {
                dir,
                max_bytes: AtomicU64::new(max_bytes),
                http,
                resolver,
                active: Mutex::default(),
                held: Mutex::default(),
                events: Mutex::default(),
                links: Mutex::default(),
                beat: Duration::from_secs(1),
            }),
        };
        c.inner.evict();
        Ok(c)
    }

    pub fn with_beat(mut self, d: Duration) -> Self {
        Arc::get_mut(&mut self.inner).expect("antes de usarla").beat = d;
        self
    }

    pub fn on_event(&self, f: impl Fn(CacheEvent) + Send + 'static) {
        *lock(&self.inner.events) = Some(Box::new(f));
    }

    /// Empieza a bajar una canción sin que nadie la lea aún, y suelta la que hubiera preparada.
    pub fn prepare(&self, id: Option<&str>) {
        let new = id.map(|id| self.inner.join(id, |s| s.held = true));
        let old = std::mem::replace(&mut *lock(&self.inner.held), new.clone());
        if let Some(o) = old.filter(|o| new.as_ref().is_none_or(|n| !Arc::ptr_eq(o, n))) {
            lock(&o.state).held = false;
            o.changed.notify_all();
        }
    }

    /// Abre una canción. No espera a nada: la primera lectura es la que aguarda a los datos.
    pub fn open(&self, id: &str) -> Reader {
        let d = self.inner.join(id, |s| s.readers += 1);
        Reader { download: d, file: None, pos: 0, cancelled: Arc::default() }
    }

    pub fn is_cached(&self, id: &str) -> bool {
        self.inner.file(id).is_file()
    }

    /// El archivo de una canción que ya está entera.
    pub fn file(&self, id: &str) -> Option<PathBuf> {
        Some(self.inner.file(id)).filter(|p| p.is_file())
    }

    /// Por qué ha fallado la última descarga de esta canción, si sigue abierta.
    pub fn error(&self, id: &str) -> Option<SourceError> {
        let d = lock(&self.inner.active).get(id)?.upgrade()?;
        lock(&d.state).failed.clone()
    }

    /// La descarga de esta canción está parada, reintentando.
    pub fn stalled(&self, id: &str) -> Option<ErrorKind> {
        let d = lock(&self.inner.active).get(id)?.upgrade()?;
        lock(&d.state).stalled
    }

    /// Tira lo guardado de una canción: el archivo está dañado.
    pub fn forget(&self, id: &str) {
        lock(&self.inner.active).remove(id);
        let _ = fs::remove_file(self.inner.file(id));
    }

    pub fn set_limit(&self, max_bytes: u64) {
        self.inner.max_bytes.store(max_bytes, Ordering::Relaxed);
        self.inner.evict();
    }

    pub fn used_bytes(&self) -> u64 {
        self.inner.files().iter().map(|f| f.1).sum()
    }

    /// Borra lo guardado, menos lo que esté sonando.
    pub fn clear(&self) {
        let active = lock(&self.inner.active);
        for (p, _, _) in self.inner.files() {
            if !in_use(&active, &p) {
                let _ = fs::remove_file(p);
            }
        }
    }
}

fn in_use(active: &HashMap<String, Weak<Download>>, p: &Path) -> bool {
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    active.get(stem).is_some_and(|w| w.strong_count() > 0)
}

impl Inner {
    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.audio"))
    }

    /// (ruta, tamaño, último uso) de lo guardado.
    fn files(&self) -> Vec<(PathBuf, u64, SystemTime)> {
        fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|e| e == "audio"))
            .filter_map(|f| {
                let m = f.metadata().ok()?;
                Some((f.path(), m.len(), m.modified().unwrap_or(UNIX_EPOCH)))
            })
            .collect()
    }

    /// Quita lo que lleva más tiempo sin sonar hasta caber en el límite.
    fn evict(&self) {
        let mut f = self.files();
        let mut total: u64 = f.iter().map(|x| x.1).sum();
        f.sort_by_key(|x| x.2);
        let active = lock(&self.active);
        for (p, size, _) in f {
            if total <= self.max_bytes.load(Ordering::Relaxed) {
                break;
            }
            if !in_use(&active, &p) && fs::remove_file(&p).is_ok() {
                total -= size;
            }
        }
    }

    fn emit(&self, e: CacheEvent) {
        if let Some(f) = &*lock(&self.events) {
            f(e);
        }
    }

    /// Se apunta a la descarga de una canción. Si justo se estaba abandonando, empieza otra.
    fn join(self: &Arc<Self>, id: &str, mark: impl Fn(&mut State)) -> Arc<Download> {
        for _ in 0..3 {
            let d = self.start(id);
            let mut s = lock(&d.state);
            if !s.abandoned {
                mark(&mut s);
                drop(s);
                return d;
            }
        }
        let d = self.start(id);
        mark(&mut lock(&d.state));
        d
    }

    fn start(self: &Arc<Self>, id: &str) -> Arc<Download> {
        let mut active = lock(&self.active);
        if let Some(d) = active.get(id).and_then(Weak::upgrade).filter(|d| {
            let s = lock(&d.state);
            s.failed.is_none() && !s.abandoned
        }) {
            return d;
        }
        active.retain(|_, w| w.strong_count() > 0);
        let done = self.file(id);
        let mut st =
            State { path: self.dir.join(format!("{id}-{}.part", SERIAL.fetch_add(1, Ordering::Relaxed))), ..Default::default() };
        let cached = fs::metadata(&done).ok().filter(|m| m.len() > 0);
        if let Some(m) = &cached {
            st = State { size: Some(m.len()), complete: true, path: done.clone(), ..Default::default() };
            // La fecha del archivo es la de su último uso.
            let _ = OpenOptions::new().append(true).open(&done).and_then(|f| f.set_modified(SystemTime::now()));
        }
        let d = Arc::new(Download { id: id.into(), state: Mutex::new(st), changed: Condvar::new() });
        active.insert(id.into(), Arc::downgrade(&d));
        if cached.is_none() {
            let (me, dl) = (self.clone(), d.clone());
            let run = std::thread::Builder::new().name("descarga".into()).stack_size(256 << 10).spawn(move || me.run(dl));
            if let Err(e) = run {
                lock(&d.state).failed = Some(SourceError::new(ErrorKind::Fatal, e.to_string()));
            }
        }
        d
    }

    fn run(&self, d: Arc<Download>) {
        match self.download(&d) {
            Ok(true) => {
                self.emit(CacheEvent::Done { id: d.id.clone() });
                self.evict();
            }
            Ok(false) => {
                let _ = fs::remove_file(&lock(&d.state).path);
            }
            Err(error) => {
                // Primero el aviso: quien esté leyendo falla en cuanto se apunta, y así ya se sabe por qué.
                self.emit(CacheEvent::Failed { id: d.id.clone(), error: error.clone() });
                {
                    let mut s = lock(&d.state);
                    s.failed = Some(error);
                    let _ = fs::remove_file(&s.path);
                }
            }
        }
        d.changed.notify_all();
    }

    /// `Ok(true)` si se ha completado; `Ok(false)` si se ha dejado porque ya no hacía falta.
    fn download(&self, d: &Download) -> Result<bool, SourceError> {
        let mut link: Option<(Instant, Playable)> = None;
        let mut reused = false;
        let mut file: Option<File> = None;
        let (mut failures, mut forbidden, mut stalled, mut asked) = (0u32, 0u32, false, 0u64);
        // A este enlace ya se le ha dado un segundo por si aún no valía.
        let mut waited = false;
        loop {
            if d.abandon() {
                if let Some(l) = link.filter(|_| forbidden == 0) {
                    let mut links = lock(&self.links);
                    links.retain(|_, l| l.0.elapsed() < LINK_LIFE);
                    links.insert(d.id.clone(), l);
                }
                return Ok(false);
            }
            let step = (|| {
                let l = match &link {
                    Some(l) => l,
                    None => {
                        let kept = lock(&self.links).remove(&d.id).filter(|l| l.0.elapsed() < LINK_LIFE);
                        reused = kept.is_some();
                        let l = match kept {
                            Some(l) => l,
                            None if forbidden > 0 => (Instant::now(), self.resolver.another(&d.id, forbidden)?),
                            None => (Instant::now(), self.resolver.resolve(&d.id)?),
                        };
                        let early = l.1.available_at.unwrap_or(0).saturating_sub(unix());
                        // Nunca más de unos segundos: si el reloj del PC va mal, no se espera de más.
                        d.pause(Duration::from_secs(early.min(8)));
                        link.insert(l)
                    }
                };
                let Some((from, to)) = lock(&d.state).next_range(if asked < 2 { FIRST } else { MANY }) else { return Ok(true) };
                asked += 1;
                self.fetch(d, &l.1, from, to, &mut file)?;
                Ok(false)
            })();
            match step {
                Ok(done) => {
                    failures = 0;
                    if std::mem::take(&mut stalled) {
                        lock(&d.state).stalled = None;
                        self.emit(CacheEvent::Resumed { id: d.id.clone() });
                    }
                    if done {
                        drop(file);
                        self.finish(d)?;
                        return Ok(true);
                    }
                    forbidden = 0;
                }
                // 403 o 410: enlace caducado, capado o todavía no aceptado.
                Err(Problem::Link) if std::mem::take(&mut reused) => link = None,
                Err(Problem::Link) => {
                    // Solo el principio puede no valer aún. Más allá, insistir con el mismo no sirve de nada.
                    let begun = lock(&d.state).have.contains(&true);
                    if !begun && !std::mem::replace(&mut waited, true) {
                        d.pause(self.beat);
                        continue;
                    }
                    (link, waited) = (None, false);
                    forbidden += 1;
                    if forbidden >= MAX_REFUSED {
                        return Err(SourceError::new(ErrorKind::Outdated, "YouTube rechaza el audio de esta canción"));
                    }
                    // Los primeros, sin esperar: la canción ya está sonando.
                    d.pause(self.beat * forbidden.saturating_sub(2));
                }
                Err(Problem::Source(e)) => {
                    failures += 1;
                    // Sin red se insiste mientras alguien espere; un fallo raro, solo unas cuantas veces.
                    let give_up = !e.kind.retryable()
                        || e.kind == ErrorKind::RateLimited
                        || (e.kind == ErrorKind::Transient && failures > 6);
                    if give_up {
                        return Err(e);
                    }
                    lock(&d.state).stalled = Some(e.kind);
                    if !std::mem::replace(&mut stalled, true) {
                        self.emit(CacheEvent::Stalled { id: d.id.clone(), kind: e.kind });
                    }
                    d.pause(self.beat * 2u32.pow(failures.min(4) - 1));
                    // Tras un rato largo el enlace habrá caducado.
                    if failures % 4 == 0 {
                        link = None;
                    }
                }
            }
        }
    }

    fn fetch(&self, d: &Download, l: &Playable, from: u64, to: u64, file: &mut Option<File>) -> Result<(), Problem> {
        let mut r = Request::get(&l.url).timeout(Duration::from_secs(45)).header("Range", format!("bytes={from}-{}", to - 1));
        r.headers.extend(l.headers.iter().cloned());
        let mut resp = self.http.open(&r)?;
        match resp.status {
            206 => {}
            // Sin tramos: solo sirve si pedíamos el principio.
            200 if from == 0 => {}
            401 | 403 | 404 | 410 => return Err(Problem::Link),
            429 => return Err(SourceError::new(ErrorKind::RateLimited, "YouTube pide ir más despacio").into()),
            s => return Err(SourceError::new(ErrorKind::Transient, format!("el audio ha respondido {s}")).into()),
        }
        let total = resp
            .header("Content-Range")
            .and_then(|h| h.rsplit('/').next()?.parse::<u64>().ok())
            .or(if resp.status == 200 { resp.header("Content-Length").and_then(|h| h.parse().ok()) } else { None })
            .or(l.size)
            .filter(|t| *t > 0)
            .ok_or_else(|| SourceError::new(ErrorKind::Transient, "el audio no dice cuánto ocupa"))?;
        {
            let mut s = lock(&d.state);
            match s.size {
                None => {
                    s.size = Some(total);
                    s.missing = total.div_ceil(CHUNK) as usize;
                    s.have = vec![false; s.missing];
                }
                // Al renovar el enlace, YouTube podría dar otro archivo: mezclar los dos sonaría roto.
                Some(old) if old != total => {
                    return Err(SourceError::new(ErrorKind::Fatal, "el audio ha cambiado a mitad").into());
                }
                _ => {}
            }
        }
        let disk = |e: io::Error| {
            let kind = if e.kind() == io::ErrorKind::StorageFull { ErrorKind::NoSpace } else { ErrorKind::Fatal };
            SourceError::new(kind, format!("no se puede guardar el audio: {e}"))
        };
        if file.is_none() {
            let path = lock(&d.state).path.clone();
            *file = Some(OpenOptions::new().create(true).write(true).truncate(true).open(path).map_err(disk)?);
        }
        let f = file.as_mut().expect("recién abierto");
        let end = to.min(total);
        let mut at = from;
        let mut buf = vec![0u8; 32 << 10];
        f.seek(SeekFrom::Start(at)).map_err(disk)?;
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
            let before = at;
            at += n as u64;
            // Los tramos se dan por buenos según se completan.
            let mut c = before / CHUNK;
            while (c + 1) * CHUNK <= at || (at == total && c * CHUNK < total) {
                let mut s = lock(&d.state);
                if !std::mem::replace(&mut s.have[c as usize], true) {
                    s.missing -= 1;
                }
                drop(s);
                d.changed.notify_all();
                c += 1;
            }
            // Han saltado a otro punto o ya no hace falta: se deja esta petición.
            if at % CHUNK < n as u64 && !d.still_useful(at) {
                return Ok(());
            }
        }
        Ok(())
    }

    fn finish(&self, d: &Download) -> Result<(), SourceError> {
        let mut s = lock(&d.state);
        let to = self.file(&d.id);
        if fs::rename(&s.path, &to).is_ok() {
            s.path = to;
        }
        s.complete = true;
        Ok(())
    }
}

enum Problem {
    Link,
    Source(SourceError),
}
impl From<SourceError> for Problem {
    fn from(e: SourceError) -> Self {
        Self::Source(e)
    }
}

fn unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

impl State {
    /// Lo siguiente que falta a partir de donde se está leyendo, y si no, desde el principio.
    fn next_range(&self, chunks: u64) -> Option<(u64, u64)> {
        let Some(size) = self.size else { return Some((0, chunks * CHUNK)) };
        if self.missing == 0 {
            return None;
        }
        let n = self.have.len();
        let start = (self.want as usize).min(n);
        let first = (start..n).chain(0..start).find(|c| !self.have[*c])?;
        let last = (first..n).take(chunks as usize).take_while(|c| !self.have[*c]).last()?;
        Some((first as u64 * CHUNK, ((last as u64 + 1) * CHUNK).min(size)))
    }

    fn ready(&self, pos: u64) -> bool {
        self.complete || self.have.get((pos / CHUNK) as usize).copied().unwrap_or(false)
    }
}

impl Download {
    /// La deja si ya no la quiere nadie. Si ya ha llegado entera, se guarda igual.
    fn abandon(&self) -> bool {
        let mut s = lock(&self.state);
        let whole = s.size.is_some() && s.missing == 0;
        s.abandoned = s.readers == 0 && !s.held && !whole;
        s.abandoned
    }

    /// ¿Sigue teniendo sentido lo que se está bajando en `at`?
    fn still_useful(&self, at: u64) -> bool {
        let s = lock(&self.state);
        let here = at / CHUNK;
        (s.readers > 0 || s.held) && (s.ready(s.want * CHUNK) || (s.want >= here && s.want < here + MANY))
    }

    /// Espera, pero despierta si ya no la quiere nadie.
    fn pause(&self, d: Duration) {
        if d.is_zero() {
            return;
        }
        let s = lock(&self.state);
        let _ = self.changed.wait_timeout_while(s, d, |s| s.readers > 0 || s.held);
    }
}

/// Lectura de una canción que puede estar llegando todavía.
pub struct Reader {
    download: Arc<Download>,
    file: Option<File>,
    pos: u64,
    cancelled: Arc<AtomicBool>,
}

/// Corta desde otro hilo una lectura que está esperando datos.
#[derive(Clone)]
pub struct Canceller {
    download: Weak<Download>,
    flag: Arc<AtomicBool>,
}

impl Canceller {
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::Release);
        if let Some(d) = self.download.upgrade() {
            // Con el estado cogido, el aviso no se puede perder entre la comprobación y la espera.
            drop(lock(&d.state));
            d.changed.notify_all();
        }
    }
}

impl Reader {
    pub fn canceller(&self) -> Canceller {
        Canceller { download: Arc::downgrade(&self.download), flag: self.cancelled.clone() }
    }

    fn wait(&self, ready: impl Fn(&State) -> bool) -> io::Result<MutexGuard<'_, State>> {
        let mut s = lock(&self.download.state);
        loop {
            if self.cancelled.load(Ordering::Acquire) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelado"));
            }
            if ready(&s) {
                return Ok(s);
            }
            if let Some(e) = &s.failed {
                return Err(io::Error::other(e.clone()));
            }
            s = self.download.changed.wait(s).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Espera a saber cuánto ocupa.
    pub fn size(&self) -> io::Result<u64> {
        Ok(self.wait(|s| s.size.is_some())?.size.unwrap_or(0))
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let size = self.size()?;
        if self.pos >= size || buf.is_empty() {
            return Ok(0);
        }
        let chunk = self.pos / CHUNK;
        {
            let mut s = lock(&self.download.state);
            s.want = chunk;
        }
        let pos = self.pos;
        let s = self.wait(|s| s.ready(pos))?;
        let limit = if s.complete { size } else { ((chunk + 1) * CHUNK).min(size) };
        let path = s.path.clone();
        drop(s);
        if self.file.is_none() {
            // Al completarse cambia de nombre: si justo ha pasado, vale el nuevo.
            self.file = Some(File::open(&path).or_else(|_| File::open(&lock(&self.download.state).path))?);
        }
        let f = self.file.as_mut().expect("recién abierto");
        f.seek(SeekFrom::Start(self.pos))?;
        let n = buf.len().min((limit - self.pos) as usize);
        let n = f.read(&mut buf[..n])?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for Reader {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let p = match to {
            SeekFrom::Start(p) => p as i64,
            SeekFrom::Current(d) => self.pos as i64 + d,
            SeekFrom::End(d) => self.size()? as i64 + d,
        };
        self.pos = u64::try_from(p).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "antes del principio"))?;
        Ok(self.pos)
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        lock(&self.download.state).readers -= 1;
        self.download.changed.notify_all();
    }
}
