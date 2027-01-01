//! La app entera, por la misma puerta que usa la interfaz.

mod common;
use common::*;
use mp_audio::Surround;
use mp_core::ErrorKind;
use mp_engine::{
    Command, Event, Status,
    app::{App, Settings},
};
use mp_lyrics::Sync as Quality;
use mp_sources::TimedLine;
use mp_sources::{SearchKind, http::Fake};
use serde_json::json;
use std::{
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

#[test]
fn search_play_like_and_history() {
    let t = T::new("uso");
    *t.net.catalog.lock().unwrap() = vec![track("a", "Uno"), track("b", "Dos")];
    assert!(t.app.search("  ", SearchKind::Songs).unwrap().tracks.is_empty());
    assert_eq!(*t.net.searches.lock().unwrap(), 0);
    let found = t.app.search("uno", SearchKind::Songs).unwrap().tracks;
    // Volver a los mismos resultados no gasta otra petición; buscar otra cosa, sí.
    assert_eq!(t.app.search(" uno ", SearchKind::Songs).unwrap().tracks.len(), found.len());
    assert_eq!(*t.net.searches.lock().unwrap(), 1);
    t.app.search("uno", SearchKind::Videos).unwrap();
    assert_eq!(*t.net.searches.lock().unwrap(), 2);
    *t.net.offline.lock().unwrap() = true;
    assert_eq!(t.app.search("dos", SearchKind::Songs).unwrap_err().kind, ErrorKind::Offline);
    *t.net.offline.lock().unwrap() = false;
    assert_eq!(t.app.search("dos", SearchKind::Songs).unwrap().tracks.len(), 2, "un fallo no se recuerda");
    let ids = t.app.remember(&found).unwrap();
    t.app.play(ids.clone(), Some(0));
    t.until("que suene", |a| a.player().status == Status::Playing);
    // Escuchar algo no lo mete en la biblioteca; el me gusta, sí, y se ve en lo que suena.
    assert!(t.app.songs("", false, 10, 0).unwrap().is_empty());
    t.app.like(ids[0], true).unwrap();
    t.until("me gusta", |a| a.player().song.unwrap().liked);
    assert_eq!(t.app.songs("uno", true, 10, 0).unwrap().len(), 1);
    t.app.correct(ids[0], "title", "Uno corregido").unwrap();
    t.until("título", |a| a.player().song.unwrap().title == "Uno corregido");
    t.app.enqueue(vec![ids[0]], true).unwrap();
    let q = t.app.queue();
    assert_eq!((q.index, q.items.iter().map(|i| i.song.id).collect::<Vec<_>>()), (Some(0), vec![ids[0], ids[0], ids[1]]));
    assert!(t.events.lock().unwrap().iter().any(|e| matches!(e, Event::Library)));
    let i = t.app.info();
    assert_eq!((i.library, i.ytdlp), ("normal", Ok("prueba".into())));
}

#[test]
fn closed_list_of_requests() {
    let t = T::new("api");
    *t.net.catalog.lock().unwrap() = vec![track("a", "Uno")];
    let call = |v| t.app.call(v);
    let r = call(serde_json::json!({"cmd": "search", "args": {"query": "uno", "kind": "songs"}})).unwrap();
    call(serde_json::json!({"cmd": "play_tracks", "args": {"tracks": r["tracks"], "start": 0}})).unwrap();
    t.until("que suene", |a| a.player().status == Status::Playing);
    let p = call(serde_json::json!({"cmd": "player"})).unwrap();
    assert_eq!((p["status"].as_str(), p["song"]["title"].as_str()), (Some("playing"), Some("Uno")));
    let r = call(serde_json::json!({"cmd": "import_file", "args": {"name": "l.txt", "data": "VW5vIC0gRG9z"}})).unwrap();
    assert_eq!(r[0]["total"], 1);
    assert!(call(serde_json::json!({"cmd": "format_disk"})).is_err());
    assert!(call(serde_json::json!({"cmd": "seek", "args": {"ms": "x"}})).is_err());
}

const CSV: &str = "Track Name,Artist Name(s),Track Duration (ms),ISRC\n\
    Primera,Artista de prueba,200000,AAA111\n\
    Segunda,Artista de prueba,200000,\n\
    Tercera (Live),Artista de prueba,200000,\n\
    No existe,Nadie conocido,200000,\n";

#[test]
fn import_with_review() {
    let t = T::new("importar");
    *t.net.catalog.lock().unwrap() = vec![track("1", "Primera"), track("2", "Segunda"), track("3", "Tercera")];
    let r = t.app.import_file("Mi lista.csv", CSV.as_bytes()).unwrap();
    assert_eq!((r.len(), r[0].name.as_str(), r[0].total), (1, "Mi lista", 4));
    let id = r[0].playlist;
    t.until("buscarlas todas", |a| a.import_progress(id).unwrap().is_none_or(|p| p.pending == 0));
    let titles = |a: &App| a.playlist(id).unwrap().iter().map(|e| e.song.title.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&t.app), ["Primera", "Segunda"]);
    let review = t.app.review().unwrap();
    assert_eq!(review.iter().map(|r| r.entry.wanted.title.as_str()).collect::<Vec<_>>(), ["Tercera (Live)", "No existe"]);
    // Se elige una para la tercera y se descarta la otra.
    t.app.accept_review(review[0].id, &track("3v", "Tercera (en directo)")).unwrap();
    t.app.dismiss_review(review[1].id).unwrap();
    assert_eq!(titles(&t.app), ["Primera", "Segunda", "Tercera (en directo)"]);
    assert!(t.app.review().unwrap().is_empty());
    assert!(t.events.lock().unwrap().iter().any(|e| matches!(e, Event::Import { playlist } if *playlist == id)));
}

