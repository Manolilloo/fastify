use mp_core::{
    AlbumRef, ArtistRef, SourceRef, Track,
    matching::{Verdict, Wanted},
};
use mp_library::{Library, Opened};
use mp_lyrics::{format::parse_lrc, model::Sync};
use mp_sources::import::{Candidate, Entry};
use std::{fs, path::PathBuf};

fn track(id: &str, title: &str, artist: &str) -> Track {
    Track {
        title: title.into(),
        artists: vec![ArtistRef { name: artist.into(), id: Some("UC1".into()) }],
        album: None,
        duration_ms: Some(200_000),
        isrc: None,
        cover: None,
        source: SourceRef::youtube(id),
        video: false,
    }
}
fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp-lib-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}
fn titles(l: &Library, p: i64) -> Vec<String> {
    l.playlist(p).unwrap().into_iter().map(|e| e.song.title).collect()
}

#[test]
fn same_source_is_the_same_song_and_keeps_details() {
    let l = Library::in_memory().unwrap();
    let mut t = track("a", "Canción", "Alguien");
    let id = l.upsert(&t).unwrap();
    t.album = Some(AlbumRef { name: "Disco".into(), id: Some("MPRE".into()) });
    assert_eq!(l.upsert(&t).unwrap(), id);
    t.album = None;
    t.duration_ms = None;
    l.upsert(&t).unwrap();
    let s = l.song(id).unwrap().unwrap();
    assert_eq!((s.album.unwrap().name.as_str(), s.duration_ms), ("Disco", Some(200_000)));
}

#[test]
fn likes_search_and_order() {
    let l = Library::in_memory().unwrap();
    let a = l.upsert(&track("a", "夜に駆ける", "YOASOBI")).unwrap();
    let b = l.upsert(&track("b", "Corazón partío", "Alejandro Sanz")).unwrap();
    l.upsert(&track("c", "Solo ha sonado", "Nadie")).unwrap();
    l.like(a, true).unwrap();
    l.save(b, true).unwrap();
    assert_eq!(l.songs("", false, 10, 0).unwrap().len(), 2, "lo que solo ha sonado no llena la biblioteca");
    assert_eq!(l.songs("", true, 10, 0).unwrap()[0].id, a);
    assert_eq!(l.songs("sanz CORAZON", false, 10, 0).unwrap()[0].id, b);
    assert_eq!(l.songs("駆ける", false, 10, 0).unwrap()[0].id, a);
    assert!(l.songs("100%_", false, 10, 0).unwrap().is_empty());
    l.like(a, false).unwrap();
    assert!(l.song(a).unwrap().unwrap().saved, "quitar el me gusta no la saca de la biblioteca");
}

#[test]
fn hand_corrections_survive_updates() {
    let l = Library::in_memory().unwrap();
    let id = l.upsert(&track("a", "titulo malo", "artista malo")).unwrap();
    l.save(id, true).unwrap();
    l.correct(id, "title", "Título bueno").unwrap();
    l.correct(id, "artists", "Uno, Dos").unwrap();
    l.upsert(&track("a", "otro título de YouTube", "x")).unwrap();
    let s = l.song(id).unwrap().unwrap();
    assert_eq!((s.title.as_str(), s.artist_line().as_str()), ("Título bueno", "Uno, Dos"));
    assert_eq!(l.songs("titulo bueno dos", false, 5, 0).unwrap().len(), 1, "se encuentra por lo corregido");
    l.correct(id, "title", "").unwrap();
    assert_eq!(l.song(id).unwrap().unwrap().title, "titulo malo");
    assert!(l.correct(id, "id", "9").is_err());
}

