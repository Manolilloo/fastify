//! La pantalla de Inicio: al instante, con pocas peticiones y sin quedarse vacía.

mod common;
use common::*;
use mp_core::{ArtistRef, Track};
use mp_engine::{
    Event, Status,
    app::App,
    groups::{Card, Kind},
};
use mp_library::home::Heard;
use mp_sources::{AlbumHit, ArtistHit, ArtistPage};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn by(id: &str, title: &str, artist: &str) -> Track {
    let cover = Some(format!("https://c/{id}=w544-h544-l90-rj"));
    Track { artists: vec![ArtistRef { name: artist.into(), id: None }], cover, ..track(id, title) }
}
fn many(prefix: &str, n: usize) -> Vec<Track> {
    (0..n).map(|i| by(&format!("{prefix}{i}"), &format!("{prefix} {i}"), &format!("artista {prefix}{i}"))).collect()
}
fn ready(t: &T) -> mp_engine::home::HomeView {
    t.app.home().unwrap();
    t.until("sugerencias", |a: &App| !a.home().unwrap().refreshing);
    t.app.home().unwrap()
}
fn red() -> Vec<u8> {
    let mut v = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(8, 8, image::Rgb([120, 0, 0])).write_to(&mut v, image::ImageFormat::Png).unwrap();
    v.into_inner()
}
fn asked(t: &T) -> usize {
    t.net.related_calls.lock().unwrap().len()
}
/// Hace como si las sugerencias tuvieran esas horas.
fn age(d: &std::path::Path, hours: i64) {
    let l = mp_library::Library::open(d.join("b.db")).unwrap().0;
    // Las respuestas de YouTube que se recuerdan también caducan.
    ["a", "b"].iter().for_each(|i| l.keep_page(&format!("related:{i}"), &Value::Null).unwrap());
    let mut v: Value = l.setting("suggestions").unwrap();
    v["at"] = json!(v["at"].as_i64().unwrap() - hours * 3600);
    l.set_setting("suggestions", &v).unwrap();
}

#[test]
fn new_user_gets_what_is_popular() {
    let t = T::new("inicio-nuevo");
    *t.net.popular.lock().unwrap() = many("exito", 40);
    let h = ready(&t);
    assert_eq!((h.suggestions.len(), asked(&t)), (40, 0));
    assert!(h.suggestions.iter().all(|s| s.because.is_none()));
    assert!(h.searches.is_empty() && h.heard.is_empty());
}

#[test]
fn suggestions_say_where_they_come_from_and_are_not_asked_twice() {
    let t = T::new("inicio-sugerencias");
    let ids = t.app.remember(&[by("a", "Una", "X"), by("b", "Otra", "Y")]).unwrap();
    t.app.like(ids[0], true).unwrap();
    t.app.save(ids[1], true).unwrap();
    let mut from_a = many("na", 20);
    from_a.push(by("z", "Otra", "Y")); // La que ya tiene, en otro vídeo.
    t.net.related.lock().unwrap().extend([("a".to_string(), from_a), ("b".to_string(), many("nb", 20))]);
    let h = ready(&t);
    assert_eq!(h.suggestions.len(), 40);
    for s in &h.suggestions {
        let b = s.because.as_ref().unwrap();
        assert_eq!(b.id, if s.track.title.starts_with("na") { ids[0] } else { ids[1] });
        assert_ne!(s.track.title, "Otra");
    }
    assert_eq!(asked(&t), 2);
    (0..20).for_each(|_| drop(t.app.home().unwrap()));
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(asked(&t), 2, "lo guardado vale");
    // Guardar una la quita de las nuevas al momento.
    let one = t.app.remember(&[h.suggestions[0].track.clone()]).unwrap()[0];
    t.app.save(one, true).unwrap();
    assert_eq!(t.app.home().unwrap().suggestions.len(), 39);
    // Borrar el historial borra también lo que salió de él.
    t.app.clear_history().unwrap();
    assert!(t.app.home().unwrap().suggestions.is_empty());
}

