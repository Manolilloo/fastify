//! Decide si dos fichas son la misma grabación. Un directo, un remix o una versión en otro idioma
//! nunca se dan por buenos en lugar del original: como mucho, quedan como dudosos.

use crate::{
    text::{fold, scripts, similarity},
    track::Track,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tag {
    Live,
    Remix,
    Instrumental,
    Karaoke,
    Cover,
    Acoustic,
    Demo,
    Edit,
    Extended,
    /// Más rápida, más lenta, «nightcore», 8D…
    Speed,
    Rerecorded,
    /// Versión en un idioma concreto.
    Language(&'static str),
    /// Corte corto para televisión.
    TvSize,
    /// «X ver.» que no reconocemos: distinta salvo que la otra diga lo mismo.
    Other(String),
}

/// Título desmontado en lo que es nombre y lo que describe la versión.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TitleParts {
    /// Nombre sin paréntesis descriptivos, ya normalizado.
    pub base: String,
    /// Otros nombres de la misma canción: «アイドル (Idol)» da dos.
    pub names: Vec<String>,
    pub tags: BTreeSet<Tag>,
}

const LANGS: &[(&str, &[&str])] = &[
    ("en", &["english", "ingles", "英語", "영어"]),
    ("ja", &["japanese", "japones", "日本語", "일본어", "jp"]),
    ("ko", &["korean", "coreano", "韓国語", "한국어", "kr"]),
    ("es", &["spanish", "espanol", "spanglish", "castellano", "スペイン語"]),
    ("zh", &["chinese", "mandarin", "chino", "中国語", "中文", "cn", "중국어"]),
    ("fr", &["french", "frances", "francais", "francaise"]),
    ("it", &["italian", "italiano", "italiana"]),
    ("pt", &["portuguese", "portugues"]),
    ("de", &["german", "aleman", "deutsch"]),
];

/// Palabras que bastan para reconocer una versión dentro de un paréntesis o tras un guion.
const MARKS: &[(&str, Tag)] = &[
    ("live", Tag::Live),
    ("en vivo", Tag::Live),
    ("en directo", Tag::Live),
    ("directo", Tag::Live),
    ("vivo", Tag::Live),
    ("らいぶ", Tag::Live),
    ("라이브", Tag::Live),
    ("現場", Tag::Live),
    ("concert", Tag::Live),
    ("concierto", Tag::Live),
    ("unplugged", Tag::Live),
    ("the first take", Tag::Live),
    ("session", Tag::Live),
    ("sessions", Tag::Live),
    ("ao vivo", Tag::Live),
    ("remix", Tag::Remix),
    ("rmx", Tag::Remix),
    ("rmx", Tag::Remix),
    ("bootleg", Tag::Remix),
    ("mashup", Tag::Remix),
    ("rework", Tag::Remix),
    ("flip", Tag::Remix),
    ("vip mix", Tag::Remix),
    ("りみっくす", Tag::Remix),
    ("리믹스", Tag::Remix),
    ("instrumental", Tag::Instrumental),
    ("inst", Tag::Instrumental),
    ("off vocal", Tag::Instrumental),
    ("backing track", Tag::Karaoke),
    ("karaoke", Tag::Karaoke),
    ("からおけ", Tag::Karaoke),
    ("노래방", Tag::Karaoke),
    ("cover", Tag::Cover),
    ("covered by", Tag::Cover),
    ("かばー", Tag::Cover),
    ("歌ってみた", Tag::Cover),
    ("커버", Tag::Cover),
    ("tribute", Tag::Cover),
    ("in the style of", Tag::Cover),
    ("made famous by", Tag::Cover),
    ("originally performed by", Tag::Cover),
    ("orchestral", Tag::Cover),
    ("music box", Tag::Cover),
    ("lullaby", Tag::Cover),
    ("8 bit", Tag::Cover),
    ("acoustic", Tag::Acoustic),
    ("acustico", Tag::Acoustic),
    ("acustica", Tag::Acoustic),
    ("あこーすてぃっく", Tag::Acoustic),
    ("stripped", Tag::Acoustic),
    ("demo", Tag::Demo),
    ("maqueta", Tag::Demo),
    ("radio edit", Tag::Edit),
    ("edit", Tag::Edit),
    ("short version", Tag::Edit),
    ("extended", Tag::Extended),
    ("sped up", Tag::Speed),
    ("speed up", Tag::Speed),
    ("slowed", Tag::Speed),
    ("nightcore", Tag::Speed),
    ("8d", Tag::Speed),
    ("taylors version", Tag::Rerecorded),
    ("re recorded", Tag::Rerecorded),
    ("rerecorded", Tag::Rerecorded),
    ("tv size", Tag::TvSize),
    ("tvさいず", Tag::TvSize),
    ("tv ver", Tag::TvSize),
    ("tv version", Tag::TvSize),
    ("anime size", Tag::TvSize),
];

/// Describe el mismo audio: se ignora.
const NEUTRAL: &[&str] = &[
    "remaster",
    "remastered",
    "remasterizado",
    "remasterizada",
    "りますたー",
    "original mix",
    "original version",
    "version original",
    "album version",
    "single version",
    "lp version",
    "stereo",
    "mono",
    "explicit",
    "clean",
    "deluxe",
    "bonus track",
    "official",
    "oficial",
    "video",
    "videoclip",
    "audio",
    "lyrics",
    "lyric",
    "letra",
    "mv",
    "m v",
    "hd",
    "hq",
    "4k",
    "music video",
    "visualizer",
    "from",
    "theme",
    "ost",
    "soundtrack",
    "opening",
    "ending",
    "主題歌",
    "prod",
    "with",
    "con",
];

const VERSION_WORDS: &[&str] = &["version", "ver", "versión", "mix", "ばーじょん", "버전", "take", "arrange", "piano"];

/// ¿Aparece `needle` como palabra entera? En japonés y coreano, que no separan, basta con que esté.
fn has_word(hay: &str, needle: &str) -> bool {
    if scripts(needle).asian() {
        return hay.contains(needle);
    }
    let mut from = 0;
    while let Some(i) = hay[from..].find(needle) {
        let (s, e) = (from + i, from + i + needle.len());
        let before = hay[..s].chars().next_back();
        let after = hay[e..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| c == ' ' || !c.is_ascii_alphanumeric());
        if edge(before) && edge(after) {
            return true;
        }
        from = e;
    }
    false
}

/// Etiquetas de un trozo descriptivo ya normalizado. `None` si no describe ninguna versión.
fn tags_of(piece: &str) -> Option<BTreeSet<Tag>> {
    let mut tags = BTreeSet::new();
    for (w, t) in MARKS {
        if has_word(piece, w) {
            tags.insert(t.clone());
        }
    }
    let versionish = VERSION_WORDS.iter().any(|w| has_word(piece, w));
    let words = piece.split(' ').count();
    for (code, names) in LANGS {
        // «jp», «kr» y «cn» sueltos solo cuentan junto a «ver.».
        if names.iter().any(|n| has_word(piece, n) && (versionish || (n.len() > 2 && words == 1))) {
            tags.insert(Tag::Language(code));
        }
    }
    let neutral = NEUTRAL.iter().any(|w| has_word(piece, w));
    if tags.is_empty() && versionish && !neutral {
        tags.insert(Tag::Other(piece.to_string()));
    }
    // Un remix o un directo «edit» es sobre todo un remix o un directo.
    if tags.len() > 1 {
        tags.remove(&Tag::Edit);
    }
    if !tags.is_empty() || neutral { Some(tags) } else { None }
}

fn is_feat(piece: &str) -> bool {
    ["feat", "ft", "featuring", "with", "con", "prod", "duet with", "a duo con"]
        .iter()
        .any(|w| piece == *w || (piece.starts_with(w) && piece[w.len()..].starts_with(' ')))
}

/// Separa los paréntesis de cualquier clase del resto.
fn brackets(s: &str) -> (String, Vec<String>) {
    const OPEN: &str = "([{（［【「『〈《<";
    const CLOSE: &str = ")]}）］】」』〉》>";
    let (mut out, mut parts, mut cur, mut depth) = (String::new(), Vec::new(), String::new(), 0u32);
    for c in s.chars() {
        if OPEN.contains(c) {
            if depth == 0 {
                out.push(' ');
            } else {
                cur.push(' ');
            }
            depth += 1;
        } else if CLOSE.contains(c) && depth > 0 {
            depth -= 1;
            if depth == 0 {
                parts.push(std::mem::take(&mut cur));
            } else {
                cur.push(' ');
            }
        } else if depth > 0 {
            cur.push(c);
        } else {
            out.push(c);
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    }
    (out, parts)
}

pub fn parse_title(raw: &str) -> TitleParts {
    let (outside, inside) = brackets(raw);
    let mut parts = TitleParts::default();
    let mut names: Vec<String> = Vec::new();

    // Lo que va tras un guion o una barra puede ser versión («Song - Live at…») u otro nombre.
    let mut segments = Vec::new();
    for seg in outside.replace(" – ", " - ").replace(" — ", " - ").replace(" / ", " - ").replace('～', " - ").split(" - ") {
        segments.push(cut_feat(seg));
    }
    for (i, seg) in segments.iter().enumerate() {
        let f = fold(seg);
        if f.is_empty() || (i > 0 && is_feat(&f)) {
            continue;
        }
        match tags_of(&f) {
            // El primer segmento es el título aunque se llame «Live Forever» o «Remix».
            Some(t) if i > 0 => parts.tags.extend(t),
            _ => names.push(strip_trailing_version(f, &mut parts.tags)),
        }
    }
    for p in &inside {
        let f = fold(p);
        if f.is_empty() || is_feat(&f) {
            continue;
        }
        match tags_of(&f) {
            Some(t) if !names.is_empty() => parts.tags.extend(t),
            _ => names.push(f),
        }
    }
    if names.is_empty() {
        names.push(fold(raw));
    }
    parts.base = names[0].clone();
    if names.len() > 1 {
        names.push(names.join(" "));
    }
    parts.names = names;
    parts
}

/// «Dynamite Remix» o «夜に駆ける English Ver.» sin paréntesis ni guion.
fn strip_trailing_version(f: String, tags: &mut BTreeSet<Tag>) -> String {
    for tail in [
        "remix",
        "rmx",
        "live",
        "acoustic",
        "instrumental",
        "karaoke",
        "sped up",
        "slowed",
        "nightcore",
        "en vivo",
        "en directo",
        "tv size",
        "english ver",
        "japanese ver",
        "korean ver",
        "english version",
        "japanese version",
        "korean version",
        "spanish version",
        "acoustic version",
        "live version",
        "instrumental version",
        "radio edit",
        "taylors version",
    ] {
        if let Some(head) = f.strip_suffix(tail).filter(|h| h.ends_with(' ') && h.trim().chars().count() > 1)
            && let Some(t) = tags_of(tail)
        {
            tags.extend(t);
            return head.trim().to_string();
        }
    }
    f
}

fn cut_feat(s: &str) -> String {
    let low = s.to_lowercase();
    // `to_lowercase` puede cambiar la longitud en bytes de letras raras: en ese caso no se corta.
    if low.len() != s.len() {
        return s.to_string();
    }
    for m in [" feat. ", " feat ", " ft. ", " ft ", " featuring "] {
        if let Some(i) = low.find(m) {
            return s[..i].to_string();
        }
    }
    s.to_string()
}

fn album_tags(album: &str) -> BTreeSet<Tag> {
    tags_of(&fold(album))
        .unwrap_or_default()
        .into_iter()
        .filter(|t| matches!(t, Tag::Live | Tag::Karaoke | Tag::Cover | Tag::Instrumental | Tag::Remix | Tag::Acoustic))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    No,
    Doubtful,
    Sure,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Match {
    pub verdict: Verdict,
    pub score: f32,
    /// Por qué no es seguro, para enseñarlo en «Revisar».
    pub reasons: Vec<String>,
    /// El artista está escrito en otro alfabeto y hay que confirmarlo por otra vía.
    pub artist_unverified: bool,
    /// Coinciden el título o el artista, y no hay ninguna versión distinta por medio.
    pub same_name: bool,
    /// Es su videoclip, con casi la misma duración.
    pub clip: bool,
    /// Se parece en algo: si no hay nada mejor, merece la pena enseñarla.
    pub close: bool,
}

/// Lo que sabemos de la canción que buscamos.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Wanted {
    pub title: String,
    pub artists: Vec<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u32>,
    #[serde(default)]
    pub isrc: Option<String>,
    /// Cómo se llaman los artistas en su idioma: «Yuki Hayashi» es también «林ゆうき».
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
}

/// Parte «A, B & C feat. D» en artistas sueltos.
pub fn split_artists(s: &str) -> Vec<String> {
    let mut v = vec![s.to_string()];
    for sep in [", ", "; ", ";", " & ", " feat. ", " Feat. ", " ft. ", " x ", " X ", " / ", "、", " y ", " and ", " with "] {
        v = v.iter().flat_map(|p| p.split(sep)).map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
    }
    v
}

fn artist_names(a: &str) -> Vec<String> {
    let (out, inside) = brackets(a);
    let mut v = vec![fold(a), fold(&out)];
    v.extend(inside.iter().map(|p| fold(p)));
    v.extend(split_artists(a).iter().map(|p| fold(p)));
    v.retain(|x| !x.is_empty());
    v.dedup();
    v
}

enum ArtistFit {
    Same,
    /// Un nombre contiene al otro: «Bob Marley» y «Bob Marley & The Wailers».
    Partial,
    OtherScript,
    Different,
}

fn artist_fit(want: &[String], got: &[String]) -> ArtistFit {
    let w: Vec<String> = want.iter().flat_map(|a| artist_names(a)).collect();
    let g: Vec<String> = got.iter().flat_map(|a| artist_names(a)).collect();
    if w.is_empty() || g.is_empty() {
        return ArtistFit::Partial;
    }
    let mut partial = false;
    for a in &w {
        for b in &g {
            if similarity(a, b) >= 0.88 {
                return ArtistFit::Same;
            }
            let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
            partial |= short.chars().count() >= 3 && has_word(long, short);
        }
    }
    if partial {
        return ArtistFit::Partial;
    }
    // Manda el primero: «梅田サイファー, peko» puede venir como «UMEDA CYPHER».
    let (sw, sg) = (scripts(&want[0]), scripts(&got.join(" ")));
    if sw.disjoint(sg) { ArtistFit::OtherScript } else { ArtistFit::Different }
}

pub fn compare(want: &Wanted, got: &Track) -> Match {
    let (w, g) = (parse_title(&want.title), parse_title(&got.title));
    let mut reasons = Vec::new();
    let mut worst = Verdict::Sure;
    let mut limit = |v: Verdict, why: String, reasons: &mut Vec<String>| {
        worst = worst.min(v);
        reasons.push(why);
    };

    let mut title = 0f32;
    for a in &w.names {
        for b in &g.names {
            title = title.max(similarity(a, b));
        }
    }
    // «Artista - Título» en un vídeo suelto.
    title = title.max(similarity(&fold(&want.title), &fold(&got.title)));
    // El título buscado está entero dentro del otro, o al revés.
    let contained = {
        let (a, b) = (&w.base, &g.base);
        let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
        short.chars().count() >= 4 && has_word(long, short)
    };
    let title_other_script = title < 0.8 && scripts(&w.base).disjoint(scripts(&g.base));

    if title < 0.8 {
        if title_other_script {
            limit(Verdict::Doubtful, "título en otro alfabeto".into(), &mut reasons);
        } else if contained {
            limit(Verdict::Doubtful, "el título solo coincide en parte".into(), &mut reasons);
        } else {
            limit(Verdict::No, "título distinto".into(), &mut reasons);
        }
    } else if title < 0.92 {
        limit(Verdict::Doubtful, "título parecido, no igual".into(), &mut reasons);
    }

    let got_artists: Vec<String> = got.artists.iter().map(|a| a.name.clone()).collect();
    let mut artist_unverified = false;
    let artist = match artist_fit(&[&want.artists[..], &want.aliases].concat(), &got_artists) {
        ArtistFit::Same => 1.0,
        ArtistFit::Partial => 0.85,
        ArtistFit::OtherScript => {
            artist_unverified = true;
            limit(Verdict::Doubtful, "artista en otro alfabeto".into(), &mut reasons);
            0.5
        }
        ArtistFit::Different => {
            // En un vídeo subido por otro, el artista suele ir en el título.
            let in_title = want
                .artists
                .iter()
                .chain(&want.aliases)
                .any(|a| artist_names(a).iter().any(|n| n.chars().count() >= 2 && has_word(&fold(&got.title), n)));
            if in_title {
                limit(Verdict::Doubtful, "subida por otra cuenta".into(), &mut reasons);
                0.6
            } else {
                limit(Verdict::No, "artista distinto".into(), &mut reasons);
                0.0
            }
        }
    };

    // Versiones: cuentan el título y, si ayuda, el nombre del disco.
    let wa = want.album.as_deref().map(album_tags).unwrap_or_default();
    let ga = got.album.as_ref().map(|a| album_tags(&a.name)).unwrap_or_default();
    let miss: Vec<&Tag> = w.tags.iter().filter(|t| !g.tags.contains(*t) && !ga.contains(*t)).collect();
    let extra: Vec<&Tag> = g.tags.iter().filter(|t| !w.tags.contains(*t) && !wa.contains(*t)).collect();
    if !miss.is_empty() || !extra.is_empty() {
        let names = |v: &[&Tag]| v.iter().map(|t| tag_name(t)).collect::<Vec<_>>().join(", ");
        let why = match (miss.is_empty(), extra.is_empty()) {
            (false, true) => format!("se buscaba la versión: {}", names(&miss)),
            (true, false) => format!("es otra versión: {}", names(&extra)),
            _ => format!("versión distinta: {} en vez de {}", names(&extra), names(&miss)),
        };
        limit(Verdict::Doubtful, why, &mut reasons);
    } else if ga.iter().any(|t| !wa.contains(t) && !w.tags.contains(t)) {
        limit(
            Verdict::Doubtful,
            format!("disco de otra versión: {}", got.album.as_ref().map(|a| a.name.as_str()).unwrap_or("")),
            &mut reasons,
        );
    }

    let mut duration = 0.6;
    match (want.duration_ms, got.duration_ms) {
        (Some(a), Some(b)) => {
            let d = a.abs_diff(b);
            duration = match d {
                0..=2500 => 1.0,
                2501..=5000 => 0.85,
                5001..=10000 => 0.5,
                _ => 0.0,
            };
            // Con título y artista en otro alfabeto, la duración es lo único que se puede comprobar.
            let blind = title_other_script && artist_unverified;
            if d > 30_000 || (blind && d > 2500) {
                limit(Verdict::No, format!("dura {} s de diferencia", d / 1000), &mut reasons);
            } else if d > 5000 {
                limit(Verdict::Doubtful, format!("dura {} s de diferencia", d / 1000), &mut reasons);
            }
        }
        _ => {
            // Sin duración no se puede descartar otra grabación: hace falta que el disco coincida.
            let same_album = match (&want.album, &got.album) {
                (Some(a), Some(b)) => similarity(&fold(a), &fold(&b.name)) > 0.85,
                _ => false,
            };
            if got.video && !same_album {
                limit(Verdict::Doubtful, "sin duración para comprobarlo".into(), &mut reasons);
            }
        }
    }
    if got.video && reasons.is_empty() && duration < 1.0 {
        limit(Verdict::Doubtful, "es un vídeo, no la pista del disco".into(), &mut reasons);
    }

    let album = match (&want.album, &got.album) {
        (Some(a), Some(b)) => similarity(&fold(a), &fold(&b.name)),
        _ => 0.5,
    };
    let tag_fit = if miss.is_empty() && extra.is_empty() { 1.0 } else { 0.0 };
    let mut score = title * 0.35 + artist * 0.25 + duration * 0.2 + tag_fit * 0.12 + album * 0.08;
    if got.video {
        score -= 0.03;
    }
    let same_name = (title >= 0.92 || artist >= 0.85) && tag_fit == 1.0;
    // El videoclip de su propia cuenta: suele llevar unos segundos más al principio o al final.
    let clip = got.video && title >= 0.92 && artist == 1.0 && tag_fit == 1.0 && duration >= 0.5;
    let close = title >= 0.8 || contained || (artist >= 0.85 && duration == 1.0);
    Match { verdict: worst, score, reasons, artist_unverified, same_name, clip, close }
}

fn tag_name(t: &Tag) -> String {
    match t {
        Tag::Live => "directo".into(),
        Tag::Remix => "remix".into(),
        Tag::Instrumental => "instrumental".into(),
        Tag::Karaoke => "karaoke".into(),
        Tag::Cover => "versión de otro".into(),
        Tag::Acoustic => "acústica".into(),
        Tag::Demo => "maqueta".into(),
        Tag::Edit => "recortada".into(),
        Tag::Extended => "alargada".into(),
        Tag::Speed => "velocidad cambiada".into(),
        Tag::Rerecorded => "regrabada".into(),
        Tag::Language(l) => format!("idioma {l}"),
        Tag::TvSize => "corte de televisión".into(),
        Tag::Other(s) => s.clone(),
    }
}

/// Ordena de mejor a peor; a igual veredicto manda la puntuación y, si empatan, el orden de la fuente.
pub fn rank<'a>(want: &Wanted, got: &'a [Track]) -> Vec<(&'a Track, Match)> {
    let mut v: Vec<(&Track, Match)> = got.iter().map(|t| (t, compare(want, t))).collect();
    v.sort_by(|a, b| b.1.verdict.cmp(&a.1.verdict).then(b.1.score.total_cmp(&a.1.score)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::*;

    fn t(title: &str, artist: &str, album: &str, s: u32) -> Track {
        Track {
            title: title.into(),
            artists: split_artists(artist).into_iter().map(|name| ArtistRef { name, id: None }).collect(),
            album: (!album.is_empty()).then(|| AlbumRef { name: album.into(), id: None }),
            duration_ms: Some(s * 1000),
            isrc: None,
            cover: None,
            source: SourceRef::youtube("x"),
            video: false,
        }
    }
    fn w(title: &str, artist: &str, album: &str, s: u32) -> Wanted {
        Wanted {
            title: title.into(),
            artists: split_artists(artist),
            album: (!album.is_empty()).then(|| album.into()),
            duration_ms: (s > 0).then_some(s * 1000),
            ..Default::default()
        }
    }
    fn v(a: &Wanted, b: &Track) -> Verdict {
        compare(a, b).verdict
    }

    #[test]
    fn same_song_written_differently() {
        assert_eq!(
            v(
                &w("Bohemian Rhapsody - Remastered 2011", "Queen", "A Night at the Opera", 354),
                &t("Bohemian Rhapsody", "Queen", "A Night At The Opera (Deluxe)", 355)
            ),
            Verdict::Sure
        );
        assert_eq!(v(&w("DESPECHÁ", "ROSALÍA", "", 157), &t("Despecha", "Rosalia", "MOTOMAMI +", 158)), Verdict::Sure);
        assert_eq!(v(&w("Idol", "YOASOBI", "", 213), &t("アイドル (Idol)", "YOASOBI", "", 213)), Verdict::Sure);
        assert_eq!(
            v(
                &w("Stay (with Justin Bieber)", "The Kid LAROI, Justin Bieber", "", 141),
                &t("STAY", "The Kid LAROI & Justin Bieber", "", 142)
            ),
            Verdict::Sure
        );
        assert_eq!(v(&w("Umbrella (feat. JAY-Z)", "Rihanna", "", 275), &t("Umbrella", "Rihanna", "", 276)), Verdict::Sure);
    }

    #[test]
    fn versions_never_pass_as_original() {
        let o = w("Yesterday", "The Beatles", "Help!", 125);
        for bad in [
            "Yesterday (Live)",
            "Yesterday - Live at Budokan",
            "Yesterday (Remix)",
            "Yesterday (Instrumental)",
            "Yesterday (Karaoke Version)",
            "Yesterday - En Directo",
            "Yesterday (English Version)",
            "Yesterday (Sped Up)",
            "Yesterday (Demo)",
            "Yesterday Remix",
            "Yesterday (Piano Version)",
            "Yesterday (Acoustic)",
            "Yesterday (TV Size)",
            "Yesterday (らいぶ)",
        ] {
            assert_ne!(v(&o, &t(bad, "The Beatles", "", 125)), Verdict::Sure, "{bad}");
        }
        assert_ne!(v(&o, &t("Yesterday", "The Beatles", "Live at the BBC", 125)), Verdict::Sure);
    }

    #[test]
    fn asking_for_a_version_gets_that_version() {
        let l = w("夜に駆ける - Live", "YOASOBI", "", 260);
        assert_eq!(v(&l, &t("夜に駆ける (Live)", "YOASOBI", "", 260)), Verdict::Sure);
        assert_ne!(v(&l, &t("夜に駆ける", "YOASOBI", "", 260)), Verdict::Sure);
        assert_eq!(
            v(
                &w("All Too Well (Taylor's Version)", "Taylor Swift", "", 329),
                &t("All Too Well (Taylor's Version)", "Taylor Swift", "", 329)
            ),
            Verdict::Sure
        );
        assert_ne!(
            v(&w("All Too Well", "Taylor Swift", "", 329), &t("All Too Well (Taylor's Version)", "Taylor Swift", "", 329)),
            Verdict::Sure
        );
        assert_ne!(
            v(&w("Blinding Lights (Major Lazer Remix)", "The Weeknd", "", 200), &t("Blinding Lights", "The Weeknd", "", 200)),
            Verdict::Sure
        );
    }

    #[test]
    fn english_idol_is_not_idol() {
        // Caso real: las dos duran 3:34 en YouTube Music.
        assert_ne!(v(&w("アイドル", "YOASOBI", "アイドル", 214), &t("Idol", "YOASOBI", "Idol", 214)), Verdict::Sure);
        assert_eq!(v(&w("アイドル", "YOASOBI", "アイドル", 214), &t("アイドル", "YOASOBI", "アイドル", 214)), Verdict::Sure);
    }

    #[test]
    fn titles_that_look_like_versions() {
        assert!(parse_title("Live Forever").tags.is_empty());
        assert!(parse_title("Remix").tags.is_empty());
        assert!(parse_title("Vivo").tags.is_empty());
        assert_eq!(v(&w("Live Forever", "Oasis", "", 276), &t("Live Forever (Remastered)", "Oasis", "", 276)), Verdict::Sure);
        assert!(parse_title("Alive").tags.is_empty());
        assert!(parse_title("Song (Olive)").tags.is_empty());
    }

    #[test]
    fn other_script_artist_needs_checking() {
        let m = compare(&w("Lemon", "Kenshi Yonezu", "", 256), &t("Lemon", "米津玄師", "Lemon", 256));
        assert_eq!(m.verdict, Verdict::Doubtful);
        assert!(m.artist_unverified);
    }

    #[test]
    fn nothing_readable_and_another_length_is_another_song() {
        // Caso real: «In Other Words» de 우늘 salía como dudosa de una canción que no tiene nada que ver.
        assert_eq!(
            v(&w("In Other Words", "우늘", "The Korean Love Songs", 288), &t("하늘 끝에서 흘린 눈물", "Junyfore", "Vol. 1", 269)),
            Verdict::No
        );
    }

    #[test]
    fn different_songs() {
        assert_eq!(v(&w("Hello", "Adele", "", 295), &t("Hello", "Lionel Richie", "", 250)), Verdict::No);
        assert_eq!(v(&w("Lemon", "Kenshi Yonezu", "", 256), &t("KICK BACK", "米津玄師", "", 193)), Verdict::No);
    }
}