#[test]
fn playlist_order() {
    let l = Library::in_memory().unwrap();
    let ids: Vec<i64> = (0..5).map(|i| l.upsert(&track(&i.to_string(), &i.to_string(), "x")).unwrap()).collect();
    let p = l.create_playlist("  ", None).unwrap();
    l.add_to_playlist(p, &ids).unwrap();
    let item = |n: usize| l.playlist(p).unwrap()[n].item;
    l.move_in_playlist(item(4), 0).unwrap();
    assert_eq!(titles(&l, p), ["4", "0", "1", "2", "3"]);
    l.move_in_playlist(item(0), 99).unwrap();
    assert_eq!(titles(&l, p), ["0", "1", "2", "3", "4"]);
    // Tantos movimientos al mismo hueco que hay que renumerar.
    for _ in 0..60 {
        l.move_in_playlist(item(4), 1).unwrap();
    }
    assert_eq!(titles(&l, p).len(), 5);
    let mut now = titles(&l, p);
    now.sort();
    assert_eq!(now, ["0", "1", "2", "3", "4"]);
    l.remove_from_playlist(item(0)).unwrap();
    assert_eq!(l.playlists().unwrap()[0].count, 4);
    l.delete_playlist(p).unwrap();
    assert_eq!(l.songs("", false, 10, 0).unwrap().len(), 5, "borrar la lista no borra las canciones");
}

fn entry(t: &str) -> Entry {
    Entry { wanted: Wanted { title: t.into(), isrc: Some(format!("ISRC{t}")), ..Default::default() }, ..Default::default() }
}

#[test]
fn import_survives_and_review_keeps_the_place() {
    let d = dir("import");
    let path = d.join("b.db");
    let p = {
        let (l, _) = Library::open(&path).unwrap();
        let p = l.create_playlist("Mía", None).unwrap();
        l.queue_import(p, &[entry("0"), entry("1"), entry("2"), entry("3")]).unwrap();
        let n = l.next_imports(1, &[]).unwrap().remove(0);
        l.accept_import(n.id, &track("v0", "0", "x")).unwrap();
        let n = l.next_imports(1, &[]).unwrap().remove(0);
        l.doubt_import(
            n.id,
            &[Candidate { track: track("v1", "1", "x"), score: 0.7, verdict: Verdict::Doubtful, reasons: vec!["dudas".into()] }],
        )
        .unwrap();
        p
    };
    // Se cierra y se vuelve a abrir: sigue por donde iba.
    let (l, _) = Library::open(&path).unwrap();
    let n = l.next_imports(1, &[]).unwrap().remove(0);
    assert_eq!(n.entry.wanted.title, "2");
    l.accept_import(n.id, &track("v2", "2", "x")).unwrap();
    l.doubt_import(l.next_imports(1, &[]).unwrap().remove(0).id, &[]).unwrap();
    assert!(l.next_imports(1, &[]).unwrap().is_empty());
    let g = l.import_progress(p).unwrap().unwrap();
    assert_eq!((g.total, g.added, g.review, g.missing, g.pending), (4, 2, 1, 1, 0));

    let r = l.review().unwrap();
    assert_eq!((r.len(), r[0].candidates.len(), r[1].candidates.len()), (2, 1, 0));
    l.accept_import(r[0].id, &r[0].candidates[0].track).unwrap();
    assert_eq!(titles(&l, p), ["0", "1", "2"], "entra en su sitio, no al final");
    assert!(l.accept_import(r[0].id, &r[0].candidates[0].track).unwrap().is_none(), "dos veces no la duplica");
    l.dismiss_import(r[1].id).unwrap();
    assert!(l.review().unwrap().is_empty());
    assert_eq!(l.playlist(p).unwrap()[0].song.isrc.as_deref(), Some("ISRC0"));
    let _ = fs::remove_dir_all(d);
}