#[test]
fn import_survives_network_and_restart() {
    let d = dir("importar-corte");
    let net: Arc<Net> = Arc::default();
    *net.catalog.lock().unwrap() = vec![track("1", "Primera"), track("2", "Segunda")];
    *net.offline.lock().unwrap() = true;
    let t = open(&d, net.clone());
    let id = t.app.import_file("x.csv", CSV.as_bytes()).unwrap()[0].playlist;
    sleep(Duration::from_millis(200));
    assert_eq!(t.app.import_progress(id).unwrap().unwrap().pending, 4, "sin red no se da ninguna por perdida");
    drop(t);
    *net.offline.lock().unwrap() = false;
    let t = open(&d, net);
    t.until("seguir donde iba", |a| a.import_progress(id).unwrap().is_none_or(|p| p.pending == 0));
    assert_eq!(t.app.playlist(id).unwrap().len(), 2);
}

#[test]
fn import_links_and_bad_input() {
    let t = T::new("enlaces");
    *t.net.catalog.lock().unwrap() = vec![track("dQw4w9WgXcQ", "Del enlace")];
    let r =
        t.app.import_file("enlaces.txt", b"https://youtu.be/dQw4w9WgXcQ\nhttps://www.youtube.com/watch?v=aaaaaaaaaaa\n").unwrap();
    t.until("los dos", |a| a.playlist(r[0].playlist).unwrap().len() == 2);
    assert_eq!(t.app.playlist(r[0].playlist).unwrap()[0].song.title, "Del enlace");
    assert!(t.app.import_link("https://open.spotify.com/playlist/x").is_err());
    // Una lista de Spotify: llegan los nombres y cada canción se busca.
    *t.net.catalog.lock().unwrap() = vec![track("dQw4w9WgXcQ", "Del enlace")];
    let page = r#"<script id="__NEXT_DATA__">{"props":{"pageProps":{"state":{"data":{"entity":{"type":"playlist","name":"De fuera","trackList":[{"title":"Del enlace","subtitle":"Artista de prueba","entityType":"track"}]}}}}}}</script>"#;
    t.net.pages.lock().unwrap().insert("/embed/playlist/".into(), page.into());
    let r = t.app.import_link("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=1").unwrap();
    assert_eq!((r.name.as_str(), r.total, r.capped), ("De fuera", 1, false));
    t.until("la de Spotify", |a| a.playlist(r.playlist).unwrap().len() == 1);
    assert!(t.app.import_link("hola").is_err());
}

fn lrc_reply(synced: &str) -> Vec<u8> {
    serde_json::json!({
        "id": 7, "trackName": "Canción a", "artistName": "Artista de prueba", "albumName": "", "duration": 200.0,
        "instrumental": false, "plainLyrics": "x", "syncedLyrics": synced
    })
    .to_string()
    .into_bytes()
}

