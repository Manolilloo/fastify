//! «Escuchando…» en el perfil de Discord. Habla con el Discord abierto en este ordenador por la conexión local
//! que ofrece a los juegos: ni cuenta, ni contraseña, ni permisos. Si no está abierto, no pasa nada.
//! En Android no hay esa conexión: el camino lo pone la app (`movil/src/discord.rs`) y la tarjeta es la misma.

use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, Read, Write},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
const MAX_FRAME: u32 = 1 << 20;
/// El tipo de tarjeta que dice «Escuchando».
const LISTENING: u8 = 2;
/// Lo que sale junto al nombre en la lista de gente: el artista, como con Spotify, o el título si no se sabe.
const SHOW_ARTIST: u8 = 1;
const SHOW_TITLE: u8 = 2;
/// El botón de debajo de la tarjeta. Discord no deja probar los propios: los ve la otra gente. Hasta 32 letras.
const BUTTON: (&str, &str) = ("Escuchar también 🎧", "https://github.com/Manolilloo/fastify#instalar");
/// Letras que admite Discord en cada texto, y en la dirección de una imagen.
const LONGEST: usize = 128;
const LONGEST_URL: usize = 256;
/// Un salto en la canción, a partir de aquí; menos es que los relojes no van clavados.
const JUMP: i64 = 2;
/// Lo que se espera a saber con qué cuenta se está.
const WHO: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listening {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<String>,
    pub position_ms: u32,
    pub duration_ms: Option<u32>,
}

/// Cada cuánto se manda y se reintenta. Discord admite cinco cambios cada veinte segundos.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub gap: Duration,
    pub retry: Duration,
}
impl Default for Timing {
    fn default() -> Self {
        Self { gap: Duration::from_secs(4), retry: Duration::from_secs(20) }
    }
}

/// Por dónde llega la tarjeta a Discord. `None` la quita.
pub trait Wire {
    fn show(&mut self, activity: Option<&Value>) -> io::Result<()>;
    /// La cuenta que tiene abierta Discord. Comprueba que sigue ahí: no vale contestar de memoria.
    fn who(&mut self) -> io::Result<Account>;
}

/// El nombre que se ve y el de usuario. Se enseña en Ajustes y no se guarda ni sale de aquí.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub name: String,
    pub user: String,
}

enum Ask {
    Show(Card),
    Who(Sender<io::Result<Account>>),
}

/// Un hilo que enseña lo último que se le dice. Al cerrarse la app, Discord quita la tarjeta solo.
pub struct Presence(Sender<Ask>);

impl Presence {
    pub fn new(app: &str) -> Self {
        Self::with(app, r"\\.\pipe\discord-ipc-", Timing::default())
    }
    pub fn with(app: &str, pipes: &str, timing: Timing) -> Self {
        let (app, pipes) = (app.to_string(), pipes.to_string());
        Self::over(move || Ok(Box::new(Link::open(&app, &pipes)?)), timing)
    }
    /// Por otro camino. Se abre en el propio hilo, y solo cuando hay algo que enseñar.
    pub fn over(open: impl FnMut() -> io::Result<Box<dyn Wire>> + Send + 'static, timing: Timing) -> Self {
        let (tx, rx) = channel();
        let _ = std::thread::Builder::new().name("discord".into()).spawn(move || run(&rx, open, timing));
        Self(tx)
    }
    /// `None`: no suena nada, está en pausa o no se quiere enseñar.
    pub fn show(&self, what: Option<Listening>) {
        let _ = self.0.send(Ask::Show(what.map(|l| {
            let start = now() - i64::from(l.position_ms / 1000);
            (l, start)
        })));
    }
    /// Con quién se está conectado, para enseñarlo en Ajustes. Espera la respuesta: nunca desde el hilo de la ventana.
    pub fn who(&self) -> Value {
        let (tx, rx) = channel();
        let _ = self.0.send(Ask::Who(tx));
        match rx.recv_timeout(WHO) {
            Ok(Ok(a)) => json!({"state": "on", "name": a.name, "user": a.user}),
            Ok(Err(e)) if e.kind() == io::ErrorKind::NotFound => json!({"state": "missing"}),
            _ => json!({"state": "silent"}),
        }
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

type Card = Option<(Listening, i64)>;

fn same(a: &Card, b: &Card) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some((a, x)), Some((b, y))) => {
            let words = |l: &Listening| Listening { position_ms: 0, ..l.clone() };
            words(a) == words(b) && (x - y).abs() <= JUMP
        }
        _ => false,
    }
}