#[test]
fn chosen_lyrics_are_not_overwritten() {
    let l = Library::in_memory().unwrap();
    let id = l.upsert(&track("a", "a", "a")).unwrap();
    let (x, y) = (parse_lrc("[00:01.00]uno"), parse_lrc("[00:01.00]dos"));
    l.set_lyrics(id, "ninguna", None, None, false).unwrap();
    assert!(l.lyrics(id).unwrap().unwrap().lyrics.is_none());
    l.set_lyrics(id, "lrclib", Some("1"), Some(&x), true).unwrap();
    l.set_lyrics(id, "lrclib", Some("2"), Some(&y), false).unwrap();
    let s = l.lyrics(id).unwrap().unwrap();
    assert_eq!((s.ext_id.as_deref(), s.lyrics.as_ref().unwrap().sync), (Some("1"), Sync::Line));
    l.set_lyrics_offset(id, -350).unwrap();
    l.set_lyrics(id, "lrclib", Some("2"), Some(&y), true).unwrap();
    assert_eq!(l.lyrics_offset(id).unwrap(), -350);
    l.fix_reading(id, "運命", "さだめ").unwrap();
    assert_eq!(l.reading_fixes(id).unwrap()[0].reading, "さだめ");
    l.fix_reading(id, "運命", " ").unwrap();
    assert!(l.reading_fixes(id).unwrap().is_empty());
}

#[test]
fn recent_and_settings() {
    let l = Library::in_memory().unwrap();
    let a = l.upsert(&track("a", "a", "a")).unwrap();
    let b = l.upsert(&track("b", "b", "b")).unwrap();
    for i in [a, b, a] {
        l.played(i, 1000, None).unwrap();
    }
    assert_eq!(l.recent(10).unwrap().iter().map(|s| s.id).collect::<Vec<_>>(), [a, b]);
    l.set_setting("volumen", &0.4).unwrap();
    assert_eq!(l.setting::<f64>("volumen"), Some(0.4));
    assert_eq!(l.setting::<f64>("nada"), None);
}

#[test]
fn damaged_database_is_set_aside_and_restored() {
    let d = dir("danada");
    let path = d.join("b.db");
    let id = {
        let (l, o) = Library::open(&path).unwrap();
        assert_eq!(o, Opened::Normal);
        let id = l.upsert(&track("a", "Sobrevive", "x")).unwrap();
        l.like(id, true).unwrap();
        id
    };
    drop(Library::open(&path).unwrap()); // esta apertura hace la copia
    assert_eq!(fs::read_dir(d.join("copias")).unwrap().count(), 1);

    fs::write(&path, vec![7u8; 9000]).unwrap();
    let (l, o) = Library::open(&path).unwrap();
    assert!(matches!(&o, Opened::Restored { damaged } if damaged.exists()), "{o:?}");
    assert_eq!(l.song(id).unwrap().unwrap().title, "Sobrevive");
    drop(l);

    // Sin copias buenas: empieza de cero, pero guarda el archivo dañado.
    for f in fs::read_dir(d.join("copias")).unwrap().flatten() {
        fs::write(f.path(), b"basura que no es una base de datos").unwrap();
    }
    fs::write(&path, vec![9u8; 9000]).unwrap();
    let (l, o) = Library::open(&path).unwrap();
    assert!(matches!(o, Opened::Reset { .. }));
    assert!(l.songs("", false, 5, 0).unwrap().is_empty());
    drop(l);
    let _ = fs::remove_dir_all(d);
}

#[test]
fn newer_database_is_not_touched() {
    let d = dir("futura");
    let path = d.join("b.db");
    drop(Library::open(&path).unwrap());
    rusqlite::Connection::open(&path).unwrap().execute_batch("PRAGMA user_version=99").unwrap();
    assert!(Library::open(&path).err().unwrap().0.contains("más nueva"));
    assert!(path.exists());
    let _ = fs::remove_dir_all(d);
}

