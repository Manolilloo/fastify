//! El motor: un hilo que recibe órdenes del usuario y avisos del sonido y la descarga, y decide qué hacer.

use crate::{
    app::Settings,
    event::{Event, PlayerState, Problem, Status},
    queue::{Item, Origin, Queue, Repeat},
    radio,
};
use mp_audio::{
    AudioCache, CacheEvent,
    eq::Gains,
    player::{Clock, Device, Listener, Media, MediaKind, Player, PlayerEvent, Sound},
    surround::Surround,
};
use mp_core::{
    ErrorKind, SourceError, SourceRef,
    matching::{Verdict, Wanted},
};
use mp_library::{Library, Song};
use mp_sources::{
    Catalog,
    import::{ArtistIds, find},
};
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

pub enum Command {
    /// Cambia la cola y empieza. Sin `start`, por el principio, o por cualquiera si está en aleatorio.
    Play {
        songs: Vec<i64>,
        start: Option<usize>,
        from: Option<Origin>,
    },
    Append(Vec<i64>),
    PlayNext(Vec<i64>),
    Toggle,
    Pause,
    Resume,
    Next,
    Previous,
    Seek(u32),
    Volume(f32),
    Mute(bool),
    Shuffle(bool),
    Repeat(Repeat),
    Jump(u64),
    Remove(u64),
    Move {
        uid: u64,
        to: usize,
    },
    ClearUpcoming,
    Stop,
    Device(Option<String>),
    /// Ha cambiado la ficha de una canción.
    Refresh(i64),
    /// Seguir con música parecida cuando se acaba lo puesto.
    Autoplay(bool),
    /// Entra en una jam, o se entera de algo que ha cambiado en ella.
    Share(Shared),
    /// Sale de la jam: vuelve la cola propia, en pausa por donde iba.
    Unshare,
}

impl Command {
    /// Cambia lo que suena. En una jam no se hace aquí: se le pide a quien la lleva.
    pub fn for_everyone(&self) -> bool {
        use Command as C;
        !matches!(self, C::Volume(_) | C::Mute(_) | C::Device(_) | C::Refresh(_) | C::Autoplay(_) | C::Share(_) | C::Unshare)
    }
}

/// Lo que toca oír en una jam. Lo decide el servicio: el motor solo se pone a la par.
#[derive(Clone, Debug)]
pub struct Shared {
    pub items: Vec<Item>,
    pub current: Option<u64>,
    /// Por dónde tiene que ir, con la hora de este PC. Anda solo si está sonando.
    pub clock: Clock,
    /// Hay que tenerla abierta y en pausa: arranca cuando la tengan todos.
    pub hold: bool,
    /// A este PC le toca buscar música parecida cuando quede poca.
    pub fill: bool,
    pub tell: Tell,
}

/// Lo que el motor le cuenta a la jam de una canción, por su `uid`.
#[derive(Clone, Debug, PartialEq)]
pub enum Moment {
    /// Ya puede sonar.
    Ready,
    /// Aquí no va a sonar.
    Broken,
    /// Ha terminado, a esta hora de este PC.
    Ended(f64),
    /// Música parecida para seguir.
    More(Vec<i64>),
}

#[derive(Clone)]
pub struct Tell(pub Arc<dyn Fn(u64, Moment) + Send + Sync>);
impl std::fmt::Debug for Tell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tell")
    }
}

/// Una jam en marcha.
struct Following {
    goal: Shared,
    /// La cola propia y por dónde iba, para la vuelta.
    own: (Queue, u32),
    /// La que ha terminado aquí y aún no lo sabe el servicio.
    ended: Option<u64>,
    broken: Option<u64>,
    /// Veces seguidas que se ha visto fuera de sitio.
    off: u32,
    moved: Option<Instant>,
    /// Saltos hechos en esta canción: cada uno se oye, así que cada vez se espera más.
    moves: u32,
    /// Lo que tarda en volver a sonar después de un salto.
    lag: f64,
    look_at: Option<Instant>,
}

/// Por debajo de esto no se nota ni con dos altavoces en la misma habitación.
const APART: f64 = 90.0;
const LOOK: Duration = Duration::from_millis(500);

enum Msg {
    Command(Command),
    Player(PlayerEvent),
    Cache(CacheEvent),
    Replacement {
        song: i64,
        result: Result<Option<SourceRef>, SourceError>,
    },
    Updated(Result<Option<String>, SourceError>),
    /// Música parecida para esa tanda.
    Similar {
        asked: u64,
        songs: Vec<i64>,
        /// Se ha buscado sabiendo que no hay red.
        offline: bool,
    },
    Ask(Sender<(PlayerState, Queue, bool)>),
    Quit,
}

/// Plazos. Las pruebas los acortan.
#[derive(Clone, Debug)]
pub struct Timing {
    /// Si se salta de canción más deprisa que esto, no se pide nada hasta que se pare.
    pub skipping: Duration,
    /// Cuánto se espera para preparar la siguiente.
    pub prepare: Duration,
    /// Lo que tiene que llevar sonando una canción para buscarle parecidas: las que se pasan de largo no gastan nada.
    pub similar: Duration,
    /// Entre reintentos de un fallo pasajero.
    pub retry: Duration,
    pub save: Duration,
    pub save_playing: Duration,
    /// Mínimo entre dos actualizaciones de yt-dlp por un fallo.
    pub update: Duration,
    /// Revisión rutinaria de yt-dlp. Cero la quita.
    pub check: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            skipping: Duration::from_millis(500),
            prepare: Duration::from_secs(3),
            similar: Duration::from_secs(1),
            retry: Duration::from_secs(20),
            save: Duration::from_secs(1),
            save_playing: Duration::from_secs(15),
            update: Duration::from_secs(6 * 3600),
            check: Duration::from_secs(24 * 3600),
        }
    }
}

type Update = Arc<dyn Fn() -> Result<Option<String>, SourceError> + Send + Sync>;

/// Canciones descargadas para escuchar sin conexión.
pub trait Offline: Send + Sync {
    /// Su archivo, si está y está entero.
    fn file(&self, song: i64) -> Option<String>;
    /// No se deja reproducir.
    fn broken(&self, song: i64);
}

/// Fuente inventada para el archivo de una descarga; nunca llega a la biblioteca.
const DOWNLOAD: &str = "download";

pub struct Deps {
    pub library: Arc<Library>,
    pub cache: Arc<AudioCache>,
    pub catalog: Arc<dyn Catalog>,
    pub offline: Arc<dyn Offline>,
    /// Pone al día yt-dlp.
    pub update: Update,
    /// Cuánto falta para que la fuente deje de rechazarnos.
    pub blocked: Arc<dyn Fn() -> Option<Duration> + Send + Sync>,
    pub emit: Arc<dyn Fn(Event) + Send + Sync>,
    pub timing: Timing,
}