#[test]
fn renewed_a_few_times_a_day_and_kept_without_network() {
    let d = dir("inicio-renovar");
    let t = open(&d, Default::default());
    let id = t.app.remember(&[by("a", "Una", "X")]).unwrap()[0];
    t.app.like(id, true).unwrap();
    t.net.related.lock().unwrap().insert("a".into(), many("n", 110));
    let first = ready(&t);
    age(&d, 7);
    ready(&t);
    assert_eq!(asked(&t), 1, "aún no toca");
    age(&d, 2);
    *t.net.offline.lock().unwrap() = true;
    *t.net.slow.lock().unwrap() = Duration::from_millis(600);
    let start = Instant::now();
    let h = t.app.home().unwrap();
    assert!(start.elapsed() < Duration::from_millis(300) && h.refreshing);
    // Los colores de las portadas llegan de fondo: aquí solo cuentan las canciones.
    let songs = |h: &mp_engine::home::HomeView| h.suggestions.iter().map(|s| s.track.clone()).collect::<Vec<_>>();
    assert_eq!(songs(&h), songs(&first), "mientras, lo de antes");
    let h = ready(&t);
    assert_eq!(songs(&h), songs(&first), "sin red, también");
    (0..10).for_each(|_| drop(ready(&t)));
    assert_eq!(asked(&t), 2, "tras un fallo no insiste");
    // Al volver a abrir la app con red, se renueva y no repite: primero las que faltaban por enseñar.
    *t.net.offline.lock().unwrap() = false;
    let net = t.net.clone();
    t.app.close();
    drop(t);
    let t = open(&d, net);
    let h = ready(&t);
    assert_eq!(asked(&t), 3);
    let old: Vec<&str> = first.suggestions.iter().map(|s| s.track.title.as_str()).collect();
    assert!(h.suggestions.len() >= 15 && h.suggestions.iter().all(|s| !old.contains(&s.track.title.as_str())));
}

/// Una canción de un artista con página: su identificador es `UC` y el nombre.
fn of(id: &str, title: &str, artist: &str) -> Track {
    let who = ArtistRef { name: artist.into(), id: Some(format!("UC{artist}")) };
    Track { artists: vec![who], ..by(id, title, artist) }
}
fn artist_page(name: &str) -> (String, ArtistPage) {
    let id = format!("UC{name}");
    let album = |i| AlbumHit { id: format!("MPRE{name}{i}"), title: format!("{name} disco {i}"), ..Default::default() };
    let artist = ArtistHit { id: id.clone(), name: name.into(), cover: Some(format!("https://c/{name}")) };
    let top = (0..5).map(|i| of(&format!("{name}t{i}"), &format!("{name} éxito {i}"), name)).collect();
    (id, ArtistPage { artist, top, all_songs: None, albums: vec![album(0), album(1)], singles: vec![], ..Default::default() })
}

#[test]
fn groups_fill_the_screen_and_say_why() {
    let d = dir("inicio-grupos");
    let t = open(&d, Default::default());
    // Seis canciones de tres artistas, y ni una lista.
    let own: Vec<Track> = (0..6).map(|i| of(&format!("m{i}"), &format!("Mía {i}"), ["Uno", "Dos", "Tres"][i % 3])).collect();
    let ids = t.app.remember(&own).unwrap();
    ids.iter().for_each(|i| t.app.like(*i, true).unwrap());
    for (i, own) in own.iter().enumerate() {
        // Dos nuevos que salen en todas, uno suyo y los demás de cada una.
        let mut v =
            vec![of(&format!("n{i}"), &format!("Nueva {i}"), "Nuevo"), of(&format!("o{i}"), &format!("Oliva {i}"), "Oliva")];
        v.push(of(&format!("u{i}"), &format!("De uno {i}"), "Uno"));
        v.extend((0..12).map(|k| of(&format!("r{i}x{k}"), &format!("Rel {i} {k}"), &format!("R{i}x{k}"))));
        t.net.related.lock().unwrap().insert(own.source.id.clone(), v);
    }
    *t.net.popular.lock().unwrap() = many("exito", 30);
    let names = ["Uno", "Dos", "Tres", "Nuevo", "Oliva"].map(String::from).into_iter();
    let names = names.chain((0..6).flat_map(|i| (0..12).map(move |k| format!("R{i}x{k}"))));
    t.net.artists.lock().unwrap().extend(names.map(|n| artist_page(&n)));
    let h = ready(&t);
    let get = |k: Kind| h.groups.iter().filter(|g| g.kind == k).collect::<Vec<_>>();
    let all = [Kind::Mixes, Kind::Artists, Kind::Again, Kind::Albums, Kind::FromArtists, Kind::NewAlbums, Kind::Popular];
    for k in all {
        assert_eq!(get(k).len(), 1, "{k:?}");
    }
    assert!(get(Kind::Because).len() >= 4);
    assert!(h.groups.iter().all(|g| g.items.len() >= 4 && !g.title.is_empty()));
    assert!(get(Kind::Because).iter().all(|g| g.title == format!("Porque te gusta {}", g.because.as_ref().unwrap().title)));
    // Las mezclas: la suya, con lo suyo y lo nuevo por turnos, y una por canción de partida.
    let mixes: Vec<_> =
        get(Kind::Mixes)[0].items.iter().map(|c| if let Card::Mix { mix, .. } = c { mix } else { panic!() }).collect();
    assert_eq!((mixes[0].title.as_str(), mixes[1].title.starts_with("Mezcla de ")), ("Tu mezcla", true));
    let mine = |t: &Track| t.title.starts_with("Mía");
    assert!(mine(&mixes[0].tracks[0]) && !mine(&mixes[0].tracks[1]));
    assert!(mixes.iter().all(|m| m.tracks.len() >= 8 && !m.covers.is_empty() && !m.subtitle.is_empty()));
    // Artistas: los que más se repiten delante y ninguno de los suyos.
    let who: Vec<&str> = get(Kind::Artists)[0]
        .items
        .iter()
        .map(|c| if let Card::Artist { artist, .. } = c { &artist.name[..] } else { panic!() })
        .collect();
    assert_eq!((&who[..2], who.len()), (&["Nuevo", "Oliva"][..], 10));
    assert!(!who.contains(&"Uno"));
    // Volver no pide nada, y sin red tampoco se vacía.
    let calls = t.net.artist_calls.lock().unwrap().len();
    assert_eq!((asked(&t), calls), (6, 13));
    *t.net.offline.lock().unwrap() = true;
    age(&d, 9);
    let n = h.groups.len();
    assert_eq!(ready(&t).groups.len(), n);
    // Una mezcla se pone tal cual, y lo que ya tenía no se duplica.
    *t.net.offline.lock().unwrap() = false;
    let v = t.app.call(json!({"cmd": "home"})).unwrap();
    let mix = &v["groups"][0]["items"][0];
    assert_eq!((mix["type"].as_str(), v["groups"][0]["kind"].as_str()), (Some("mix"), Some("mixes")));
    t.app.call(json!({"cmd": "play_tracks", "args": {"tracks": mix["mix"]["tracks"], "start": 0}})).unwrap();
    assert!(ids.contains(&t.app.queue().items[0].song.id));
}