/// WAV mínimo de silencio: una cabecera y ceros.
fn wav(ms: u32) -> Vec<u8> {
    let n = 8000 * 2 * ms / 1000;
    let mut v = Vec::new();
    v.extend(b"RIFF");
    v.extend((36 + n).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    for x in [1u16, 1] {
        v.extend(x.to_le_bytes());
    }
    v.extend(8000u32.to_le_bytes());
    v.extend(16000u32.to_le_bytes());
    for x in [2u16, 16] {
        v.extend(x.to_le_bytes());
    }
    v.extend(b"data");
    v.extend(n.to_le_bytes());
    v.resize(v.len() + n as usize, 0);
    v
}

/// Suenan aunque no sepamos leer sus etiquetas: entran con su nombre.
#[test]
fn files_without_readable_tags() {
    let d = dir("sin-etiquetas");
    for f in ["Grupo - Tema.mka", "07 - Otro.ec3", "roto.flac"] {
        fs::write(d.join(f), b"x").unwrap();
    }
    let t = mp_library::files::read_track(&d.join("Grupo - Tema.mka")).unwrap();
    assert_eq!((t.title.as_str(), t.artists[0].name.as_str(), t.duration_ms), ("Tema", "Grupo", None));
    let r = Library::in_memory().unwrap().scan(&d, &mut |_, _| {}).unwrap();
    assert_eq!((r.total, r.added, r.unreadable), (3, 2, 1));
}

#[test]
fn local_files() {
    let d = dir("archivos");
    let l = Library::in_memory().unwrap();
    // Muchas que empiezan igual no tapan a la buena.
    for i in 0..60 {
        l.upsert(&track(&format!("y{i}"), &format!("Misma canción de {i}"), "Alguien")).unwrap();
    }
    let mut online = track("yt", "Misma canción", "Grupo");
    online.duration_ms = Some(2_000);
    let known = l.upsert(&online).unwrap();
    fs::create_dir_all(d.join("sub")).unwrap();
    fs::write(d.join("Grupo - Misma canción.wav"), wav(2000)).unwrap();
    fs::write(d.join("sub/03 - 夜.wav"), wav(1500)).unwrap();
    fs::write(d.join("sub/roto.mp3"), b"no es musica").unwrap();
    fs::write(d.join("nota.txt"), b"x").unwrap();
    fs::write(d.join("sub/03 - 夜.lrc"), "[00:01.00]x").unwrap();

    let r = l.scan(&d, &mut |_, _| {}).unwrap();
    assert_eq!((r.total, r.added, r.unreadable), (3, 2, 1));
    let s = l.song(known).unwrap().unwrap();
    assert_eq!(s.sources[0].source, "local", "el archivo propio va antes que internet");
    assert_eq!(s.sources.len(), 2);
    let night = l.songs("夜", false, 5, 0).unwrap().remove(0);
    assert_eq!((night.title.as_str(), night.duration_ms), ("夜", Some(1500)));
    assert!(mp_library::files::lyrics_text(night.sources[0].id.as_ref()).is_some());

    let again = l.scan(&d, &mut |_, _| {}).unwrap();
    assert_eq!((again.added, again.updated, again.removed), (0, 0, 0));
    fs::remove_file(d.join("sub/03 - 夜.wav")).unwrap();
    assert_eq!(l.scan(&d, &mut |_, _| {}).unwrap().removed, 1);
    assert!(l.song(night.id).unwrap().unwrap().unavailable);
    assert!(l.scan(&d.join("no-existe"), &mut |_, _| {}).is_err());
    let _ = fs::remove_dir_all(d);
}

#[test]
fn killed_while_writing() {
    use std::io::BufRead;
    // Otro proceso escribe sin parar y se le mata: la base tiene que abrir y conservar lo confirmado.
    if let Ok(p) = std::env::var("MP_VICTIMA") {
        let (l, _) = Library::open(p).unwrap();
        for i in 0.. {
            let id = l.upsert(&track(&format!("v{i}"), &format!("t{i}"), "x")).unwrap();
            l.like(id, true).unwrap();
            println!("{i}");
        }
    }
    let d = dir("matado");
    let path = d.join("b.db");
    for round in 0..5 {
        let mut c = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["killed_while_writing", "--exact", "--nocapture"])
            .env("MP_VICTIMA", &path)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // Cada número es una canción ya confirmada. Se le mata un rato después de la primera, tarde lo que tarde en arrancar.
        let mut lines = std::io::BufReader::new(c.stdout.take().unwrap()).lines().map_while(Result::ok);
        let number = |s: &String| s.trim().parse::<usize>().ok();
        let first = lines.by_ref().find_map(|s| number(&s)).expect("no llega a escribir");
        let rest = std::thread::spawn(move || lines.filter_map(|s| number(&s)).last());
        std::thread::sleep(std::time::Duration::from_millis(100 + round * 40));
        c.kill().unwrap();
        c.wait().unwrap();
        let done = rest.join().unwrap().unwrap_or(first) + 1;
        let (l, o) = Library::open(&path).unwrap();
        assert_eq!(o, Opened::Normal, "vuelta {round}");
        let kept = l.songs("", true, 100_000, 0).unwrap().len();
        assert!(kept >= done, "vuelta {round}: {kept} de {done}");
    }
    let _ = fs::remove_dir_all(d);
}