pub struct Engine {
    tx: Sender<Msg>,
    player: Arc<dyn Player>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

fn ask(tx: &Sender<Msg>) -> Option<(PlayerState, Queue, bool)> {
    let (back, rx) = channel();
    tx.send(Msg::Ask(back)).ok()?;
    rx.recv_timeout(Duration::from_secs(5)).ok()
}

impl Engine {
    /// `player` recibe a quién avisar y devuelve el reproductor ya montado.
    pub fn new(d: Deps, player: impl FnOnce(Listener) -> Arc<dyn Player>) -> Self {
        let (tx, rx) = channel();
        let t = tx.clone();
        let player = player(Box::new(move |e| {
            let _ = t.send(Msg::Player(e));
        }));
        let t = tx.clone();
        d.cache.on_event(move |e| {
            let _ = t.send(Msg::Cache(e));
        });
        let mut a = Actor::new(d, player.clone(), tx.clone());
        let thread = std::thread::Builder::new().name("motor".into()).spawn(move || a.run(&rx)).ok();
        Self { tx, player, thread: Mutex::new(thread) }
    }

    /// Va directo al sonido: no espera a lo que esté haciendo el motor.
    pub fn equalizer(&self) -> impl Fn(Option<Gains>) + Send + Sync + use<> {
        let p = self.player.clone();
        move |g| p.equalizer(g)
    }

    /// Mandar sin tocar los archivos propios con Dolby Atmos.
    pub fn direct(&self, on: bool) {
        self.player.direct(on);
    }
    pub fn surround(&self, s: Surround) {
        self.player.surround(s);
    }
    pub fn even(&self, on: bool) {
        self.player.even(on);
    }
    pub fn ceiling(&self, max: f32) {
        self.player.ceiling(max);
    }
    pub fn sound(&self) -> Option<Sound> {
        self.player.sound()
    }

    pub fn send(&self, c: Command) {
        let _ = self.tx.send(Msg::Command(c));
    }

    /// Para darle órdenes desde otro hilo sin retenerlo.
    pub fn remote(&self) -> impl Fn(Command) + Send + use<> {
        let tx = self.tx.clone();
        move |c| {
            let _ = tx.send(Msg::Command(c));
        }
    }

    pub fn state(&self) -> PlayerState {
        self.ask().map(|x| x.0).unwrap_or_default()
    }

    /// La cola, y si se está buscando música parecida para seguirla.
    pub fn queue(&self) -> (Queue, bool) {
        self.ask().map(|x| (x.1, x.2)).unwrap_or_default()
    }

    /// Lo que suena y lo que va detrás. Vacío si está parado o en pausa.
    pub fn upcoming(&self) -> impl Fn() -> Vec<i64> + Send + Sync + use<> {
        let tx = self.tx.clone();
        move || {
            let Some((state, queue, _)) = ask(&tx) else { return Vec::new() };
            if matches!(state.status, Status::Stopped | Status::Paused) {
                return Vec::new();
            }
            let next = queue.peek(true).into_iter().chain(queue.after(AHEAD)).map(|i| i.song);
            let mut all: Vec<i64> = Vec::new();
            for id in state.song.map(|s| s.id).into_iter().chain(next) {
                if !all.contains(&id) {
                    all.push(id);
                }
            }
            all
        }
    }

    fn ask(&self) -> Option<(PlayerState, Queue, bool)> {
        ask(&self.tx)
    }

    pub fn devices(&self) -> Vec<Device> {
        self.player.devices()
    }

    /// Reloj exacto, sin pasar por el motor.
    pub fn clock(&self) -> Clock {
        self.player.clock()
    }

    /// Guarda la sesión y para. Se puede llamar más de una vez.
    pub fn close(&self) {
        let _ = self.tx.send(Msg::Quit);
        if let Some(t) = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = t.join();
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.close();
    }
}

/// La canción que tiene el reproductor.
struct Playing {
    token: u64,
    song: Song,
    source: SourceRef,
    started: bool,
    duration_ms: Option<u32>,
    start_ms: u32,
    clock: Clock,
    listened_ms: f64,
    buffering: bool,
    /// Lista o álbum del que venía, como se guarda en el historial.
    from: Option<String>,
}

/// La última sesión. La cola solo se escribe cuando cambia; por dónde va, aparte en `position`, cada poco.
#[derive(serde::Serialize, serde::Deserialize)]
struct Session<Q> {
    queue: Q,
    position_ms: u32,
}

struct Actor {
    d: Deps,
    player: Arc<dyn Player>,
    tx: Sender<Msg>,
    q: Queue,
    now: Option<Playing>,
    /// Preparada detrás de la actual.
    next: Option<(u64, Item, SourceRef)>,
    /// Falló al prepararla: ya se verá cuando le toque.
    next_failed: Option<u64>,
    want: bool,
    /// Por dónde empezar cuando no hay nada cargado.
    resume_ms: u32,
    token: u64,
    /// Fuentes ya probadas en este intento con la canción actual.
    tried: Vec<SourceRef>,
    retried_broken: bool,
    /// Canciones seguidas que no han sonado.
    failures: u32,
    retries: u32,
    problem: Option<Problem>,
    /// Se espera un repuesto o una herramienta nueva para esta canción.
    searching: Option<i64>,
    updating: bool,
    updated: Option<Instant>,
    errors: HashMap<String, SourceError>,
    stalled: Option<ErrorKind>,
    volume: f32,
    muted: bool,
    device: Option<String>,
    devices: Vec<Device>,
    ids: Arc<ArtistIds>,
    last_start: Option<Instant>,
    load_at: Option<Instant>,
    next_at: Option<Instant>,
    retry_at: Option<Instant>,
    save_at: Option<Instant>,
    check_at: Option<Instant>,
    shown: PlayerState,
    shown_queue: (Vec<Item>, Option<usize>, bool),
    autoplay: bool,
    /// Tanda de parecidas que se está buscando.
    asking: Option<u64>,
    asked: u64,
    similar_at: Option<Instant>,
    /// Pasar a la siguiente en cuanto llegue: la que había, por su `uid`, se ha acabado o se ha saltado.
    go_on: Option<u64>,
    /// La última que se cambió por otra al no haber red.
    gave_way: Option<u64>,
    /// Con esta cola no se ha encontrado nada con que seguir.
    dry: bool,
    /// Lo último escuchado de verdad, lo más nuevo al final: de ahí sale lo siguiente.
    listened: Vec<i64>,
    current_song: Option<Song>,
    /// La cola que ya está guardada.
    saved: Option<Queue>,
    shared: Option<Following>,
}

const MAX_FAILURES: u32 = 4;
/// Cuántas de la cola, detrás de la que suena, se escuchan por adelantado para clavar su letra.
const AHEAD: usize = 4;
/// Con menos canciones que estas por delante se buscan más.
const FEW: usize = 4;
const MAX_RETRIES: u32 = 30;

impl Actor {
    fn new(d: Deps, player: Arc<dyn Player>, tx: Sender<Msg>) -> Self {
        let lib = &d.library;
        let seed = Clock::now_ms() as u64;
        let (q, resume_ms) =
            lib.setting::<Session<Queue>>("session").map_or_else(|| (Queue::new(seed), 0), |s| (s.queue, s.position_ms));
        // Es posterior a la cola guardada, si habla de la misma canción.
        let later = lib.setting::<(Option<u64>, u32)>("position").filter(|p| p.0 == q.current().map(|i| i.uid));
        let resume_ms = later.map_or(resume_ms, |p| p.1);
        let autoplay = lib.setting::<Settings>("settings").unwrap_or_default().autoplay;
        let volume = lib.setting("volume").unwrap_or(0.7f32).clamp(0.0, 1.0);
        let device = lib.setting::<Option<String>>("device").flatten();
        let check_at = (!d.timing.check.is_zero()).then(|| {
            let last: f64 = lib.setting("tool_checked").unwrap_or(0.0);
            let left = d.timing.check.as_secs_f64() - (Clock::now_ms() / 1000.0 - last).max(0.0);
            // Nunca nada más abrir: lo primero es que suene.
            Instant::now() + Duration::from_secs_f64(left.max(60.0))
        });
        player.volume(volume);
        Self {
            player,
            tx,
            q,
            now: None,
            next: None,
            next_failed: None,
            want: false,
            resume_ms,
            token: 0,
            tried: Vec::new(),
            retried_broken: false,
            failures: 0,
            retries: 0,
            problem: None,
            searching: None,
            updating: false,
            updated: None,
            errors: HashMap::new(),
            stalled: None,
            volume,
            muted: false,
            device,
            devices: Vec::new(),
            ids: Arc::default(),
            last_start: None,
            load_at: None,
            next_at: None,
            retry_at: None,
            save_at: None,
            check_at,
            shown: PlayerState::default(),
            shown_queue: (Vec::new(), None, false),
            autoplay,
            asking: None,
            asked: 0,
            similar_at: None,
            go_on: None,
            gave_way: None,
            dry: false,
            listened: Vec::new(),
            current_song: None,
            saved: None,
            shared: None,
            d,
        }
    }

