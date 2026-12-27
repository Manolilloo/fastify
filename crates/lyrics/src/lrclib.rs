//! LRCLIB: letras de una canción, de mejor a peor. Una petición por canción casi siempre, y nunca en ráfaga.

use crate::{
    format::{parse_lrc, parse_lyricsfile},
    model::{Lyrics, Sync},
};
use mp_core::{
    ArtistRef, ErrorKind, SourceError, SourceRef, Track,
    matching::{Verdict, Wanted, compare, parse_title},
    text::scripts,
};
use mp_sources::http::{Http, Request, fetch};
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
        let artist = w.artists.first().map(String::as_str).unwrap_or_default();
        let base = parse_title(&w.title);
        // Los títulos dobles de YouTube («打上花火 - Uchiagehanabi») no existen en LRCLIB: se busca el primero.
        let title = if base.tags.is_empty() { first_name(&w.title) } else { w.title.clone() };
        let mut all = self.search(&format!("/search?track_name={}&artist_name={}", enc(&title), enc(artist)), w)?;
        if !all.iter().any(|c| c.trusted) {
            // Con el artista escrito de otra manera, la búsqueda general encuentra más.
            let q = format!("{title} {artist}");
            for c in self.search(&format!("/search?q={}", enc(q.trim())), w)? {
                if !all.iter().any(|a| a.id == c.id) {
                    all.push(c);
                }
            }
        }
        rank(&mut all, w);
        Ok(all)
    }

    fn search(&self, path: &str, w: &Wanted) -> Result<Vec<Candidate>, SourceError> {
        let v = self.get(path)?;
        let r: Vec<Record> = serde_json::from_slice(&v)
            .map_err(|e| SourceError::new(ErrorKind::Outdated, format!("LRCLIB ha respondido algo ilegible: {e}")))?;
        Ok(r.into_iter().filter_map(|r| candidate(r, w)).collect())
    }
}

/// Primer nombre de un título doble, sin colaboraciones ni paréntesis que no describan una versión.
fn first_name(t: &str) -> String {
    let cut = t.split(" - ").next().unwrap_or(t);
    let low = cut.to_lowercase();
    let end = ["(feat", "(ft.", "(with ", "[feat", " feat. "].iter().filter_map(|m| low.find(m)).min();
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

fn candidate(r: Record, w: &Wanted) -> Option<Candidate> {
    let lyrics = read(&r)?;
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
    let m = compare(w, &t);
    // Con el tiempo clavado, el nombre en otro alfabeto se acepta: la búsqueda ya ha casado lo demás.
    let near = matches!((w.duration_ms, t.duration_ms), (Some(a), Some(b)) if a.abs_diff(b) <= 3000);
    let trusted = m.verdict == Verdict::Sure || (near && m.verdict == Verdict::Doubtful && m.same_name);
    (m.verdict != Verdict::No || near).then(|| Candidate {
        id: r.id.to_string(),
        title: t.title.clone(),
        artist: t.artist_line(),
        album: r.album_name,
        duration_ms: t.duration_ms,
        score: m.score,
        trusted,
        lyrics,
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
        assert_eq!(h.calls.load(Ordering::Relaxed), 2);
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
