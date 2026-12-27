//! Formatos de letra: LRC, LRC con tiempos por palabra y el `lyricsfile` de LRCLIB.

use crate::model::{Line, Lyrics, Word};
use serde::Deserialize;

/// `mm:ss`, `mm:ss.x`, `mm:ss.xx`, `mm:ss.xxx` o `mm:ss:xx`.
fn stamp(s: &str) -> Option<i64> {
    let (m, rest) = s.trim().split_once(':')?;
    let (sec, frac) = rest.split_once(['.', ':']).unwrap_or((rest, ""));
    let num = |s: &str| {
        (!s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<i64>().ok()).flatten()
    };
    let ms = match frac.len() {
        0 => 0,
        1 => num(frac)? * 100,
        2 => num(frac)? * 10,
        3 => num(frac)?,
        _ => return None,
    };
    Some(num(m)? * 60_000 + num(sec)? * 1000 + ms)
}

/// Lee LRC. Sin ningún tiempo, lo trata como texto corrido.
pub fn parse_lrc(text: &str) -> Lyrics {
    let mut offset = 0i64;
    let mut lines: Vec<Line> = Vec::new();
    let mut plain: Vec<Line> = Vec::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        let mut meta = false;
        while let Some(r) = rest.strip_prefix('[') {
            let Some((tag, after)) = r.split_once(']') else { break };
            match stamp(tag) {
                Some(t) => times.push(t),
                None => match tag.split_once(':') {
                    Some((k, v))
                        if times.is_empty() && k.chars().all(|c| c.is_ascii_alphabetic() || c == '#') && k.len() <= 8 =>
                    {
                        meta = true;
                        if k.eq_ignore_ascii_case("offset") {
                            offset = v.trim().trim_start_matches('+').parse().unwrap_or(0);
                        }
                    }
                    // «[Estribillo]» es texto.
                    _ => break,
                },
            }
            rest = after.trim_start();
        }
        if times.is_empty() {
            if !meta {
                plain.push(Line { text: rest.into(), ..Default::default() });
            }
            continue;
        }
        let at = |t: i64| (t - offset).clamp(0, u32::MAX as i64) as u32;
        let (text, words, end) = inline_words(rest, &at);
        for t in &times {
            // Con varias marcas, los tiempos por palabra solo valen para la primera aparición.
            let words = if times.len() == 1 { words.clone() } else { Vec::new() };
            lines.push(Line {
                start_ms: Some(at(*t)),
                end_ms: if times.len() == 1 { end } else { None },
                text: text.clone(),
                words,
                extra: None,
            });
        }
    }
    if lines.is_empty() {
        while plain.last().is_some_and(|l| l.text.is_empty()) {
            plain.pop();
        }
        return Lyrics { lines: plain, ..Default::default() }.finish();
    }
    lines.sort_by_key(|l| l.start_ms);
    // Dos textos con el mismo tiempo: original y traducción.
    let mut merged: Vec<Line> = Vec::with_capacity(lines.len());
    for l in lines {
        match merged.last_mut() {
            Some(p) if p.start_ms == l.start_ms && !p.text.is_empty() && !l.text.is_empty() => {
                if p.extra.is_none() && p.text != l.text {
                    p.extra = Some(l.text);
                }
            }
            Some(p) if p.start_ms == l.start_ms && p.text.is_empty() => *p = l,
            _ => merged.push(l),
        }
    }
    Lyrics { lines: merged, ..Default::default() }.finish()
}

/// `<00:12.34>palabra <00:12.90>otra`. Devuelve el texto limpio, las piezas y el final si venía marcado.
fn inline_words(s: &str, at: &dyn Fn(i64) -> u32) -> (String, Vec<Word>, Option<u32>) {
    if !s.contains('<') {
        return (s.trim().into(), Vec::new(), None);
    }
    let (mut text, mut words, mut end) = (String::new(), Vec::<Word>::new(), None);
    let mut rest = s;
    let mut now: Option<u32> = None;
    loop {
        let next = rest.char_indices().filter(|(_, c)| *c == '<').find_map(|(i, _)| {
            let close = rest[i..].find('>')? + i;
            Some((i, close, stamp(&rest[i + 1..close])?))
        });
        let piece = &rest[..next.map_or(rest.len(), |n| n.0)];
        if !piece.trim().is_empty() {
            text.push_str(piece);
            if let Some(t) = now {
                words.push(Word { text: piece.into(), start_ms: t, end_ms: 0 });
            }
        } else if !piece.is_empty() && !text.is_empty() {
            text.push(' ');
        }
        let Some((_, close, t)) = next else { break };
        let t = at(t);
        if let Some(w) = words.last_mut().filter(|w| w.end_ms == 0) {
            w.end_ms = t;
        }
        if rest[close + 1..].trim().is_empty() {
            end = Some(t);
        }
        now = Some(t);
        rest = &rest[close + 1..];
    }
    (text.split_whitespace().collect::<Vec<_>>().join(" "), words, end)
}