#[test]
fn other_names_of_an_artist() {
    let l = Library::in_memory().unwrap();
    let a = ArtistRef { name: "UMEDA CYPHER".into(), id: Some("UCx".into()) };
    l.add_alias(&a, "umeda cypher").unwrap();
    assert!(l.aliases(&a).unwrap().is_empty(), "el mismo nombre no es otro nombre");
    l.add_alias(&a, "梅田サイファー").unwrap();
    l.add_alias(&a, "梅田サイファー").unwrap();
    assert_eq!(l.aliases(&a).unwrap(), ["梅田サイファー"]);
    assert!(l.aliases(&ArtistRef { id: None, ..a }).unwrap().is_empty());
}

#[test]
fn downloads_queue() {
    use mp_library::DownloadState::*;
    let l = Library::in_memory().unwrap();
    let ids: Vec<i64> = ["a", "b"].iter().map(|i| l.upsert(&track(i, i, "x")).unwrap()).collect();
    assert_eq!(l.queue_downloads(&ids).unwrap(), 2);
    assert_eq!(l.songs("", false, 10, 0).unwrap().len(), 2, "entran en la biblioteca");
    assert_eq!(l.queue_downloads(&ids).unwrap(), 0, "no se repiten");
    let mut d = l.next_download().unwrap().unwrap();
    assert_eq!((d.song, d.state, d.bytes), (ids[0], Queued, 0));
    (d.state, d.bytes, d.size, d.ext_id) = (Done, 10, Some(10), Some("a".into()));
    assert!(l.update_download(&d).unwrap());
    l.set_available(&SourceRef::youtube("a"), false).unwrap();
    let s = l.song(ids[0]).unwrap().unwrap();
    assert!(s.offline && !s.unavailable, "descargada sigue sonando aunque borren el vídeo");
    let mut e = l.next_download().unwrap().unwrap();
    (e.state, e.error) = (Failed, Some("no".into()));
    l.update_download(&e).unwrap();
    assert!(l.next_download().unwrap().is_none());
    assert_eq!(l.queue_downloads(&ids).unwrap(), 1, "solo se reintenta la que falló");
    assert_eq!(l.downloads().unwrap().iter().map(|x| x.1.id).collect::<Vec<_>>(), ids);
    // Quitada y vuelta a pedir es otra petición distinta.
    assert!(l.remove_download(e.id).unwrap() && !l.update_download(&e).unwrap());
    l.queue_downloads(&ids[1..]).unwrap();
    assert_ne!(l.download(ids[1]).unwrap().unwrap().id, e.id);
}

