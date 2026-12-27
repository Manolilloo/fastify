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
        _ => {
            eprintln!("Uso:\n  mp buscar <texto>\n  mp abrir <id de vídeo>\n  mp emparejar <lista.csv> <salida.json>");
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
    YouTube::new(Arc::new(RealHttp::default()))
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
    let (cat, ids) = (yt(), import::ArtistIds::default());
    let mut rows = Vec::new();
    for e in lists.iter().flat_map(|l| &l.entries) {
        let t = Instant::now();
        let f = import::find(&cat, &e.wanted, &ids);
        let ms = t.elapsed().as_millis() as u64;
        rows.push(match f {
            Ok(f) => serde_json::json!({"wanted": e.wanted, "found": f, "ms": ms}),
            Err(x) => serde_json::json!({"wanted": e.wanted, "error": x, "ms": ms}),
        });
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    std::fs::write(out, serde_json::to_vec_pretty(&rows)?)?;
    println!("{} canciones", rows.len());
    Ok(())
}