    fn run(&mut self, rx: &Receiver<Msg>) {
        self.apply_device(self.player.devices());
        self.publish();
        loop {
            let look_at = self.shared.as_ref().and_then(|f| f.look_at);
            let due = [self.load_at, self.next_at, self.retry_at, self.save_at, self.check_at, self.similar_at, look_at]
                .into_iter()
                .flatten()
                .min();
            let msg = match due {
                Some(t) => match rx.recv_timeout(t.saturating_duration_since(Instant::now())) {
                    Ok(m) => Some(m),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => break,
                },
                None => match rx.recv() {
                    Ok(m) => Some(m),
                    Err(_) => break,
                },
            };
            match msg {
                Some(Msg::Quit) => break,
                Some(Msg::Ask(tx)) => {
                    let _ = tx.send((self.snapshot(), self.q.clone(), self.asking.is_some()));
                    continue;
                }
                Some(Msg::Command(c)) => self.command(c),
                Some(Msg::Player(e)) => self.player_event(e),
                Some(Msg::Cache(e)) => self.cache_event(e),
                Some(Msg::Replacement { song, result }) => self.replacement(song, result),
                Some(Msg::Updated(r)) => self.tool_updated(r),
                Some(Msg::Similar { asked, songs, offline }) => self.similar(asked, songs, offline),
                None => {}
            }
            self.timers();
            self.plan_similar();
            self.publish();
        }
        self.leave();
        self.save();
        self.player.stop();
        self.d.cache.prepare(None);
    }

    fn timers(&mut self) {
        let now = Instant::now();
        let due = |t: &mut Option<Instant>| t.take_if(|t| *t <= now).is_some();
        if due(&mut self.load_at) {
            self.load();
        }
        if due(&mut self.retry_at) && self.want {
            self.problem = None;
            self.tried.clear();
            self.load();
        }
        if due(&mut self.similar_at) {
            self.ask_similar();
        }
        if due(&mut self.next_at) {
            self.prepare_next();
        }
        if self.shared.as_mut().is_some_and(|f| due(&mut f.look_at)) {
            self.tune();
        }
        if due(&mut self.check_at) {
            self.check_at = Some(now + self.d.timing.check);
            self.update_tool();
        }
        if due(&mut self.save_at) {
            self.save();
            if self.now.as_ref().is_some_and(|p| p.clock.rate > 0.0) {
                self.save_at = Some(now + self.d.timing.save_playing);
            }
        }
    }

    // ---- órdenes ----

    fn command(&mut self, c: Command) {
        if self.shared.is_some() && c.for_everyone() {
            return;
        }
        self.save_soon();
        match c {
            Command::Share(s) => return self.share(s),
            Command::Unshare => return self.unshare(),
            Command::Play { songs, start, from } => {
                self.q.replace(&songs, start);
                self.q.set_from(from);
                self.new_queue();
                self.failures = 0;
                self.want = true;
                self.go(0);
            }
            Command::Append(s) => {
                self.q.append(&s);
                self.dry = false;
            }
            Command::PlayNext(s) => {
                self.q.play_next(&s);
                self.dry = false;
            }
            Command::Toggle => {
                let c = if self.want { Command::Pause } else { Command::Resume };
                self.command(c);
            }
            Command::Pause => {
                self.want = false;
                self.retry_at = None;
                self.player.pause(true);
            }
            Command::Resume => {
                if self.q.current().is_none() && !self.q.items().is_empty() {
                    self.q.jump(self.q.items()[0].uid);
                }
                self.want = self.q.current().is_some();
                self.failures = 0;
                if self.now.is_some() {
                    self.player.pause(false);
                } else if self.want && self.searching.is_none() {
                    self.go(self.resume_ms);
                }
            }
            Command::Next => {
                self.failures = 0;
                if self.q.advance(false).is_some() {
                    self.go(0);
                } else {
                    self.go_on();
                }
            }
            Command::Previous => {
                self.failures = 0;
                if self.position() > 3000 {
                    self.seek(0);
                } else if self.q.back().is_some() {
                    self.go(0);
                }
            }
            Command::Seek(ms) => self.seek(ms),
            Command::Volume(v) => {
                self.volume = if v.is_finite() { v.clamp(0.0, 1.0) } else { self.volume };
                self.muted = false;
                self.player.volume(self.volume);
                let _ = self.d.library.set_setting("volume", &self.volume);
            }
            Command::Mute(m) => {
                self.muted = m;
                self.player.volume(if m { 0.0 } else { self.volume });
            }
            Command::Shuffle(on) => self.q.set_shuffle(on),
            Command::Repeat(r) => {
                self.q.set_repeat(r);
                // Se repite lo que ha puesto el usuario.
                if r == Repeat::All {
                    self.q.drop_auto();
                }
            }
            Command::Autoplay(on) => {
                self.autoplay = on;
                if let Some(f) = &mut self.shared {
                    if !on {
                        f.own.0.drop_auto();
                    }
                    return;
                }
                self.new_queue();
                if !on {
                    self.q.drop_auto();
                }
            }
            Command::Jump(uid) => {
                if self.q.jump(uid) {
                    self.failures = 0;
                    self.want = true;
                    self.go(0);
                }
            }
            Command::Remove(uid) => {
                if self.q.remove(uid) {
                    self.go(0);
                }
            }
            Command::Move { uid, to } => self.q.move_to(uid, to),
            Command::ClearUpcoming => self.q.clear_upcoming(),
            Command::Stop => {
                self.unload();
                self.q.clear();
                self.new_queue();
                self.want = false;
                self.resume_ms = 0;
            }
            Command::Device(id) => {
                let _ = self.d.library.set_setting("device", &id);
                self.device = id;
                self.apply_device(self.player.devices());
            }
            Command::Refresh(id) => {
                if let Ok(Some(s)) = self.d.library.song(id) {
                    if let Some(p) = self.now.as_mut().filter(|p| p.song.id == id) {
                        p.song = s.clone();
                    }
                    if self.current_song.as_ref().is_some_and(|c| c.id == id) {
                        self.current_song = Some(s);
                    }
                }
            }
        }
        self.plan_next();
    }

