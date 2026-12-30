//! El oído de las letras: escucha lo que suena y lo que viene después para saber cuándo empieza cada palabra.
//! Escuchar lo hace otro programa (carpeta `oido`), que se abre, tarda unos segundos y desaparece con su memoria.
//! Solo si el usuario lo enciende: entonces se baja el modelo, una vez.

use crate::{
    event::Event,
    words::{EAR, Words},
};
use mp_audio::shape::decode;
use mp_core::{ErrorKind, SourceError};
use mp_library::Library;
use mp_lyrics::align::listen;
use mp_sources::http::{Http, Request, check_status};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, SourceError>;

/// Whisper «tiny», comprimido. Publicado por el autor de whisper.cpp, con licencia MIT.
const MODEL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-tiny-q5_1.bin";
const MODEL_SHA: &str = "818710568da3ca15689e31a743197b520007872ff9576237bda97bd1b469c3d7";
const MODEL_SIZE: u64 = 32_152_673;
const MODEL_FILE: &str = "ggml-tiny-q5_1.bin";
const RATE: usize = 16_000;
/// Mientras falte el audio entero, se vuelve a mirar.
const AGAIN: Duration = Duration::from_secs(3);
/// En un PC muy lento, una canción larga tarda alrededor de un minuto.
const LIMIT: Duration = Duration::from_secs(240);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EarState {
    #[default]
    Off,
    /// Bajando el modelo.
    Downloading,
    Ready,
    /// No se ha podido bajar.
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct EarView {
    /// Este ordenador puede.
    pub available: bool,
    pub on: bool,
    pub state: EarState,
    /// De la descarga, de 0 a 100.
    pub percent: u8,
    pub problem: Option<String>,
}

#[derive(Default)]
struct Now {
    state: EarState,
    percent: u8,
    problem: Option<String>,
    child: Option<Child>,
    closed: bool,
}

struct Inner {
    exe: PathBuf,
    dll: PathBuf,
    dir: PathBuf,
    http: Arc<dyn Http>,
    lib: Arc<Library>,
    words: Arc<Words>,
    songs: Box<dyn Fn() -> Vec<i64> + Send + Sync>,
    file: Box<dyn Fn(i64) -> Option<PathBuf> + Send + Sync>,
    emit: Arc<dyn Fn(Event) + Send + Sync>,
    now: Mutex<Now>,
}

pub struct Ear {
    inner: Arc<Inner>,
    tx: Sender<()>,
    able: bool,
}

/// Lo que necesita el procesador para que merezca la pena: cualquiera desde 2013, más o menos.
fn able() -> bool {
    #[cfg(target_arch = "x86_64")]
    return ["avx2", "fma", "f16c", "bmi2"].iter().all(|x| match *x {
        "avx2" => is_x86_feature_detected!("avx2"),
        "fma" => is_x86_feature_detected!("fma"),
        "f16c" => is_x86_feature_detected!("f16c"),
        _ => is_x86_feature_detected!("bmi2"),
    });
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// Uno. Con dos acababa solo 2 s antes, y en un ordenador ocupado se esperaban el uno al otro: cuatro veces más trabajo.
const THREADS: &str = "1";

impl Ear {
    /// `songs`: lo que suena y lo que va detrás. `file`: dónde está el audio de una canción, si está entero.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        exe: PathBuf,
        dll: PathBuf,
        dir: PathBuf,
        http: Arc<dyn Http>,
        lib: Arc<Library>,
        words: Arc<Words>,
        songs: impl Fn() -> Vec<i64> + Send + Sync + 'static,
        file: impl Fn(i64) -> Option<PathBuf> + Send + Sync + 'static,
        emit: Arc<dyn Fn(Event) + Send + Sync>,
    ) -> Self {
        let (songs, file) = (Box::new(songs), Box::new(file));
        let inner = Arc::new(Inner { exe, dll, dir, http, lib, words, songs, file, emit, now: Mutex::default() });
        let (tx, rx) = channel();
        let i = inner.clone();
        let _ = std::thread::Builder::new().name("oído".into()).spawn(move || i.run(&rx));
        let ear = Self { inner, tx, able: able() };
        ear.look();
        ear
    }

    /// Ha cambiado lo que suena o lo que viene.
    pub fn look(&self) {
        if self.able {
            let _ = self.tx.send(());
        }
    }

    pub fn view(&self) -> EarView {
        let on = self.inner.on();
        let n = self.inner.now();
        let state = if on { n.state } else { EarState::Off };
        EarView { available: self.able, on, state, percent: n.percent, problem: n.problem.clone().filter(|_| on) }
    }

    pub fn set(&self, on: bool) -> Result<()> {
        if on && !self.able {
            return Err(SourceError::new(
                ErrorKind::Fatal,
                "a este procesador le falta lo necesario para escuchar las canciones",
            ));
        }
        self.inner.lib.set_setting(EAR, &on)?;
        {
            let mut n = self.inner.now();
            if on {
                (n.state, n.percent, n.problem) = (EarState::Downloading, 0, None);
            } else {
                n.stop();
            }
        }
        self.look();
        (self.inner.emit)(Event::Ear);
        // Lo ya escuchado aparece o desaparece al momento.
        for song in (self.inner.songs)().into_iter().take(1) {
            (self.inner.emit)(Event::Lyrics { song });
        }
        Ok(())
    }

    pub fn close(&self) {
        let mut n = self.inner.now();
        n.closed = true;
        n.stop();
    }
}

impl Now {
    fn stop(&mut self) {
        if let Some(c) = &mut self.child {
            let _ = c.kill();
        }
    }
}

impl Inner {
    fn now(&self) -> std::sync::MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn on(&self) -> bool {
        self.lib.setting(EAR).unwrap_or(false)
    }

    fn run(&self, rx: &Receiver<()>) {
        // Las que han fallado no se repiten hasta volver a abrir la app.
        let mut failed = HashSet::new();
        let mut waiting = false;
        loop {
            let poked = if waiting {
                match rx.recv_timeout(AGAIN) {
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    r => r.is_ok(),
                }
            } else if rx.recv().is_err() {
                return;
            } else {
                true
            };
            if poked {
                // Al pasar canciones deprisa solo cuenta la última.
                while rx.recv_timeout(Duration::from_millis(400)).is_ok() {}
            }
            if self.now().closed {
                return;
            }
            waiting = false;
            if !self.on() || !self.model() {
                continue;
            }
            for (k, song) in (self.songs)().into_iter().enumerate() {
                // Más allá de la siguiente, solo las que ya lo tienen todo en el disco.
                if failed.contains(&song) || k > 1 && (self.words.missing(song) || (self.file)(song).is_none()) {
                    continue;
                }
                match self.hear(song) {
                    // Primero lo que suena: mientras no se pueda, la siguiente espera. Y al acabar una se vuelve a
                    // mirar, que ha podido cambiar.
                    Ok(Some(_)) => {
                        waiting = true;
                        break;
                    }
                    Ok(None) => {}
                    Err(()) => {
                        failed.insert(song);
                    }
                }
            }
        }
    }

    /// `None`: no hace falta. Falso: aún falta el audio. Verdadero: hecha. Error: no se ha podido.
    fn hear(&self, song: i64) -> std::result::Result<Option<bool>, ()> {
        // La de la siguiente también se adelanta. Si no se puede preguntar ahora, ya se verá cuando suene.
        if self.words.missing(song) && self.words.get(song).is_err() {
            return Ok(None);
        }
        let Some((lyrics, offset)) = self.words.to_hear(song).map_err(drop)? else { return Ok(None) };
        let Some(file) = (self.file)(song) else { return Ok(Some(false)) };
        // Siempre el mismo: si la app se cierra de golpe, el siguiente lo pisa y no se acumulan.
        let wav = self.dir.join("escucha.wav");
        let decoded = decode(&self.dll, &file, &wav, RATE);
        let mut broken = decoded.is_none();
        let language = lyrics.language.clone().unwrap_or_else(|| "en".into());
        let ears = decoded.and_then(|()| {
            let mut hear = |plan: &str| {
                let r = self.ask(&wav, &language, plan);
                broken |= r.is_none();
                r
            };
            listen(&lyrics, offset as f32, &mut hear, &mut |lag| {
                if self.words.leans(song, &lyrics, lag as i32 - offset) {
                    (self.emit)(Event::Lyrics { song });
                }
            })
        });
        let _ = fs::remove_file(&wav);
        if broken {
            return Err(());
        }
        if self.words.heard(song, &lyrics, ears, offset).map_err(drop)? {
            (self.emit)(Event::Lyrics { song });
        }
        Ok(Some(true))
    }

    /// Abre el programa que escucha, le pasa el plan y espera lo oído.
    fn ask(&self, wav: &Path, language: &str, plan: &str) -> Option<Vec<u8>> {
        let mut c = Command::new(&self.exe);
        c.arg(self.dir.join(MODEL_FILE)).arg(wav).arg(language).arg(THREADS);
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Sin ventana y por detrás de todo lo demás.
            c.creation_flags(0x0800_0000 | 0x0000_4000);
        }
        let mut child = c.spawn().ok()?;
        let (mut stdin, mut stdout) = (child.stdin.take()?, child.stdout.take()?);
        {
            let mut n = self.now();
            if n.closed || !self.on() {
                let _ = child.kill();
            }
            n.child = Some(child);
        }
        let reader = std::thread::spawn(move || {
            let mut v = Vec::new();
            stdout.read_to_end(&mut v).ok().map(|_| v)
        });
        let _ = stdin.write_all(plan.as_bytes());
        drop(stdin);
        let end = Instant::now() + LIMIT;
        let done = loop {
            {
                let mut n = self.now();
                match n.child.as_mut().map(Child::try_wait) {
                    Some(Ok(None)) if Instant::now() < end => {}
                    Some(Ok(Some(s))) => {
                        n.child = None;
                        break s.success();
                    }
                    _ => {
                        n.stop();
                        if let Some(mut c) = n.child.take() {
                            let _ = c.wait();
                        }
                        break false;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(60));
        };
        reader.join().ok().flatten().filter(|_| done)
    }

    /// ¿Está el modelo? Si falta, se baja.
    fn model(&self) -> bool {
        let state = self.now().state;
        if state == EarState::Failed {
            return false;
        }
        let file = self.dir.join(MODEL_FILE);
        let there = fs::metadata(&file).is_ok_and(|m| m.len() == MODEL_SIZE);
        if there {
            if state != EarState::Ready {
                self.tell(EarState::Ready, 100, None);
            }
            return true;
        }
        self.tell(EarState::Downloading, 0, None);
        match self.download(&file) {
            Ok(()) => self.tell(EarState::Ready, 100, None),
            Err(e) => self.tell(EarState::Failed, 0, Some(e.message)),
        }
        self.now().state == EarState::Ready
    }

    fn tell(&self, state: EarState, percent: u8, problem: Option<String>) {
        {
            let mut n = self.now();
            (n.state, n.percent, n.problem) = (state, percent, problem);
        }
        (self.emit)(Event::Ear);
    }

    fn download(&self, file: &Path) -> Result<()> {
        let disk = |e: std::io::Error| SourceError::new(ErrorKind::Fatal, format!("no se puede guardar: {e}"));
        let cut = |m: String| SourceError::new(ErrorKind::Transient, m);
        fs::create_dir_all(&self.dir).map_err(disk)?;
        let r = self.http.open(&Request::get(MODEL).timeout(Duration::from_secs(1800)))?;
        check_status(r.status)?;
        let part = file.with_extension("parte");
        let mut out = fs::File::create(&part).map_err(disk)?;
        let mut body = r.body.take(MODEL_SIZE + 1);
        let (mut hash, mut got, mut shown) = (Sha256::new(), 0u64, 0u8);
        let mut some = vec![0u8; 64 << 10];
        let all = loop {
            let n = body.read(&mut some).map_err(|e| cut(format!("se ha cortado la descarga: {e}")));
            match n {
                Ok(0) => break Ok(()),
                Ok(n) => {
                    if let Err(e) = out.write_all(&some[..n]) {
                        break Err(disk(e));
                    }
                    hash.update(&some[..n]);
                    got += n as u64;
                }
                Err(e) => break Err(e),
            }
            if self.now().closed || !self.on() {
                break Err(cut("descarga parada".into()));
            }
            let p = (got * 100 / MODEL_SIZE).min(99) as u8;
            if p > shown {
                shown = p;
                self.tell(EarState::Downloading, p, None);
            }
        };
        drop(out);
        let good = all.and_then(|()| {
            let sum: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
            if sum == MODEL_SHA { Ok(()) } else { Err(cut("lo descargado no es lo que se esperaba".into())) }
        });
        if good.is_err() {
            let _ = fs::remove_file(&part);
        }
        good?;
        fs::rename(&part, file).map_err(disk)
    }
}
