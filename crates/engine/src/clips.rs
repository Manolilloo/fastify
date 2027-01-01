//! El videoclip de una canción, mudo, para la tarjeta del modo cine. Es un adorno: si algo falla, no hay clip y ya está.

use mp_core::{
    ErrorKind, SourceError, Track,
    matching::{Wanted, rank},
};
use mp_library::{Library, Song};
use mp_sources::{
    Catalog, Resolver, SearchKind,
    http::{Http, Request},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Clip {
    /// Caduca: ni se guarda en disco ni sale de aquí.
    #[serde(skip)]
    pub url: String,
    pub duration_ms: Option<u32>,
    /// Va a la vez que la canción, segundo a segundo.
    pub synced: bool,
}

/// Un trozo de la imagen, para el reproductor de la ventana.
pub struct ClipPart {
    pub from: u64,
    pub total: u64,
    pub kind: String,
    pub bytes: Vec<u8>,
}
/// Unos ocho segundos. YouTube no da el vídeo entero de una vez, y el reproductor pide el siguiente trozo cuando le hace falta.
const PART: u64 = 1 << 20;

/// Lo que se da por bueno un enlace. Duran unas seis horas.
const FRESH: Duration = Duration::from_secs(3600);
const KEEP: usize = 24;
/// Enlaces que se piden para un mismo trozo. El vídeo es un adorno: no merece insistir más.
const TRIES: u32 = 4;
const DAY: i64 = 24 * 3600;
/// Más diferencia que esta ya es otro montaje.
const SAME_CUT: u32 = 1500;

pub struct Clips {
    lib: Arc<Library>,
    http: Arc<dyn Http>,
    catalog: Arc<dyn Catalog>,
    resolver: Arc<dyn Resolver>,
    open: Mutex<HashMap<String, (Instant, Clip)>>,
}

impl Clips {
    pub fn new(lib: Arc<Library>, http: Arc<dyn Http>, catalog: Arc<dyn Catalog>, resolver: Arc<dyn Resolver>) -> Self {
        Self { lib, http, catalog, resolver, open: Mutex::default() }
    }

    /// Lo que hay a partir de ese byte.
    pub fn part(&self, song: &Song, from: u64) -> Result<Option<ClipPart>, SourceError> {
        let range = format!("bytes={from}-{}", from.saturating_add(PART - 1));
        let mut refused = 0;
        loop {
            let Some(clip) = self.of(song)? else { return Ok(None) };
            let r = self.http.open(&Request::get(&clip.url).timeout(Duration::from_secs(30)).header("Range", range.clone()))?;
            let total = r.header("Content-Range").and_then(|h| h.rsplit('/').next()?.parse().ok());
            if let Some(total) = total.filter(|_| r.status == 206) {
                let kind = r.header("Content-Type").unwrap_or("video/webm").to_string();
                return Ok(Some(ClipPart { from, total, kind, bytes: r.bytes()? }));
            }
            // Caducado o capado: se pide otro.
            self.open.lock().unwrap_or_else(|e| e.into_inner()).retain(|_, c| c.1.url != clip.url);
            refused += 1;
            if !matches!(r.status, 403 | 410) || refused >= TRIES {
                return Err(SourceError::new(ErrorKind::Transient, format!("el vídeo ha respondido {}", r.status)));
            }
        }
    }

    pub fn of(&self, song: &Song) -> Result<Option<Clip>, SourceError> {
        let Some(own) = song.sources.iter().find(|s| s.source == "youtube").map(|s| s.id.as_str()) else { return Ok(None) };
        let lock = || self.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, c)) = lock().get(own).filter(|c| c.0.elapsed() < FRESH) {
            return Ok(Some(c.clone()));
        }
        let video = if song.video { Some(own.to_string()) } else { self.find(own, song)? };
        let Some(video) = video else { return Ok(None) };
        let p = self.resolver.resolve(&video)?;
        let near = |a: u32, b: u32| a.abs_diff(b) <= SAME_CUT;
        let synced = video == own || song.duration_ms.zip(p.duration_ms).is_some_and(|(a, b)| near(a, b));
        let clip = Clip { url: p.url, duration_ms: p.duration_ms, synced };
        let mut open = lock();
        open.retain(|_, c| c.0.elapsed() < FRESH);
        if open.len() < KEEP {
            open.insert(own.into(), (Instant::now(), clip.clone()));
        }
        Ok(Some(clip))
    }

    /// Cuál es su videoclip. Lo que se averigua se recuerda, también que no hay.
    fn find(&self, own: &str, song: &Song) -> Result<Option<String>, SourceError> {
        let key = format!("clip:{own}");
        if let Some((v, age)) = self.lib.page::<Option<String>>(&key)
            && age < if v.is_some() { 60 * DAY } else { 7 * DAY }
        {
            return Ok(v);
        }
        let want = Wanted {
            title: song.title.clone(),
            artists: song.artists.iter().map(|a| a.name.clone()).collect(),
            ..Default::default()
        };
        // La página del artista suele estar ya guardada y trae los suyos.
        let from_artist = match song.artists.first().and_then(|a| a.id.as_deref()) {
            Some(id) => choose(&want, song, &self.catalog.artist(id)?.videos),
            None => None,
        };
        let found = match from_artist {
            Some(v) => Some(v),
            None => {
                let by = song.artists.first().map(|a| a.name.as_str()).unwrap_or_default();
                choose(&want, song, &self.catalog.search(&format!("{} {by}", song.title), SearchKind::Videos)?.tracks)
            }
        };
        self.lib.keep_page(&key, &found)?;
        Ok(found)
    }
}

/// Solo vale el que ha subido el propio artista: los demás pueden ser cualquier cosa. De varios, el que dure lo más parecido.
fn choose(want: &Wanted, song: &Song, videos: &[Track]) -> Option<String> {
    let far = |t: &Track| song.duration_ms.zip(t.duration_ms).map_or(0, |(a, b)| a.abs_diff(b));
    let good = rank(want, videos).into_iter().filter(|(_, m)| m.clip).map(|(t, _)| t);
    good.min_by_key(|t| far(t)).map(|t| t.source.id.clone())
}
