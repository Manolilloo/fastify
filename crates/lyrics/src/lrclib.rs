//! LRCLIB: letras de una canción, de mejor a peor. Una petición por canción casi siempre, y nunca en ráfaga.

use crate::{
    format::{parse_lrc, parse_lyricsfile},
    model::{Lyrics, Sync},
};
use mp_core::{
    ArtistRef, ErrorKind, SourceError, SourceRef, Track,
    matching::{Verdict, Wanted, compare, parse_title},
    text::{fold, is_han, is_hangul, is_hiragana, is_katakana, scripts},
};
use mp_sources::{
    Names,
    http::{Http, Request, fetch},
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const BASE: &str = "https://lrclib.net/api";

pub struct LrcLib {
    http: Arc<dyn Http>,
    /// Momento de la próxima petición permitida.
    next: Mutex<Option<Instant>>,
    gap: Duration,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Record {
    id: i64,
    track_name: Option<String>,
    artist_name: Option<String>,
    album_name: Option<String>,
    duration: Option<f64>,
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
    lyricsfile: Option<String>,
}

/// Una letra encontrada, con lo necesario para elegir otra a mano.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: Option<u32>,
    pub score: f32,
    /// Se puede poner sola. Las demás solo se ofrecen en «otra letra».
    pub trusted: bool,
    pub lyrics: Lyrics,
}

impl LrcLib {
    pub fn new(http: Arc<dyn Http>) -> Self {
        Self { http, next: Mutex::default(), gap: Duration::from_millis(1200) }
    }

    pub fn without_waiting(mut self) -> Self {
        self.gap = Duration::ZERO;
        self
    }

    fn get(&self, path: &str) -> Result<Vec<u8>, SourceError> {
        let mut wait = Duration::from_secs(2);
        for attempt in 0.. {
            {
                // Se espera con el turno cogido: las demás peticiones hacen cola detrás.
                let mut next = self.next.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(d) = next.and_then(|n| n.checked_duration_since(Instant::now())) {
                    std::thread::sleep(d);
                }
                *next = Some(Instant::now() + self.gap);
            }
            let r = fetch(&*self.http, &Request::get(format!("{BASE}{path}")).header("User-Agent", "musicplayer-propio/0.1"));
            match r {
                Err(e) if e.kind == ErrorKind::RateLimited && attempt < 2 && !self.gap.is_zero() => {
                    std::thread::sleep(wait);
                    wait *= 3;
                }
                r => return r,
            }
        }
        unreachable!()
    }

    /// Letras posibles, la mejor primero. Vacío si no hay ninguna.
    pub fn find(&self, w: &Wanted) -> Result<Vec<Candidate>, SourceError> {
        self.find_with(w, &[], &mut |_| Ok(None))
    }

    /// Igual, sabiendo otros nombres del artista. `names` da el título y los artistas en otro idioma, y solo se
    /// llama si con lo demás no hay ninguna de fiar.
    pub fn find_with(
        &self,
        w: &Wanted,
        aliases: &[String],
        names: &mut dyn FnMut(&str) -> Result<Option<Names>, SourceError>,
    ) -> Result<Vec<Candidate>, SourceError> {
        let title = search_title(&w.title);
        let artist = w.artists.first().map(String::as_str).unwrap_or_default();
        let mut s = Search { lib: self, wants: vec![w.clone()], found: Vec::new() };
        if s.ask(&by_name(&title, artist))? {
            return Ok(s.done());
        }
        for t in other_titles(&w.title) {
            if s.ask(&by_name(&t, artist))? {
                return Ok(s.done());
            }
        }
        for a in aliases {
            s.wants.push(Wanted { artists: vec![a.clone()], ..w.clone() });
            if s.ask(&by_name(&title, a))? {
                return Ok(s.done());
            }
        }
        // Con el artista escrito de otra manera, la búsqueda general encuentra más.
        if s.ask(&format!("/search?q={}", enc(format!("{title} {artist}").trim())))? || artist.is_empty() {
            return Ok(s.done());
        }
        // YouTube da «UMEDA CYPHER» y la letra está como «梅田サイファー»: por el título sale, pero sin confirmar.
        if s.ask(&by_name(&title, ""))? {
            return Ok(s.done());
        }
        for lang in s.languages() {
            let Some(n) = names(lang)? else { continue };
            let Some(first) = n.artists.first().cloned() else { continue };
            let known = |x: &Wanted| fold(&x.artists.join(" ")) == fold(&n.artists.join(" "));
            let (same_title, same_artist) = (fold(&n.title) == fold(&w.title), s.wants.iter().any(known));
            if same_title && same_artist {
                continue;
            }
            s.wants.push(Wanted { artists: n.artists.clone(), ..w.clone() });
            s.wants.push(Wanted { title: n.title.clone(), artists: n.artists, ..w.clone() });
            // Puede que ya estuviera entre las que salieron por el título.
            if s.sure() || s.ask(&by_name(&search_title(&n.title), &first))? {
                break;
            }
        }
        Ok(s.done())
    }

    /// Búsqueda escrita por el usuario: se enseña todo lo que salga, aunque no se parezca a la canción.
    pub fn by_hand(&self, w: &Wanted) -> Result<Vec<Candidate>, SourceError> {
        let artist = w.artists.first().map(String::as_str).unwrap_or_default();
        let mut all = self.search(&by_name(&w.title, artist))?;
        if all.is_empty() {
            all = self.search(&format!("/search?q={}", enc(format!("{} {artist}", w.title).trim())))?;
        }
        let mut all: Vec<Candidate> = all.iter().filter_map(|r| candidate(r, std::slice::from_ref(w), true)).collect();
        rank(&mut all, w);
        Ok(all)
    }

    fn search(&self, path: &str) -> Result<Vec<Record>, SourceError> {
        let v = self.get(path)?;
        serde_json::from_slice(&v)
            .map_err(|e| SourceError::new(ErrorKind::Outdated, format!("LRCLIB ha respondido algo ilegible: {e}")))
    }
}

/// Lo que se lleva encontrado, y todas las formas de escribir la canción que se conocen.
struct Search<'a> {
    lib: &'a LrcLib,
    wants: Vec<Wanted>,
    found: Vec<Record>,
}