    fn seek(&mut self, ms: u32) {
        match &mut self.now {
            Some(p) if p.started => {
                let ms = p.duration_ms.map_or(ms, |d| ms.min(d.saturating_sub(300)));
                let c = Clock { position_ms: ms.into(), at_ms: Clock::now_ms(), rate: p.clock.rate };
                p.count(c);
                p.clock = c;
                self.player.seek(ms);
            }
            // Aún no ha abierto: se vuelve a pedir desde ahí.
            Some(p) => {
                p.start_ms = ms;
                let m = Media { token: p.token, kind: kind_of(&p.source) };
                self.player.load(&m, ms, !self.want);
            }
            None => self.resume_ms = ms,
        }
    }

    // ---- jam ----

    fn share(&mut self, goal: Shared) {
        if self.shared.is_none() {
            let own = (self.q.clone(), self.position());
            self.unload();
            self.q = Queue::default();
            self.want = false;
            self.new_queue();
            self.shared = Some(Following {
                goal: goal.clone(),
                own,
                ended: None,
                broken: None,
                off: 0,
                moved: None,
                moves: 0,
                lag: 0.0,
                look_at: None,
            });
            self.save();
        }
        // La que suena aquí puede ir un paso por delante: ha encadenado antes de que lo diga el servicio.
        let here = self.q.current().map(|i| i.uid).filter(|u| goal.items.iter().any(|i| i.uid == *u));
        if self.q.items() != goal.items {
            self.q = Queue::shared(goal.items.clone(), here);
            self.dry = false;
        }
        if let Some(f) = &mut self.shared {
            f.goal = goal;
        }
        self.align();
        self.plan_next();
    }

    fn unshare(&mut self) {
        let Some(f) = self.shared.take() else { return };
        self.unload();
        self.q = f.own.0;
        self.want = false;
        self.new_queue();
        self.go(f.own.1);
    }

    fn tell(&self, uid: u64, m: Moment) {
        if let Some(f) = &self.shared {
            (f.goal.tell.0)(uid, m);
        }
    }

    /// Pone lo que toca, por donde toca.
    fn align(&mut self) {
        let Some(f) = &mut self.shared else { return };
        let (g, here) = (&f.goal, self.q.current().map(|i| i.uid));
        let Some(uid) = g.current else {
            self.unload();
            self.q.clear();
            self.want = false;
            return;
        };
        let (at, want) = (g.clock.position(), g.clock.rate > 0.0);
        if f.ended == Some(uid) {
            let long = self.q.items().iter().find(|i| i.uid == uid).map(|i| i.song);
            let long = long.and_then(|s| self.d.library.song(s).ok().flatten()).and_then(|s| s.duration_ms);
            // Aquí ya ha acabado y falta que lo diga el servicio. Si han vuelto atrás, no.
            if want && long.is_none_or(|d| at > f64::from(d) - 10_000.0) {
                return;
            }
        }
        f.ended = None;
        f.broken = f.broken.filter(|b| *b == uid);
        let lost = self.now.is_none()
            && f.broken.is_none()
            && self.searching.is_none()
            && self.load_at.is_none()
            && self.retry_at.is_none();
        if here != Some(uid) || lost {
            (f.off, f.moves, f.moved) = (0, 0, None);
            self.q.jump(uid);
            self.want = want;
            self.failures = 0;
            self.go(at as u32);
        } else if want != self.want {
            self.want = want;
            self.player.pause(!want);
        }
        self.tune();
    }

    /// Compara por dónde va con por dónde debería ir, y salta solo si se nota.
    fn tune(&mut self) {
        let uid = self.q.current().map(|i| i.uid);
        let Some(f) = self.shared.as_mut().filter(|f| f.goal.current == uid) else { return };
        let Some(p) = self.now.as_ref().filter(|p| p.started) else { return };
        let (goal, want) = (f.goal.clock.position(), f.goal.clock.rate > 0.0);
        if want {
            f.look_at = Some(Instant::now() + LOOK);
            if p.buffering || p.clock.rate == 0.0 {
                return;
            }
        }
        let drift = p.clock.position() - goal;
        let since = f.moved.map_or(Duration::MAX, |t| t.elapsed());
        if !want {
            // Se mueve una vez: puede que el archivo no llegue justo hasta ahí.
            if drift.abs() > 40.0 && since > LOOK {
                f.moved = Some(Instant::now());
                self.seek(goal as u32);
            }
            if self.shared.as_ref().is_some_and(|f| f.goal.hold) {
                self.tell(uid.unwrap_or_default(), Moment::Ready);
            }
            return;
        }
        if drift.abs() <= APART {
            f.off = 0;
            // Ya está en su sitio: basta con echar un vistazo de vez en cuando.
            f.look_at = Some(Instant::now() + LOOK * 4);
            return;
        }
        // Recién saltado, el reloj aún no se ha asentado.
        if since < LOOK * 2 {
            return;
        }
        if f.off == 0 && f.moves > 0 {
            f.lag = (f.lag - drift).clamp(0.0, 1500.0);
        }
        f.off += 1;
        let patience = LOOK * 2 * 2u32.pow(f.moves.min(5));
        if f.off < 2 && drift.abs() < 2000.0 || since < patience {
            return;
        }
        (f.off, f.moves, f.moved) = (0, f.moves + 1, Some(Instant::now()));
        let to = goal + f.lag;
        self.seek(to as u32);
    }

    // ---- poner una canción ----

    /// Empieza la actual de la cola, sin pedirla todavía si se está saltando deprisa.
    fn go(&mut self, start_ms: u32) {
        self.unload();
        self.tried.clear();
        self.dry = false;
        self.retried_broken = false;
        self.retries = 0;
        self.resume_ms = start_ms;
        let Some(it) = self.q.current() else {
            self.want = false;
            return;
        };
        self.current_song = self.d.library.song(it.song).ok().flatten();
        let hurry = self.last_start.replace(Instant::now()).is_some_and(|t| t.elapsed() < self.d.timing.skipping);
        if !self.want && self.shared.is_none() {
            return;
        }
        let ready = self.current_song.as_ref().and_then(|s| self.pick(s, &[])).is_some_and(|s| self.ready(&s));
        if hurry && !ready {
            self.load_at = Some(Instant::now() + self.d.timing.skipping);
        } else {
            self.load();
        }
    }

