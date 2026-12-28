//! Las jams: habla con el servicio de `servicio/` y pone al motor a la par de los demás.
//!
//! Por aquí no pasa música. El servicio dice qué canción toca y por dónde va; cada uno la pone en su PC.

mod clock;

use mp_audio::player::Clock;
use mp_core::{AlbumRef, ArtistRef, ErrorKind, SourceError, SourceRef, Track};
use mp_engine::{App, Command, Leader, Moment, Shared, Status, Tell, queue::Item};
use mp_friends::Friends;
use mp_library::Song;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    io::ErrorKind as Io,
    net::{TcpStream, ToSocketAddrs},
    sync::{
        Arc, Mutex, MutexGuard, OnceLock,
        mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel},
    },
    time::{Duration, Instant},
};
use tungstenite::{Error, Message, WebSocket, client::IntoClientRequest, http::HeaderValue, stream::MaybeTlsStream};

type Result<T> = std::result::Result<T, SourceError>;
type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// Las que caben en un mensaje.
const BATCH: usize = 200;
/// Cada cuánto se mira si hay algo que mandar.
const BEAT: Duration = Duration::from_millis(20);
const PING: Duration = Duration::from_secs(40);
/// El servicio guarda el sitio un minuto y la jam, tres.
const GIVE_UP: Duration = Duration::from_secs(170);

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn fatal(m: impl Into<String>) -> SourceError {
    SourceError::new(ErrorKind::Fatal, m)
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "cmd", content = "args", rename_all = "snake_case")]
pub enum Ask {
    State,
    /// Abre la propia, con lo que esté sonando.
    Open,
    /// Entra en la de un amigo.
    Join {
        code: String,
    },
    Leave,
    /// Si todos pueden cambiar la música, o solo quien la lleva.
    Control {
        open: bool,
    },
    Kick {
        code: String,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Off,
    Joining,
    On,
    /// Se ha cortado y se está volviendo a entrar.
    Lost,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guest {
    pub code: String,
    pub name: String,
    pub here: bool,
}

/// Lo que se enseña.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct View {
    pub phase: Phase,
    pub me: String,
    pub host: String,
    /// Todos pueden cambiar la música.
    pub open: bool,
    pub people: Vec<Guest>,
    /// Quién ha puesto cada canción de la cola, por su `uid`.
    pub by: BTreeMap<u64, String>,
}

#[derive(Clone, Debug, Deserialize)]
struct Card {
    id: String,
    title: String,
    artists: Vec<ArtistRef>,
    album: Option<AlbumRef>,
    duration_ms: Option<u32>,
    cover: Option<String>,
    #[serde(default)]
    video: bool,
}
#[derive(Clone, Debug, Deserialize)]
struct Entry {
    uid: u64,
    by: String,
    #[serde(default)]
    auto: bool,
    track: Card,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
struct Now {
    uid: Option<u64>,
    ms: f64,
    at: f64,
    on: bool,
    hold: bool,
}

/// Lo que dice el servicio.
#[derive(Debug, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum Heard {
    Hello {
        id: String,
        time: f64,
    },
    Queue {
        items: Vec<Entry>,
    },
    Now(Now),
    People {
        host: Option<String>,
        open: bool,
        people: Vec<Guest>,
    },
    Pong {
        at: f64,
        time: f64,
    },
    Did {
        code: String,
        name: String,
        what: String,
        title: String,
        n: u32,
    },
    No {
        message: String,
    },
    Bye {
        message: String,
    },
    #[serde(other)]
    Other,
}

enum Out {
    Say(Value),
    Leave,
}

/// Una jam en la que se está.
struct Live {
    turn: u64,
    tx: Sender<Out>,
    view: View,
    items: Vec<Item>,
    now: Now,
}

type Emit = Box<dyn Fn(Value) + Send + Sync>;
struct Inner {
    app: Arc<OnceLock<App>>,
    friends: Arc<OnceLock<Friends>>,
    emit: Emit,
    live: Mutex<Option<Live>>,
    turns: Mutex<u64>,
}

#[derive(Clone)]
pub struct Jams {
    inner: Arc<Inner>,
}

impl Jams {
    /// `emit` recibe lo que hay que enseñar: `{type: "view" | "did" | "no" | "bye", …}`.
    pub fn new(app: Arc<OnceLock<App>>, friends: Arc<OnceLock<Friends>>, emit: impl Fn(Value) + Send + Sync + 'static) -> Self {
        Self { inner: Arc::new(Inner { app, friends, emit: Box::new(emit), live: Mutex::default(), turns: Mutex::default() }) }
    }

