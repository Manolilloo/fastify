//! Programa de consola para probar la lógica sin ventana.

use mp_core::format_ms;
use mp_sources::{
    Catalog, Resolver, SearchKind,
    http::RealHttp,
    import,
    youtube::YouTube,
    ytdlp::{YtDlp, find_in_path},
};
use std::{sync::Arc, time::Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match a.as_slice() {
        ["buscar", q @ ..] if !q.is_empty() => search(&q.join(" ")),
        ["abrir", id] => open(id),
        ["emparejar", file, out] => match_file(file, out),
        ["letras", file, out] => lyrics_file(file, out),
        _ => {
            eprintln!(
                "Uso:\n  mp buscar <texto>\n  mp abrir <id de vídeo>\n  mp emparejar <lista.csv> <salida.json>\n  mp letras <lista.csv> <salida.json>"
            );
            std::process::exit(2);
        }
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

type R = Result<(), Box<dyn std::error::Error>>;

fn yt() -> YouTube {
    YouTube::new(Arc::new(RealHttp::default()), Arc::default())
}

fn search(q: &str) -> R {
    for t in yt().search(q, SearchKind::Songs)?.tracks {
        println!(
            "{}  {:>6}  {} — {}  [{}]",
            t.source.id,
            t.duration_ms.map(format_ms).unwrap_or_default(),
            t.title,
            t.artist_line(),
            t.album.map(|a| a.name).unwrap_or_default()
        );
    }
    Ok(())
}

fn open(id: &str) -> R {
    let y = YtDlp::new("herramientas/yt-dlp-app", find_in_path());
    let t = Instant::now();
    let p = y.resolve(id)?;
    println!("{} {} kb/s {:?} bytes en {:?}", p.codec, p.bitrate.unwrap_or(0), p.size, t.elapsed());
    Ok(())
}

fn match_file(file: &str, out: &str) -> R {
    let lists = import::parse_file(file, &std::fs::read(file)?)?;
    let (cat, ids) = (yt().background(), import::ArtistIds::default());
    let mut rows = Vec::new();
    for e in lists.iter().flat_map(|l| &l.entries) {
        let t = Instant::now();
        let f = import::find(&cat, &e.wanted, &ids);
        let ms = t.elapsed().as_millis() as u64;
        rows.push(match f {
            Ok(f) => serde_json::json!({"wanted": e.wanted, "found": f, "ms": ms}),
            Err(x) => serde_json::json!({"wanted": e.wanted, "error": x, "ms": ms}),
        });
    }
    std::fs::write(out, serde_json::to_vec_pretty(&rows)?)?;
    println!("{} canciones", rows.len());
    Ok(())
}

/// Mide qué letras hay para una lista. Guarda cifras, no letras.
fn lyrics_file(file: &str, out: &str) -> R {
    let lists = import::parse_file(file, &std::fs::read(file)?)?;
    let lib = mp_lyrics::lrclib::LrcLib::new(Arc::new(RealHttp::default()));
    let mut rows = Vec::new();
    for e in lists.iter().flat_map(|l| &l.entries) {
        let w = &e.wanted;
        rows.push(match lib.find(w) {
            Ok(c) => {
                let best = c.first().filter(|c| c.trusted);
                let unread = best.map(|b| {
                    let l = &b.lyrics;
                    let read = |t: &str| mp_lyrics::reading::read_line(t, l.language.as_deref(), &[]);
                    l.lines.iter().filter(|x| read(&x.text).is_some_and(|r| r.latin.chars().any(|c| c as u32 > 0x2FF))).count()
                });
                serde_json::json!({"title": w.title, "artist": w.artists.first(), "found": c.len(), "trusted": c.iter().filter(|c| c.trusted).count(),
                    "sync": best.map(|b| b.lyrics.sync), "lang": best.and_then(|b| b.lyrics.language.clone()), "lines": best.map(|b| b.lyrics.lines.len()),
                    "delta_ms": best.and_then(|b| Some(b.duration_ms? as i64 - w.duration_ms? as i64)), "match": best.map(|b| format!("{} — {}", b.title, b.artist)), "sin_leer": unread})
            }
            Err(x) => serde_json::json!({"title": w.title, "error": x}),
        });
    }
    std::fs::write(out, serde_json::to_vec_pretty(&rows)?)?;
    Ok(())
}
