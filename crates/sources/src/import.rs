//! Leer listas exportadas de otros sitios y encontrar cada canción en el catálogo.

use crate::{Catalog, SearchKind, youtube};
use mp_core::{
    SourceError, SourceRef, Track,
    matching::{Match, Verdict, Wanted, compare, parse_title, rank, split_artists},
    text::{fold, similarity},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, sync::Mutex};

/// Una canción tal como venía en el archivo.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub wanted: Wanted,
    /// Ya sabemos cuál es: un enlace de YouTube o un archivo del disco.
    #[serde(default)]
    pub direct: Option<SourceRef>,
    /// Su número en Spotify, para preguntar en qué disco está si no aparece a la primera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spotify: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ParsedList {
    pub name: String,
    pub entries: Vec<Entry>,
    /// Filas que no se han podido leer.
    pub skipped: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportError(pub String);

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ImportError {}

/// Lee un archivo de lista mirando su contenido, no solo su extensión.
pub fn parse_file(name: &str, bytes: &[u8]) -> Result<Vec<ParsedList>, ImportError> {
    let text = decode(bytes);
    let stem = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let stem = stem.rsplit_once('.').map_or(stem, |(s, _)| s).to_string();
    let head = text.trim_start();
    if head.is_empty() {
        return Err(ImportError("el archivo está vacío".into()));
    }
    let lists = if head.starts_with('{') || head.starts_with('[') {
        parse_spotify_json(head, &stem)?
    } else if head.starts_with("#EXTM3U")
        || head.contains("#EXTINF")
        || name.to_lowercase().ends_with(".m3u")
        || name.to_lowercase().ends_with(".m3u8")
    {
        vec![parse_m3u(&text, stem)]
    } else if let Some(l) = parse_csv(&text, &stem)? {
        l
    } else {
        vec![parse_lines(&text, stem)]
    };
    if lists.iter().all(|l| l.entries.is_empty()) {
        return Err(ImportError("no se ha encontrado ninguna canción en el archivo".into()));
    }
    Ok(lists)
}

