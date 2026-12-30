//! El oído de las letras: escucha lo que suena y lo que viene después para saber cuándo empieza cada palabra.
//! Escuchar lo hace otro programa (carpeta `oido`), que se abre, tarda unos segundos y desaparece con su memoria.
//! Solo si el usuario lo enciende: entonces se baja el modelo, una vez.
//!
//! Con «Máxima precisión» hay además un oído fino (carpeta `voz`), que aparta la voz de la música en la gráfica. Va
//! después del ligero, y no mientras haya un juego abierto.

use crate::{
    event::Event,
    machine::{Gpu, busy, gpu},
    pack::{Pack, Piece},
    words::{EAR, FINE, Words},
};
use mp_audio::shape::decode;
use mp_core::{ErrorKind, SourceError};
use mp_library::Library;
use mp_lyrics::{
    Lyrics,
    align::listen,
    fine::{Sounds, refine},
};
use mp_sources::http::Http;
use serde::Serialize;
use std::{
    collections::{HashSet, VecDeque},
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
const MODEL_FROM: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/";
const MODEL_SHA: &str = "818710568da3ca15689e31a743197b520007872ff9576237bda97bd1b469c3d7";
const MODEL_SIZE: u64 = 32_152_673;
const MODEL_FILE: &str = "ggml-tiny-q5_1.bin";
const RATE: usize = 16_000;
/// Lo del oído fino: el programa, los dos modelos y lo que hace falta para llevarlos a la gráfica.
const FINE_FROM: &str = "https://github.com/Manolilloo/fastify/releases/download/maxima-precision-1/";
const FINE_PIECES: &str = include_str!("../../../voz/piezas.json");
const FINE_RATE: usize = 44_100;
/// Memoria que tiene que tener la gráfica. Usa 3 GB, y el resto es para lo demás que haya abierto.
const FINE_MEMORY: u64 = 5_800 << 20;
/// Lo que se le deja por canción. Una gráfica que tarde más no vale para esto.
const FINE_LIMIT: Duration = Duration::from_secs(600);
/// Lo que deja por el camino: la canción, la voz apartada y sus sonidos.
const TEMPS: [&str; 3] = ["fina.wav", "voz.wav", "sonidos"];
/// Las que se han quedado esperando a que se cierre el juego.
const PENDING: usize = 40;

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
    /// No se ha podido bajar, o no funciona.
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
    pub fine: FineView,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct FineView {
    /// Esta gráfica puede.
    pub available: bool,
    /// Cómo se llama, y su memoria en GB.
    pub gpu: String,
    pub gpu_gb: u32,
    pub on: bool,
    pub state: EarState,
    pub percent: u8,
    pub problem: Option<String>,
    /// Lo que ocupa todo, y lo que hay ya en el disco, en MB de mil.
    pub size_mb: u32,
    pub kept_mb: u32,
    /// La canción que está afinando.
    pub song: Option<i64>,
    /// Hay canciones esperando a que se cierre lo que está a pantalla completa.
    pub waiting: bool,
}

/// Cómo va una descarga.
#[derive(Default)]
struct Load {
    state: EarState,
    percent: u8,
    problem: Option<String>,
}

#[derive(Default)]
struct Now {
    light: Load,
    fine: Load,
    song: Option<i64>,
    waiting: bool,
    child: Option<Child>,
    closed: bool,
}

struct Inner {
    exe: PathBuf,
    dll: PathBuf,
    light: Pack,
    fine: Pack,
    gpu: Gpu,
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
    /// Para el hilo que baja lo del fino.
    get: Sender<()>,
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
        let model = Piece { name: MODEL_FILE.into(), size: MODEL_SIZE, sha256: MODEL_SHA.into() };
        // Otro sitio, para probar sin publicar nada. Da igual cuál: las huellas van dentro de la app.
        let from = std::env::var("MP_FINE").unwrap_or_else(|_| FINE_FROM.into());
        let fine = Pack::new(dir.join("fino"), from, serde_json::from_str(FINE_PIECES).unwrap_or_default());
        let light = Pack::new(dir, MODEL_FROM.into(), vec![model]);
        let gpu = if able() { gpu() } else { Gpu::default() };
        let inner = Arc::new(Inner { exe, dll, light, fine, gpu, http, lib, words, songs, file, emit, now: Mutex::default() });
        let (tx, rx) = channel();
        let i = inner.clone();
        let _ = std::thread::Builder::new().name("oído".into()).spawn(move || i.run(&rx));
        let (get, asked) = channel();
        let (i, done) = (inner.clone(), tx.clone());
        let _ = std::thread::Builder::new().name("piezas".into()).spawn(move || i.pieces(&asked, &done));
        let ear = Self { inner, tx, get, able: able() };
        ear.look();
        ear
    }

    /// Ha cambiado lo que suena o lo que viene.
    pub fn look(&self) {
        if self.able {
            let _ = self.tx.send(());
            let _ = self.get.send(());
        }
    }

    pub fn view(&self) -> EarView {
        let i = &self.inner;
        let (on, fine_on) = (i.on(), i.fine_on());
        let mb = |b: u64| (b / 1_000_000) as u32;
        let kept_mb = mb(i.fine.kept());
        let n = i.now();
        let state = |on: bool, l: &Load| if on { l.state } else { EarState::Off };
        let fine = FineView {
            available: self.able && i.gpu.memory >= FINE_MEMORY,
            gpu: i.gpu.name.clone(),
            gpu_gb: (i.gpu.memory as f64 / f64::from(1 << 30)).round() as u32,
            on: fine_on,
            state: state(fine_on, &n.fine),
            percent: n.fine.percent,
            problem: n.fine.problem.clone().filter(|_| fine_on),
            size_mb: mb(i.fine.total()),
            kept_mb,
            song: n.song,
            waiting: n.waiting && fine_on,
        };
        let problem = n.light.problem.clone().filter(|_| on);
        EarView { available: self.able, on, state: state(on, &n.light), percent: n.light.percent, problem, fine }
    }

    pub fn set(&self, on: bool) -> Result<()> {
        if on && !self.able {
            return Err(SourceError::new(
                ErrorKind::Fatal,
                "a este procesador le falta lo necesario para escuchar las canciones",
            ));
        }
        self.inner.lib.set_setting(EAR, &on)?;
        self.changed(on, &self.inner.light, |n| &mut n.light);
        Ok(())
    }

    /// «Máxima precisión». Apagarla a media descarga la para, y al encenderla sigue por donde iba.
    pub fn set_fine(&self, on: bool) -> Result<()> {
        if on && !self.view().fine.available {
            return Err(SourceError::new(ErrorKind::Fatal, "esta gráfica no tiene memoria bastante para la máxima precisión"));
        }
        self.inner.lib.set_setting(FINE, &on)?;
        self.changed(on, &self.inner.fine, |n| &mut n.fine);
        Ok(())
    }

    /// La apaga y borra lo descargado. Las letras ya afinadas se guardan, por si vuelve a encenderla.
    pub fn forget_fine(&self) -> Result<()> {
        self.set_fine(false)?;
        // El programa puede tardar un instante en soltar sus archivos.
        let mut last = Ok(());
        for _ in 0..40 {
            last = self.inner.fine.remove();
            if last.is_ok() && self.inner.fine.kept() == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        (self.inner.emit)(Event::Ear);
        last
    }

    fn changed(&self, on: bool, pack: &Pack, which: fn(&mut Now) -> &mut Load) {
        // Si se quedó a medias, desde donde iba.
        let percent = pack.percent(pack.kept());
        {
            let mut n = self.inner.now();
            if on {
                *which(&mut n) = Load { state: EarState::Downloading, percent, problem: None };
            } else {
                // Apagar el fino no corta lo que esté escuchando el ligero.
                if n.song.is_some() || !self.inner.on() {
                    n.stop();
                }
                n.waiting = false;
            }
        }
        self.look();
        (self.inner.emit)(Event::Ear);
        // Lo ya escuchado aparece o desaparece al momento.
        for song in (self.inner.songs)().into_iter().take(1) {
            (self.inner.emit)(Event::Lyrics { song });
        }
    }

    pub fn close(&self) {
        let mut n = self.inner.now();
        n.closed = true;
        n.stop();
    }
}

/// Cómo va el oído fino mientras la app está abierta.
#[derive(Default)]
struct Fine {
    pending: VecDeque<i64>,
    failed: HashSet<i64>,
    /// Fallos seguidos.
    bad: u32,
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
    /// El fino va encima del ligero: sin uno no hay otro.
    fn fine_on(&self) -> bool {
        self.on() && self.lib.setting(FINE).unwrap_or(false)
    }

    fn run(&self, rx: &Receiver<()>) {
        // Si la app se cerró de golpe a mitad de una.
        for f in TEMPS {
            let _ = fs::remove_file(self.light.dir.join(f));
        }
        // Las que han fallado no se repiten hasta volver a abrir la app.
        let mut failed = HashSet::new();
        let mut fine = Fine::default();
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
            let songs = (self.songs)();
            for (k, song) in songs.iter().copied().enumerate() {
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
                // Cada una se afina antes de pasar a la siguiente.
                if self.finest(song, &mut fine) {
                    waiting = true;
                    break;
                }
            }
            // Lo que se quedó esperando, cuando lo que suena ya está.
            if !waiting && let Some(song) = fine.pending.front().copied() {
                self.finest(song, &mut fine);
                waiting = true;
            }
            let wait = self.fine_on() && !fine.pending.is_empty();
            if self.now().waiting != wait {
                self.now().waiting = wait;
                (self.emit)(Event::Ear);
            }
        }
    }

    /// Afina más una canción, si toca y se puede ahora. Verdadero si ha trabajado: conviene volver a mirar qué suena.
    fn finest(&self, song: i64, f: &mut Fine) -> bool {
        if !self.fine_on() || f.failed.contains(&song) {
            f.pending.retain(|x| *x != song);
            return false;
        }
        let todo = self.words.to_refine(song).ok().flatten().zip((self.file)(song));
        let Some(((lyrics, offset, heard), file)) = todo else {
            f.pending.retain(|x| *x != song);
            return false;
        };
        // Descargándose, o no funciona.
        if self.now().fine.state != EarState::Ready || !self.fine.ready() {
            return false;
        }
        if busy() {
            if !f.pending.contains(&song) {
                f.pending.push_back(song);
                f.pending.truncate(PENDING);
            }
            return false;
        }
        f.pending.retain(|x| *x != song);
        self.at_work(Some(song));
        let done = self.refine(&lyrics, offset, heard, &file);
        self.at_work(None);
        match done {
            Ok(fine) => {
                f.bad = 0;
                if self.words.refined(song, &lyrics, fine, offset).unwrap_or(false) {
                    (self.emit)(Event::Lyrics { song });
                }
            }
            // Se ha abierto un juego o la han apagado: otra vez será.
            Err(true) => f.pending.push_front(song),
            Err(false) => {
                f.failed.insert(song);
                f.bad += 1;
                // Una puede ser la canción; dos seguidas, la gráfica.
                if f.bad >= 2 {
                    f.bad = 0;
                    f.failed.clear();
                    let problem = Some("la gráfica no ha podido con ello".into());
                    self.now().fine = Load { state: EarState::Failed, percent: 0, problem };
                    (self.emit)(Event::Ear);
                }
            }
        }
        true
    }

    fn at_work(&self, song: Option<i64>) {
        self.now().song = song;
        (self.emit)(Event::Ear);
    }

    /// Aparta la voz, la escucha y afina con lo que suena. Error verdadero: se ha parado a propósito.
    fn refine(&self, l: &Lyrics, offset: i32, heard: Option<Lyrics>, file: &Path) -> std::result::Result<Option<Lyrics>, bool> {
        let [song, voice, sounds] = TEMPS.map(|name| self.light.dir.join(name));
        let gone = || self.now().closed || !self.fine_on();
        let stop = || gone() || busy();
        let out = (|| {
            decode(&self.dll, file, &song, FINE_RATE, 2).ok_or(false)?;
            let dir = &self.fine.dir;
            let mut c = Command::new(dir.join("fastify-voz.exe"));
            c.arg(dir).arg(&song).arg(&voice).arg(&sounds);
            self.launch(c, "", FINE_LIMIT, &stop).ok_or_else(stop)?;
            let sounds = fs::read(&sounds).ok().and_then(|d| Sounds::read(&d)).ok_or(false)?;
            let language = l.language.clone().unwrap_or_else(|| "en".into());
            let mut broken = false;
            let mut hear = |plan: &str| {
                let r = self.ask(&voice, &language, plan);
                broken |= r.is_none();
                r
            };
            // Con la voz sola se coloca mejor. Si así no se reconoce, vale lo que se oyó con la música.
            let base = listen(l, offset as f32, &mut hear, &mut |_| {}).or(heard);
            if broken && gone() {
                return Err(true);
            }
            Ok(base.map(|b| refine(&b, &sounds)))
        })();
        for f in [&song, &voice, &sounds] {
            let _ = fs::remove_file(f);
        }
        out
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
        let wav = self.light.dir.join("escucha.wav");
        let decoded = decode(&self.dll, &file, &wav, RATE, 1);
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
        c.arg(self.light.dir.join(MODEL_FILE)).arg(wav).arg(language).arg(THREADS);
        self.launch(c, plan, LIMIT, &|| !self.on())
    }

    /// Abre un programa por detrás de todo lo demás y espera lo que diga. `stop`: ya no hace falta.
    fn launch(&self, mut c: Command, input: &str, limit: Duration, stop: &dyn Fn() -> bool) -> Option<Vec<u8>> {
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
        let _ = stdin.write_all(input.as_bytes());
        drop(stdin);
        let start = Instant::now();
        let mut looked = start;
        let done = loop {
            {
                let mut n = self.now();
                match n.child.as_mut().map(Child::try_wait) {
                    Some(Ok(None)) if start.elapsed() < limit => {}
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
            if looked.elapsed() > Duration::from_secs(1) {
                looked = Instant::now();
                if stop() {
                    self.now().stop();
                }
            }
            std::thread::sleep(Duration::from_millis(60));
        };
        reader.join().ok().flatten().filter(|_| done)
    }

    /// ¿Está el modelo del oído ligero? Si falta, se baja.
    fn model(&self) -> bool {
        self.bring(&self.light, |n| &mut n.light, &|| self.on())
    }
    /// Baja lo del fino en su propio hilo: puede ser largo, y mientras tanto el ligero sigue escuchando.
    fn pieces(&self, rx: &Receiver<()>, done: &Sender<()>) {
        while rx.recv().is_ok() && !self.now().closed {
            let was = self.now().fine.state;
            if self.fine_on() && self.bring(&self.fine, |n| &mut n.fine, &|| self.fine_on()) && was != EarState::Ready {
                let _ = done.send(());
            }
        }
    }

    fn bring(&self, pack: &Pack, which: fn(&mut Now) -> &mut Load, wanted: &dyn Fn() -> bool) -> bool {
        let state = which(&mut self.now()).state;
        if state == EarState::Failed {
            return false;
        }
        let tell = |state, percent, problem| {
            *which(&mut self.now()) = Load { state, percent, problem };
            (self.emit)(Event::Ear);
        };
        if pack.ready() {
            if state != EarState::Ready {
                tell(EarState::Ready, 100, None);
            }
            return true;
        }
        let mut shown = pack.percent(pack.kept());
        tell(EarState::Downloading, shown, None);
        let mut stopped = true;
        let mut r = Ok(());
        // Si la para y la sigue enseguida, puede no haber dado tiempo ni a pararse.
        while stopped && wanted() && !self.now().closed {
            stopped = false;
            r = pack.fetch(&*self.http, &mut |got| {
                let p = pack.percent(got);
                if p > shown {
                    shown = p;
                    tell(EarState::Downloading, p, None);
                }
                stopped = self.now().closed || !wanted();
                !stopped
            });
        }
        match r {
            _ if pack.ready() => tell(EarState::Ready, 100, None),
            // La ha parado el usuario: no es un fallo.
            _ if stopped => tell(EarState::Off, 0, None),
            Ok(()) => {}
            Err(e) => tell(EarState::Failed, 0, Some(e.message)),
        }
        pack.ready()
    }
}
