//! Programa de consola para probar la lógica sin ventana.

use mp_core::format_ms;
use mp_core::{Track, matching::Wanted};
use mp_engine::{App, Command, Event, Paths, Status};
use mp_sources::{
    Catalog, Resolver, SearchKind,
    http::RealHttp,
    import,
    youtube::YouTube,
    ytdlp::{YtDlp, find_in_path},
};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = match a.as_slice() {
        ["buscar", q @ ..] if !q.is_empty() => search(&q.join(" ")),
        ["abrir", id] => open(id),
        ["emparejar", file, out] => match_file(file, out),
        ["letras", file, out] => lyrics_file(file, out),
        ["sonar", json, out, n] => play_list(json, out, n.parse().unwrap_or(100)),
        ["larga", json, minutes] => long_run(json, minutes.parse().unwrap_or(120.0)),
        ["salidas", folder] => outputs(folder),
        ["despues", songs @ ..] => after(songs),
        ["inicio", songs @ ..] => home(songs),
        ["traer", link] => bring(link),
        ["orden", all @ ..] if !all.is_empty() => orders(all),
        _ => {
            eprintln!(
                "Uso:\n  mp buscar <texto>\n  mp abrir <id de vídeo>\n  mp emparejar <lista.csv> <salida.json>\n  mp letras <emparejado.json> <salida.json>\n  mp sonar <emparejado.json> <salida.json> <cuántas>   mide cuánto tarda en sonar cada una\n  mp larga <emparejado.json> <minutos>                 suena sin parar y apunta cada corte\n  mp salidas <carpeta con música>                      pasa por todas las salidas de audio sin parar\n  mp despues <texto>...                                pone cada canción y dice qué sonaría después\n  mp inicio <texto>...                                 guarda esas canciones y enseña el Inicio que sale\n  mp traer <enlace o número de lista>                  trae una lista (o reintenta una que ya está) y dice cuánto tarda\n  mp orden <json>...                                   órdenes de docs/API.md, una cada 8 segundos\nCon MP_SILENT=1 no sale sonido por los altavoces."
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
    let list: Vec<serde_json::Value> = serde_json::from_slice(&std::fs::read(file)?)?;
    let (lib, cat) = (mp_lyrics::lrclib::LrcLib::new(Arc::new(RealHttp::default())), yt());
    let mut rows = Vec::new();
    let tracks = list.iter().filter_map(|r| serde_json::from_value::<Track>(r["found"]["candidates"][0]["track"].clone()).ok());
    for t in tracks {
        // Con los nombres que da YouTube, como hace la app.
        let w = &Wanted {
            title: t.title.clone(),
            artists: t.artists.iter().map(|a| a.name.clone()).collect(),
            album: t.album.as_ref().map(|a| a.name.clone()),
            duration_ms: t.duration_ms,
            isrc: None,
            aliases: Vec::new(),
        };
        let mut asked = Vec::new();
        let found = lib.find_with(w, &[], &mut |lang| {
            let n = cat.names(&t.source.id, lang)?;
            asked.push(n.clone().map(|n| (n.title, n.artists)));
            Ok(n)
        });
        rows.push(match found {
            Ok(c) => {
                let best = c.first().filter(|c| c.trusted);
                let unread = best.map(|b| {
                    let l = &b.lyrics;
                    let read = |t: &str| mp_lyrics::reading::read_line(t, l.language.as_deref(), &[]);
                    l.lines.iter().filter(|x| read(&x.text).is_some_and(|r| r.latin.chars().any(|c| c as u32 > 0x2FF))).count()
                });
                serde_json::json!({"title": w.title, "artist": w.artists.first(), "asked": asked, "found": c.len(), "trusted": c.iter().filter(|c| c.trusted).count(),
                    "sync": best.map(|b| b.lyrics.sync), "lang": best.and_then(|b| b.lyrics.language.clone()), "lines": best.map(|b| b.lyrics.lines.len()),
                    "delta_ms": best.and_then(|b| Some(b.duration_ms? as i64 - w.duration_ms? as i64)), "match": best.map(|b| format!("{} — {}", b.title, b.artist)), "sin_leer": unread})
            }
            Err(x) => serde_json::json!({"title": w.title, "error": x}),
        });
    }
    std::fs::write(out, serde_json::to_vec_pretty(&rows)?)?;
    Ok(())
}

// ---- con sonido de verdad ----

/// La app sin ventana, con sus datos aparte para no tocar los del usuario.
fn app(tx: mpsc::Sender<(Instant, Event)>) -> Result<App, Box<dyn std::error::Error>> {
    let tools = PathBuf::from("herramientas");
    let p = Paths {
        data: std::env::var_os("MP_DATA").map_or_else(|| "datos-prueba/app".into(), PathBuf::from),
        tools: tools.join("yt-dlp-app"),
        ytdlp: [tools.join("yt-dlp/yt-dlp.exe")].into_iter().chain(find_in_path()).collect(),
        libmpv: vec![tools.join("libmpv/libmpv-2.dll")],
        ear: None,
        silent: std::env::var_os("MP_SILENT").is_some(),
        no_update: true,
    };
    let a = App::open(&p, move |e| {
        let _ = tx.send((Instant::now(), e));
    })?;
    a.info().audio?;
    a.send(Command::Volume(0.02));
    Ok(a)
}

/// Las canciones seguras de un emparejado ya hecho.
fn matched(json: &str) -> Result<Vec<Track>, Box<dyn std::error::Error>> {
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&std::fs::read(json)?)?;
    let sure = rows.iter().filter(|r| r["found"]["verdict"] == "sure");
    Ok(sure.filter_map(|r| serde_json::from_value(r["found"]["candidates"][0]["track"].clone()).ok()).collect())
}

fn play_list(json: &str, out: &str, n: usize) -> R {
    let (tx, rx) = mpsc::channel();
    let a = app(tx)?;
    let mut rows = Vec::new();
    for t in matched(json)?.into_iter().take(n) {
        let id = a.remember(std::slice::from_ref(&t))?;
        while rx.try_recv().is_ok() {}
        let start = Instant::now();
        a.play(id.clone(), Some(0));
        let mut end = None;
        while let Ok((at, e)) = rx.recv_timeout(Duration::from_secs(40)) {
            if let Event::Player { state: s } = e {
                if s.status == Status::Playing && s.clock.rate > 0.0 && s.song.as_ref().is_some_and(|x| x.id == id[0]) {
                    end = Some(Ok((at - start).as_millis() as u64));
                    break;
                }
                if let Some(p) = s.problem {
                    end = Some(Err(p.message));
                    break;
                }
            }
        }
        println!("{:?}  {}", end, t.title);
        rows.push(match end {
            Some(Ok(ms)) => serde_json::json!({"id": t.source.id, "ms": ms}),
            Some(Err(e)) => serde_json::json!({"id": t.source.id, "error": e}),
            None => serde_json::json!({"id": t.source.id, "error": "no suena en 40 s"}),
        });
        // Un respiro, como haría una persona.
        std::thread::sleep(Duration::from_secs(10));
    }
    std::fs::write(out, serde_json::to_vec_pretty(&rows)?)?;
    Ok(())
}

fn long_run(json: &str, minutes: f64) -> R {
    let (tx, rx) = mpsc::channel();
    let a = app(tx)?;
    let ids = a.remember(&matched(json)?)?;
    a.play(ids, Some(0));
    let start = Instant::now();
    let (mut songs, mut cuts, mut silent, mut last) = (0, 0, Duration::ZERO, None::<(Instant, String)>);
    while start.elapsed().as_secs_f64() < minutes * 60.0 {
        let Ok((at, e)) = rx.recv_timeout(Duration::from_secs(5)) else { continue };
        let clock = (at - start).as_secs();
        let stamp = format!("{:>3}:{:02}", clock / 60, clock % 60);
        match e {
            Event::Player { state: s } => {
                let sounding = s.status == Status::Playing && s.clock.rate > 0.0;
                let title = s.song.map(|x| x.title).unwrap_or_default();
                match (&last, sounding) {
                    (Some((since, was)), true) => {
                        let gap = at - *since;
                        silent += gap;
                        if *was == title && songs > 0 {
                            cuts += 1;
                            println!("{stamp} CORTE de {gap:?} en {title}");
                        } else {
                            songs += 1;
                            println!("{stamp} {title} (hueco {} ms)", gap.as_millis());
                        }
                        last = None;
                    }
                    (None, false) => last = Some((at, title)),
                    _ => {}
                }
                if let Some(p) = s.problem {
                    println!("{stamp} {:?}: {}", p.kind, p.message);
                }
            }
            Event::Notice { code, title, message } => println!("{stamp} {code} · {title}: {message}"),
            _ => {}
        }
    }
    println!("{minutes} min: {songs} canciones, {cuts} cortes, {silent:?} sin sonido en total");
    Ok(())
}

/// Cambia de salida con la música puesta y comprueba que el reloj no se para ni salta.
/// Lo mismo que pide la interfaz, para ver qué contesta.
fn orders(all: &[&str]) -> R {
    let (tx, _rx) = mpsc::channel();
    let a = app(tx)?;
    for (i, o) in all.iter().enumerate() {
        if i > 0 {
            std::thread::sleep(Duration::from_secs(8));
        }
        println!("{}", a.call(serde_json::from_str(o)?)?);
    }
    Ok(())
}

/// Trae una lista, o reintenta lo que le falta a una que ya está, y cuenta cómo va.
fn bring(what: &str) -> R {
    let (tx, _rx) = mpsc::channel();
    let a = app(tx)?;
    let start = Instant::now();
    let list = match what.parse::<i64>() {
        Ok(n) => {
            println!("{} por buscar otra vez", a.retry_import(n)?);
            n
        }
        Err(_) => a.import_link(what)?.playlist,
    };
    println!("leída en {:.1} s", start.elapsed().as_secs_f64());
    let mut shown = 0;
    while let Some(p) = a.import_progress(list)? {
        let tenth = (p.total - p.pending) * 10 / p.total.max(1);
        if tenth != shown || p.pending == 0 {
            shown = tenth;
            println!(
                "{:>5.1} s: {} dentro, {} por revisar, {} sin rastro, {} por buscar",
                start.elapsed().as_secs_f64(),
                p.added,
                p.review,
                p.missing,
                p.pending
            );
        }
        if p.pending == 0 || start.elapsed() > Duration::from_secs(600) {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    for r in a.review()? {
        let w = &r.entry.wanted;
        println!("¿? {} — {} {:?}", w.title, w.artists.join(", "), w.duration_ms.map(format_ms));
        for c in r.candidates.iter().take(3) {
            let t = &c.track;
            println!("     {} — {} {:?} {:?}", t.title, t.artist_line(), t.duration_ms.map(format_ms), c.reasons);
        }
    }
    Ok(())
}

/// Guarda la primera canción que sale al buscar cada texto y enseña el Inicio que se prepara con ellas.
fn home(songs: &[&str]) -> R {
    use mp_engine::groups::Card;
    let (tx, _rx) = mpsc::channel();
    let a = app(tx)?;
    for text in songs {
        if let Some(t) = a.search(text, SearchKind::Songs)?.tracks.into_iter().next() {
            a.like(a.remember(&[t])?[0], true)?;
        }
    }
    let start = Instant::now();
    while a.home()?.refreshing && start.elapsed() < Duration::from_secs(300) {
        std::thread::sleep(Duration::from_millis(200));
    }
    println!("listo a los {} ms", start.elapsed().as_millis());
    let start = Instant::now();
    let view = a.home()?;
    println!("pedirlo ya listo: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    for g in view.groups {
        println!("\n{} ({:?}, {})", g.title, g.kind, g.items.len());
        for c in g.items.iter().take(10) {
            match c {
                Card::Track { track, .. } => println!("  {} — {}", track.title, track.artist_line()),
                Card::Song { song } => println!("  {}", song.title),
                Card::Album { album, .. } => println!("  {} — {} {:?} {}", album.title, album.artist, album.year, album.kind),
                Card::Artist { artist, .. } => println!("  {}", artist.name),
                Card::Mix { mix, .. } => {
                    println!("  {}: {} ({}, {} portadas)", mix.title, mix.subtitle, mix.tracks.len(), mix.covers.len())
                }
            }
        }
    }
    Ok(())
}

/// Pone la primera canción que sale al buscar cada texto y dice qué sonaría después.
fn after(songs: &[&str]) -> R {
    let (tx, rx) = mpsc::channel();
    let a = app(tx)?;
    for text in songs {
        let Some(t) = a.search(text, SearchKind::Songs)?.tracks.into_iter().next() else { continue };
        println!("\n{} — {}", t.title, t.artist_line());
        let start = Instant::now();
        a.play_track(&t)?;
        let mut sounds = false;
        while a.queue().items.len() < 2 && start.elapsed() < Duration::from_secs(30) {
            let _ = rx.recv_timeout(Duration::from_millis(100));
            if !sounds && a.player().status == Status::Playing {
                sounds = true;
                println!("  suena a los {} ms", start.elapsed().as_millis());
            }
        }
        println!("  cola a los {} ms", start.elapsed().as_millis());
        for i in a.queue().items.iter().skip(1) {
            println!("  {} — {}", i.song.title, i.song.artist_line());
        }
        a.send(mp_engine::Command::Stop);
        std::thread::sleep(Duration::from_secs(8));
    }
    Ok(())
}

fn outputs(folder: &str) -> R {
    let (tx, _rx) = mpsc::channel();
    let a = app(tx)?;
    a.add_folder(&std::fs::canonicalize(folder)?.to_string_lossy())?;
    let ids: Vec<i64> = a.songs("", false, 50, 0)?.iter().map(|s| s.id).collect();
    a.set_repeat(mp_engine::queue::Repeat::All);
    a.play(ids, Some(0));
    std::thread::sleep(Duration::from_secs(1));
    let all = a.devices().into_iter().map(|d| (Some(d.id), d.name));
    for (id, name) in all.chain([(None, "predeterminado".to_string())]) {
        let (uid, before, t) = (a.player().uid, a.clock().position(), Instant::now());
        a.send(Command::Device(id));
        std::thread::sleep(Duration::from_millis(2500));
        let (s, c) = (a.player(), a.clock());
        let lost = t.elapsed().as_millis() as f64 - (c.position() - before);
        let moved = if s.uid == uid { format!("se retrasa {lost:.0} ms") } else { "ha cambiado de canción".into() };
        println!("{name}: {:?}, {moved}", s.status);
    }
    Ok(())
}