/// UTF-8, UTF-16 con marca o, si no cuadra, la codificación antigua de Windows en Europa occidental.
fn decode(b: &[u8]) -> String {
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| {
        String::from_utf16_lossy(&b[2..].chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>())
    };
    match b {
        [0xFF, 0xFE, ..] => wide(b, u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(b, u16::from_be_bytes),
        _ => match std::str::from_utf8(b) {
            Ok(s) => s.trim_start_matches('\u{FEFF}').to_string(),
            Err(_) => b.iter().map(|&c| cp1252(c)).collect(),
        },
    }
}

fn cp1252(c: u8) -> char {
    match c {
        0x80 => '€',
        0x85 => '…',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x96 => '–',
        0x97 => '—',
        _ => c as char,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Col {
    Title,
    Artist,
    Album,
    DurationMs,
    Duration,
    Isrc,
    Playlist,
    Kind,
}

fn column(h: &str) -> Option<Col> {
    let h = fold(h);
    Some(match h.as_str() {
        "track name"
        | "title"
        | "track"
        | "song"
        | "song name"
        | "name"
        | "titulo"
        | "cancion"
        | "nombre"
        | "pista"
        | "nombre de la cancion"
        | "nombre de la pista"
        | "track title" => Col::Title,
        "artist name s"
        | "artist name"
        | "artist"
        | "artists"
        | "artist names"
        | "artista"
        | "artistas"
        | "nombre s del artista"
        | "nombre del artista" => Col::Artist,
        "album name" | "album" | "disco" | "nombre del album" | "album title" => Col::Album,
        "duration ms" | "track duration ms" | "duracion ms" | "duracion de la pista ms" => Col::DurationMs,
        "duration" | "duracion" | "time" | "length" | "duration s" => Col::Duration,
        "isrc" => Col::Isrc,
        "playlist name" | "playlist" | "lista" | "nombre de la lista" => Col::Playlist,
        "type" | "tipo" => Col::Kind,
        _ => return None,
    })
}

fn parse_csv(text: &str, stem: &str) -> Result<Option<Vec<ParsedList>>, ImportError> {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
    let delim = [b',', b';', b'\t'].into_iter().max_by_key(|d| first.bytes().filter(|b| b == d).count()).unwrap_or(b',');
    let mut r = csv::ReaderBuilder::new().delimiter(delim).flexible(true).trim(csv::Trim::All).from_reader(text.as_bytes());
    let Ok(headers) = r.headers().cloned() else { return Ok(None) };
    let mut cols: HashMap<Col, usize> = HashMap::new();
    for (i, h) in headers.iter().enumerate() {
        if let Some(c) = column(h) {
            cols.entry(c).or_insert(i);
        }
    }
    if !cols.contains_key(&Col::Title) {
        return if headers.len() >= 3 {
            Err(ImportError("el CSV no tiene una columna de título reconocible".into()))
        } else {
            Ok(None)
        };
    }
    let mut lists: Vec<ParsedList> = Vec::new();
    for rec in r.records() {
        let Ok(rec) = rec else {
            if let Some(l) = lists.last_mut() {
                l.skipped += 1;
            }
            continue;
        };
        let get = |c: Col| cols.get(&c).and_then(|i| rec.get(*i)).map(str::trim).filter(|s| !s.is_empty());
        let list = get(Col::Playlist).unwrap_or(stem).to_string();
        let at = match lists.iter().position(|l| l.name == list) {
            Some(i) => i,
            None => {
                lists.push(ParsedList { name: list, ..Default::default() });
                lists.len() - 1
            }
        };
        if get(Col::Kind).is_some_and(|k| ["album", "artist"].contains(&k.to_lowercase().as_str())) {
            continue;
        }
        let Some(title) = get(Col::Title) else {
            lists[at].skipped += 1;
            continue;
        };
        let duration_ms = get(Col::DurationMs).and_then(|v| v.parse::<f64>().ok()).map(|v| v as u32).or_else(|| {
            let v = get(Col::Duration)?;
            youtube::parse_clock(v).or_else(|| {
                let n = v.parse::<f64>().ok()?;
                // Sin unidad: nadie mide una canción de 20 minutos en segundos ni una de 10 s en milisegundos.
                Some(if n > 10_000.0 { n as u32 } else { (n * 1000.0) as u32 })
            })
        });
        lists[at].entries.push(Entry {
            wanted: Wanted {
                title: title.into(),
                artists: get(Col::Artist).map(csv_artists).unwrap_or_default(),
                album: get(Col::Album).map(Into::into),
                duration_ms: duration_ms.filter(|d| *d > 0),
                isrc: get(Col::Isrc).map(|s| s.to_uppercase()),
                ..Default::default()
            },
            ..Default::default()
        });
    }
    Ok(Some(lists))
}

/// Exportify separa los artistas con coma o con punto y coma, pero hay nombres con coma: «Tyler, The Creator».
fn csv_artists(s: &str) -> Vec<String> {
    if s.contains(';') {
        return s.split(';').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
    }
    if s.contains(',') { std::iter::once(s.to_string()).chain(split_artists(s)).collect() } else { vec![s.to_string()] }
}

fn parse_spotify_json(text: &str, stem: &str) -> Result<Vec<ParsedList>, ImportError> {
    let v: Value = serde_json::from_str(text).map_err(|e| ImportError(format!("el JSON está dañado: {e}")))?;
    let s = |v: &Value, k: &str| v[k].as_str().map(str::to_string).filter(|s| !s.is_empty());
    let entry = |title: Option<String>, artist: Option<String>, album: Option<String>| {
        title.map(|title| Entry {
            wanted: Wanted { title, artists: artist.into_iter().collect(), album, ..Default::default() },
            ..Default::default()
        })
    };
    let mut out = Vec::new();
    for p in v["playlists"].as_array().into_iter().flatten() {
        let mut l = ParsedList { name: s(p, "name").unwrap_or_else(|| stem.into()), ..Default::default() };
        for i in p["items"].as_array().into_iter().flatten() {
            let t = &i["track"];
            match entry(s(t, "trackName"), s(t, "artistName"), s(t, "albumName")) {
                Some(e) => l.entries.push(e),
                None => l.skipped += 1,
            }
        }
        out.push(l);
    }
    if let Some(tracks) = v["tracks"].as_array() {
        let mut l = ParsedList { name: "Me gusta de Spotify".into(), ..Default::default() };
        for t in tracks {
            match entry(s(t, "track"), s(t, "artist"), s(t, "album")) {
                Some(e) => l.entries.push(e),
                None => l.skipped += 1,
            }
        }
        out.push(l);
    }
    if out.is_empty() { Err(ImportError("el JSON no es una exportación de Spotify".into())) } else { Ok(out) }
}

fn from_line(s: &str) -> Wanted {
    let s = s.trim();
    match [" - ", " – ", " — "].iter().find_map(|d| s.split_once(d)) {
        Some((a, t)) => Wanted { title: t.trim().into(), artists: split_artists(a), ..Default::default() },
        None => Wanted { title: s.into(), ..Default::default() },
    }
}

/// Vídeo de YouTube dentro de un enlace.
pub fn video_id(s: &str) -> Option<String> {
    let s = s.trim();
    if !s.contains("youtu") {
        return None;
    }
    let rest = s
        .split_once("v=")
        .map(|x| x.1)
        .or_else(|| s.split_once("youtu.be/").map(|x| x.1))
        .or_else(|| s.split_once("/shorts/").map(|x| x.1))?;
    let id: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    (id.len() == 11).then_some(id)
}

fn parse_m3u(text: &str, name: String) -> ParsedList {
    let mut l = ParsedList { name, ..Default::default() };
    let mut info: Option<Wanted> = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(r) = line.strip_prefix("#EXTINF:") {
            let (secs, label) = r.split_once(',').unwrap_or((r, ""));
            let mut w = from_line(label);
            let secs = secs.split(' ').next().unwrap_or_default().parse::<f64>().unwrap_or(0.0);
            w.duration_ms = (secs > 0.0).then_some((secs * 1000.0) as u32);
            info = Some(w);
        } else if let Some(r) = line.strip_prefix("#PLAYLIST:") {
            l.name = r.trim().into();
        } else if !line.starts_with('#') {
            let direct = match video_id(line) {
                Some(id) => Some(SourceRef::youtube(id)),
                None if line.contains("://") => None,
                None => Some(SourceRef::local(line)),
            };
            let file = line.rsplit(['/', '\\']).next().unwrap_or(line);
            let wanted = info
                .take()
                .filter(|w| !w.title.is_empty())
                .unwrap_or_else(|| from_line(file.rsplit_once('.').map_or(file, |x| x.0)));
            l.entries.push(Entry { wanted, direct, spotify: None });
        }
    }
    l
}

fn parse_lines(text: &str, name: String) -> ParsedList {
    let mut l = ParsedList { name, ..Default::default() };
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        match video_id(line) {
            Some(id) => l.entries.push(Entry {
                wanted: Wanted { title: line.into(), ..Default::default() },
                direct: Some(SourceRef::youtube(id)),
                spotify: None,
            }),
            None => l.entries.push(Entry { wanted: from_line(line), direct: None, spotify: None }),
        }
    }
    l
}

// ---- encontrar cada canción ----

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub track: Track,
    pub score: f32,
    pub verdict: Verdict,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    /// `Sure` entra sola; `Doubtful` va a «Revisar»; `No` es que no aparece.
    pub verdict: Verdict,
    /// De mejor a peor.
    pub candidates: Vec<Candidate>,
}