#[test]
fn lyrics_are_fetched_once_and_can_be_corrected() {
    let t = T::new("letras");
    // Texto inventado para la prueba.
    let body = lrc_reply("[00:01.00]夜の空\n[00:05.00]二行目");
    t.web.set("/api/get", Fake::Reply(200, body.clone()));
    t.web.set("/api/search", Fake::Reply(200, [b"[", &body[..], b"]"].concat()));
    let id = t.app.remember(&[track("a", "Canción a")]).unwrap()[0];
    t.app.play(vec![id], Some(0));
    // Se busca sola al sonar.
    let t0 = Instant::now();
    while !t.events.lock().unwrap().iter().any(|e| matches!(e, Event::Lyrics { song } if *song == id)) {
        assert!(t0.elapsed() < Duration::from_secs(5));
        sleep(Duration::from_millis(10));
    }
    let calls = t.web.calls.load(std::sync::atomic::Ordering::SeqCst);
    let v = t.app.lyrics(id).unwrap();
    assert_eq!((v.sync, v.lines.len(), v.source.as_deref(), v.chosen), (Quality::Line, 2, Some("lrclib"), false));
    assert_eq!(v.lines[0].reading.as_ref().unwrap().latin, "yoru no sora");
    assert_eq!(t.web.calls.load(std::sync::atomic::Ordering::SeqCst), calls, "ya estaba guardada");
    // Lectura corregida, desfase y letra a mano.
    let v = t.app.fix_reading(id, "空", "から").unwrap();
    assert_eq!(v.lines[0].reading.as_ref().unwrap().latin, "yoru no kara");
    t.app.lyrics_offset(id, -350).unwrap();
    assert_eq!(t.app.lyrics(id).unwrap().offset_ms, -350);
    let text = t.app.lyrics_text(id).unwrap().replace("二行目", "三行目");
    let v = t.app.write_lyrics(id, &text).unwrap();
    assert_eq!((v.lines[1].line.text.as_str(), v.chosen, v.source.as_deref()), ("三行目", true, Some("mano")));
    assert_eq!((v.offset_ms, v.lines[1].line.start_ms), (-350, Some(5000)));
    let v = t.app.reset_lyrics(id).unwrap();
    assert_eq!((v.lines[1].line.text.as_str(), v.chosen), ("二行目", false));
    let o = t.app.lyrics_options(id, Some("Canción a"), None).unwrap();
    assert!(t.app.choose_lyrics(id, &o[0]).unwrap().chosen);
}

#[test]
fn lyrics_under_the_original_name() {
    let t = T::new("letras-nombre");
    let rec =
        String::from_utf8(lrc_reply("[00:01.00]夜の空\n[00:05.00]二行目")).unwrap().replace("Artista de prueba", "見本の歌手");
    t.web.set("artist_name=Artista", Fake::Reply(200, b"[]".to_vec()));
    t.web.set("?q=", Fake::Reply(200, b"[]".to_vec()));
    t.web.set("track_name=", Fake::Reply(200, format!("[{rec}]").into_bytes()));
    let ids = t.app.remember(&[track("a", "Canción a"), track("b", "Canción a")]).unwrap();
    // Si no se puede preguntar el nombre, no se da por «sin letra»: se probará luego.
    *t.net.offline.lock().unwrap() = true;
    assert_eq!(t.app.lyrics(ids[0]).unwrap_err().kind, ErrorKind::Offline);
    assert!(!t.app.lyrics_options(ids[0], None, None).unwrap()[0].trusted);
    *t.net.offline.lock().unwrap() = false;
    *t.net.native.lock().unwrap() = Some("見本の歌手".into());
    assert_eq!(t.app.lyrics(ids[0]).unwrap().lines.len(), 2);
    // Aprendido: con otra canción suya no se vuelve a preguntar.
    let n = *t.net.native_calls.lock().unwrap();
    assert_eq!(t.app.lyrics(ids[1]).unwrap().lines.len(), 2);
    assert_eq!(*t.net.native_calls.lock().unwrap(), n);
}