#[derive(Deserialize)]
struct FileDoc {
    #[serde(default)]
    metadata: Option<FileMeta>,
    #[serde(default)]
    lines: Vec<FileLine>,
}
#[derive(Deserialize)]
struct FileMeta {
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    instrumental: Option<bool>,
}
#[derive(Deserialize)]
struct FileLine {
    #[serde(default)]
    text: Option<String>,
    start_ms: Option<i64>,
    end_ms: Option<i64>,
    #[serde(default)]
    words: Option<Vec<FileWord>>,
}
#[derive(Deserialize)]
struct FileWord {
    #[serde(default)]
    text: Option<String>,
    start_ms: Option<i64>,
    end_ms: Option<i64>,
}

/// El YAML de LRCLIB. `None` si no se entiende: entonces se usa su LRC.
pub fn parse_lyricsfile(text: &str) -> Option<Lyrics> {
    // El tamaño real ronda los 15 KB; algo cien veces mayor no es una letra.
    if text.len() > 2_000_000 {
        return None;
    }
    let d: FileDoc = serde_yaml_ng::from_str(text).ok()?;
    let ms = |v: Option<i64>| v.and_then(|v| u32::try_from(v).ok());
    let lines: Vec<Line> = d
        .lines
        .into_iter()
        .map(|l| {
            let words: Option<Vec<Word>> = l
                .words
                .unwrap_or_default()
                .into_iter()
                .map(|w| {
                    Some(Word { text: w.text.unwrap_or_default(), start_ms: ms(w.start_ms)?, end_ms: ms(w.end_ms).unwrap_or(0) })
                })
                .collect();
            Line {
                start_ms: ms(l.start_ms),
                end_ms: ms(l.end_ms),
                text: l.text.unwrap_or_default(),
                words: words.unwrap_or_default(),
                extra: None,
            }
        })
        .collect();
    let meta = d.metadata;
    let instrumental = meta.as_ref().and_then(|m| m.instrumental).unwrap_or(false);
    if lines.is_empty() && !instrumental {
        return None;
    }
    let mut l = Lyrics { lines, instrumental, ..Default::default() }.finish();
    l.language = l.language.or(meta.and_then(|m| m.language).filter(|s| (2..=3).contains(&s.len())));
    Some(l)
}