#[test]
fn recent_searches() {
    let l = Library::in_memory().unwrap();
    let a = l.upsert(&track("a", "Uno", "Alguien")).unwrap();
    let b = l.upsert(&track("b", "Dos", "Alguien")).unwrap();
    let see = |l: &Library| -> Vec<(String, Option<i64>)> {
        l.searches(20).unwrap().into_iter().map(|s| (s.query, s.song.map(|s| s.id))).collect()
    };
    l.searched("  ", None).unwrap();
    l.searched("uno", None).unwrap();
    l.searched("Uno", Some(a)).unwrap();
    assert_eq!(see(&l), [("Uno".into(), Some(a))], "elegir no deja la búsqueda suelta");
    l.searched("alguien", Some(b)).unwrap();
    // La misma canción por otro camino, y volver a buscar lo de antes: suben, no se repiten.
    l.searched("una canción", Some(a)).unwrap();
    assert_eq!(see(&l), [("una canción".into(), Some(a)), ("alguien".into(), Some(b))]);
    l.searched("ALGUIEN", None).unwrap();
    assert_eq!(see(&l), [("ALGUIEN".into(), Some(b)), ("una canción".into(), Some(a))]);
    l.forget_search(Some(l.searches(1).unwrap()[0].id)).unwrap();
    assert_eq!(see(&l).len(), 1);
    (0..80).for_each(|i| l.searched(&format!("n{i}"), None).unwrap());
    assert_eq!(l.searches(500).unwrap().len(), 50);
    l.forget_search(None).unwrap();
    assert!(see(&l).is_empty());
}

#[test]
fn heard_songs_albums_and_lists() {
    use mp_library::home::Heard;
    let l = Library::in_memory().unwrap();
    let mut t = track("a", "Uno", "Alguien");
    t.album = Some(AlbumRef { name: "Disco".into(), id: Some("MPRE1".into()) });
    let a = l.upsert(&t).unwrap();
    let b = l.upsert(&track("b", "Dos", "Otro")).unwrap();
    let p = l.create_playlist("Mía", None).unwrap();
    let gone = l.create_playlist("Borrada", None).unwrap();
    l.played(b, 1, Some(&format!("playlist:{gone}"))).unwrap();
    l.played(a, 1, Some("album:MPRE1")).unwrap();
    l.played(b, 1, Some(&format!("playlist:{p}"))).unwrap();
    l.played(a, 1, None).unwrap();
    l.delete_playlist(gone).unwrap();
    let see = |l: &Library| -> Vec<String> {
        l.heard(10)
            .unwrap()
            .into_iter()
            .map(|h| match h {
                Heard::Song { song, .. } => song.title,
                Heard::Album { album, .. } => format!("{} de {}", album.name, album.artist),
                Heard::Playlist { playlist, .. } => format!("lista {}", playlist.name),
            })
            .collect()
    };
    assert_eq!(see(&l), ["Uno", "lista Mía", "Dos", "Disco de Alguien"]);
    // Con la portada dentro del archivo, se da dónde se sirve y no la ruta del disco.
    t.cover = Some("archivo:C:/música/uno.flac".into());
    l.upsert(&t).unwrap();
    let covers = serde_json::to_string(&l.heard(10).unwrap()).unwrap();
    assert!(!covers.contains("archivo:"));
    assert_eq!(covers.matches(&format!("http://cover.localhost/{a}\"")).count(), 2, "canción y álbum: {covers}");
    l.keep_album("MPRE1", "Disco", "Varios", None).unwrap();
    assert_eq!(see(&l)[3], "Disco de Varios", "manda la ficha del álbum");
    assert_eq!(l.heard(1).unwrap().len(), 3, "una de cada clase");
    assert_eq!(l.most_heard(30, 5).unwrap().len(), 2);
    l.clear_history().unwrap();
    assert!(see(&l).is_empty());
}