/// Una letra difícil de encontrar no hace esperar a la de la canción siguiente, ni se busca dos veces.
#[test]
fn slow_lyrics_do_not_hold_back_others() {
    let t = T::new("letras-lentas");
    let good = String::from_utf8(lrc_reply("[00:01.00]una\n[00:05.00]dos")).unwrap().replace("Canción a", "Fácil");
    t.web.set("track_name=F", Fake::Reply(200, format!("[{good}]").into_bytes()));
    t.web.set("/api/search", Fake::Reply(200, b"[]".to_vec()));
    let ids = t.app.remember(&[track("a", "Difícil"), track("b", "Fácil")]).unwrap();
    *t.net.slow.lock().unwrap() = Duration::from_millis(400);
    std::thread::scope(|s| {
        let two: Vec<_> = (0..2).map(|_| s.spawn(|| t.app.lyrics(ids[0]).unwrap())).collect();
        t.until("que empiece", |_| *t.net.native_calls.lock().unwrap() > 0);
        assert_eq!(t.app.lyrics(ids[1]).unwrap().lines.len(), 2);
        assert!(two.iter().all(|h| !h.is_finished()), "la fácil ha esperado a la difícil");
        two.into_iter().for_each(|h| assert!(h.join().unwrap().lines.is_empty()));
    });
    // Sin nombre en otro idioma, se pregunta en japonés y en coreano: una vez cada uno.
    assert_eq!(*t.net.native_calls.lock().unwrap(), 2);
}

#[test]
fn lyrics_missing_or_offline() {
    let t = T::new("sin-letra");
    let id = t.app.remember(&[track("a", "Canción a")]).unwrap()[0];
    // Sin red es un error y no se apunta nada; si de verdad no hay, sí.
    assert_eq!(t.app.lyrics(id).unwrap_err().kind, ErrorKind::Offline);
    t.web.set("/api/get", Fake::Reply(404, b"{}".to_vec()));
    t.web.set("/api/search", Fake::Reply(200, b"[]".to_vec()));
    let v = t.app.lyrics(id).unwrap();
    assert!(v.source.is_none() && v.lines.is_empty());
    let calls = t.web.calls.load(std::sync::atomic::Ordering::SeqCst);
    t.app.lyrics(id).unwrap();
    assert_eq!(t.web.calls.load(std::sync::atomic::Ordering::SeqCst), calls);
}

/// Sin letra en LRCLIB vale la de YouTube, y se ve que las palabras van a ojo.
#[test]
fn lyrics_from_youtube_when_there_are_no_others() {
    let t = T::new("letra-youtube");
    let line = |a: u32, b: u32, x: &str| TimedLine { start_ms: a, end_ms: b, text: x.into() };
    t.web.set("/api/search", Fake::Reply(200, b"[]".to_vec()));
    let ids = t.app.remember(&[track("a", "Canción a"), track("b", "Canción b")]).unwrap();
    // La primera se da por perdida; la segunda, con YouTube sin contestar, no.
    assert!(t.app.lyrics(ids[0]).unwrap().source.is_none());
    *t.net.offline.lock().unwrap() = true;
    assert_eq!(t.app.lyrics(ids[1]).unwrap_err().kind, ErrorKind::Offline);
    *t.net.offline.lock().unwrap() = false;
    *t.net.lyrics.lock().unwrap() =
        Some(vec![line(0, 4000, ""), line(4000, 7000, "la luna sale despacio"), line(7000, 9000, "")]);
    let v = t.app.lyrics(ids[1]).unwrap();
    assert_eq!((v.source.as_deref(), v.sync, v.guessed), (Some("youtube"), Quality::Line, true));
    let w = &v.lines[1].line.words;
    assert_eq!((w.len(), w[0].start_ms), (4, 4000));
    assert!(w[3].end_ms < 7000);
    assert!(!t.app.lyrics_text(ids[1]).unwrap().contains("<00:04"), "lo calculado no se guarda como si fuera bueno");
    // Y en las demás está para elegirla a mano.
    let o = t.app.lyrics_options(ids[0], None, None).unwrap();
    let v = t.app.choose_lyrics(ids[0], &o[0]).unwrap();
    assert!(v.chosen && v.source.as_deref() == Some("youtube"));
}

