//! La lista cerrada de cosas que se le pueden pedir a la lógica. La interfaz, la consola y las pruebas
//! usan solo esto; está descrita en `docs/API.md`.

use crate::{
    clips::{Clip, ClipPart, Clips},
    downloads::{self, Asked, Downloads, DownloadsView, Free},
    ear::{Ear, EarView},
    engine::{Command, Deps, Engine, Shared, Timing},
    equalizer::Equalizer,
    event::{Event, PlayerState, Status},
    home::{Home, HomeView},
    importer::Importer,
    painter::Painter,
    queue::Repeat,
    recent::Recent,
    song_page::{SongPage, SongPages},
    words::{LyricsView, Words},
};

use mp_audio::{
    AudioCache, Mpv,
    loud::{Book, Loud},
    mpv::Output,
    player::{Clock, Device, Listener, NoPlayer, Player, Sound},
    pulse::Pulse,
    spatial::{Spatial, spatial},
    surround::Surround,
};
use mp_core::{ErrorKind, SourceError, Track};

use mp_library::{
    ImportProgress, Library, Opened, Playlist, PlaylistEntry, ReviewItem, Song, files, files::ScanResult, home::Heard,
};
use mp_lyrics::lrclib::{Candidate, LrcLib};
use mp_sources::{
    AlbumPage, ArtistPage, Catalog, Playable, PlaylistPage, Resolver, SearchKind, SearchResults,
    gate::{Gate, Pace},
    http::{Http, RealHttp},
    import::{ParsedList, parse_file},
    spotify,
    youtube::{YouTube, playlist_id},
    ytdlp::{Pictures, YtDlp},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{Sender, channel},
    },
    time::Duration,
};

/// Todo error sale con una clase que la interfaz sabe tratar y un texto para enseñar.
pub type Result<T> = std::result::Result<T, SourceError>;

fn bad(m: impl Into<String>) -> SourceError {
    SourceError::new(ErrorKind::Fatal, m)
}