    pub fn view(&self) -> View {
        held(&self.inner.live).as_ref().map(|l| l.view.clone()).unwrap_or_default()
    }

    /// Puede tardar lo que tarde en conectar.
    pub fn answer(&self, ask: Ask) -> Result<View> {
        match ask {
            Ask::State => {}
            Ask::Open => self.enter(None)?,
            Ask::Join { code } => self.enter(Some(code))?,
            Ask::Leave => self.leave(),
            Ask::Control { open } => self.inner.say(json!({ "t": "open", "on": open }))?,
            Ask::Kick { code } => self.inner.say(json!({ "t": "kick", "code": code }))?,
        }
        Ok(self.view())
    }

    /// Sale y espera a que esté hecho.
    pub fn leave(&self) {
        let Some(turn) = held(&self.inner.live).as_ref().map(|l| {
            let _ = l.tx.send(Out::Leave);
            l.turn
        }) else {
            return;
        };
        for _ in 0..150 {
            if held(&self.inner.live).as_ref().is_none_or(|l| l.turn != turn) {
                return;
            }
            std::thread::sleep(BEAT);
        }
    }

    fn enter(&self, of: Option<String>) -> Result<()> {
        let pass = self.inner.friends.get().and_then(Friends::pass).ok_or_else(|| fatal("primero crea tu perfil"))?;
        self.leave();
        let (tx, rx) = channel();
        let (told, first) = channel();
        let turn = {
            let mut t = held(&self.inner.turns);
            *t += 1;
            *t
        };
        let own = of.is_none();
        let me = pass.2.clone();
        let code = of.unwrap_or_else(|| me.clone());
        let view = View { phase: Phase::Joining, me, ..View::default() };
        {
            let mut live = held(&self.inner.live);
            if live.is_some() {
                return Err(SourceError::new(ErrorKind::Transient, "aún se está saliendo de la otra jam"));
            }
            *live = Some(Live { turn, tx: tx.clone(), view, items: Vec::new(), now: Now::default() });
        }
        self.inner.show();
        let mut s = Session {
            inner: self.inner.clone(),
            turn,
            pass,
            code,
            id: None,
            bring: own,
            tx,
            told: Some(told),
            clock: Arc::default(),
            known: HashMap::new(),
            entries: Vec::new(),
            stale: true,
        };
        let run = move || s.run(&rx);
        if std::thread::Builder::new().name("jam".into()).spawn(run).is_err() {
            *held(&self.inner.live) = None;
            self.inner.show();
            return Err(fatal("Windows no deja abrir otro hilo"));
        }
        first.recv().unwrap_or_else(|_| Err(fatal("no se ha podido entrar")))
    }
}

impl Inner {
    fn show(&self) {
        let view = held(&self.live).as_ref().map(|l| l.view.clone()).unwrap_or_default();
        (self.emit)(json!({ "type": "view", "view": view }));
    }
    fn say(&self, v: Value) -> Result<()> {
        let live = held(&self.live);
        let l = live.as_ref().ok_or_else(|| fatal("no estás en ninguna jam"))?;
        if l.view.phase != Phase::On {
            return Err(SourceError::new(ErrorKind::Transient, "se ha cortado la jam: volviendo a entrar"));
        }
        l.tx.send(Out::Say(v)).map_err(|_| fatal("la jam ya ha terminado"))
    }
    /// Las fichas que se pueden compartir, y cuántas no. Un archivo propio solo lo tiene uno.
    fn cards(&self, songs: &[i64]) -> Result<(Vec<Value>, usize)> {
        let app = self.app.get().ok_or_else(|| fatal("la app aún está abriendo"))?;
        let songs = &songs[..songs.len().min(BATCH)];
        let known = app.songs_by_id(songs)?;
        let cards: Vec<_> = songs.iter().filter_map(|i| card(known.get(i)?)).collect();
        let left = songs.len() - cards.len();
        Ok((cards, left))
    }
}

const OWN_FILE: &str = "es un archivo de tu PC: los demás no pueden oírlo";

impl Leader for Inner {
    fn order(&self, c: Command) -> Result<()> {
        use Command as C;
        let app = self.app.get().ok_or_else(|| fatal("la app aún está abriendo"))?;
        // Lo que suena aquí manda: puede ir un paso por delante de lo último que ha dicho el servicio.
        let uid = || app.player().uid;
        let say = match c {
            C::Play { songs, start, .. } => {
                let from = start.unwrap_or(0).min(songs.len().saturating_sub(1));
                let Some(chosen) = songs.get(from..=from) else { return Ok(()) };
                if self.cards(chosen)?.0.is_empty() {
                    return Err(SourceError::new(ErrorKind::Unavailable, OWN_FILE));
                }
                json!({ "t": "play", "tracks": self.cards(&songs[from..])?.0, "start": 0 })
            }
            C::Append(ref songs) | C::PlayNext(ref songs) => {
                let (cards, left) = self.cards(songs)?;
                if cards.is_empty() {
                    return if songs.is_empty() { Ok(()) } else { Err(SourceError::new(ErrorKind::Unavailable, OWN_FILE)) };
                }
                if left > 0 {
                    let m = format!("{left} no se {} compartir: solo están en tu PC", if left == 1 { "puede" } else { "pueden" });
                    (self.emit)(json!({ "type": "no", "message": m }));
                }
                json!({ "t": "add", "tracks": cards, "next": matches!(c, C::PlayNext(_)) })
            }
            C::Toggle => json!({ "t": if held(&self.live).as_ref().is_some_and(|l| l.now.on) { "pause" } else { "resume" } }),
            C::Pause | C::Stop => json!({ "t": "pause" }),
            C::Resume => json!({ "t": "resume" }),
            C::Next => json!({ "t": "next", "uid": uid() }),
            C::Previous => {
                let s = app.player();
                if s.clock.position() > 3000.0 {
                    json!({ "t": "seek", "ms": 0 })
                } else {
                    json!({ "t": "previous", "uid": s.uid })
                }
            }
            C::Seek(ms) => json!({ "t": "seek", "ms": ms }),
            C::Jump(uid) => json!({ "t": "jump", "uid": uid }),
            C::Remove(uid) => json!({ "t": "remove", "uid": uid }),
            C::Move { uid, to } => json!({ "t": "move", "uid": uid, "to": to }),
            C::ClearUpcoming => json!({ "t": "clear" }),
            C::Shuffle(_) | C::Repeat(_) => return Err(fatal("en una jam no se puede mezclar ni repetir")),
            // Lo demás es de cada uno y no llega hasta aquí.
            _ => return Ok(()),
        };
        self.say(say)
    }
}

fn card(s: &Song) -> Option<Value> {
    let id = &s.sources.iter().find(|x| x.source == "youtube")?.id;
    let name = |n: &str, id: &Option<String>| json!({ "name": n, "id": id });
    Some(json!({
        "id": id,
        "title": s.title,
        "artists": s.artists.iter().map(|a| name(&a.name, &a.id)).collect::<Vec<_>>(),
        "album": s.album.as_ref().map(|a| name(&a.name, &a.id)),
        "duration_ms": s.duration_ms,
        "cover": s.cover,
        "video": s.video,
    }))
}

impl From<Card> for Track {
    fn from(c: Card) -> Self {
        Self {
            title: c.title,
            artists: c.artists,
            album: c.album,
            duration_ms: c.duration_ms,
            isrc: None,
            cover: c.cover,
            source: SourceRef::youtube(c.id),
            video: c.video,
        }
    }
}

/// El hilo de una jam, desde que se entra hasta que se sale.
struct Session {
    inner: Arc<Inner>,
    turn: u64,
    /// Servicio, clave y código propio.
    pass: (String, String, String),
    /// De quién es la jam en la que se entra.
    code: String,
    /// Su número, para volver a entrar si se corta.
    id: Option<String>,
    /// Es la propia y está por estrenar: se lleva lo que suena.
    bring: bool,
    tx: Sender<Out>,
    /// A quien espera saber si se ha entrado.
    told: Option<Sender<Result<()>>>,
    clock: Arc<Mutex<clock::Sync>>,
    /// Qué número tiene aquí cada canción.
    known: HashMap<String, i64>,
    entries: Vec<Entry>,
    /// Recién conectado: lo que se sabía es viejo hasta que diga por dónde va.
    stale: bool,
}

enum End {
    Left,
    Bye(String),
    Lost,
}

impl Session {
    fn run(&mut self, rx: &Receiver<Out>) {
        let mut lost: Option<Instant> = None;
        let mut wait = Duration::from_millis(500);
        let why = loop {
            let end = match self.connect() {
                Ok(ws) => {
                    let end = self.talk(ws, rx);
                    if self.id.is_some() && self.view(|v| v.phase) == Some(Phase::On) {
                        (lost, wait) = (None, Duration::from_millis(500));
                    }
                    end
                }
                Err(e) if self.told.is_some() => {
                    self.told.take().map(|t| t.send(Err(e)));
                    break None;
                }
                Err(_) => End::Lost,
            };
            match end {
                End::Left => break None,
                End::Bye(m) => match self.told.take() {
                    Some(t) => {
                        let _ = t.send(Err(SourceError::new(ErrorKind::Unavailable, m)));
                        break None;
                    }
                    None => break Some(m),
                },
                End::Lost if self.told.is_some() => {
                    let e = SourceError::new(ErrorKind::Transient, "el servicio de amigos no responde: prueba en un momento");
                    self.told.take().map(|t| t.send(Err(e)));
                    break None;
                }
                End::Lost => {
                    let since = *lost.get_or_insert_with(Instant::now);
                    if since.elapsed() > GIVE_UP {
                        break Some("se ha perdido la conexión con la jam".into());
                    }
                    self.change(|l| l.view.phase = Phase::Lost);
                    self.inner.show();
                    if self.rest(rx, wait) {
                        break None;
                    }
                    wait = (wait * 2).min(Duration::from_secs(8));
                }
            }
        };
        if let Some(a) = self.inner.app.get().filter(|_| self.id.is_some()) {
            a.unfollow();
        }
        {
            let mut live = held(&self.inner.live);
            if live.as_ref().is_some_and(|l| l.turn == self.turn) {
                *live = None;
            }
        }
        self.inner.show();
        if let Some(message) = why {
            (self.inner.emit)(json!({ "type": "bye", "message": message }));
        }
    }