impl Search<'_> {
    /// Hace una búsqueda. Cierto si ya hay alguna de fiar.
    fn ask(&mut self, path: &str) -> Result<bool, SourceError> {
        for r in self.lib.search(path)? {
            if !self.found.iter().any(|f| f.id == r.id) {
                self.found.push(r);
            }
        }
        Ok(self.sure())
    }

    fn done(&self) -> Vec<Candidate> {
        let mut all: Vec<Candidate> = self.found.iter().filter_map(|r| candidate(r, &self.wants, false)).collect();
        rank(&mut all, &self.wants[0]);
        all
    }

    fn sure(&self) -> bool {
        self.done().iter().any(|c| c.trusted)
    }

    /// En qué idiomas preguntar el nombre original, según el título y las que cuadran en título y duración.
    fn languages(&self) -> &'static [&'static str] {
        let near = self.done().into_iter().map(|c| c.artist);
        let text = near.chain([self.wants[0].title.clone()]).collect::<String>();
        if text.chars().any(is_hangul) {
            &["ko"]
        } else if text.chars().any(|c| is_hiragana(c) || is_katakana(c)) {
            &["ja"]
        } else if text.chars().any(is_han) {
            &["ja", "zh-TW"]
        } else {
            &["ja", "ko"]
        }
    }
}

fn by_name(title: &str, artist: &str) -> String {
    let artist = if artist.is_empty() { String::new() } else { format!("&artist_name={}", enc(artist)) };
    format!("/search?track_name={}{artist}", enc(title))
}

/// Los títulos dobles de YouTube («打上花火 - Uchiagehanabi») no existen en LRCLIB: se busca primero uno.
fn search_title(t: &str) -> String {
    if parse_title(t).tags.is_empty() { first_name(t) } else { t.to_string() }
}

/// Los otros nombres de un título doble: hay letras que solo están con el transcrito («Tunnel (터널)»).
fn other_titles(t: &str) -> Vec<String> {
    let p = parse_title(t);
    if !p.tags.is_empty() || p.names.len() < 3 {
        return Vec::new();
    }
    // El último es la suma de todos.
    let first = fold(&first_name(t));
    p.names[..p.names.len() - 1].iter().filter(|n| **n != first).take(2).cloned().collect()
}