#[test]
fn folders_settings_and_devices() {
    let t = T::new("ajustes");
    let d = dir("ajustes-musica");
    std::fs::write(d.join("no es música.mp3"), b"nada").unwrap();
    let r = t.app.add_folder(d.to_str().unwrap()).unwrap();
    assert_eq!((r.total, r.unreadable), (1, 1));
    assert!(t.app.add_folder("Z:\\no\\existe").is_err());
    t.app.add_folder(d.to_str().unwrap()).unwrap();
    assert_eq!(t.app.folders().len(), 1);
    t.app.remove_folder(d.to_str().unwrap()).unwrap();
    assert!(t.app.folders().is_empty());
    t.app
        .set_settings(&Settings {
            cache_mb: 1,
            close_to_tray: false,
            prefetch_lyrics: false,
            autoplay: true,
            atmos_direct: false,
            surround: Surround::Wide,
            max_volume: 0.01,
            even: false,
            discord: true,
            updates: false,
        })
        .unwrap();
    assert_eq!(
        t.app.settings(),
        Settings {
            cache_mb: 100,
            close_to_tray: false,
            prefetch_lyrics: false,
            autoplay: true,
            atmos_direct: false,
            surround: Surround::Wide,
            max_volume: 0.1,
            even: false,
            discord: true,
            updates: false
        }
    );
    t.app.set_device_delay(Some("cascos"), 180).unwrap();
    assert_eq!((t.app.device_delay(Some("cascos")), t.app.device_delay(None)), (180, 0));
    // Mandar órdenes con la app cerrada no la rompe.
    t.app.close();
    t.app.send(Command::Next);
    assert_eq!(t.app.player().status, Status::Stopped);
}

#[test]
fn a_big_library_stays_quick() {
    let t = T::new("grande");
    let tracks: Vec<_> = (0..5000).map(|i| track(&format!("v{i}"), &format!("Canción número {i}"))).collect();
    let ids = t.app.remember(&tracks).unwrap();
    let list = t.app.create_playlist("Todas").unwrap();
    t.app.add_to_playlist(list, &ids).unwrap();
    let time = |what: &str, limit: u64, f: &dyn Fn() -> usize| {
        let s = Instant::now();
        let n = f();
        let e = s.elapsed();
        println!("{what}: {n} en {e:?}");
        assert!(e < Duration::from_millis(limit), "{what} tarda {e:?}");
    };
    time("filtrar", 300, &|| t.app.songs("numero 49", false, 200, 0).unwrap().len());
    time("abrir la lista entera", 1000, &|| t.app.playlist(list).unwrap().len());
    t.app.play(ids, Some(4000));
    time("ver la cola entera", 1500, &|| t.app.queue().items.len());
    time("saltar", 300, &|| {
        t.app.send(Command::Next);
        t.app.player().uid.unwrap() as usize
    });
}

#[test]
fn a_public_playlist_is_opened_and_saved() {
    let t = T::new("app-publica");
    *t.net.catalog.lock().unwrap() = vec![track("aaa", "Una"), track("bbb", "Dos")];
    let call = |c: &str, id: &str| t.app.call(json!({"cmd": c, "args": {"link": id}})).unwrap();
    let id = "PLiomXdAuOA96x_xPm1WZGIfewX2gFqIyR";
    let p = call("online_playlist", id);
    assert_eq!((p["title"].as_str(), p["tracks"].as_array().unwrap().len()), (Some("Pública"), 2));
    assert!(p["saved"].is_null() && t.app.songs("", false, 10, 0).unwrap().is_empty(), "mirarla no guarda nada");
    let saved = call("import_link", id);
    assert_eq!((saved["total"].as_i64(), saved["skipped"].as_i64()), (Some(2), Some(1)));
    // Se reconoce también por el enlace entero.
    for link in [id.to_string(), format!("https://music.youtube.com/playlist?list={id}&si=x")] {
        assert_eq!(call("online_playlist", &link)["saved"], saved["playlist"]);
    }
}

/// Al llegar el tope, quien ya tenía un volumen lo oye igual que antes. Solo se ajusta una vez.
#[test]
fn an_old_volume_sounds_the_same_under_the_new_top() {
    let d = dir("volumen-antes");
    let (lib, _) = mp_library::Library::open(d.join("b.db")).unwrap();
    lib.set_setting("volume", &0.2f32).unwrap();
    drop(lib);
    for _ in 0..2 {
        let t = open(&d, Default::default());
        let (v, top) = (t.app.player().volume, t.app.settings().max_volume);
        assert_eq!((v, top), (0.4, 0.5));
    }
}