/// Escribe la letra en LRC, con los tiempos de cada palabra si los hay, para corregirla a mano.
pub fn to_lrc(l: &Lyrics) -> String {
    let t = |ms: u32| format!("{:02}:{:02}.{:02}", ms / 60_000, ms / 1000 % 60, ms / 10 % 100);
    let mut out = String::new();
    for (i, line) in l.lines.iter().enumerate() {
        if let Some(s) = line.start_ms {
            out += &format!("[{}]", t(s));
        }
        for w in &line.words {
            out += &format!("<{}>{}", t(w.start_ms), w.text);
        }
        match line.words.last() {
            Some(w) => out += &format!("<{}>", t(w.end_ms)),
            None => {
                out += &line.text;
                // Si acaba antes de que empiece la siguiente, hay que decirlo.
                let next = l.lines.get(i + 1).and_then(|n| n.start_ms);
                if let Some(e) = line.end_ms.filter(|_| line.end_ms != next) {
                    out += &format!("<{}>", t(e));
                }
            }
        }
        out.push('\n');
        if let (Some(e), Some(s)) = (&line.extra, line.start_ms) {
            out += &format!("[{}]{e}\n", t(s));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Sync;

    #[test]
    fn written_and_read_again() {
        let src = "[00:10.00]<00:10.00>uno <00:10.50>dos <00:11.00>tres<00:12.00>\n[00:13.00]línea sola\n[00:15.20]otra línea\n[00:15.20]traducción\n";
        let a = parse_lrc(src);
        assert_eq!(parse_lrc(&to_lrc(&a)), a);
        let words =
            parse_lrc("[00:01.00]<00:01.00>uno <00:01.50>dos<00:02.00>\n[00:03.00]<00:03.00>tres <00:03.50>cuatro<00:04.00>");
        assert!(words.lines[0].words.len() == 2);
        assert_eq!(parse_lrc(&to_lrc(&words)), words);
        let plain = parse_lrc("sin tiempos\nninguno");
        assert_eq!(parse_lrc(&to_lrc(&plain)), plain);
    }

    #[test]
    fn basic_lrc() {
        let l = parse_lrc(
            "[ar:Alguien]\r\n[offset:+500]\r\n[00:12.50]Primera\r\n[00:15.5]Segunda\r\n[00:18.123]\r\n[01:00:20]Última",
        );
        assert_eq!(l.lines.len(), 4);
        assert_eq!(l.lines.iter().map(|l| l.start_ms.unwrap()).collect::<Vec<_>>(), [12_000, 15_000, 17_623, 59_700]);
        assert_eq!(l.lines[0].end_ms, Some(15_000));
        assert_eq!(l.lines[2].text, "", "los huecos instrumentales se conservan");
        assert_eq!(l.sync, Sync::Line);
    }

    #[test]
    fn repeated_chorus_and_translation() {
        let l = parse_lrc("[00:10.00][00:50.00]Coro\n[00:20.00]夜に\n[00:20.00]En la noche");
        assert_eq!(l.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Coro", "夜に", "Coro"]);
        assert_eq!(l.lines[1].extra.as_deref(), Some("En la noche"));
    }

    #[test]
    fn enhanced_lrc() {
        let src: String = (0..6)
            .map(|i| {
                format!(
                    "[00:{:02}.00] <00:{:02}.00> uno <00:{:02}.30> dos <00:{:02}.90> tres <00:{:02}.50>\n",
                    i * 5,
                    i * 5,
                    i * 5,
                    i * 5,
                    i * 5 + 1
                )
            })
            .collect();
        let l = parse_lrc(&src);
        assert_eq!((l.sync, l.lines[0].text.as_str(), l.lines[0].words.len()), (Sync::Word, "uno dos tres", 3));
        assert_eq!((l.lines[0].words[2].end_ms, l.lines[0].end_ms), (1500, Some(1500)));
        assert_eq!(l.lines[0].words.iter().map(|w| w.text.as_str()).collect::<String>(), "uno dos tres");
    }

    #[test]
    fn plain_text_and_oddities() {
        let l = parse_lrc("[Estribillo]\nHola <3\n\nAdiós\n\n");
        assert_eq!((l.sync, l.lines.len()), (Sync::None, 4));
        assert_eq!(l.lines[1].text, "Hola <3");
        assert_eq!(parse_lrc("").lines.len(), 0);
        assert_eq!(parse_lrc("[00:01.00]te <3 mucho").lines[0].text, "te <3 mucho");
        assert_eq!(parse_lrc("[99999:00.00]x").sync, Sync::None);
        // Un desfase mayor que el tiempo no puede dar negativos.
        assert_eq!(parse_lrc("[offset:9000]\n[00:01.00]x").lines[0].start_ms, Some(0));
    }

    #[test]
    fn lyricsfile_with_the_false_mark() {
        // Misma forma que el archivo real de «Lemon» (id 5394409), con texto inventado.
        let y: String = "version: '1.0'\nmetadata:\n  title: Lemon\n  instrumental: false\n  language: ja\nlines:\n".to_string()
            + &(0..8).map(|i| format!("- text: 夏の終わりの道を歩いた\n  start_ms: {0}\n  end_ms: {1}\n  words:\n  - text: 夏の終わりの道を歩いた\n    start_ms: {0}\n", i * 5000, i * 5000 + 4000)).collect::<String>();
        let l = parse_lyricsfile(&y).unwrap();
        assert_eq!((l.sync, l.language.as_deref()), (Sync::Line, Some("ja")));
        assert_eq!(l.lines[0].end_ms, Some(4000));
    }

    #[test]
    fn broken_lyricsfile() {
        assert!(parse_lyricsfile("{{{{").is_none());
        assert!(parse_lyricsfile("lines: 3").is_none());
        assert!(parse_lyricsfile("version: 1").is_none());
        assert!(parse_lyricsfile("metadata:\n  instrumental: true\n").unwrap().instrumental);
        // Tiempos negativos: se queda la línea sin tiempo en vez de romperse.
        assert_eq!(parse_lyricsfile("lines:\n- text: a\n  start_ms: -5\n").unwrap().sync, Sync::None);
    }
}