/// Dónde está cada cosa en este PC.
#[derive(Clone, Debug, Default)]
pub struct Paths {
    /// Biblioteca y caché de audio.
    pub data: PathBuf,
    /// Donde la app guarda las versiones de yt-dlp que descarga.
    pub tools: PathBuf,
    /// Copias de yt-dlp de reserva.
    pub ytdlp: Vec<PathBuf>,
    /// Sitios donde puede estar libmpv.
    pub libmpv: Vec<PathBuf>,
    /// El programa que escucha las canciones para clavar la letra. Sin él, la opción no sale.
    pub ear: Option<PathBuf>,
    /// Descarta el sonido: para pruebas.
    pub silent: bool,
    /// No descarga versiones nuevas de yt-dlp: para pruebas.
    pub no_update: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub cache_mb: u32,
    /// Al cerrar la ventana, la música sigue y la app queda en la bandeja.
    pub close_to_tray: bool,
    /// Busca la letra de lo que suena aunque no se esté mirando.
    pub prefetch_lyrics: bool,
    /// Al acabarse lo puesto, seguir con música parecida.
    pub autoplay: bool,
    /// Mandar sin tocar los archivos propios con Dolby Atmos, a un receptor o barra que lo entienda.
    pub atmos_direct: bool,
    pub surround: Surround,
    /// Cuánto suena con la barra al máximo: 1 es sin rebajar nada, y con auriculares hace daño.
    pub max_volume: f32,
    /// Que todas las canciones suenen igual de fuerte.
    pub even: bool,
    /// Enseñar en Discord lo que suena, si está abierto.
    pub discord: bool,
    /// Buscar versiones nuevas de la app y ponerlas solas.
    pub updates: bool,
}
/// La mitad de la barra de antes: unos 18 dB menos.
const MAX_VOLUME: f32 = 0.5;
impl Default for Settings {
    fn default() -> Self {
        Self {
            cache_mb: 1024,
            close_to_tray: true,
            prefetch_lyrics: true,
            autoplay: true,
            atmos_direct: false,
            surround: Surround::Off,
            max_volume: MAX_VOLUME,
            even: true,
            discord: true,
            updates: true,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct SoundView {
    /// `None` si no suena nada.
    pub playing: Option<Sound>,
    /// Lo que Windows aplica a la salida elegida, suene algo o no.
    pub spatial: Spatial,
}

#[derive(Clone, Debug, Serialize)]
pub struct QueueView {
    pub index: Option<usize>,
    pub items: Vec<QueueSong>,
    /// Se está buscando música parecida para añadirla.
    pub searching: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct QueueSong {
    pub uid: u64,
    pub song: Song,
    /// La ha puesto la app, porque pega con lo que suena.
    pub auto: bool,
}

/// Una lista pública y, si ya se guardó, su número en la biblioteca.
#[derive(Clone, Debug, Serialize)]
pub struct OnlinePlaylist {
    #[serde(flatten)]
    pub page: PlaylistPage,
    pub saved: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Imported {
    pub playlist: i64,
    pub name: String,
    pub total: usize,
    /// Filas ilegibles, o vídeos que YouTube ya no deja ver.
    pub skipped: usize,
    /// El sitio de donde viene no enseña más: puede que falten las del final.
    pub capped: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Info {
    pub version: &'static str,
    pub ytdlp: std::result::Result<String, String>,
    pub audio: std::result::Result<String, String>,
    pub cache_bytes: u64,
    /// Segundos que faltan para que YouTube vuelva a atendernos, si nos ha frenado.
    pub blocked_s: Option<u64>,
    /// La biblioteca estaba dañada al abrir y se ha recuperado de una copia, o no.
    pub library: &'static str,
}

/// Lo que cambia entre la app de verdad y las pruebas.
pub struct Parts {
    pub library: Library,
    pub opened: Opened,
    pub http: Arc<dyn Http>,
    pub resolver: Arc<dyn Resolver>,
    /// Para lo que pide el usuario, y para el trabajo de fondo.
    pub catalog: Arc<dyn Catalog>,
    pub slow_catalog: Arc<dyn Catalog>,
    /// El que busca las canciones de una lista que se trae.
    pub batch_catalog: Arc<dyn Catalog>,
    pub lrclib: LrcLib,
    pub gate: Arc<Gate>,
    pub update: Arc<dyn Fn() -> Result<Option<String>> + Send + Sync>,
    pub tool_version: Box<dyn Fn() -> Result<String> + Send + Sync>,
    /// Para las descargas: a ritmo lento.
    pub slow_resolver: Arc<dyn Resolver>,
    /// Da la imagen de un vídeo, sin sonido.
    pub pictures: Arc<dyn Resolver>,
    pub free: Free,
    /// Mínimo entre dos descargas.
    pub download_gap: Duration,
    pub audio_dir: PathBuf,
    pub downloads_dir: PathBuf,
    pub timing: Timing,
}

/// Quien lleva la música en una jam.
pub trait Leader: Send + Sync {
    /// Lo que ha pedido el usuario para todos.
    fn order(&self, c: Command) -> Result<()>;
}

pub struct App {
    leader: Mutex<Option<Arc<dyn Leader>>>,
    lib: Arc<Library>,
    engine: Engine,
    cache: Arc<AudioCache>,
    catalog: Arc<dyn Catalog>,
    words: Arc<Words>,
    importer: Importer,
    http: Arc<dyn Http>,
    downloads: Arc<Downloads>,
    equalizer: Equalizer,
    home: Home,
    song_pages: SongPages,
    clips: Clips,
    painter: Arc<Painter>,
    gate: Arc<Gate>,
    emit: Arc<dyn Fn(Event) + Send + Sync>,
    tool_version: Box<dyn Fn() -> Result<String> + Send + Sync>,
    audio: std::result::Result<String, String>,
    opened: &'static str,
    scanning: Arc<Mutex<()>>,
    /// La libmpv con la que se mide la silueta de cada canción, de una en una.
    measuring: Mutex<Option<PathBuf>>,
    ear: Arc<OnceLock<Ear>>,
}

/// Lo fuerte que suena cada canción, apuntado en la biblioteca.
struct Scale(Arc<Library>);
impl Book for Scale {
    fn read(&self, key: &str) -> Option<Loud> {
        self.0.loudness(key).map(|(lufs, peak)| Loud { lufs, peak })
    }
    fn write(&self, key: &str, l: Loud) {
        let _ = self.0.keep_loudness(key, l.lufs, l.peak);
    }
}

/// Todo lo que toca YouTube pasa por el mismo control de ritmo.
struct Gated {
    inner: Arc<dyn Resolver>,
    gate: Arc<Gate>,
    pace: Pace,
}
impl Resolver for Gated {
    fn resolve(&self, id: &str) -> Result<Playable> {
        self.gate.enter(self.pace)?;
        let r = self.inner.resolve(id);
        self.gate.report(&r);
        r
    }
    fn another(&self, id: &str, refused: u32) -> Result<Playable> {
        self.gate.enter(self.pace)?;
        let r = self.inner.another(id, refused);
        self.gate.report(&r);
        r
    }
}

impl App {
    /// La app de verdad.
    pub fn open(p: &Paths, emit: impl Fn(Event) + Send + Sync + 'static) -> Result<Self> {
        std::fs::create_dir_all(&p.data).map_err(|e| bad(format!("no se puede crear {}: {e}", p.data.display())))?;
        let (library, opened) = Library::open(p.data.join("biblioteca.db"))?;
        let http: Arc<dyn Http> = Arc::new(RealHttp::default());
        let gate: Arc<Gate> = Arc::default();
        let yt = YouTube::new(http.clone(), gate.clone());
        let tool = Arc::new(YtDlp::new(&p.tools, p.ytdlp.clone()));
        let (t, h) = (tool.clone(), http.clone());
        let parts = Parts {
            library,
            opened,
            lrclib: LrcLib::new(http.clone()),
            http,
            resolver: Arc::new(Gated { inner: tool.clone(), gate: gate.clone(), pace: Pace::Interactive }),
            slow_resolver: Arc::new(Gated { inner: tool.clone(), gate: gate.clone(), pace: Pace::Background }),
            pictures: Arc::new(Gated { inner: Arc::new(Pictures(tool.clone())), gate: gate.clone(), pace: Pace::Interactive }),
            free: Arc::new(downloads::free_space),
            // Unas 4 canciones por minuto: una lista de 100, en menos de media hora.
            download_gap: Duration::from_secs(15),
            slow_catalog: Arc::new(yt.background()),
            batch_catalog: Arc::new(yt.batch()),
            catalog: Arc::new(yt),
            gate,
            update: if p.no_update { Arc::new(|| Ok(None)) } else { Arc::new(move || t.update(&*h)) },
            tool_version: Box::new(move || tool.version()),
            audio_dir: p.data.join("audio"),
            downloads_dir: p.data.join("descargas"),
            timing: Timing { check: if p.no_update { Duration::ZERO } else { Timing::default().check }, ..Timing::default() },
        };
        let mut audio = Err(String::new());
        let app = Self::with(parts, emit, |events, cache| match Self::mpv(p, cache.clone(), events) {
            Ok(m) => {
                audio = Ok(m.version().unwrap_or_default());
                Arc::new(m)
            }
            Err((message, events)) => {
                audio = Err(message.clone());
                Arc::new(NoPlayer { message, events })
            }
        })?;
        let measuring = Mutex::new(p.libmpv.iter().find(|f| f.is_file()).cloned());
        if let (Some(exe), Some(dll)) = (&p.ear, p.libmpv.iter().find(|f| f.is_file())) {
            app.hear(exe.clone(), dll.clone(), p.data.join("oido"));
        }
        Ok(Self { audio, measuring, ..app })
    }

    fn mpv(p: &Paths, cache: Arc<AudioCache>, events: Listener) -> std::result::Result<Mpv, (String, Listener)> {
        let Some(dll) = p.libmpv.iter().find(|f| f.is_file()) else {
            return Err(("falta libmpv: sin ella no hay sonido".into(), events));
        };
        let events = Arc::new(events);
        let e = events.clone();
        Mpv::new(dll, cache, Box::new(move |x| e(x)), if p.silent { Output::Silent } else { Output::Windows })
            .map_err(|e| (e.to_string(), Box::new(move |x| events(x)) as Listener))
    }

    /// Con qué libmpv medir la silueta de cada canción, cuando las piezas las pone quien llama a `with`.
    pub fn measuring(self, libmpv: PathBuf) -> Self {
        Self { measuring: Mutex::new(Some(libmpv)), ..self }
    }

    pub fn with(
        mut p: Parts,
        emit: impl Fn(Event) + Send + Sync + 'static,
        player: impl FnOnce(Listener, &Arc<AudioCache>) -> Arc<dyn Player>,
    ) -> Result<Self> {
        let lib = Arc::new(p.library);
        p.catalog = Arc::new(Recent::new(p.catalog, lib.clone()));
        p.slow_catalog = Arc::new(Recent::new(p.slow_catalog, lib.clone()));
        p.batch_catalog = Arc::new(Recent::new(p.batch_catalog, lib.clone()));
        let settings: Settings = lib.setting("settings").unwrap_or_default();
        // Quien ya tenía un volumen puesto lo sigue oyendo igual de alto, con más barra por delante.
        if !lib.setting::<bool>("volume_scaled").unwrap_or(false) {
            if let Some(v) = lib.setting::<f32>("volume") {
                lib.set_setting("volume", &(v / settings.max_volume).clamp(0.0, 1.0))?;
            }
            lib.set_setting("volume_scaled", &true)?;
        }
        let cache = AudioCache::new(p.audio_dir, u64::from(settings.cache_mb) << 20, p.http.clone(), p.resolver)
            .map_err(|e| bad(format!("no se puede preparar la caché: {e}")))?;
        let cache = Arc::new(cache);
        let words = Arc::new(Words::new(lib.clone(), p.lrclib, p.catalog.clone()));
        let emit: Arc<dyn Fn(Event) + Send + Sync> = Arc::new(emit);

        // La letra de lo que suena se busca aparte, sin frenar al motor.
        let prefetch = prefetch_lyrics(lib.clone(), words.clone(), emit.clone());
        let last = Mutex::new((prefetch, None));
        let painter: Arc<OnceLock<Arc<Painter>>> = Arc::default();
        let paint = painter.clone();
        let out = emit.clone();
        let poke: Arc<OnceLock<Ear>> = Arc::default();
        let ears = poke.clone();
        let heard: Arc<dyn Fn(Event) + Send + Sync> = Arc::new(move |e| {
            // Con el oído apagado no hace nada.
            let news = matches!(&e, Event::Queue) || matches!(&e, Event::Player { state } if state.status == Status::Playing);
            if let (true, Some(ear)) = (news, ears.get()) {
                ear.look();
            }
            if let Event::Player { state } = &e
                && state.status == Status::Playing
                && let Some(id) = state.song.as_ref().map(|s| s.id)
            {
                let mut l = last.lock().unwrap_or_else(|e| e.into_inner());
                if l.1.replace(id) != Some(id) {
                    let _ = l.0.send(id);
                    if let (Some(p), Some(s)) = (paint.get(), &state.song) {
                        p.song(s);
                    }
                }
            }
            out(e);
        });
        let g = p.gate.clone();
        let blocked: Arc<dyn Fn() -> Option<Duration> + Send + Sync> = Arc::new(move || g.blocked_for());
        let retry = p.timing.retry;
        let (http, web) = (p.http.clone(), p.http.clone());
        let downloads = Downloads::new(
            p.downloads_dir,
            downloads::Deps {
                library: lib.clone(),
                cache: cache.clone(),
                catalog: p.slow_catalog.clone(),
                resolver: p.slow_resolver,
                http: p.http,
                words: words.clone(),
                blocked: blocked.clone(),
                emit: emit.clone(),
                free: p.free,
                gap: p.download_gap,
                retry,
            },
        )
        .map_err(|e| bad(format!("no se puede preparar la carpeta de descargas: {e}")))?;
        let deps = Deps {
            offline: downloads.offline(),
            library: lib.clone(),
            cache: cache.clone(),
            catalog: p.catalog.clone(),
            update: p.update,
            blocked: blocked.clone(),
            emit: heard,
            timing: p.timing,
        };
        let engine = Engine::new(deps, |events| {
            let p = player(events, &cache);
            // Antes que nada: ni un instante a todo volumen.
            p.ceiling(settings.max_volume);
            p.surround(settings.surround);
            p.book(Arc::new(Scale(lib.clone())));
            p.even(settings.even);
            p
        });
        let downloads = Arc::new(downloads);
        let (l, d, tell) = (lib.clone(), downloads.clone(), engine.remote());
        let disk = move |id| cover_on_disk(&l, &d, id).map(|c| c.0);
        let done = move |id| tell(Command::Refresh(id));
        let painter = painter
            .get_or_init(|| Arc::new(Painter::new(lib.clone(), http, Box::new(disk), emit.clone(), Box::new(done))))
            .clone();
        let home = Home::new(lib.clone(), p.slow_catalog.clone(), emit.clone());
        let song_pages = SongPages::new(lib.clone(), p.catalog.clone(), emit.clone());
        let clips = Clips::new(lib.clone(), web.clone(), p.catalog.clone(), p.pictures);
        engine.direct(settings.atmos_direct);
        let w = web.clone();
        let disc = Box::new(move |id: &str| spotify::disc(&*w, id));
        let equalizer = Equalizer::new(lib.clone(), Box::new(engine.equalizer()));
        let importer = Importer::new(lib.clone(), p.batch_catalog, disc, blocked, emit.clone(), retry);
        let app = Self {
            leader: Mutex::default(),
            lib,
            engine,
            cache,
            catalog: p.catalog,
            words,
            importer,
            http: web,
            downloads,
            equalizer,
            home,
            song_pages,
            clips,
            painter,
            gate: p.gate,
            emit,
            tool_version: p.tool_version,
            audio: Ok("de prueba".into()),
            opened: match p.opened {
                Opened::Normal => "normal",
                Opened::Restored { .. } => "restored",
                Opened::Reset { .. } => "reset",
            },
            measuring: Mutex::default(),
            ear: poke,
            scanning: Arc::default(),
        };
        app.scan_all(Duration::from_secs(10));
        Ok(app)
    }

    /// Prepara el oído de las letras. Hace falta su programa y una libmpv; el modelo se baja al encenderlo.
    pub fn hear(&self, exe: PathBuf, libmpv: PathBuf, dir: PathBuf) {
        let (songs, files) = (self.engine.upcoming(), self.files());
        let ear =
            Ear::new(exe, libmpv, dir, self.http.clone(), self.lib.clone(), self.words.clone(), songs, files, self.emit.clone());
        let _ = self.ear.set(ear);
    }

    /// Guarda la sesión y para el sonido.
    pub fn close(&self) {
        if let Some(e) = self.ear.get() {
            e.close();
        }
        self.equalizer.close();
        self.downloads.close();
        self.engine.close();
    }

    fn changed(&self) {
        (self.emit)(Event::Library);
    }

    // ---- inicio ----

    /// Todo lo de la pantalla de Inicio, al instante.
    pub fn home(&self) -> Result<HomeView> {
        let v = self.home.view()?;
        self.paint_heard(&v.heard);
        v.most_heard.iter().chain(v.searches.iter().filter_map(|s| s.song.as_ref())).for_each(|s| self.painter.song(s));
        // De cada fila, lo que se ve sin moverla.
        let cards = v.groups.iter().flat_map(|g| g.items.iter().take(10));
        self.painter.covers(cards.filter(|c| c.color().is_none()).filter_map(|c| c.cover()));
        self.painter.covers(v.suggestions.iter().filter(|s| s.color.is_none()).filter_map(|s| s.track.cover.as_deref()));
        Ok(v)
    }
    fn paint_heard(&self, heard: &[Heard]) {
        for h in heard {
            let (color, cover) = match h {
                Heard::Song { song, .. } => {
                    self.painter.song(song);
                    continue;
                }
                Heard::Album { album, .. } => (&album.color, &album.cover),
                Heard::Playlist { playlist, .. } => (&playlist.color, &playlist.cover),
            };
            if color.is_none() {
                self.painter.covers(cover.as_deref());
            }
        }
    }
    pub fn heard(&self, limit: u32) -> Result<Vec<Heard>> {
        let h = self.lib.heard(limit)?;
        self.paint_heard(&h);
        Ok(h)
    }
    pub fn searched(&self, query: &str, track: Option<&Track>) -> Result<()> {
        let song = track.map(|t| self.lib.upsert(t)).transpose()?;
        self.lib.searched(query, song)?;
        (self.emit)(Event::Home);
        Ok(())
    }
    pub fn forget_search(&self, id: Option<i64>) -> Result<()> {
        self.lib.forget_search(id)?;
        (self.emit)(Event::Home);
        Ok(())
    }
    /// Colores ya calculados; los que faltan llegan con el evento `colors`.
    pub fn colors(&self, covers: &[String]) -> HashMap<String, String> {
        self.painter.covers(covers.iter().take(200).map(String::as_str))
    }

    // ---- buscar ----

    pub fn search(&self, query: &str, kind: SearchKind) -> Result<SearchResults> {
        let q = query.trim();
        if q.is_empty() { Ok(SearchResults::default()) } else { self.catalog.search(q, kind) }
    }
    pub fn album(&self, id: &str) -> Result<AlbumPage> {
        let page = self.catalog.album(id)?;
        let a = &page.album;
        let _ = self.lib.keep_album(&a.id, &a.title, &a.artist, a.cover.as_deref());
        Ok(page)
    }
    pub fn artist(&self, id: &str) -> Result<ArtistPage> {
        self.catalog.artist(id)
    }
    pub fn online_playlist(&self, link: &str) -> Result<OnlinePlaylist> {
        let id = playlist_id(link).unwrap_or_else(|| link.into());
        let page = self.catalog.playlist(&id)?;
        let same = |p: &Playlist| p.origin.as_deref().and_then(playlist_id).as_ref() == Some(&id);
        let saved = self.lib.playlists()?.iter().find(|p| same(p)).map(|p| p.id);
        Ok(OnlinePlaylist { page, saved })
    }

    /// Todo lo de la pantalla de una canción, al instante; lo que falte avisa con `song_page`.
    pub fn song_page(&self, id: i64) -> Result<SongPage> {
        let song = self.lib.song(id)?.ok_or_else(|| bad("esa canción ya no está"))?;
        self.painter.song(&song);
        self.song_pages.view(song)
    }

    /// Su videoclip mudo, si lo tiene y se puede ver ahora.
    pub fn clip(&self, id: i64) -> Result<Option<Clip>> {
        let Some(song) = self.lib.song(id)? else { return Ok(None) };
        Ok(self.clips.of(&song).unwrap_or_default())
    }

    /// Dónde está el audio de una canción, si está entero en el disco.
    fn files(&self) -> impl Fn(i64) -> Option<PathBuf> + Send + Sync + 'static {
        let (lib, offline, cache) = (self.lib.clone(), self.downloads.offline(), self.cache.clone());
        move |id| {
            let song = lib.song(id).ok()??;
            let own = song.sources.iter().filter(|s| s.source == "local").map(|s| PathBuf::from(&s.id)).find(|p| p.is_file());
            let saved = || offline.file(id).map(PathBuf::from);
            let heard = || song.sources.iter().filter(|s| s.source != "local").find_map(|s| cache.file(&s.id));
            own.or_else(saved).or_else(heard)
        }
    }

    /// Lo fuerte que suena en cada momento, de 0 a 255. `None` mientras no esté entera en el disco; vacía si no se puede medir.
    pub fn shape(&self, id: i64) -> Result<Option<Vec<u8>>> {
        let key = format!("shape:{id}");
        if let Some((v, _)) = self.lib.page::<Vec<u8>>(&key) {
            return Ok(Some(v));
        }
        let Some(file) = self.files()(id) else { return Ok(None) };
        let dll = self.measuring.lock().unwrap_or_else(|e| e.into_inner());
        let v = dll.as_ref().and_then(|d| mp_audio::shape::shape(d, &file)).unwrap_or_default();
        if !v.is_empty() {
            self.lib.keep_page(&key, &v)?;
        }
        Ok(Some(v))
    }

    /// Lo que empujan sus bajos, cada parte de su sonido y su estribillo. Como la silueta: `None` mientras no esté entera, y vacío si no se puede medir.
    pub fn pulse(&self, id: i64) -> Result<Option<Pulse>> {
        let key = format!("sound:{id}");
        if let Some((p, _)) = self.lib.page::<Pulse>(&key) {
            return Ok(Some(p));
        }
        let Some(file) = self.files()(id) else { return Ok(None) };
        let dll = self.measuring.lock().unwrap_or_else(|e| e.into_inner());
        let p = dll.as_ref().and_then(|d| mp_audio::pulse::pulse(d, &file)).unwrap_or_default();
        if p != Pulse::default() {
            self.lib.keep_page(&key, &p)?;
        }
        Ok(Some(p))
    }

    /// Un trozo de ese videoclip, desde el byte `from`.
    pub fn clip_part(&self, id: i64, from: u64) -> Option<ClipPart> {
        self.clips.part(&self.lib.song(id).ok()??, from).ok()?
    }

    /// Da de alta fichas encontradas fuera y devuelve sus números.
    pub fn remember(&self, tracks: &[Track]) -> Result<Vec<i64>> {
        tracks.iter().map(|t| self.lib.upsert(t).map_err(Into::into)).collect()
    }

    // ---- sonar ----

    pub fn player(&self) -> PlayerState {
        self.engine.state()
    }
    pub fn clock(&self) -> Clock {
        self.engine.clock()
    }
    pub fn send(&self, c: Command) {
        let _ = self.order(c);
    }
    /// En una jam, lo que cambia la música para todos se le pide a ella.
    pub fn order(&self, c: Command) -> Result<()> {
        let leader = self.leader.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|_| c.for_everyone());
        match leader {
            Some(l) => l.order(c),
            None => {
                self.engine.send(c);
                Ok(())
            }
        }
    }
    /// Entra en una jam. Desde aquí la música llega con `share`.
    pub fn follow(&self, l: Arc<dyn Leader>) {
        *self.leader.lock().unwrap_or_else(|e| e.into_inner()) = Some(l);
    }
    pub fn share(&self, s: Shared) {
        self.engine.send(Command::Share(s));
    }
    /// Sale de ella: vuelve la cola propia.
    pub fn unfollow(&self) {
        *self.leader.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.engine.send(Command::Unshare);
    }
    pub fn songs_by_id(&self, ids: &[i64]) -> Result<HashMap<i64, Song>> {
        self.lib.songs_by_id(ids.iter().copied()).map_err(Into::into)
    }
    pub fn play(&self, songs: Vec<i64>, start: Option<usize>) {
        self.send(Command::Play { songs, start, from: None });
    }
    /// Una canción suelta. Si está puesto `autoplay`, detrás va música parecida.
    pub fn play_track(&self, t: &Track) -> Result<i64> {
        let id = self.lib.upsert(t)?;
        self.order(Command::Play { songs: vec![id], start: Some(0), from: None })?;
        Ok(id)
    }
    pub fn enqueue(&self, songs: Vec<i64>, next: bool) -> Result<()> {
        self.order(if next { Command::PlayNext(songs) } else { Command::Append(songs) })
    }
    pub fn set_repeat(&self, r: Repeat) {
        self.send(Command::Repeat(r));
    }
    pub fn devices(&self) -> Vec<Device> {
        self.engine.devices()
    }
    pub fn queue(&self) -> QueueView {
        let (q, searching) = self.engine.queue();
        let songs = self.lib.songs_by_id(q.items().iter().map(|i| i.song)).unwrap_or_default();
        // La misma canción puede estar varias veces.
        let items: Vec<QueueSong> = q
            .items()
            .iter()
            .filter_map(|i| Some(QueueSong { uid: i.uid, song: songs.get(&i.song)?.clone(), auto: i.auto }))
            .collect();
        let now = q.current().map(|c| c.uid);
        QueueView { index: items.iter().position(|i| Some(i.uid) == now), items, searching }
    }

    // ---- biblioteca ----

    pub fn songs(&self, text: &str, liked: bool, limit: u32, offset: u32) -> Result<Vec<Song>> {
        self.lib.songs(text, liked, limit, offset).map_err(Into::into)
    }
    pub fn song(&self, id: i64) -> Result<Option<Song>> {
        self.lib.song(id).map_err(Into::into)
    }
    pub fn like(&self, id: i64, on: bool) -> Result<()> {
        self.lib.like(id, on)?;
        self.song_changed(id);
        Ok(())
    }
    pub fn save(&self, id: i64, on: bool) -> Result<()> {
        self.lib.save(id, on)?;
        self.song_changed(id);
        Ok(())
    }
    /// `field`: `title`, `artists` o `album`. Vacío quita la corrección.
    pub fn correct(&self, id: i64, field: &str, value: &str) -> Result<()> {
        self.lib.correct(id, field, value)?;
        self.song_changed(id);
        Ok(())
    }
    fn song_changed(&self, id: i64) {
        self.send(Command::Refresh(id));
        self.changed();
    }
    pub fn recent(&self, limit: u32) -> Result<Vec<Song>> {
        self.lib.recent(limit).map_err(Into::into)
    }
    pub fn clear_history(&self) -> Result<()> {
        self.lib.clear_history()?;
        self.home.forget()?;
        self.changed();
        Ok(())
    }
    /// Portada que está en el disco: la de una descarga o la incrustada en un archivo propio.
    pub fn file_cover(&self, song: i64) -> Option<(Vec<u8>, String)> {
        cover_on_disk(&self.lib, &self.downloads, song)
    }

    // ---- listas ----

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        self.lib.playlists().map_err(Into::into)
    }
    pub fn playlist(&self, id: i64) -> Result<Vec<PlaylistEntry>> {
        self.lib.playlist(id).map_err(Into::into)
    }
    pub fn create_playlist(&self, name: &str) -> Result<i64> {
        let id = self.lib.create_playlist(name, None)?;
        self.changed();
        Ok(id)
    }
    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<()> {
        self.lib.rename_playlist(id, name)?;
        self.changed();
        Ok(())
    }
    pub fn delete_playlist(&self, id: i64) -> Result<()> {
        self.lib.delete_playlist(id)?;
        self.changed();
        Ok(())
    }
    pub fn add_to_playlist(&self, id: i64, songs: &[i64]) -> Result<()> {
        self.lib.add_to_playlist(id, songs)?;
        self.changed();
        Ok(())
    }
    pub fn remove_from_playlist(&self, item: i64) -> Result<()> {
        self.lib.remove_from_playlist(item)?;
        self.changed();
        Ok(())
    }
    pub fn move_in_playlist(&self, item: i64, to: usize) -> Result<()> {
        self.lib.move_in_playlist(item, to)?;
        self.changed();
        Ok(())
    }

    // ---- importar ----

    /// Archivo CSV, JSON de Spotify, M3U o texto. Las canciones se buscan después, en segundo plano.
    pub fn import_file(&self, name: &str, bytes: &[u8]) -> Result<Vec<Imported>> {
        let lists = parse_file(name, bytes).map_err(|e| bad(e.0))?;
        let mut out = Vec::new();
        for l in lists {
            out.push(self.queue_list(l, None)?);
        }
        self.importer.wake();
        self.changed();
        Ok(out)
    }
    fn queue_list(&self, l: ParsedList, link: Option<&str>) -> Result<Imported> {
        let id = self.lib.create_playlist(&l.name, link)?;
        self.lib.queue_import(id, &l.entries)?;
        Ok(Imported { playlist: id, name: l.name, total: l.entries.len(), skipped: l.skipped, capped: false })
    }

    /// Lista pública de YouTube, YouTube Music o Spotify. De Spotify solo vienen los nombres: se buscan después, como las
    /// de un archivo. De YouTube no hay nada que buscar: ya dice qué vídeo es cada una.
    pub fn import_link(&self, link: &str) -> Result<Imported> {
        if spotify::is_link(link) {
            let l = spotify::read(&*self.http, link)?;
            let capped = l.entries.len() + l.skipped >= spotify::SHOWN;
            let out = Imported { capped, ..self.queue_list(l, Some(link))? };
            self.importer.wake();
            self.changed();
            return Ok(out);
        }
        let Some(list) = playlist_id(link) else {
            return Err(bad("ese enlace no es de una lista de YouTube ni de Spotify"));
        };
        let p = self.catalog.playlist(&list)?;
        let songs = self.remember(&p.tracks)?;
        let id = self.lib.create_playlist(&p.title, Some(link))?;
        self.lib.add_to_playlist(id, &songs)?;
        self.changed();
        Ok(Imported { playlist: id, name: p.title, total: songs.len(), skipped: p.unavailable, capped: false })
    }

    pub fn import_progress(&self, playlist: i64) -> Result<Option<ImportProgress>> {
        self.lib.import_progress(playlist).map_err(Into::into)
    }
    /// Busca otra vez las dudosas y las que no aparecieron. Devuelve cuántas.
    pub fn retry_import(&self, playlist: i64) -> Result<usize> {
        let from = self.lib.playlist_origin(playlist)?.filter(|o| spotify::is_link(o));
        // Si su página no contesta, se busca con lo que ya se sabía.
        let fresh = from.and_then(|o| spotify::read(&*self.http, &o).ok()).map(|l| l.entries).unwrap_or_default();
        let n = self.lib.retry_import(playlist, &fresh)?;
        self.importer.wake();
        (self.emit)(Event::Import { playlist });
        Ok(n)
    }
    pub fn cancel_import(&self, playlist: i64) -> Result<()> {
        self.lib.cancel_import(playlist)?;
        (self.emit)(Event::Import { playlist });
        Ok(())
    }
    pub fn review(&self) -> Result<Vec<ReviewItem>> {
        self.lib.review().map_err(Into::into)
    }
    /// La canción buena para una dudosa: una candidata u otra que se haya buscado aparte.
    pub fn accept_review(&self, item: i64, track: &Track) -> Result<()> {
        self.lib.accept_import(item, track)?;
        self.changed();
        Ok(())
    }
    pub fn dismiss_review(&self, item: i64) -> Result<()> {
        self.lib.dismiss_import(item)?;
        self.changed();
        Ok(())
    }

    // ---- descargas ----

    pub fn downloads(&self) -> Result<DownloadsView> {
        self.downloads.view()
    }
    /// Apunta canciones para escuchar sin conexión. Si no caben, no apunta ninguna salvo con `force`.
    pub fn download(&self, songs: &[i64], force: bool) -> Result<Asked> {
        self.downloads.ask(songs, force)
    }
    pub fn pause_downloads(&self, on: bool) -> Result<()> {
        self.downloads.pause(on)
    }
    pub fn cancel_downloads(&self, songs: Option<&[i64]>) -> Result<()> {
        self.downloads.cancel(songs)
    }
    pub fn delete_downloads(&self, songs: &[i64]) -> Result<()> {
        self.downloads.delete(songs)?;
        for s in songs {
            self.send(Command::Refresh(*s));
        }
        self.changed();
        Ok(())
    }

    // ---- archivos propios ----

    pub fn folders(&self) -> Vec<String> {
        self.lib.setting("folders").unwrap_or_default()
    }
    pub fn add_folder(&self, dir: &str) -> Result<ScanResult> {
        let path = Path::new(dir);
        if !path.is_dir() {
            return Err(bad(format!("no existe la carpeta {dir}")));
        }
        let mut f = self.folders();
        if !f.iter().any(|x| x == dir) {
            f.push(dir.into());
            self.lib.set_setting("folders", &f)?;
        }
        let _one = self.scanning.lock().unwrap_or_else(|e| e.into_inner());
        let r = self.lib.scan(path, &mut |_, _| {})?;
        self.changed();
        Ok(r)
    }
    pub fn remove_folder(&self, dir: &str) -> Result<()> {
        let mut f = self.folders();
        f.retain(|x| x != dir);
        self.lib.set_setting("folders", &f)?;
        self.lib.forget_folder(Path::new(dir))?;
        self.changed();
        Ok(())
    }
    /// Pone al día todas las carpetas, sin hacer esperar.
    pub fn scan_all(&self, after: Duration) {
        let folders = self.folders();
        if folders.is_empty() {
            return;
        }
        let (lib, emit, one) = (self.lib.clone(), self.emit.clone(), self.scanning.clone());
        let _ = std::thread::Builder::new().name("carpetas".into()).spawn(move || {
            std::thread::sleep(after);
            let _one = one.lock().unwrap_or_else(|e| e.into_inner());
            for f in folders {
                if let Ok(r) = lib.scan(Path::new(&f), &mut |_, _| {})
                    && r.added + r.updated + r.removed > 0
                {
                    emit(Event::Library);
                }
            }
        });
    }

    // ---- letras ----

    pub fn lyrics(&self, song: i64) -> Result<LyricsView> {
        self.words.get(song)
    }
    pub fn ear(&self) -> EarView {
        self.ear.get().map(Ear::view).unwrap_or_default()
    }
    pub fn set_ear(&self, on: bool) -> Result<EarView> {
        let e = self.ear.get().ok_or_else(|| bad("este ordenador no puede escuchar las canciones"))?;
        e.set(on)?;
        Ok(e.view())
    }
    pub fn set_ear_fine(&self, on: bool) -> Result<EarView> {
        let e = self.ear.get().ok_or_else(|| bad("este ordenador no puede escuchar las canciones"))?;
        e.set_fine(on)?;
        Ok(e.view())
    }
    pub fn forget_ear_fine(&self) -> Result<EarView> {
        let e = self.ear.get().ok_or_else(|| bad("este ordenador no puede escuchar las canciones"))?;
        e.forget_fine()?;
        Ok(e.view())
    }
    pub fn lyrics_options(&self, song: i64, title: Option<&str>, artist: Option<&str>) -> Result<Vec<Candidate>> {
        self.words.options(song, title, artist)
    }
    pub fn choose_lyrics(&self, song: i64, c: &Candidate) -> Result<LyricsView> {
        self.words.choose(song, c)
    }
    pub fn lyrics_text(&self, song: i64) -> Result<String> {
        self.words.text(song)
    }
    pub fn write_lyrics(&self, song: i64, text: &str) -> Result<LyricsView> {
        self.words.write(song, text)
    }
    pub fn reset_lyrics(&self, song: i64) -> Result<LyricsView> {
        self.words.reset(song)
    }
    pub fn lyrics_offset(&self, song: i64, ms: i32) -> Result<()> {
        self.words.offset(song, ms)
    }
    pub fn fix_reading(&self, song: i64, text: &str, reading: &str) -> Result<LyricsView> {
        self.words.fix_reading(song, text, reading)
    }
    /// Retraso propio de un dispositivo (unos auriculares Bluetooth, por ejemplo), en milisegundos.
    pub fn device_delay(&self, device: Option<&str>) -> i32 {
        self.lib.setting(&format!("delay:{}", device.unwrap_or("auto"))).unwrap_or(0)
    }
    pub fn set_device_delay(&self, device: Option<&str>, ms: i32) -> Result<()> {
        self.lib.set_setting(&format!("delay:{}", device.unwrap_or("auto")), &ms.clamp(-5000, 5000)).map_err(Into::into)
    }

    // ---- ecualizador ----

    pub fn equalizer(&self) -> &Equalizer {
        &self.equalizer
    }

    // ---- cómo suena ----

    /// Qué lleva lo que suena, cómo sale y si Windows le pone sonido espacial. Solo lo comprobado.
    pub fn sound(&self) -> SoundView {
        let p = self.engine.state();
        let device = p.device.filter(|_| !p.device_missing);
        SoundView { playing: self.engine.sound(), spatial: spatial(device.as_deref()) }
    }

    // ---- ajustes ----

    pub fn settings(&self) -> Settings {
        self.lib.setting("settings").unwrap_or_default()
    }
    pub fn set_settings(&self, s: &Settings) -> Result<()> {
        let max_volume = if s.max_volume.is_finite() { s.max_volume.clamp(0.1, 1.0) } else { MAX_VOLUME };
        let s = Settings { cache_mb: s.cache_mb.clamp(100, 100_000), max_volume, ..s.clone() };
        self.cache.set_limit(u64::from(s.cache_mb) << 20);
        let before = self.settings();
        self.lib.set_setting("settings", &s)?;
        if s.autoplay != before.autoplay {
            self.send(Command::Autoplay(s.autoplay));
        }
        self.engine.direct(s.atmos_direct);
        self.engine.surround(s.surround);
        self.engine.ceiling(s.max_volume);
        self.engine.even(s.even);
        if s.discord != before.discord {
            // Quien lo enseña mira el ajuste con cada aviso: así se entera ya.
            (self.emit)(Event::Player { state: Box::new(self.player()) });
        }
        Ok(())
    }
    pub fn clear_cache(&self) {
        self.cache.clear();
    }
    pub fn info(&self) -> Info {
        Info {
            version: env!("CARGO_PKG_VERSION"),
            ytdlp: (self.tool_version)().map_err(|e| e.to_string()),
            audio: self.audio.clone(),
            cache_bytes: self.cache.used_bytes(),
            blocked_s: self.gate.blocked_for().map(|d| d.as_secs() + 1),
            library: self.opened,
        }
    }
}

/// Hilo que busca la letra de lo que va sonando. Si se salta deprisa, solo la última.
fn cover_on_disk(lib: &Library, downloads: &Downloads, song: i64) -> Option<(Vec<u8>, String)> {
    if let Some(c) = downloads.cover(song) {
        return Some(c);
    }
    let s = lib.song(song).ok()??;
    s.sources.iter().filter(|s| s.source == "local").find_map(|s| files::cover(Path::new(&s.id)))
}

fn prefetch_lyrics(lib: Arc<Library>, words: Arc<Words>, emit: Arc<dyn Fn(Event) + Send + Sync>) -> Sender<i64> {
    let (tx, rx) = channel::<i64>();
    let _ = std::thread::Builder::new().name("letras".into()).spawn(move || {
        while let Ok(mut song) = rx.recv() {
            while let Ok(s) = rx.recv_timeout(Duration::from_secs(1)) {
                song = s;
            }
            let on = lib.setting::<Settings>("settings").unwrap_or_default().prefetch_lyrics;
            if on && words.missing(song) && words.get(song).is_ok() {
                emit(Event::Lyrics { song });
            }
        }
    });
    tx
}