#[test]
fn searches_albums_and_colors() {
    let t = T::new("inicio-resto");
    *t.net.image.lock().unwrap() = Some(red());
    *t.net.popular.lock().unwrap() = many("exito", 3);
    let call = |v| t.app.call(v).unwrap();
    let a = by("a", "Una", "X");
    call(json!({"cmd": "searched", "args": {"query": "una", "track": a}}));
    call(json!({"cmd": "searched", "args": {"query": "nada", "track": null}}));
    // Un álbum abierto y escuchado sale con su ficha, no con la de la canción.
    *t.net.catalog.lock().unwrap() = vec![by("a", "Una", "X"), by("b", "Dos", "X")];
    let page = call(json!({"cmd": "album", "args": {"id": "MPRE9"}}));
    call(json!({"cmd": "play_tracks", "args": {"tracks": page["tracks"], "start": 0, "from": {"type": "album", "id": "MPRE9"}}}));
    t.until("que suene", |a| a.player().status == Status::Playing);
    // Lo que suena recibe su color sin que nadie lo pida.
    t.until("color", |a| a.player().song.is_some_and(|s| s.color.is_some()));
    t.player.event(mp_audio::player::PlayerEvent::Clock(mp_audio::player::Clock {
        position_ms: 0.0,
        at_ms: mp_audio::player::Clock::now_ms() - 120_000.0,
        rate: 1.0,
    }));
    t.app.send(mp_engine::Command::Next);
    t.until("escuchada", |a| !a.heard(5).unwrap().is_empty());
    let heard = t.app.heard(5).unwrap();
    assert!(matches!(&heard[0], Heard::Album { album, .. } if album.name == "Disco" && album.artist == "Varios"));
    assert!(matches!(&heard[1], Heard::Song { song, .. } if song.title == "Una"));

    ready(&t);
    t.until("colores", |a| a.home().unwrap().suggestions.iter().all(|s| s.color.is_some()));
    let h = call(json!({"cmd": "home"}));
    let color = h["suggestions"][0]["color"].as_str().unwrap().to_string();
    assert!(color.starts_with('#') && color.len() == 7 && h["searches"][1]["song"]["color"] == json!(color));
    call(json!({"cmd": "colors", "args": {"covers": [a.cover, "file:///c:/x", "nada"]}}));
    call(json!({"cmd": "home"}));
    std::thread::sleep(Duration::from_millis(250));
    let images = t.net.images.lock().unwrap().clone();
    let once: std::collections::HashSet<&String> = images.iter().collect();
    assert_eq!(images.len(), once.len(), "cada portada se mira una vez: {images:?}");
    assert!(images.iter().all(|u| u.contains("=w120-h120-")));
    assert!(t.events.lock().unwrap().iter().any(|e| matches!(e, Event::Colors { .. })));

    let id = h["searches"][0]["id"].as_i64();
    call(json!({"cmd": "forget_search", "args": {"id": id}}));
    assert_eq!(call(json!({"cmd": "home"}))["searches"].as_array().unwrap().len(), 1);
    call(json!({"cmd": "forget_search", "args": {"id": null}}));
    assert_eq!(call(json!({"cmd": "home"}))["searches"], json!([]));
}