    /// De dónde sacarla: archivo propio, descarga y, si no, internet.
    fn pick(&self, song: &Song, tried: &[SourceRef]) -> Option<SourceRef> {
        let (own, web): (Vec<_>, Vec<_>) = song.sources.iter().cloned().partition(|s| s.source == "local");
        let saved = song.offline.then(|| self.d.offline.file(song.id)).flatten();
        let saved = saved.map(|id| SourceRef { source: DOWNLOAD.into(), id });
        // Si ninguna fuente responde, `sources` las trae todas: entonces la descarga va por delante.
        own.into_iter().chain(saved).chain(web).find(|s| !tried.contains(s))
    }

    /// Suena sin pedir nada a internet.
    fn ready(&self, s: &SourceRef) -> bool {
        on_disk(s) || self.d.cache.is_cached(&s.id)
    }

    fn unload(&mut self) {
        self.leave();
        self.now = None;
        self.next = None;
        self.next_failed = None;
        self.stalled = None;
        self.problem = None;
        self.searching = None;
        (self.load_at, self.retry_at, self.next_at) = (None, None, None);
        self.player.stop();
    }

    fn load(&mut self) {
        let Some(it) = self.q.current() else { return };
        let song = match self.d.library.song(it.song) {
            Ok(Some(s)) => s,
            _ => {
                let e = SourceError::new(ErrorKind::Fatal, "la canción ya no está en la biblioteca");
                return self.give_up(e);
            }
        };
        self.current_song = Some(song.clone());
        let Some(source) = self.pick(&song, &self.tried) else {
            return self.find_replacement(song);
        };
        self.token += 1;
        self.stalled = None;
        self.errors.remove(&source.id);
        let m = Media { token: self.token, kind: kind_of(&source) };
        // Mientras se abría, los demás han seguido.
        let start_ms = self.shared.as_ref().map_or(self.resume_ms, |f| f.goal.clock.position() as u32);
        self.now = Some(Playing {
            token: self.token,
            duration_ms: song.duration_ms,
            song,
            source,
            started: false,
            start_ms,
            clock: Clock { position_ms: start_ms.into(), at_ms: Clock::now_ms(), rate: 0.0 },
            listened_ms: 0.0,
            buffering: false,
            from: self.q.from_of(it.uid).map(Origin::key),
        });
        // Puede que esa descarga ya estuviera en marcha, y parada.
        self.player.load(&m, start_ms, !self.want);
        self.stalled = self.now.as_ref().and_then(|p| self.d.cache.stalled(&p.source.id));
    }

    /// Cierra la cuenta de la canción que se deja y la apunta en el historial si se ha escuchado de verdad.
    fn leave(&mut self) {
        let Some(p) = &mut self.now else { return };
        let end = p.clock;
        p.count(Clock { rate: 0.0, at_ms: Clock::now_ms(), ..end });
        let heard = p.listened_ms;
        if heard > 5000.0 {
            self.failures = 0;
        }
        let half = p.duration_ms.is_some_and(|d| d > 0 && heard >= f64::from(d) * 0.5);
        if heard >= 30_000.0 || half {
            self.listened.retain(|s| *s != p.song.id);
            self.listened.push(p.song.id);
            let _ = self.d.library.played(p.song.id, heard as u64, p.from.as_deref());
            (self.d.emit)(Event::Library);
        }
        p.listened_ms = 0.0;
    }

    fn position(&self) -> u32 {
        match &self.now {
            Some(p) if p.started => p.clock.position() as u32,
            Some(p) => p.start_ms,
            None => self.resume_ms,
        }
    }

    // ---- la siguiente, sin hueco ----

    /// Si ha cambiado cuál toca después, suelta la que hubiera y apunta cuándo preparar la nueva.
    fn plan_next(&mut self) {
        let want = self.now.as_ref().and_then(|_| self.q.peek(true)).map(|i| i.uid);
        if self.next.as_ref().map(|n| n.1.uid) == want {
            return;
        }
        if self.next.take().is_some() {
            self.player.prepare(None);
            self.d.cache.prepare(None);
        }
        self.next_at = want.filter(|u| self.next_failed != Some(*u)).map(|_| Instant::now() + self.d.timing.prepare);
    }

    fn prepare_next(&mut self) {
        let Some(p) = self.now.as_ref() else { return };
        let Some(it) = self.q.peek(true).filter(|i| self.next_failed != Some(i.uid)) else { return };
        // La que suena tiene preferencia: hasta que no esté entera no se baja otra, salvo que ya acabe.
        let left = p.duration_ms.map_or(0.0, |d| f64::from(d) - p.clock.position());
        if !p.started || (!self.ready(&p.source) && left > 40_000.0) {
            self.next_at = Some(Instant::now() + self.d.timing.prepare);
            return;
        }
        let Ok(Some(song)) = self.d.library.song(it.song) else { return };
        let Some(source) = self.pick(&song, &[]).filter(|_| !song.unavailable) else { return };
        self.token += 1;
        self.errors.remove(&source.id);
        self.d.cache.prepare((!on_disk(&source)).then_some(source.id.as_str()));
        self.player.prepare(Some(&Media { token: self.token, kind: kind_of(&source) }));
        self.next = Some((self.token, it, source));
    }

    // ---- música parecida ----

    fn new_queue(&mut self) {
        (self.asking, self.similar_at, self.go_on, self.dry) = (None, None, None, false);
        self.listened.clear();
    }

    fn can_follow(&self) -> bool {
        if let Some(f) = &self.shared {
            return f.goal.fill && self.autoplay && !self.dry && self.q.current().is_some();
        }
        self.autoplay && !self.dry && self.q.repeat() == Repeat::Off && self.q.current().is_some()
    }

    /// Una automática que no arranca porque no hay red. No la ha elegido nadie: mejor otra que sí pueda sonar.
    fn cut_off(&self) -> bool {
        self.want
            && self.shared.is_none()
            && self.stalled == Some(ErrorKind::Offline)
            && self.now.as_ref().is_some_and(|p| !p.started)
            && self.q.current().is_some_and(|i| i.auto && self.gave_way != Some(i.uid))
    }

    /// Si queda poco por sonar y la actual se está escuchando, apunta cuándo buscar más.
    fn plan_similar(&mut self) {
        let playing = self.now.as_ref().is_some_and(|p| p.started && p.clock.rate > 0.0);
        let cut = self.cut_off();
        if !self.can_follow() || self.asking.is_some() || !(cut || playing && self.q.upcoming() < FEW) {
            self.similar_at = None;
        } else if self.similar_at.is_none() {
            let wait = if cut { self.d.timing.retry / 4 } else { self.d.timing.similar };
            self.similar_at = Some(Instant::now() + wait);
        }
    }

