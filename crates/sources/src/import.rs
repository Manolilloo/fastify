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
        if get(Col::Kind).is_some_and(|k| ["album", "artist", "playlist"].contains(&k.to_lowercase().as_str())) {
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
            },
            direct: None,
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
            wanted: Wanted { title, artists: artist.into_iter().collect(), album, duration_ms: None, isrc: None },
            direct: None,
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
            l.entries.push(Entry { wanted, direct });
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
            }),
            None => l.entries.push(Entry { wanted: from_line(line), direct: None }),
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
pub struct ArtistIds(Mutex<HashMap<String, Vec<String>>>);

impl ArtistIds {
    fn get(&self, cat: &dyn Catalog, name: &str) -> Result<Vec<String>, SourceError> {
        let key = fold(name);
        if let Some(v) = self.0.lock().unwrap().get(&key) {
            return Ok(v.clone());
        }
        let hits = cat.search(name, SearchKind::Artists)?.artists;
        // Solo el primero, salvo que otro se llame exactamente igual.
        let ids: Vec<String> =
            hits.iter().enumerate().filter(|(i, h)| *i == 0 || fold(&h.name) == key).map(|(_, h)| h.id.clone()).collect();
        self.0.lock().unwrap().insert(key, ids.clone());
        Ok(ids)
    }
}

pub fn find(cat: &dyn Catalog, w: &Wanted, ids: &ArtistIds) -> Result<Found, SourceError> {
    let main = w.artists.first().cloned().unwrap_or_default();
    let mut all: Vec<Candidate> = Vec::new();

    // Con el código de la grabación, YouTube Music suele devolverla la primera. Si no la tiene, devuelve
    // cualquier cosa: solo vale si además cuadran la duración y el título o el artista.
    if let Some(isrc) = &w.isrc {
        let got = cat.search(isrc, SearchKind::Songs)?.tracks;
        if let Some(c) = got.first().and_then(|t| by_isrc(w, t)) {
            return Ok(finish(vec![c]));
        }
    }
    let first = format!("{main} {}", w.title);
    if add(cat, w, ids, &first, SearchKind::Songs, &mut all)? {
        return Ok(finish(all));
    }
    // Con el título limpio y el disco se encuentran las que el buscador confunde con otra versión.
    let base = parse_title(&w.title);
    let clean = if base.tags.is_empty() { base.base.clone() } else { w.title.clone() };
    let second = format!("{clean} {main} {}", w.album.as_deref().unwrap_or_default());
    if fold(&second) != fold(&first) && add(cat, w, ids, &second, SearchKind::Songs, &mut all)? {
        return Ok(finish(all));
    }
    add(cat, w, ids, &first, SearchKind::Videos, &mut all)?;
    Ok(finish(all))
}

fn by_isrc(w: &Wanted, t: &Track) -> Option<Candidate> {
    let m = compare(w, t);
    let near = matches!((w.duration_ms, t.duration_ms), (Some(a), Some(b)) if a.abs_diff(b) <= 3000);
    // Con el código exacto, un nombre en otro alfabeto o un disco recopilatorio ya no son motivo de duda.
    let ok = m.verdict == Verdict::Sure || (near && m.verdict == Verdict::Doubtful && m.same_name);
    ok.then(|| Candidate { track: t.clone(), score: m.score, verdict: Verdict::Sure, reasons: Vec::new() })
}

/// Busca, puntúa y añade. Devuelve si ya hay una segura.
fn add(
    cat: &dyn Catalog,
    w: &Wanted,
    ids: &ArtistIds,
    q: &str,
    kind: SearchKind,
    all: &mut Vec<Candidate>,
) -> Result<bool, SourceError> {
    let got = cat.search(q, kind)?.tracks;
    for (t, m) in rank(w, &got) {
        if m.verdict == Verdict::No || all.iter().any(|c| c.track.source == t.source) {
            continue;
        }
        let m = if m.artist_unverified { verify_artist(cat, w, t, m, ids)? } else { m };
        all.push(Candidate { track: t.clone(), score: m.score, verdict: m.verdict, reasons: m.reasons });
    }
    Ok(all.iter().any(|c| c.verdict == Verdict::Sure))
}

/// El artista está en otro alfabeto: se busca su nombre y se mira si lleva a la misma página.
fn verify_artist(cat: &dyn Catalog, w: &Wanted, t: &Track, m: Match, ids: &ArtistIds) -> Result<Match, SourceError> {
    // Solo merece la pena si es lo único que falla.
    if m.reasons.len() > 1 {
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

fn finish(mut all: Vec<Candidate>) -> Found {
    all.sort_by(|a, b| b.verdict.cmp(&a.verdict).then(b.score.total_cmp(&a.score)));
    all.truncate(6);
    Found { verdict: all.first().map_or(Verdict::No, |c| c.verdict), candidates: all }
}

/// ¿Es la misma lista de artistas a efectos prácticos? Para no duplicar al reimportar.
pub fn same_artist(a: &str, b: &str) -> bool {
    similarity(&fold(a), &fold(b)) > 0.9
}
