//! La pantalla de Inicio: se contesta con lo guardado y, si toca, se renuevan las sugerencias por detrás.

use crate::{
    event::Event,
    groups::{self, Group, Stock},
    radio::of_song,
};
use mp_core::{ErrorKind, SourceError, Track, matching::parse_title, text::fold};
use mp_library::{
    Library, Song,
    home::{Heard, Searched, track_key},
};
use mp_sources::Catalog;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const KEY: &str = "suggestions";
/// Tres veces al día como mucho.
const EVERY: i64 = 8 * 3600;
/// Mientras hay pocos datos se renueva antes, solo si hay canciones nuevas de las que partir.
const EARLY: i64 = 3600;
const RETRY: Duration = Duration::from_secs(15 * 60);
/// Canciones de las que se parte cada vez: una petición por cada una.
const SEEDS: usize = 6;
/// Páginas de artista que se miran cada vez: de los suyos y de los nuevos.
const OWN_ARTISTS: usize = 5;
const NEW_ARTISTS: usize = 10;
const TOTAL: usize = 60;
/// Con menos que esto se completa con lo más escuchado.
const LOW: usize = 15;
/// Cambia cuando cambia lo que se prepara: lo guardado por una versión anterior se renueva.
const VERSION: u32 = 2;
const PER_ARTIST: usize = 2;
/// Cuántas de las ya sugeridas se recuerdan para no repetirlas.
const REMEMBER: usize = 300;

/// La canción por la que se sugiere otra.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Because {
    pub id: i64,
    pub title: String,
    pub artist: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub track: Track,
    /// `None`: es de lo más escuchado, porque aún no hay de qué partir.
    pub because: Option<Because>,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Saved {
    at: i64,
    seeds: Vec<i64>,
    items: Vec<Suggestion>,
    /// Nombres de las últimas sugeridas, las más nuevas al final.
    shown: Vec<String>,
    #[serde(default)]
    version: u32,
    /// Artistas suyos mirados la última vez: la próxima, otros.
    #[serde(default)]
    artists: Vec<String>,
    #[serde(default)]
    stock: Stock,
}

#[derive(Clone, Debug, Serialize)]
pub struct HomeView {
    pub searches: Vec<Searched>,
    pub heard: Vec<Heard>,
    /// Lo que más ha puesto en el último mes.
    pub most_heard: Vec<Song>,
    pub suggestions: Vec<Suggestion>,
    /// Todo lo recomendado, repartido en filas y en orden.
    pub groups: Vec<Group>,
    /// Cuándo se hicieron las sugerencias (Unix, en segundos).
    pub suggested_at: Option<i64>,
    /// Se están renovando: al acabar llega el evento `home`.
    pub refreshing: bool,
}

struct Inner {
    lib: Arc<Library>,
    catalog: Arc<dyn Catalog>,
    emit: Arc<dyn Fn(Event) + Send + Sync>,
    busy: AtomicBool,
    failed: Mutex<Option<Instant>>,
}

pub struct Home(Arc<Inner>);

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

impl Home {
    pub fn new(lib: Arc<Library>, catalog: Arc<dyn Catalog>, emit: Arc<dyn Fn(Event) + Send + Sync>) -> Self {
        Self(Arc::new(Inner { lib, catalog, emit, busy: AtomicBool::new(false), failed: Mutex::new(None) }))
    }

    /// Nunca espera a la red.
    pub fn view(&self) -> Result<HomeView, SourceError> {
        let me = &self.0;
        let saved: Saved = me.lib.setting(KEY).unwrap_or_default();
        self.refresh_if_due(&saved)?;
        let mut suggestions = saved.items;
        // Lo que ya ha escuchado o guardado desde entonces deja de ser nuevo.
        suggestions.retain(|s| !me.lib.knows_video(&s.track.source.id).unwrap_or(false));
        for s in &mut suggestions {
            s.color = s.track.cover.as_deref().and_then(|c| me.lib.color(c).ok().flatten());
        }
        let groups = groups::groups(&me.lib, saved.stock, &suggestions, me.lib.forgotten(14, 16)?);
        Ok(HomeView {
            groups,
            searches: me.lib.searches(12)?,
            heard: me.lib.heard(20)?,
            most_heard: me.lib.most_heard(30, 12)?,
            suggested_at: (saved.at > 0).then_some(saved.at),
            refreshing: me.busy.load(Ordering::SeqCst),
            suggestions,
        })
    }

    /// Olvida las sugerencias: salen de lo escuchado, y eso se acaba de borrar.
    pub fn forget(&self) -> Result<(), SourceError> {
        self.0.lib.set_setting(KEY, &Saved::default()).map_err(Into::into)
    }