    /// De qué partir: de lo que está sonando y, si se ha puesto una lista o un álbum, de otra de ahí.
    fn seeds(&self) -> Vec<i64> {
        let Some(now) = self.q.current() else { return Vec::new() };
        let mine: Vec<i64> = self.q.items().iter().filter(|i| !i.auto && i.uid != now.uid).map(|i| i.song).collect();
        // Una automática que se acaba de poner no dice nada; una escuchada, sí.
        let first = if now.auto { self.listened.last().copied().unwrap_or(now.song) } else { now.song };
        let other = if mine.len() >= FEW { mine.get(mine.len() / 2).copied() } else { None };
        // Si esa no tiene parecidas, la que se puso al principio.
        let mut out = vec![first];
        out.extend(other.or(mine.last().copied()).filter(|s| *s != first && (other.is_some() || now.auto)));
        out
    }

    fn ask_similar(&mut self) {
        if self.asking.is_some() {
            return;
        }
        let offline = self.cut_off();
        if offline {
            self.gave_way = self.q.current().map(|i| i.uid);
            self.go_on = self.gave_way;
        }
        self.asked += 1;
        self.asking = Some(self.asked);
        let (asked, seeds) = (self.asked, self.seeds());
        let queue: Vec<i64> = self.q.items().iter().map(|i| i.song).collect();
        let (cat, ids, lib, tx) = (self.d.catalog.clone(), self.ids.clone(), self.d.library.clone(), self.tx.clone());
        let cache = self.d.cache.clone();
        let run = move || {
            let ready = |s: &Song| s.offline || s.sources.iter().any(|x| x.source == "local" || cache.is_cached(&x.id));
            let songs = radio::follow(&*cat, &ids, &lib, &seeds, &queue, &ready, offline);
            let _ = tx.send(Msg::Similar { asked, songs, offline });
        };
        if std::thread::Builder::new().name("parecidas".into()).spawn(run).is_err() {
            self.asking = None;
            self.dry = true;
        }
    }

    /// Se ha acabado la cola: en cuanto haya con qué seguir, se sigue.
    fn go_on(&mut self) {
        if self.can_follow() {
            self.go_on = self.q.current().map(|i| i.uid);
            self.ask_similar();
        }
    }

    fn similar(&mut self, asked: u64, songs: Vec<i64>, offline: bool) {
        if self.asking != Some(asked) {
            return;
        }
        self.asking = None;
        if offline && (songs.is_empty() || self.now.as_ref().is_some_and(|p| p.started)) {
            // Ha vuelto la red mientras tanto, o no hay nada a mano: se queda como estaba.
            self.go_on = None;
            return;
        }
        if self.shared.is_some() {
            // La cola es de todos: se propone, y ya llegará con el resto.
            self.dry = true;
            if !songs.is_empty() {
                self.tell(0, Moment::More(songs));
            }
            return;
        }
        self.dry = songs.is_empty();
        if self.can_follow() {
            if offline {
                self.q.drop_auto();
            }
            self.q.extend_auto(&songs);
        }
        self.save_soon();
        let waiting = self.go_on.take().is_some_and(|u| self.q.current().is_some_and(|c| c.uid == u));
        if waiting && self.q.advance(false).is_some() {
            self.last_start = None;
            self.go(0);
        } else if waiting && self.now.is_none() {
            // No hay con qué seguir: la cola se acaba aquí.
            self.want = false;
        }
        self.plan_next();
    }

    // ---- avisos del reproductor ----

    fn player_event(&mut self, e: PlayerEvent) {
        match e {
            PlayerEvent::Started { token, duration_ms } => {
                if self.next.as_ref().is_some_and(|n| n.0 == token) {
                    self.chain();
                }
                let Some(p) = self.now.as_mut().filter(|p| p.token == token) else { return };
                p.started = true;
                p.duration_ms = duration_ms.or(p.duration_ms);
                p.clock = Clock { position_ms: p.start_ms.into(), at_ms: Clock::now_ms(), rate: 0.0 };
                if p.song.unavailable {
                    // Había vuelto: que conste.
                    let _ = self.d.library.set_available(&p.source, true);
                    p.song.unavailable = false;
                    self.current_song = Some(p.song.clone());
                }
                (self.problem, self.retries, self.stalled) = (None, 0, None);
                self.plan_next();
                self.save_soon();
                self.tune();
            }
            PlayerEvent::Finished { token } if self.is_now(token) && self.shared.is_some() => {
                let uid = self.q.current().map(|i| i.uid).unwrap_or_default();
                if let Some(f) = &mut self.shared {
                    (f.ended, f.off, f.moves, f.moved) = (Some(uid), 0, 0, None);
                }
                self.tell(uid, Moment::Ended(Clock::now_ms()));
                if self.next.is_some() { self.chain() } else { self.unload() }
            }
            PlayerEvent::Finished { token } if self.is_now(token) => {
                if let Some(p) = &mut self.now {
                    // Lo último que se supo del reloj puede ser de hace rato: ha sonado hasta el final.
                    p.clock.rate = p.clock.rate.max(0.0);
                }
                if self.next.is_some() {
                    // Encadenada: el aviso de que empieza llega enseguida.
                    self.chain();
                } else if self.q.advance(true).is_some() {
                    self.last_start = None;
                    self.go(0);
                } else if self.can_follow() {
                    self.unload();
                    self.resume_ms = 0;
                    self.go_on();
                } else {
                    self.unload();
                    self.want = false;
                    self.resume_ms = 0;
                }
            }
            PlayerEvent::Failed { token, message } if self.is_now(token) => {
                let id = self.now.as_ref().map(|p| p.source.id.clone()).unwrap_or_default();
                let e = self.errors.remove(&id).or_else(|| self.d.cache.error(&id));
                self.failed(e.unwrap_or_else(|| SourceError::new(ErrorKind::Fatal, message)));
            }
            PlayerEvent::Failed { token, .. } if self.next.as_ref().is_some_and(|n| n.0 == token) => self.drop_next(),
            PlayerEvent::Clock(c) => {
                if let Some(p) = self.now.as_mut().filter(|p| p.started) {
                    let was = p.clock.rate;
                    p.count(c);
                    p.clock = c;
                    if was != c.rate {
                        self.save_soon();
                    }
                }
            }
            PlayerEvent::Buffering(b) => {
                if let Some(p) = &mut self.now {
                    p.buffering = b;
                }
            }
            PlayerEvent::Devices(d) => self.apply_device(d),
            PlayerEvent::Sound => (self.d.emit)(Event::Sound),
            PlayerEvent::Dead { message } => {
                if let (Some(i), Some(f)) = (self.q.current(), &mut self.shared) {
                    f.broken = Some(i.uid);
                    self.tell(i.uid, Moment::Broken);
                }
                self.now = None;
                self.want = false;
                self.problem = Some(Problem { kind: ErrorKind::Missing, message });
            }
            _ => {}
        }
    }

    fn is_now(&self, token: u64) -> bool {
        self.now.as_ref().is_some_and(|p| p.token == token)
    }