/// Recuerda a qué página corresponde cada nombre: «Kenshi Yonezu» y «米津玄師» son la misma.
#[derive(Default)]
pub struct ArtistIds {
    ids: Mutex<HashMap<String, Vec<String>>>,
    /// Lo que ha ido saliendo en otras búsquedas: en una lista se repiten los artistas, y muchas ya se han visto.
    seen: Option<Mutex<Vec<Track>>>,
}

impl ArtistIds {
    /// Para una lista entera: aprovecha lo que ya ha salido antes de volver a preguntar.
    pub fn remembering() -> Self {
        Self { seen: Some(Mutex::default()), ..Self::default() }
    }

    fn keep(&self, tracks: &[Track]) {
        let Some(seen) = &self.seen else { return };
        let mut seen = seen.lock().unwrap_or_else(|e| e.into_inner());
        for t in tracks.iter().filter(|t| !t.video) {
            if !seen.iter().any(|s| s.source == t.source) {
                seen.push(t.clone());
            }
        }
    }

    fn already(&self, w: &Wanted) -> Option<Candidate> {
        let seen = self.seen.as_ref()?.lock().unwrap_or_else(|e| e.into_inner());
        let (t, m) = rank(w, &seen).into_iter().next()?;
        let exact = m.verdict == Verdict::Sure && w.duration_ms.zip(t.duration_ms).is_some_and(|(a, b)| a.abs_diff(b) <= 1500);
        exact.then(|| Candidate { track: t.clone(), score: m.score, verdict: m.verdict, reasons: m.reasons })
    }

    fn get(&self, cat: &dyn Catalog, name: &str) -> Result<Vec<String>, SourceError> {
        let key = fold(name);
        if let Some(v) = self.ids.lock().unwrap().get(&key) {
            return Ok(v.clone());
        }
        let hits = cat.search(name, SearchKind::Artists)?.artists;
        // Solo el primero, salvo que otro se llame exactamente igual.
        let ids: Vec<String> =
            hits.iter().enumerate().filter(|(i, h)| *i == 0 || fold(&h.name) == key).map(|(_, h)| h.id.clone()).collect();
        self.ids.lock().unwrap().insert(key, ids.clone());
        Ok(ids)
    }
}