    /// Espera antes de volver a probar. Dice si mientras tanto se ha pedido salir.
    fn rest(&self, rx: &Receiver<Out>, wait: Duration) -> bool {
        let end = Instant::now() + wait;
        loop {
            match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(Out::Leave) | Err(RecvTimeoutError::Disconnected) => return true,
                Err(RecvTimeoutError::Timeout) => return false,
                // De antes de cortarse: ya no viene a cuento.
                Ok(Out::Say(_)) => {}
            }
        }
    }

    fn view<T>(&self, f: impl FnOnce(&View) -> T) -> Option<T> {
        held(&self.inner.live).as_ref().filter(|l| l.turn == self.turn).map(|l| f(&l.view))
    }
    fn change(&self, f: impl FnOnce(&mut Live)) {
        if let Some(l) = held(&self.inner.live).as_mut().filter(|l| l.turn == self.turn) {
            f(l);
        }
    }

    fn connect(&self) -> Result<Socket> {
        let down = || SourceError::new(ErrorKind::Offline, "no se puede hablar con el servicio de amigos");
        let (service, secret, _) = &self.pass;
        let q = match &self.id {
            Some(id) => format!("id={id}"),
            // Un código lleva solo letras y números; lo demás no tiene por qué viajar.
            None => {
                let c: String = self.code.rsplit('#').next().unwrap_or("").chars().filter(char::is_ascii_alphanumeric).collect();
                format!("of={c}")
            }
        };
        let url = format!("{}/v1/jam?{q}", service.replacen("http", "ws", 1));
        let mut r = url.into_client_request().map_err(|_| down())?;
        let key = HeaderValue::from_str(&format!("Bearer {secret}")).map_err(|_| fatal("la clave del perfil está dañada"))?;
        r.headers_mut().insert("Authorization", key);
        let host = r.uri().host().ok_or_else(down)?.to_owned();
        let port = r.uri().port_u16().unwrap_or(if service.starts_with("https") { 443 } else { 80 });
        let secs = Duration::from_secs;
        let s = (host.as_str(), port).to_socket_addrs().map_err(|_| down())?;
        let s = s.into_iter().find_map(|a| TcpStream::connect_timeout(&a, secs(5)).ok()).ok_or_else(down)?;
        let ready = s.set_read_timeout(Some(secs(10))).and(s.set_write_timeout(Some(secs(5)))).and(s.set_nodelay(true));
        ready.map_err(|_| down())?;
        let (ws, _) = tungstenite::client_tls(r, s).map_err(|_| down())?;
        let tcp = match ws.get_ref() {
            MaybeTlsStream::Plain(s) => s,
            MaybeTlsStream::Rustls(s) => s.get_ref(),
            _ => return Err(down()),
        };
        tcp.set_read_timeout(Some(BEAT)).map_err(|_| down())?;
        Ok(ws)
    }