    fn refresh_if_due(&self, saved: &Saved) -> Result<(), SourceError> {
        let me = &self.0;
        // Un reloj atrasado no deja las sugerencias congeladas.
        let age = now() - saved.at;
        let due = saved.version != VERSION
            || !(0..EVERY).contains(&age)
            || (age >= EARLY && saved.seeds.len() < SEEDS && me.lib.seeds(SEEDS as u32)?.len() > saved.seeds.len());
        let waiting = me.failed.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < RETRY);
        if !due || waiting || me.busy.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let (me, saved) = (me.clone(), saved.clone());
        let start = std::thread::Builder::new().name("sugerencias".into());
        let inner = self.0.clone();
        if start
            .spawn(move || {
                let ok = me.refresh(&saved).is_ok();
                *me.failed.lock().unwrap_or_else(|e| e.into_inner()) = (!ok).then(Instant::now);
                me.busy.store(false, Ordering::SeqCst);
                // También si ha fallado: la pantalla deja de decir que se renueva.
                (me.emit)(Event::Home);
            })
            .is_err()
        {
            inner.busy.store(false, Ordering::SeqCst);
        }
        Ok(())
    }
}

impl Inner {
    fn refresh(&self, old: &Saved) -> Result<(), SourceError> {
        // Se turnan: primero las que no se usaron la última vez.
        let mut seeds = self.lib.seeds(SEEDS as u32 * 4)?;
        seeds.sort_by_key(|s| old.seeds.contains(&s.id));
        // Cada una de un artista: si no, todo saldría del que más pone.
        let mut who = HashSet::new();
        let (one, rest): (Vec<_>, Vec<_>) = seeds.into_iter().partition(|s| who.insert(fold(of_song(s).1)));
        seeds = one.into_iter().chain(rest).collect();
        seeds.truncate(SEEDS);
        let mut groups: Vec<(Option<Because>, Vec<Track>)> = Vec::new();
        let mut used = Vec::new();
        let mut whole: Vec<(Song, Vec<Track>)> = Vec::new();
        for s in &seeds {
            let Some(video) = s.sources.iter().find(|x| x.source == "youtube") else { continue };
            match self.catalog.related(&video.id) {
                Ok(tracks) => {
                    let because = Because { id: s.id, title: s.title.clone(), artist: s.artist_line() };
                    whole.push((s.clone(), tracks.clone()));
                    groups.push((Some(because), tracks));
                    used.push(s.id);
                }
                Err(e) if e.kind == ErrorKind::Unavailable => used.push(s.id),
                Err(e) => return Err(e),
            }
        }
        let known = self.lib.known_names()?;
        for (_, tracks) in &mut groups {
            tracks.retain(|t| !self.lib.knows_video(&t.source.id).unwrap_or(false));
        }
        let shown: HashSet<String> = old.shown.iter().cloned().collect();
        let mut items = choose(&groups, &known, &shown, TOTAL);
        // Se recuerda un día, y sin ello el resto sirve igual.
        let popular = self.catalog.popular();
        if items.len() < LOW {
            // Con pocos datos se completa con lo más escuchado, sin fingir que viene de una canción suya.
            groups.push((None, popular.clone()?));
            items = choose(&groups, &known, &shown, TOTAL);
        }
        if items.is_empty() {
            return Err(SourceError::new(ErrorKind::Transient, "no hay sugerencias"));
        }
        let mut shown = old.shown.clone();
        shown.extend(items.iter().map(|s| track_key(&s.track)));
        shown.drain(..shown.len().saturating_sub(REMEMBER));
        let own = self.lib.seeds(40)?;
        // Lo de los artistas tarda más: mientras, se queda lo de la otra vez.
        let stock = Stock { mixes: groups::mixes(&whole, &own), popular: popular.unwrap_or_default(), ..old.stock.clone() };
        // Si se cierra la app a medias, dentro de una hora se sigue.
        let at = now() - EVERY + EARLY;
        let mut new = Saved { at, seeds: used, items, shown, version: VERSION, artists: old.artists.clone(), stock };
        self.lib.set_setting(KEY, &new)?;
        (self.emit)(Event::Home);

        if self.artists(&mut new, &whole, &known).is_ok() {
            self.update(&new, now())?;
        }
        Ok(())
    }

    /// Guarda lo que va llegando, salvo que mientras tanto se haya borrado el historial y con él las sugerencias.
    fn update(&self, new: &Saved, at: i64) -> Result<(), SourceError> {
        if self.lib.setting::<Saved>(KEY).is_some_and(|s| s.at == new.at && s.seeds == new.seeds) {
            self.lib.set_setting(KEY, &Saved { at, ..new.clone() })?;
            (self.emit)(Event::Home);
        }
        Ok(())
    }