/// Primer nombre de un título doble, sin colaboraciones ni paréntesis que no describan una versión.
fn first_name(t: &str) -> String {
    let cut = t.split(" - ").next().unwrap_or(t);
    let low = cut.to_lowercase();
    let end = ["(feat", "(ft.", "(with ", "[feat", "（feat", " feat. "].iter().filter_map(|m| low.find(m)).min();
    match end {
        Some(i) if low.len() == cut.len() && i > 0 => cut[..i].trim().to_string(),
        _ => cut.trim().to_string(),
    }
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn read(r: &Record) -> Option<Lyrics> {
    if r.instrumental {
        return Some(Lyrics { instrumental: true, ..Default::default() });
    }
    let synced = r.synced_lyrics.as_deref().filter(|s| !s.trim().is_empty()).map(parse_lrc);
    let file = r.lyricsfile.as_deref().and_then(parse_lyricsfile);
    let mut best = match (file, synced) {
        // El archivo solo gana si aporta más que el LRC.
        (Some(f), Some(s)) => {
            if f.sync > s.sync {
                f
            } else {
                Lyrics { language: s.language.clone().or(f.language), ..s }
            }
        }
        (Some(x), None) | (None, Some(x)) => x,
        (None, None) => parse_lrc(r.plain_lyrics.as_deref()?),
    };
    best.language = best.guess_language().or(best.language);
    (!best.lines.iter().all(|l| l.text.is_empty())).then_some(best)
}

/// `wants`: la canción con cada nombre que se le conoce. `every`: también las que no se parecen.
fn candidate(r: &Record, wants: &[Wanted], every: bool) -> Option<Candidate> {
    let t = Track {
        title: r.track_name.clone().unwrap_or_default(),
        artists: vec![ArtistRef { name: r.artist_name.clone().unwrap_or_default(), id: None }],
        album: None,
        duration_ms: r.duration.filter(|d| *d > 0.0).map(|d| (d * 1000.0) as u32),
        isrc: None,
        cover: None,
        source: SourceRef { source: "lrclib".into(), id: r.id.to_string() },
        video: false,
    };
    let near = matches!((wants[0].duration_ms, t.duration_ms), (Some(a), Some(b)) if a.abs_diff(b) <= 3000);
    let fit = |w: &Wanted| {
        let m = compare(w, &t);
        // Con el tiempo clavado basta con que cuadre lo demás, pero el artista hay que haberlo confirmado:
        // dos canciones distintas pueden llamarse y durar igual.
        let trusted = !w.artists.is_empty()
            && !m.artist_unverified
            && (m.verdict == Verdict::Sure || (near && m.verdict == Verdict::Doubtful && m.same_name));
        (trusted, m)
    };
    let (trusted, m) =
        wants.iter().map(fit).max_by(|a, b| (a.0, a.1.verdict).cmp(&(b.0, b.1.verdict)).then(a.1.score.total_cmp(&b.1.score)))?;
    if !(every || near || m.verdict != Verdict::No) {
        return None;
    }
    Some(Candidate {
        id: r.id.to_string(),
        title: t.title.clone(),
        artist: t.artist_line(),
        album: r.album_name.clone(),
        duration_ms: t.duration_ms,
        score: m.score,
        trusted,
        lyrics: read(r)?,
    })
}

fn rank(all: &mut [Candidate], w: &Wanted) {
    let asian = |c: &Candidate| c.lyrics.language.as_deref().is_some_and(|l| matches!(l, "ja" | "ko" | "zh"));
    // Si alguna de la misma duración está en su alfabeto, las que solo traen letras latinas son
    // transcripciones o la versión en inglés.
    let native = all.iter().any(|c| c.trusted && asian(c)) || scripts(&w.title).asian();
    let near = |c: &Candidate| match (w.duration_ms, c.duration_ms) {
        (Some(a), Some(b)) => a.abs_diff(b),
        _ => 10_000,
    };
    if native {
        for c in all.iter_mut().filter(|c| !asian(c) && !c.lyrics.instrumental) {
            c.trusted = false;
        }
    }
    // Primero que sea la canción; luego, el mejor nivel de tiempos; luego, la duración más parecida.
    let level = |s: Sync| match s {
        Sync::Syllable | Sync::Word => 4,
        Sync::Phrase => 3,
        Sync::Line => 2,
        Sync::None => 0,
    };
    all.sort_by_key(|c| {
        let instrumental = c.lyrics.instrumental as u8;
        (!c.trusted, instrumental, near(c) > 3000, std::cmp::Reverse(level(c.lyrics.sync)), near(c))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use mp_sources::http::{Fake, FakeHttp};
    use std::sync::atomic::Ordering;

    fn rec(id: i64, title: &str, artist: &str, s: u32, lrc: &str) -> serde_json::Value {
        serde_json::json!({"id": id, "trackName": title, "artistName": artist, "albumName": "x", "duration": s as f64, "instrumental": false, "hasWordSync": true, "plainLyrics": "", "syncedLyrics": lrc, "lyricsfile": null})
    }
    fn lib(first: serde_json::Value, second: serde_json::Value) -> (LrcLib, Arc<FakeHttp>) {
        let h = Arc::new(
            FakeHttp::default()
                .on("track_name=", Fake::Reply(200, first.to_string().into_bytes()))
                .on("?q=", Fake::Reply(200, second.to_string().into_bytes())),
        );
        (LrcLib::new(h.clone()).without_waiting(), h)
    }
    fn want(title: &str, artist: &str, s: u32) -> Wanted {
        Wanted { title: title.into(), artists: vec![artist.into()], duration_ms: Some(s * 1000), ..Default::default() }
    }

    #[test]
    fn english_version_does_not_replace_the_original() {
        // LRCLIB devuelve primero la inglesa (213 s) al buscar la original (226 s).
        let (l, h) = lib(
            serde_json::json!([
                rec(1, "Idol", "YOASOBI", 213, "[00:01.00]some english words\n[00:03.00]more words"),
                rec(2, "アイドル", "YOASOBI", 226, "[00:01.00]夏の空\n[00:03.00]歩いていく")
            ]),
            serde_json::json!([]),
        );
        let c = l.find(&want("アイドル", "YOASOBI", 226)).unwrap();
        assert_eq!((c[0].id.as_str(), c[0].trusted), ("2", true));
        assert!(!c.iter().any(|c| c.id == "1" && c.trusted));
        assert_eq!(h.calls.load(Ordering::Relaxed), 1, "una petición por canción");
    }

    #[test]
    fn native_script_beats_transcription() {
        let (l, _) = lib(
            serde_json::json!([
                rec(1, "Ditto", "NewJeans", 186, "[00:01.00]saranghae\n[00:03.00]annyeong"),
                rec(2, "Ditto", "NewJeans", 187, "[00:01.00]사랑해\n[00:03.00]안녕")
            ]),
            serde_json::json!([]),
        );
        let c = l.find(&want("Ditto", "NewJeans", 186)).unwrap();
        assert_eq!(c[0].id, "2");
        assert!(!c[1].trusted);
    }

    #[test]
    fn wrong_length_is_offered_but_never_chosen() {
        let (l, _) =
            lib(serde_json::json!([rec(1, "Canción", "Grupo", 260, "[00:01.00]a b\n[00:02.00]c d")]), serde_json::json!([]));
        let c = l.find(&want("Canción", "Grupo", 250)).unwrap();
        assert_eq!(c.len(), 1);
        assert!(!c[0].trusted);
    }

    #[test]
    fn double_titles_and_nothing_found() {
        assert_eq!(first_name("打上花火 - Uchiagehanabi"), "打上花火");
        assert_eq!(first_name("Worth It (feat. Kid Ink)"), "Worth It");
        let (l, h) = lib(serde_json::json!([]), serde_json::json!([]));
        assert!(l.find(&want("Nada", "Nadie", 100)).unwrap().is_empty());
        assert_eq!(h.calls.load(Ordering::Relaxed), 3);
    }

    fn floor(second: serde_json::Value) -> (LrcLib, Arc<FakeHttp>) {
        let real = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../pruebas/lrclib-floor-killer.json");
        let h = Arc::new(
            FakeHttp::default()
                .on("artist_name=", Fake::Reply(200, b"[]".to_vec()))
                .on("?q=", Fake::Reply(200, second.to_string().into_bytes()))
                .file("track_name=", real),
        );
        (LrcLib::new(h.clone()).without_waiting(), h)
    }
    const OURS: [&str; 3] = ["31344090", "41959924", "39673389"];

    #[test]
    fn original_name_of_the_artist() {
        let (l, h) = floor(serde_json::json!([]));
        let w = want("FLOOR KILLER (feat. Cosaqu, KennyDoes, TAKE-M & peko)", "UMEDA CYPHER", 185);
        // Sin confirmar quién es, salen pero dudosas.
        let c = l.find(&w).unwrap();
        assert!(OURS.iter().all(|i| c.iter().any(|c| c.id == *i)));
        assert!(!c.iter().any(|c| c.trusted), "sin confirmar el artista no se pone sola");
        let mut asked = Vec::new();
        h.calls.store(0, Ordering::Relaxed);
        let c = l
            .find_with(&w, &[], &mut |lang| {
                asked.push(lang.to_string());
                let title = "FLOOR KILLER（feat. Cosaqu、KennyDoes、テークエム、peko）".into();
                Ok(Some(Names { title, artists: vec!["梅田サイファー".into()] }))
            })
            .unwrap();
        assert!(c[0].trusted && OURS.contains(&c[0].id.as_str()) && c[0].lyrics.sync == Sync::Line);
        assert_eq!(c.iter().filter(|c| c.trusted).count(), 3, "ni la instrumental ni las de otros");
        assert_eq!((asked, h.calls.load(Ordering::Relaxed)), (vec!["ja".to_string()], 3), "la letra ya había salido");
        // Con el nombre ya sabido no hace falta preguntar.
        let c = l.find_with(&w, &["梅田サイファー".into()], &mut |_| panic!("ya se sabe")).unwrap();
        assert!(c[0].trusted);
    }

    #[test]
    fn same_title_by_others_stays_theirs() {
        let native = |a: &str| {
            let a = a.to_string();
            move |_: &str| Ok(Some(Names { title: "Floor Killer".into(), artists: vec![a.clone()] }))
        };
        // La de Norton Beat no está en LRCLIB: se queda sin letra, no con la de otro.
        let (l, _) = floor(serde_json::json!([]));
        let c = l.find_with(&want("Floor Killer", "Norton Beat", 215), &[], &mut native("Norton Beat")).unwrap();
        assert!(!c.iter().any(|c| c.trusted), "{c:?}");
        // Ni aunque durase lo mismo.
        let c = l.find_with(&want("Floor Killer", "Norton Beat", 184), &[], &mut native("Norton Beat")).unwrap();
        assert!(!c.iter().any(|c| c.trusted), "{c:?}");
        // La de Merm4id coge la suya y nunca la nuestra.
        let c = l.find_with(&want("Floor Killer", "Merm4id", 338), &[], &mut native("Merm4id")).unwrap();
        assert!(c[0].trusted && c[0].artist.to_lowercase().starts_with("merm4id"));
        assert!(!c.iter().any(|c| c.trusted && OURS.contains(&c.id.as_str())));
    }

    #[test]
    fn the_other_half_of_a_double_title() {
        assert_eq!(other_titles("冬のこもりうた - Fuyuno Komoriuta"), ["fuyuno komoriuta"]);
        assert_eq!(other_titles("Tunnel (터널)"), ["tunnel", "터널"]);
        assert!(other_titles("Lemon").is_empty() && other_titles("Drive (Live)").is_empty());
        let one = serde_json::json!([rec(1, "Tunnel", "SEJEONG", 200, "[00:01.00]밤의 길\n[00:03.00]별 하나")]);
        let h = Arc::new(
            FakeHttp::default()
                .on("track_name=tunnel&", Fake::Reply(200, one.to_string().into_bytes()))
                .on("lrclib", Fake::Reply(200, b"[]".to_vec())),
        );
        let c = LrcLib::new(h).without_waiting().find(&want("Tunnel (터널)", "SEJEONG", 200)).unwrap();
        assert!(c.len() == 1 && c[0].trusted);
    }

    #[test]
    fn typed_by_hand() {
        let (l, _) = floor(serde_json::json!([]));
        let w = Wanted { title: "Floor Killer".into(), duration_ms: Some(1000), ..Default::default() };
        let c = l.by_hand(&w).unwrap();
        assert_eq!(c.len(), 19, "se enseña todo");
        assert!(!c.iter().any(|c| c.trusted), "sin artista, ninguna es segura");
    }

    #[test]
    fn failures() {
        let e = |f| {
            LrcLib::new(Arc::new(FakeHttp::default().on("lrclib", f)))
                .without_waiting()
                .find(&want("a", "b", 1))
                .unwrap_err()
                .kind
        };
        assert_eq!(e(Fake::Reply(429, vec![])), ErrorKind::RateLimited);
        assert_eq!(e(Fake::Fail(ErrorKind::Offline)), ErrorKind::Offline);
        assert_eq!(e(Fake::Reply(200, b"<html>".to_vec())), ErrorKind::Outdated);
    }
}