    fn talk(&mut self, mut ws: Socket, rx: &Receiver<Out>) -> End {
        let (mut ping_at, mut pings, mut heard) = (Instant::now(), 0, Instant::now());
        let send = |ws: &mut Socket, v: Value| ws.send(Message::text(v.to_string())).is_ok();
        loop {
            loop {
                match rx.try_recv() {
                    Ok(Out::Say(v)) => {
                        if !send(&mut ws, v) {
                            return End::Lost;
                        }
                    }
                    Ok(Out::Leave) | Err(TryRecvError::Disconnected) => {
                        send(&mut ws, json!({ "t": "leave" }));
                        let _ = ws.close(None);
                        let _ = ws.flush();
                        return End::Left;
                    }
                    Err(TryRecvError::Empty) => break,
                }
            }
            if Instant::now() >= ping_at {
                if !send(&mut ws, json!({ "t": "ping", "at": Clock::now_ms() })) {
                    return End::Lost;
                }
                pings += 1;
                ping_at = Instant::now() + if pings < 6 { Duration::from_millis(200) } else { PING };
            }
            if heard.elapsed() > PING * 2 + Duration::from_secs(10) {
                return End::Lost;
            }
            match ws.read() {
                Ok(Message::Text(t)) => {
                    heard = Instant::now();
                    if let Ok(m) = serde_json::from_str::<Heard>(&t)
                        && let Some(end) = self.hear(m)
                    {
                        let _ = ws.close(None);
                        let _ = ws.flush();
                        return end;
                    }
                }
                Ok(Message::Close(_)) => return End::Lost,
                Ok(_) => heard = Instant::now(),
                Err(Error::Io(e)) if matches!(e.kind(), Io::WouldBlock | Io::TimedOut) => {}
                Err(_) => return End::Lost,
            }
        }
    }