fn run(rx: &Receiver<Ask>, mut open: impl FnMut() -> io::Result<Box<dyn Wire>>, timing: Timing) {
    let mut link: Option<Box<dyn Wire>> = None;
    let (mut want, mut shown): (Card, Card) = (None, None);
    let (mut next, mut pending) = (Instant::now(), false);
    loop {
        // Dormido del todo si no hay nada que hacer.
        let got = if pending {
            rx.recv_timeout(next.saturating_duration_since(Instant::now()))
        } else {
            rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match got {
            Ok(Ask::Show(w)) => {
                want = w;
                pending = !same(&want, &shown);
                continue;
            }
            Ok(Ask::Who(tell)) => {
                let mut r = link.as_mut().map(|l| l.who());
                if !matches!(r, Some(Ok(_))) {
                    // Sin conexión, o con una que ya no vale: se prueba con una nueva.
                    (link, shown) = (None, None);
                    r = Some(open().and_then(|mut l| {
                        let a = l.who()?;
                        link = Some(l);
                        Ok(a)
                    }));
                    // Si Discord acaba de aparecer, la tarjeta no espera al siguiente intento.
                    (pending, next) = (want.is_some(), if link.is_some() { Instant::now() } else { next });
                }
                if want.is_none() {
                    link = None;
                }
                let _ = tell.send(r.unwrap_or_else(|| Err(io::ErrorKind::NotFound.into())));
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if link.is_none() && want.is_some() {
            link = open().ok();
        }
        let sent = match &mut link {
            Some(l) => l.show(want.as_ref().map(|(l, start)| activity(l, *start)).as_ref()),
            // Sin conexión no hay tarjeta que quitar.
            None if want.is_none() => Ok(()),
            None => Err(io::ErrorKind::NotFound.into()),
        };
        match sent {
            Ok(()) => (shown, pending, next) = (want.clone(), false, Instant::now() + timing.gap),
            Err(_) => (link, shown, next) = (None, None, Instant::now() + timing.retry),
        }
        pending = pending && want.is_some();
    }
}

fn fits(t: &str) -> String {
    let t = t.trim();
    match t.chars().count() {
        // Discord pide dos letras como mínimo.
        0 | 1 => format!("{t}\u{200b}\u{200b}"),
        n if n > LONGEST => t.chars().take(LONGEST - 1).chain(['…']).collect(),
        _ => t.into(),
    }
}

fn activity(l: &Listening, start: i64) -> Value {
    let mut a = json!({"type": LISTENING, "details": fits(&l.title), "state": fits(&l.artist), "instance": false});
    a["status_display_type"] = if l.artist.trim().is_empty() { SHOW_TITLE } else { SHOW_ARTIST }.into();
    a["buttons"] = json!([{"label": BUTTON.0, "url": BUTTON.1}]);
    a["timestamps"] = json!({"start": start});
    if let Some(ms) = l.duration_ms {
        a["timestamps"]["end"] = (start + i64::from(ms / 1000)).into();
    }
    if let Some(c) = l.cover.as_deref().filter(|c| c.starts_with("https://") && c.len() <= LONGEST_URL) {
        a["assets"] = json!({"large_image": c});
        if !l.album.is_empty() {
            a["assets"]["large_text"] = fits(&l.album).into();
        }
    }
    a
}

struct Link {
    pipe: File,
    n: u64,
    account: Account,
    last: Option<Value>,
}

impl Link {
    fn open(app: &str, pipes: &str) -> io::Result<Self> {
        for i in 0..10 {
            let Ok(pipe) = File::options().read(true).write(true).open(format!("{pipes}{i}")) else { continue };
            let mut l = Self { pipe, n: 0, account: Account::default(), last: None };
            let hello = l.send(HANDSHAKE, &json!({"v": 1, "client_id": app})).and_then(|()| l.receive());
            if let Ok((FRAME, v)) = hello
                && v["evt"] == "READY"
            {
                let (u, text) = (&v["data"]["user"], |v: &Value| v.as_str().unwrap_or_default().to_string());
                l.account = Account { name: text(&u["global_name"]), user: text(&u["username"]) };
                return Ok(l);
            }
        }
        Err(io::ErrorKind::NotFound.into())
    }

    fn send(&mut self, code: u32, v: &Value) -> io::Result<()> {
        let body = v.to_string().into_bytes();
        let mut b = Vec::with_capacity(body.len() + 8);
        b.extend(code.to_le_bytes());
        b.extend((body.len() as u32).to_le_bytes());
        b.extend(body);
        self.pipe.write_all(&b)
    }

    fn receive(&mut self) -> io::Result<(u32, Value)> {
        let mut h = [0u8; 8];
        self.pipe.read_exact(&mut h)?;
        let part = |i: usize| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
        let (code, size) = (part(0), part(4));
        if size > MAX_FRAME {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut b = vec![0; size as usize];
        self.pipe.read_exact(&mut b)?;
        Ok((code, serde_json::from_slice(&b).unwrap_or_default()))
    }
}

impl Wire for Link {
    fn show(&mut self, activity: Option<&Value>) -> io::Result<()> {
        self.last = activity.cloned();
        self.n += 1;
        let nonce = self.n.to_string();
        let args = json!({"pid": std::process::id(), "activity": activity});
        self.send(FRAME, &json!({"cmd": "SET_ACTIVITY", "args": args, "nonce": nonce}))?;
        for _ in 0..20 {
            match self.receive()? {
                (PING, v) => self.send(PONG, &v)?,
                (CLOSE, _) => return Err(io::ErrorKind::ConnectionAborted.into()),
                // Una tarjeta que no le gusta no se arregla insistiendo: se da por enseñada.
                (_, v) if v["nonce"] == nonce.as_str() => return Ok(()),
                _ => {}
            }
        }
        Err(io::ErrorKind::TimedOut.into())
    }

    fn who(&mut self) -> io::Result<Account> {
        // Repetir lo que ya se enseña no cambia nada, y si Discord se ha cerrado se nota.
        let last = self.last.take();
        self.show(last.as_ref())?;
        Ok(self.account.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_says_what_spotify_says() {
        let l = Listening {
            title: "Una".into(),
            artist: "Grupo".into(),
            album: "Disco".into(),
            cover: Some("https://c/1".into()),
            position_ms: 5000,
            duration_ms: Some(200_000),
        };
        let a = activity(&l, 1000);
        assert_eq!((a["type"].as_u64(), a["details"].as_str(), a["state"].as_str()), (Some(2), Some("Una"), Some("Grupo")));
        assert_eq!(a["status_display_type"], SHOW_ARTIST);
        assert_eq!(a["timestamps"], json!({"start": 1000, "end": 1200}));
        assert_eq!(a["buttons"], json!([{"label": BUTTON.0, "url": BUTTON.1}]));
        assert!(BUTTON.0.chars().count() <= 32);
        assert_eq!(a["assets"], json!({"large_image": "https://c/1", "large_text": "Disco"}));
        // Una portada de este ordenador no le sirve a nadie más.
        let own =
            Listening { cover: Some("http://cover.localhost/1".into()), title: "ñ".repeat(300), artist: String::new(), ..l };
        let a = activity(&own, 0);
        assert!(a["assets"].is_null() && a["details"].as_str().unwrap().chars().count() == 128);
        assert!(a["state"].as_str().unwrap().chars().count() >= 2);
        assert_eq!(a["status_display_type"], SHOW_TITLE);
    }

    #[test]
    fn only_real_changes_count() {
        let l = Listening { title: "Una".into(), ..Default::default() };
        let c = |ms, start| Some((Listening { position_ms: ms, ..l.clone() }, start));
        assert!(
            same(&c(0, 100), &c(9000, 101)) && !same(&c(0, 100), &c(0, 110)) && !same(&c(0, 100), &None) && same(&None, &None)
        );
    }
}