    /// El reproductor ha pasado solo a la que tenía preparada.
    fn chain(&mut self) {
        self.leave();
        let Some((token, item, source)) = self.next.take() else { return };
        self.q.jump(item.uid);
        let Ok(Some(song)) = self.d.library.song(item.song) else { return self.go(0) };
        self.current_song = Some(song.clone());
        self.stalled = self.d.cache.stalled(&source.id);
        self.tried.clear();
        self.retried_broken = false;
        self.next_failed = None;
        self.resume_ms = 0;
        self.now = Some(Playing {
            token,
            duration_ms: song.duration_ms,
            song,
            source,
            started: false,
            start_ms: 0,
            clock: Clock { at_ms: Clock::now_ms(), ..Default::default() },
            listened_ms: 0.0,
            buffering: false,
            from: self.q.from_of(item.uid).map(Origin::key),
        });
    }

    fn drop_next(&mut self) {
        if let Some((_, it, _)) = self.next.take() {
            self.next_failed = Some(it.uid);
            self.player.prepare(None);
            self.d.cache.prepare(None);
        }
    }

    fn cache_event(&mut self, e: CacheEvent) {
        let current = self.now.as_ref().map(|p| p.source.id.clone());
        match e {
            CacheEvent::Stalled { id, kind } if Some(&id) == current.as_ref() => self.stalled = Some(kind),
            CacheEvent::Resumed { id } if Some(&id) == current.as_ref() => self.stalled = None,
            CacheEvent::Done { id } if Some(&id) == current.as_ref() && self.next_at.is_some() => {
                self.next_at = Some(Instant::now());
            }
            CacheEvent::Failed { id, error } => {
                // La siguiente no se puede bajar: se le busca arreglo ya, antes de que le toque.
                if let Some((_, it, source)) = self.next.clone().filter(|n| n.2.id == id) {
                    self.drop_next();
                    match error.kind {
                        ErrorKind::Unavailable => {
                            let _ = self.d.library.set_available(&source, false);
                            if let Ok(Some(s)) = self.d.library.song(it.song) {
                                self.search(s, vec![source]);
                            }
                        }
                        ErrorKind::Outdated => {
                            self.update_tool();
                        }
                        _ => {}
                    }
                }
                self.errors.insert(id, error);
            }
            _ => {}
        }
    }

    // ---- fallos ----

    fn failed(&mut self, e: SourceError) {
        self.resume_ms = self.position();
        self.leave();
        let Some(p) = self.now.take() else { return };
        self.next = None;
        self.player.stop();
        if p.source.source == DOWNLOAD {
            // Si está dañada se bajará otra vez; mientras tanto suena por internet.
            self.d.offline.broken(p.song.id);
            self.tried.push(p.source);
            return self.load();
        }
        match e.kind {
            ErrorKind::Unavailable => {
                let _ = self.d.library.set_available(&p.source, false);
                self.tried.push(p.source);
                self.load();
            }
            ErrorKind::Outdated => {
                self.searching = Some(p.song.id);
                if !self.update_tool() && !self.updating {
                    self.searching = None;
                    self.give_up(e);
                }
            }
            ErrorKind::Offline | ErrorKind::Transient | ErrorKind::RateLimited => {
                self.retries += 1;
                if self.retries > MAX_RETRIES {
                    return self.stop_with(e);
                }
                let wait = (self.d.blocked)().unwrap_or(self.d.timing.retry).max(self.d.timing.retry);
                self.retry_at = Some(Instant::now() + wait);
                self.problem = Some(e.into());
            }
            ErrorKind::Missing | ErrorKind::NoSpace => self.stop_with(e),
            ErrorKind::Fatal => {
                if p.source.source == "local" && !Path::new(&p.source.id).is_file() {
                    let _ = self.d.library.set_available(&p.source, false);
                    self.tried.push(p.source);
                    return self.load();
                }
                self.d.cache.forget(&p.source.id);
                if !std::mem::replace(&mut self.retried_broken, true) {
                    return self.load();
                }
                self.tried.push(p.source);
                if p.song.sources.iter().any(|s| !self.tried.contains(s)) { self.load() } else { self.give_up(e) }
            }
        }
    }

    /// Esta no va a sonar: se pasa a la siguiente, salvo que ya fallen todas.
    fn give_up(&mut self, e: SourceError) {
        if self.shared.is_some() {
            return self.stop_with(e);
        }
        self.failures += 1;
        let title = self.current_song.as_ref().map(|s| s.title.clone()).unwrap_or_default();
        if self.failures >= MAX_FAILURES || self.q.peek(false).is_none_or(|n| Some(n) == self.q.current()) {
            return self.stop_with(e);
        }
        (self.d.emit)(Event::Notice { code: "skipped", title, message: e.to_string() });
        self.q.advance(false);
        self.last_start = None;
        self.go(0);
    }

    fn stop_with(&mut self, e: SourceError) {
        if let Some(uid) = self.q.current().map(|i| i.uid).filter(|_| self.shared.is_some()) {
            // Los demás la siguen oyendo: aquí se espera a la siguiente.
            if let Some(f) = &mut self.shared {
                f.broken = Some(uid);
            }
            self.tell(uid, Moment::Broken);
        }
        self.want = false;
        self.now = None;
        self.next = None;
        self.player.stop();
        self.problem = Some(e.into());
    }

    fn find_replacement(&mut self, song: Song) {
        self.searching = Some(song.id);
        let mut known = song.sources.clone();
        known.extend(self.tried.iter().cloned());
        self.search(song, known);
    }

    /// Busca otra subida de la misma grabación. Solo vale una sin ninguna duda.
    fn search(&self, song: Song, known: Vec<SourceRef>) {
        let (cat, ids, tx) = (self.d.catalog.clone(), self.ids.clone(), self.tx.clone());
        let id = song.id;
        let run = move || {
            let result = replacement(&*cat, &ids, &song, &known);
            let _ = tx.send(Msg::Replacement { song: id, result });
        };
        if let Err(e) = std::thread::Builder::new().name("repuesto".into()).spawn(run) {
            let e = SourceError::new(ErrorKind::Fatal, e.to_string());
            let _ = self.tx.send(Msg::Replacement { song: id, result: Err(e) });
        }
    }

    fn replacement(&mut self, song: i64, result: Result<Option<SourceRef>, SourceError>) {
        if let Ok(Some(s)) = &result {
            let _ = self.d.library.add_source(song, s);
            let title = self.d.library.song(song).ok().flatten().map(|s| s.title).unwrap_or_default();
            (self.d.emit)(Event::Notice { code: "replaced", title, message: "se ha cambiado por otra subida igual".into() });
        }
        if self.searching == Some(song) {
            self.searching = None;
            match result {
                Ok(Some(_)) => self.load(),
                Ok(None) => self.give_up(SourceError::new(ErrorKind::Unavailable, "ya no está disponible y no hay otra igual")),
                Err(e) if e.kind.retryable() => {
                    self.retries += 1;
                    if self.retries > MAX_RETRIES {
                        return self.stop_with(e);
                    }
                    let wait = (self.d.blocked)().unwrap_or(self.d.timing.retry).max(self.d.timing.retry);
                    self.retry_at = Some(Instant::now() + wait);
                    self.problem = Some(e.into());
                }
                Err(e) => self.give_up(e),
            }
        } else if self.now.is_some() && matches!(result, Ok(Some(_))) {
            // Era la siguiente: ya se puede volver a preparar.
            self.next_failed = None;
            self.plan_next();
        }
    }