    fn hear(&mut self, m: Heard) -> Option<End> {
        match m {
            Heard::Hello { id, time } => {
                held(&self.clock).guess(time, Clock::now_ms());
                self.id = Some(id);
                self.stale = true;
            }
            Heard::Queue { items } => {
                self.entries = items;
                let list = self.dial();
                self.change(|l| {
                    l.items = list;
                    l.view.by = BTreeMap::new();
                });
                let by = self.entries.iter().map(|e| (e.uid, e.by.clone())).collect();
                self.change(|l| l.view.by = by);
                self.share();
                self.inner.show();
            }
            Heard::Now(n) => {
                self.change(|l| l.now = n);
                self.stale = false;
                self.share();
            }
            Heard::People { host, open, people } => {
                self.change(|l| (l.view.host, l.view.open, l.view.people) = (host.unwrap_or_default(), open, people));
                // Es lo último que llega al entrar: ya se sabe todo.
                if self.told.is_some() {
                    self.settle();
                } else {
                    self.share();
                    self.inner.show();
                }
            }
            Heard::Pong { at, time } => {
                if held(&self.clock).pong(at, time, Clock::now_ms()) {
                    self.share();
                }
            }
            Heard::Did { code, name, what, title, n } => {
                let mine = code == self.pass.2;
                let e = json!({ "type": "did", "code": code, "name": name, "what": what, "title": title, "n": n, "mine": mine });
                (self.inner.emit)(e);
            }
            Heard::No { message } => (self.inner.emit)(json!({ "type": "no", "message": message })),
            Heard::Bye { message } => return Some(End::Bye(message)),
            Heard::Other => {}
        }
        None
    }