/// El disco de una canción y qué número hace en él.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Disc {
    pub name: String,
    pub track: Option<u32>,
}

/// Lo que va saliendo al buscar una canción.
#[derive(Default)]
pub struct Tried {
    all: Vec<Candidate>,
    /// Las que no valen, pero se parecen en algo: por si no hay nada mejor que enseñar.
    spare: Vec<Candidate>,
    /// Las que son su videoclip.
    clips: Vec<SourceRef>,
}

impl Tried {
    pub fn sure(&self) -> bool {
        self.all.iter().any(|c| c.verdict == Verdict::Sure)
    }
    fn only(c: Candidate) -> Self {
        Self { all: vec![c], ..Self::default() }
    }
    /// De mejor a peor. Sin ninguna buena, las más parecidas: que nunca se pierda una canción sin enseñar nada.
    pub fn finish(mut self) -> Found {
        if self.all.is_empty() {
            self.all = self.spare;
            self.all.iter_mut().for_each(|c| c.verdict = Verdict::Doubtful);
        }
        self.all.sort_by(|a, b| b.verdict.cmp(&a.verdict).then(b.score.total_cmp(&a.score)));
        self.all.truncate(6);
        Found { verdict: self.all.first().map_or(Verdict::No, |c| c.verdict), candidates: self.all }
    }
}

pub fn find(cat: &dyn Catalog, w: &Wanted, ids: &ArtistIds) -> Result<Found, SourceError> {
    let t = quick(cat, w, ids)?;
    if t.sure() { Ok(t.finish()) } else { deep(cat, w, ids, None, t) }
}

fn first_query(w: &Wanted) -> String {
    format!("{} {}", w.artists.first().map_or("", String::as_str), w.title)
}

/// Lo justo: con una búsqueda salen casi todas.
pub fn quick(cat: &dyn Catalog, w: &Wanted, ids: &ArtistIds) -> Result<Tried, SourceError> {
    // Con el código de la grabación, YouTube Music suele devolverla la primera. Si no la tiene, devuelve
    // cualquier cosa: solo vale si además cuadran la duración y el título o el artista.
    if let Some(isrc) = &w.isrc {
        let got = cat.search(isrc, SearchKind::Songs)?.tracks;
        if let Some(c) = got.first().and_then(|t| by_isrc(w, t)) {
            return Ok(Tried::only(c));
        }
    }
    if let Some(c) = ids.already(w) {
        return Ok(Tried::only(c));
    }
    let mut t = Tried::default();
    add(cat, w, ids, &first_query(w), SearchKind::Songs, &mut t)?;
    Ok(t)
}

/// Lo que haga falta para las que se resisten. `disc`: si se sabe en qué disco está.
pub fn deep(cat: &dyn Catalog, w: &Wanted, ids: &ArtistIds, disc: Option<&Disc>, mut t: Tried) -> Result<Found, SourceError> {
    if let Some(d) = disc
        && let Some(c) = by_disc(cat, w, ids, d)?
    {
        return Ok(Tried::only(c).finish());
    }
    // Con el título limpio y el disco se encuentran las que el buscador confunde con otra versión.
    let main = w.artists.first().cloned().unwrap_or_default();
    let base = parse_title(&w.title);
    let clean = if base.tags.is_empty() { base.base.clone() } else { w.title.clone() };
    let second = format!("{clean} {main} {}", w.album.as_deref().unwrap_or_default());
    if fold(&second) != fold(&first_query(w)) {
        add(cat, w, ids, &second, SearchKind::Songs, &mut t)?;
    }
    if !t.sure() {
        add(cat, w, ids, &first_query(w), SearchKind::Videos, &mut t)?;
    }
    if !t.sure()
        && let Some(c) = t.all.iter_mut().filter(|c| t.clips.contains(&c.track.source)).max_by(|a, b| a.score.total_cmp(&b.score))
    {
        // En el catálogo no está como canción: vale el videoclip del propio artista.
        c.verdict = Verdict::Sure;
    }
    Ok(t.finish())
}