/// FLAC mínimo, sin sonido pero con etiquetas y portada.
fn flac(picture: &[u8]) -> Vec<u8> {
    let text = |s: &str, b: &mut Vec<u8>| {
        b.extend((s.len() as u32).to_le_bytes());
        b.extend(s.as_bytes());
    };
    let mut tags = Vec::new();
    text("prueba", &mut tags);
    tags.extend(3u32.to_le_bytes());
    ["TITLE=Propia", "ARTIST=Grupo", "ALBUM=Disco propio"].iter().for_each(|t| text(t, &mut tags));
    let mut pic =
        [&3u32.to_be_bytes()[..], &9u32.to_be_bytes(), b"image/png", &[0; 4], &8u32.to_be_bytes(), &8u32.to_be_bytes()].concat();
    pic.extend([&24u32.to_be_bytes()[..], &[0; 4], &(picture.len() as u32).to_be_bytes(), picture].concat());
    // 44.100 Hz, dos canales, 16 bits, dos segundos.
    let info = [&[16, 0, 16, 0, 0, 0, 0, 0, 0, 0, 0x0a, 0xc4, 0x42, 0xf0][..], &88_200u32.to_be_bytes(), &[0; 16]].concat();
    let mut b = b"fLaC".to_vec();
    for (kind, body) in [(0u8, &info), (4, &tags), (0x86, &pic)] {
        b.push(kind);
        b.extend(&(body.len() as u32).to_be_bytes()[1..]);
        b.extend(body);
    }
    b
}

/// Las listas y los álbumes enseñaban una ruta del disco, que la ventana no puede abrir.
#[test]
fn own_covers_can_be_shown_everywhere() {
    let (t, music) = (T::new("propias"), dir("propias-musica"));
    std::fs::write(music.join("a.flac"), flac(&red())).unwrap();
    let call = |cmd: &str, args: Value| t.app.call(json!({"cmd": cmd, "args": args})).unwrap();
    assert_eq!(call("add_folder", json!({"path": music.to_str().unwrap()}))["added"], 1);
    let song = t.app.songs("", false, 10, 0).unwrap().remove(0);
    let own = format!("http://cover.localhost/{}", song.id);
    assert_eq!(song.cover.as_deref(), Some(own.as_str()));
    assert_eq!(t.app.file_cover(song.id).unwrap().0, red());

    let list = t.app.create_playlist("Mía").unwrap();
    t.app.add_to_playlist(list, &[song.id]).unwrap();
    call("play", json!({"songs": [song.id], "start": 0, "from": {"type": "playlist", "id": list}}));
    t.until("que suene", |a| a.player().song.is_some());
    // La ventana devuelve la ficha tal cual la recibió: la portada de verdad no se pierde.
    let mut track: Track = mp_engine::groups::as_track(&song).unwrap();
    track.album = None;
    assert_eq!(t.app.remember(&[track]).unwrap(), [song.id]);
    assert_eq!(t.app.file_cover(song.id).unwrap().0, red());

    // El color sale de leer el archivo, y llega también para la lista.
    call("colors", json!({"covers": [own]}));
    t.until("el color", |a| a.playlists().unwrap()[0].color.is_some());
    let p = &t.app.playlists().unwrap()[0];
    assert_eq!(p.cover.as_deref(), Some(own.as_str()));
    assert_eq!(p.color, t.app.songs("", false, 10, 0).unwrap()[0].color);
    for cmd in ["home", "playlists", "player", "queue"] {
        let all = t.app.call(json!({"cmd": cmd})).unwrap().to_string();
        assert!(!all.contains("archivo:"), "{cmd}: {all}");
    }
}

/// La misma canción guardada dos veces daba dos filas iguales, y la ventana se quedaba a medio pintar.
#[test]
fn the_same_song_twice_gives_one_row() {
    let d = dir("inicio-gemelas");
    let t = open(&d, Default::default());
    let own = [of("g1", "Gemela", "Uno"), of("g2", "Gemela (Audio)", "Uno"), of("g3", "Otra", "Uno")];
    let ids = t.app.remember(&own).unwrap();
    ids.iter().for_each(|i| t.app.like(*i, true).unwrap());
    for o in &own {
        let v = (0..12)
            .map(|k| of(&format!("{}x{k}", o.source.id), &format!("{} rel {k}", o.source.id), &format!("{}a{k}", o.source.id)));
        t.net.related.lock().unwrap().insert(o.source.id.clone(), v.collect());
    }
    let h = ready(&t);
    let mut titles: Vec<&str> = h.groups.iter().filter(|g| g.kind == Kind::Because).map(|g| &g.title[..]).collect();
    titles.sort_unstable();
    assert_eq!(titles, ["Porque te gusta Gemela", "Porque te gusta Otra"]);
}