#[test]
fn where_suggestions_start_and_what_is_known() {
    let l = Library::in_memory().unwrap();
    let id = |v: &str| l.upsert(&track(v, &format!("Canción {v} (feat. Otro)"), "Alguien")).unwrap();
    let (heard, liked, saved, only_seen) = (id("h"), id("l"), id("s"), id("x"));
    let own = l
        .upsert(&Track { source: SourceRef { source: "local".into(), id: "C:/a.mp3".into() }, ..track("", "Propia", "Yo") })
        .unwrap();
    l.like(own, true).unwrap();
    (0..3).for_each(|_| l.played(heard, 1, None).unwrap());
    l.like(liked, true).unwrap();
    l.save(saved, true).unwrap();
    let seeds: Vec<i64> = l.seeds(9).unwrap().into_iter().map(|s| s.id).collect();
    assert_eq!(seeds.len(), 3, "ni la que solo salió en una búsqueda ni un archivo propio");
    assert_eq!(seeds[2], saved);
    assert!(l.knows_video("h").unwrap() && l.knows_video("s").unwrap() && !l.knows_video("x").unwrap());
    let known = l.known_names().unwrap();
    assert!(known.contains(&mp_library::home::name_key("canción H", "ALGUIEN")), "la misma en otro vídeo");
    assert!(!known.contains(&mp_library::home::name_key("Canción x", "Alguien")));
    let _ = only_seen;
}

#[test]
fn colors_are_kept() {
    let l = Library::in_memory().unwrap();
    let id = l.upsert(&Track { cover: Some("https://c/1".into()), ..track("a", "Uno", "Alguien") }).unwrap();
    let bare = l.upsert(&track("b", "Dos", "Alguien")).unwrap();
    assert_eq!(l.song(id).unwrap().unwrap().color, None);
    l.set_color("https://c/1", "#aabbcc").unwrap();
    l.set_color(&format!("song:{bare}"), "#112233").unwrap();
    assert_eq!(l.song(id).unwrap().unwrap().color.as_deref(), Some("#aabbcc"));
    assert_eq!(l.song(bare).unwrap().unwrap().color.as_deref(), Some("#112233"));
    let p = l.create_playlist("Mía", None).unwrap();
    l.add_to_playlist(p, &[id]).unwrap();
    assert_eq!(l.playlists().unwrap()[0].color.as_deref(), Some("#aabbcc"));
}

/// Llegó a tardar un segundo: por cada escucha se recorrían todos los álbumes abiertos.
#[test]
fn home_stays_quick_with_a_long_history() {
    let l = Library::in_memory().unwrap();
    let id = l.upsert(&track("a", "Una", "Alguien")).unwrap();
    for i in 0..1000 {
        l.keep_album(&format!("MPREb{i}"), "Disco", "Alguien", None).unwrap();
    }
    for i in 0..6000 {
        l.played(id, 60_000, Some(&format!("album:MPREb{}", i % 1000))).unwrap();
    }
    let t = std::time::Instant::now();
    assert_eq!(l.heard(20).unwrap().len(), 21);
    assert!(t.elapsed().as_millis() < 150, "{:?}", t.elapsed());
}

#[test]
fn what_was_not_found_can_be_tried_again_with_better_data() {
    let l = Library::open(&dir("reintentar").join("b.db")).unwrap().0;
    let p = l.create_playlist("Mía", Some("https://open.spotify.com/playlist/x")).unwrap();
    l.queue_import(p, &[entry("0"), entry("1"), entry("2")]).unwrap();
    let all = l.next_imports(5, &[]).unwrap();
    assert_eq!(l.next_imports(5, &[all[0].id]).unwrap().len(), 2, "sin las que ya tiene alguien");
    l.accept_import(all[0].id, &track("v0", "0", "x")).unwrap();
    l.doubt_import(all[1].id, &[]).unwrap();
    l.dismiss_import(all[2].id).unwrap();
    assert!(!l.import_pending(all[1].id).unwrap());
    let mut better = entry("1");
    better.wanted.aliases = vec!["林ゆうき".into()];
    // Ni la que ya entró ni la que se descartó vuelven.
    assert_eq!(l.retry_import(p, &[entry("0"), better]).unwrap(), 1);
    let again = l.next_imports(5, &[]).unwrap();
    assert_eq!((again.len(), again[0].id, again[0].entry.wanted.aliases.len()), (1, all[1].id, 1));
    assert_eq!(l.playlist_origin(p).unwrap().as_deref(), Some("https://open.spotify.com/playlist/x"));
}