/// En el mismo disco, la misma pista es la que ocupa su sitio y dura lo mismo, se llame como se llame:
/// «Class 1-A, Heading Out!» es «A組、救助へ出動!».
fn by_disc(cat: &dyn Catalog, w: &Wanted, ids: &ArtistIds, d: &Disc) -> Result<Option<Candidate>, SourceError> {
    let Some(ms) = w.duration_ms else { return Ok(None) };
    let main = w.artists.first().map_or("", String::as_str);
    let like = |t: &str| similarity(&fold(t), &fold(&d.name));
    let mut albums = cat.search(&format!("{main} {}", d.name), SearchKind::Albums)?.albums;
    albums.sort_by(|a, b| like(&b.title).total_cmp(&like(&a.title)));
    for hit in albums.into_iter().take(3) {
        let page = match cat.album(&hit.id) {
            Ok(p) => p,
            Err(e) if e.kind.retryable() => return Err(e),
            Err(_) => continue,
        };
        ids.keep(&page.tracks);
        // De quién es el disco: una canción puede ir a nombre de quien la canta.
        let owner = |t: &Track| {
            let who = [hit.artist.clone(), page.album.artist.clone()].into_iter().chain(t.artists.iter().map(|a| a.name.clone()));
            who.flat_map(|n| split_artists(&n)).any(|n| w.artists.iter().chain(&w.aliases).any(|a| same_artist(a, &n)))
        };
        let near: Vec<(usize, &Track)> = page
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.duration_ms.is_some_and(|n| n.abs_diff(ms) <= 1500) && owner(t))
            .collect();
        let named = |t: &Track| {
            parse_title(&t.title).names.iter().any(|n| parse_title(&w.title).names.iter().any(|m| similarity(n, m) >= 0.92))
        };
        let found = near
            .iter()
            .find(|(_, t)| named(t))
            .or_else(|| near.iter().find(|(i, _)| Some(*i as u32 + 1) == d.track))
            .or_else(|| near.first().filter(|_| near.len() == 1 && like(&hit.title) >= 0.6));
        if let Some((_, t)) = found {
            return Ok(Some(Candidate { track: (*t).clone(), score: 1.0, verdict: Verdict::Sure, reasons: Vec::new() }));
        }
    }
    Ok(None)
}

fn by_isrc(w: &Wanted, t: &Track) -> Option<Candidate> {
    let m = compare(w, t);
    let near = matches!((w.duration_ms, t.duration_ms), (Some(a), Some(b)) if a.abs_diff(b) <= 3000);
    // Con el código exacto, un nombre en otro alfabeto o un disco recopilatorio ya no son motivo de duda.
    let ok = m.verdict == Verdict::Sure || (near && m.verdict == Verdict::Doubtful && m.same_name);
    ok.then(|| Candidate { track: t.clone(), score: m.score, verdict: Verdict::Sure, reasons: Vec::new() })
}

/// Busca, puntúa y añade.
fn add(cat: &dyn Catalog, w: &Wanted, ids: &ArtistIds, q: &str, kind: SearchKind, to: &mut Tried) -> Result<(), SourceError> {
    let got = cat.search(q, kind)?.tracks;
    ids.keep(&got);
    for (t, m) in rank(w, &got) {
        if to.all.iter().chain(&to.spare).any(|c| c.track.source == t.source) {
            continue;
        }
        let m = if m.artist_unverified && m.verdict != Verdict::No { verify_artist(cat, w, t, m, ids)? } else { m };
        if m.clip {
            to.clips.push(t.source.clone());
        }
        let keep = if m.verdict != Verdict::No {
            &mut to.all
        } else if m.close {
            &mut to.spare
        } else {
            continue;
        };
        keep.push(Candidate { track: t.clone(), score: m.score, verdict: m.verdict, reasons: m.reasons });
    }
    Ok(())
}

/// El artista está en otro alfabeto: se busca su nombre y se mira si lleva a la misma página.
fn verify_artist(cat: &dyn Catalog, w: &Wanted, t: &Track, m: Match, ids: &ArtistIds) -> Result<Match, SourceError> {
    // Solo merece la pena si lo demás cuadra.
    if !m.same_name {
        return Ok(m);
    }
    let theirs: Vec<&str> = t.artists.iter().filter_map(|a| a.id.as_deref()).collect();
    for name in &w.artists {
        if ids.get(cat, name)?.iter().any(|i| theirs.contains(&i.as_str())) {
            let mut same = t.clone();
            same.artists.push(mp_core::ArtistRef { name: name.clone(), id: None });
            return Ok(compare(w, &same));
        }
    }
    Ok(m)
}

/// ¿Es la misma lista de artistas a efectos prácticos? Para no duplicar al reimportar.
pub fn same_artist(a: &str, b: &str) -> bool {
    similarity(&fold(a), &fold(b)) > 0.9
}