    /// Lanza la actualización de yt-dlp. Falso si ya se ha intentado hace poco.
    fn update_tool(&mut self) -> bool {
        if self.updating || self.updated.is_some_and(|t| t.elapsed() < self.d.timing.update) {
            return false;
        }
        self.updating = true;
        self.updated = Some(Instant::now());
        let (update, tx) = (self.d.update.clone(), self.tx.clone());
        let run = move || {
            let _ = tx.send(Msg::Updated(update()));
        };
        if std::thread::Builder::new().name("actualizar".into()).spawn(run).is_err() {
            self.updating = false;
        }
        self.updating
    }

    fn tool_updated(&mut self, r: Result<Option<String>, SourceError>) {
        self.updating = false;
        if r.is_ok() {
            let _ = self.d.library.set_setting("tool_checked", &(Clock::now_ms() / 1000.0));
        }
        if let Ok(Some(v)) = &r {
            (self.d.emit)(Event::Notice { code: "tool_updated", title: "yt-dlp".into(), message: v.clone() });
            self.next_failed = None;
        }
        // Solo si alguien la estaba esperando para sonar.
        let waiting = self.searching.is_some_and(|s| self.now.is_none() && self.current_song.as_ref().is_some_and(|c| c.id == s));
        if waiting && self.want {
            self.searching = None;
            match r {
                Ok(Some(_)) => self.load(),
                Ok(None) => self.give_up(SourceError::new(ErrorKind::Outdated, "YouTube ha cambiado y aún no hay arreglo")),
                Err(e) if e.kind.retryable() => {
                    // Sin red no se ha llegado a probar: que se pueda volver a intentar.
                    self.updated = None;
                    self.retry_at = Some(Instant::now() + self.d.timing.retry);
                    self.problem = Some(e.into());
                }
                Err(e) => self.give_up(e),
            }
        } else {
            self.searching = self.searching.filter(|_| !waiting);
        }
    }

    // ---- dispositivos ----

    fn apply_device(&mut self, list: Vec<Device>) {
        self.devices = list;
        // El elegido puede desenchufarse y volver: mientras no está, suena por el predeterminado.
        let here = self.device.as_ref().filter(|id| self.devices.iter().any(|d| d.id == **id));
        self.player.set_device(here.map(String::as_str));
        (self.d.emit)(Event::Devices { devices: self.devices.clone() });
    }

    // ---- guardar y contar ----

    fn save_soon(&mut self) {
        let t = Instant::now() + self.d.timing.save;
        self.save_at = Some(self.save_at.map_or(t, |s| s.min(t)));
    }

    fn save(&mut self) {
        // En una jam se guarda la cola propia: es la que tiene que estar al volver.
        let (q, position_ms) = self.shared.as_ref().map_or((&self.q, self.position()), |f| (&f.own.0, f.own.1));
        if self.saved.as_ref() != Some(q) && self.d.library.set_setting("session", &Session { queue: q, position_ms }).is_ok() {
            self.saved = Some(q.clone());
        }
        let _ = self.d.library.set_setting("position", &(q.current().map(|i| i.uid), position_ms));
    }

    fn snapshot(&self) -> PlayerState {
        let song = self.q.current().and_then(|i| {
            self.current_song.clone().filter(|s| s.id == i.song).or_else(|| self.d.library.song(i.song).ok().flatten())
        });
        let waiting = self.stalled.is_some() || self.retry_at.is_some();
        let status = match &self.now {
            _ if song.is_none() => Status::Stopped,
            _ if self.shared.as_ref().is_some_and(|f| f.goal.hold && f.broken.is_none()) => Status::Loading,
            _ if !self.want => Status::Paused,
            // Al saltar a un trozo sin bajar, mpv no dice que espera: se nota en que el reloj no anda.
            Some(p) if p.started && !p.buffering && !(p.clock.rate == 0.0 && self.stalled.is_some()) => Status::Playing,
            _ if waiting => Status::Waiting,
            _ => Status::Loading,
        };
        let clock = match &self.now {
            Some(p) => p.clock,
            None => Clock { position_ms: self.resume_ms.into(), at_ms: 0.0, rate: 0.0 },
        };
        let stalled = self.stalled.filter(|_| status == Status::Waiting).map(|kind| Problem {
            kind,
            message: if kind == ErrorKind::Offline { "sin conexión" } else { "la descarga se ha parado" }.into(),
        });
        PlayerState {
            status,
            uid: self.q.current().map(|i| i.uid),
            duration_ms: self.now.as_ref().and_then(|p| p.duration_ms).or(song.as_ref().and_then(|s| s.duration_ms)),
            song,
            clock,
            volume: self.volume,
            muted: self.muted,
            shuffle: self.q.shuffle(),
            repeat: self.q.repeat(),
            has_next: self.q.peek(false).is_some() || self.can_follow(),
            device: self.device.clone(),
            device_missing: self.device.as_ref().is_some_and(|id| !self.devices.iter().any(|d| d.id == *id)),
            problem: self.problem.clone().or(stalled),
        }
    }

    fn publish(&mut self) {
        let s = self.snapshot();
        let asking = self.asking.is_some();
        if self.shown_queue.1 != self.q.index() || self.shown_queue.0 != self.q.items() || self.shown_queue.2 != asking {
            self.shown_queue = (self.q.items().to_vec(), self.q.index(), asking);
            (self.d.emit)(Event::Queue);
        }
        if s != self.shown {
            self.shown = s.clone();
            (self.d.emit)(Event::Player { state: Box::new(s) });
        }
    }
}

impl Playing {
    /// Suma lo escuchado desde el último aviso del reloj. Si el PC ha dormido, no cuenta como música.
    fn count(&mut self, c: Clock) {
        let max = f64::from(self.duration_ms.unwrap_or(600_000));
        self.listened_ms += ((c.at_ms - self.clock.at_ms) * self.clock.rate).clamp(0.0, max);
    }
}

fn on_disk(s: &SourceRef) -> bool {
    s.source == "local" || s.source == DOWNLOAD
}

fn kind_of(s: &SourceRef) -> MediaKind {
    if on_disk(s) { MediaKind::File(s.id.clone()) } else { MediaKind::Cached(s.id.clone()) }
}

/// Otra subida de la misma grabación, solo si no hay ninguna duda.
pub fn replacement(
    cat: &dyn Catalog,
    ids: &ArtistIds,
    song: &Song,
    known: &[SourceRef],
) -> Result<Option<SourceRef>, SourceError> {
    let found = find(cat, &wanted(song), ids)?.candidates;
    Ok(found.into_iter().find(|c| c.verdict == Verdict::Sure && !known.contains(&c.track.source)).map(|c| c.track.source))
}

pub fn wanted(s: &Song) -> Wanted {
    Wanted {
        title: s.title.clone(),
        artists: s.artists.iter().map(|a| a.name.clone()).collect(),
        album: s.album.as_ref().map(|a| a.name.clone()),
        duration_ms: s.duration_ms,
        isrc: s.isrc.clone(),
        aliases: Vec::new(),
    }
}