    /// Ya se está dentro: el motor pasa a seguir la jam.
    fn settle(&mut self) {
        let Some(app) = self.inner.app.get() else { return };
        let fresh = self.entries.is_empty() && std::mem::take(&mut self.bring);
        // Antes de soltar la cola propia: es lo que se comparte al abrir.
        let mine = fresh.then(|| (app.queue(), app.player()));
        app.follow(self.inner.clone());
        self.change(|l| l.view.phase = Phase::On);
        self.share();
        self.inner.show();
        if let Some((q, p)) = mine
            && let Some(i) = q.index
        {
            let songs: Vec<i64> = q.items[i..].iter().map(|x| x.song.id).collect();
            let first = self.inner.cards(&songs[..1]).is_ok_and(|c| !c.0.is_empty());
            if let Ok((cards, _)) = self.inner.cards(&songs)
                && !cards.is_empty()
            {
                let on = matches!(p.status, Status::Playing | Status::Loading | Status::Waiting);
                let ms = if first { p.clock.position().max(0.0) as u32 } else { 0 };
                let _ = self.tx.send(Out::Say(json!({ "t": "play", "tracks": cards, "start": 0, "ms": ms, "on": on })));
            }
        }
        self.told.take().map(|t| t.send(Ok(())));
    }

    /// Da de alta aquí las canciones que no se conocen.
    fn dial(&mut self) -> Vec<Item> {
        let Some(app) = self.inner.app.get() else { return Vec::new() };
        let new: Vec<Track> = {
            let mut seen = std::collections::HashSet::new();
            let new = self.entries.iter().filter(|e| !self.known.contains_key(&e.track.id) && seen.insert(&e.track.id));
            new.map(|e| e.track.clone().into()).collect()
        };
        if let Ok(ids) = app.remember(&new) {
            self.known.extend(new.into_iter().map(|t| t.source.id).zip(ids));
        }
        let item = |e: &Entry| Some(Item { uid: e.uid, song: *self.known.get(&e.track.id)?, auto: e.auto });
        self.entries.iter().filter_map(item).collect()
    }

    /// Le pasa al motor lo último que se sabe.
    fn share(&self) {
        let Some(app) = self.inner.app.get().filter(|_| !self.stale) else { return };
        let shared = {
            let live = held(&self.inner.live);
            let Some(l) = live.as_ref().filter(|l| l.turn == self.turn && (self.told.is_none() || l.view.phase == Phase::On))
            else {
                return;
            };
            let (n, clock) = (l.now, held(&self.clock));
            let going = n.on && !n.hold;
            Shared {
                items: l.items.clone(),
                current: n.uid.filter(|u| l.items.iter().any(|i| i.uid == *u)),
                clock: Clock {
                    position_ms: n.ms,
                    at_ms: if going { clock.to_local(n.at) } else { Clock::now_ms() },
                    rate: if going { 1.0 } else { 0.0 },
                },
                hold: n.on && n.hold,
                fill: l.view.host == self.pass.2,
                tell: self.teller(),
            }
        };
        // De vuelta de un corte.
        if self.view(|v| v.phase) == Some(Phase::Lost) {
            self.change(|l| l.view.phase = Phase::On);
        }
        app.share(shared);
    }

    fn teller(&self) -> Tell {
        let (tx, clock, inner) = (self.tx.clone(), self.clock.clone(), Arc::downgrade(&self.inner));
        Tell(Arc::new(move |uid, m| {
            let say = match m {
                Moment::Ready => json!({ "t": "ready", "uid": uid }),
                Moment::Broken => json!({ "t": "broken", "uid": uid }),
                Moment::Ended(at) => json!({ "t": "ended", "uid": uid, "at": held(&clock).to_server(at) }),
                Moment::More(songs) => {
                    let Some((cards, _)) = inner.upgrade().and_then(|i| i.cards(&songs).ok()) else { return };
                    json!({ "t": "add", "tracks": cards, "auto": true })
                }
            };
            let _ = tx.send(Out::Say(say));
        }))
    }
}