    /// Los artistas nuevos y los discos y canciones de los suyos.
    fn artists(&self, new: &mut Saved, from: &[(Song, Vec<Track>)], known: &HashSet<String>) -> Result<(), SourceError> {
        let page = |id: &str| match self.catalog.artist(id) {
            Err(e) if e.kind.retryable() => Err(e),
            r => Ok(r.ok()),
        };
        let mine = self.lib.top_artists()?;
        let names: HashSet<String> = mine.iter().map(|a| fold(&a.name)).collect();
        let mut ids: Vec<String> = mine.into_iter().filter_map(|a| a.id).take(OWN_ARTISTS * 3).collect();
        ids.sort_by_key(|i| new.artists.contains(i));
        ids.truncate(OWN_ARTISTS);
        let own = ids.iter().filter_map(|i| page(i).transpose()).collect::<Result<Vec<_>, _>>()?;
        if !own.is_empty() {
            (new.stock.albums, new.stock.from_artists) = (groups::albums(&own, 4), groups::songs(&own, known));
        }
        new.artists = ids;
        self.update(new, new.at)?;

        let lists = from.iter().map(|f| &f.1[..]).chain([&new.stock.popular[..]]);
        let ids = groups::new_artists(lists, &names);
        let found = ids.iter().take(NEW_ARTISTS).filter_map(|i| page(i).transpose()).collect::<Result<Vec<_>, _>>()?;
        if !found.is_empty() {
            new.stock.new_albums = groups::albums(&found, 2);
            new.stock.artists = found.into_iter().map(|p| p.artist).collect();
        }
        Ok(())
    }
}

/// Reparte entre los grupos por turnos, sin repetir canciones ni abusar de un artista. Lo ya sugerido otras veces
/// solo vuelve si falta material.
fn choose(
    groups: &[(Option<Because>, Vec<Track>)],
    known: &HashSet<String>,
    shown: &HashSet<String>,
    total: usize,
) -> Vec<Suggestion> {
    let mut lists: Vec<(Option<&Because>, Vec<(String, &Track)>)> = groups
        .iter()
        .map(|(b, tracks)| {
            let mut v: Vec<_> = tracks
                .iter()
                // Directos, remixes y versiones no son canciones nuevas.
                .filter(|t| parse_title(&t.title).tags.is_empty())
                .map(|t| (track_key(t), t))
                .filter(|(k, _)| !known.contains(k))
                .collect();
            // La canción antes que su videoclip; por lo demás, el orden de YouTube.
            v.sort_by_key(|(_, t)| t.video);
            (b.as_ref(), v)
        })
        .collect();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut artists: HashMap<String, usize> = HashMap::new();
    for again in [false, true] {
        let goal = if again { total / 2 } else { total };
        let mut at = vec![0; lists.len()];
        let mut moved = true;
        while moved && out.len() < goal {
            moved = false;
            for ((because, tracks), at) in lists.iter_mut().zip(&mut at) {
                while let Some((key, t)) = tracks.get(*at) {
                    *at += 1;
                    let artist = key.split('\n').nth(1).unwrap_or_default();
                    let n = artists.entry(artist.into()).or_default();
                    if (!again && shown.contains(key)) || *n >= PER_ARTIST || !seen.insert(key.clone()) {
                        continue;
                    }
                    *n += 1;
                    moved = true;
                    out.push(Suggestion { track: (*t).clone(), because: because.cloned(), color: None });
                    break;
                }
                if out.len() >= goal {
                    break;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mp_core::{ArtistRef, SourceRef};

    fn t(title: &str, artist: &str) -> Track {
        Track {
            title: title.into(),
            artists: vec![ArtistRef { name: artist.into(), id: None }],
            album: None,
            duration_ms: None,
            isrc: None,
            cover: None,
            source: SourceRef::youtube(&format!("{title}{artist}")),
            video: false,
        }
    }
    fn because(id: i64) -> Option<Because> {
        Some(Because { id, title: format!("s{id}"), artist: "x".into() })
    }
    fn titles(v: &[Suggestion]) -> Vec<&str> {
        v.iter().map(|s| s.track.title.as_str()).collect()
    }

    #[test]
    fn turns_versions_and_repeats() {
        let mut clip = t("Uno", "A");
        clip.video = true;
        let groups = vec![
            (
                because(1),
                vec![
                    clip,
                    t("Uno", "A"),
                    t("Dos (Live)", "A"),
                    t("Dos Rmx", "E"),
                    t("Tres", "A"),
                    t("Cuatro", "A"),
                    t("Mía", "B"),
                ],
            ),
            (because(2), vec![t("UNO", "a"), t("Cinco", "C"), t("Seis", "D")]),
        ];
        let known = HashSet::from([track_key(&t("Mía (feat. Otro)", "B"))]);
        let v = choose(&groups, &known, &HashSet::new(), 30);
        // Ni el directo, ni la que ya tiene, ni «Uno» dos veces, ni una tercera de A.
        assert_eq!(titles(&v), ["Uno", "Cinco", "Tres", "Seis"]);
        assert!(!v[0].track.video);
        assert_eq!(v.iter().map(|s| s.because.as_ref().unwrap().id).collect::<Vec<_>>(), [1, 2, 1, 2]);
    }

    #[test]
    fn already_suggested_only_if_there_is_nothing_else() {
        let all: Vec<Track> = (0..20).map(|i| t(&format!("n{i}"), &format!("a{i}"))).collect();
        let shown: HashSet<String> = all[..10].iter().map(track_key).collect();
        let groups = vec![(because(1), all)];
        assert_eq!(titles(&choose(&groups, &HashSet::new(), &shown, 10))[0], "n10");
        let v = choose(&groups, &HashSet::new(), &shown, 30);
        assert_eq!((v.len(), titles(&v)[0], titles(&v)[10]), (15, "n10", "n0"));
    }
}
