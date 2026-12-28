//! La pantalla de una canción: lo guardado al instante, lo demás por detrás, y nada se pide dos veces.

mod common;
use common::*;
use mp_core::{AlbumRef, ArtistRef, ErrorKind, Track};
use mp_engine::Event;
use mp_sources::{AlbumHit, ArtistHit, ArtistPage};
use serde_json::{Value, json};
use std::time::Duration;

fn full(id: &str, title: &str) -> Track {
    Track {
        artists: vec![ArtistRef { name: "Grupo".into(), id: Some("UCgrupo".into()) }],
        album: Some(AlbumRef { name: "Disco".into(), id: Some("MPREdisco".into()) }),
        ..track(id, title)
    }
}
fn prepare(t: &T) {
    let other = Track { artists: vec![ArtistRef { name: "Otro".into(), id: None }], ..track("p1", "Parecida") };
    let live = Track { artists: other.artists.clone(), ..track("p2", "Parecida dos (Live)") };
    t.net.related.lock().unwrap().insert("a".into(), vec![full("a2", "Una"), other, live]);
    *t.net.catalog.lock().unwrap() = vec![full("a", "Una"), full("b", "Dos")];
    *t.net.artist.lock().unwrap() = Some(ArtistPage {
        artist: ArtistHit { id: "UCgrupo".into(), name: "Grupo".into(), cover: Some("https://c/grupo".into()) },
        top: vec![full("a", "Una"), full("c", "Tres")],
        all_songs: None,
        albums: vec![AlbumHit { id: "MPREdisco".into(), title: "Disco".into(), ..Default::default() }],
        singles: vec![],
        ..Default::default()
    });
}
fn page(t: &T, args: Value) -> Value {
    t.app.call(json!({"cmd": "song_page", "args": args})).unwrap()
}
fn names(v: &Value) -> Vec<&str> {
    v.as_array().unwrap().iter().map(|x| x["title"].as_str().unwrap()).collect()
}

#[test]
fn a_song_from_the_search_with_everything_around_it() {
    let t = T::new("cancion");
    prepare(&t);
    *t.net.slow.lock().unwrap() = Duration::from_millis(80);
    let p = page(&t, json!({"track": full("a", "Una")}));
    // Al momento: lo que ya decía la ficha.
    assert_eq!((p["loading"].as_bool(), p["song"]["saved"].as_bool()), (Some(true), Some(false)));
    assert_eq!((p["album"]["title"].as_str(), p["artists"][0]["name"].as_str()), (Some("Disco"), Some("Grupo")));
    assert!(names(&p["similar"]).is_empty() && p["problem"].is_null());
    let id = p["song"]["id"].as_i64().unwrap();
    t.until("todo", |_| page(&t, json!({"song": id}))["loading"] == false);
    let p = page(&t, json!({"song": id}));
    assert_eq!(names(&p["similar"]), ["Parecida"], "ni ella en otro vídeo ni directos");
    assert_eq!((names(&p["artist_songs"]), names(&p["artist_albums"])), (vec!["Tres"], vec!["Disco"]));
    assert_eq!((names(&p["album_tracks"]), p["artists"][0]["cover"].as_str()), (vec!["Una", "Dos"], Some("https://c/grupo")));
    assert_eq!(p["plays"], 0);
    let told = |e: &Event| matches!(e, Event::SongPage { song } if *song == id);
    assert_eq!(t.events.lock().unwrap().iter().filter(|e| told(e)).count(), 3);
    assert!(t.app.songs("", false, 10, 0).unwrap().is_empty(), "mirarla no la guarda");
    // Volver a ella, también sin red, no pide nada.
    *t.net.offline.lock().unwrap() = true;
    let p = page(&t, json!({"song": id}));
    assert_eq!((p["loading"].as_bool(), names(&p["similar"]).len()), (Some(false), 1));
    assert_eq!(t.net.related_calls.lock().unwrap().len(), 1);
}

#[test]
fn without_network_it_says_so_and_does_not_insist() {
    let t = T::new("cancion-sin-red");
    prepare(&t);
    *t.net.offline.lock().unwrap() = true;
    let id = t.app.remember(&[full("a", "Una")]).unwrap()[0];
    t.app.song_page(id).unwrap();
    t.until("el fallo", |a| a.song_page(id).unwrap().problem.is_some_and(|p| p.kind == ErrorKind::Offline));
    for _ in 0..5 {
        assert!(!t.app.song_page(id).unwrap().loading);
    }
    assert_eq!(t.net.related_calls.lock().unwrap().len(), 1);
    assert!(t.app.call(json!({"cmd": "song_page", "args": {}})).is_err());
}

fn clip(id: &str, title: &str, who: &str, ms: u32) -> Track {
    let artists = vec![ArtistRef { name: who.into(), id: None }];
    Track { artists, video: true, duration_ms: (ms > 0).then_some(ms), ..track(id, title) }
}
fn clip_of(t: &T, song: i64) -> Value {
    t.app.call(json!({"cmd": "clip", "args": {"song": song}})).unwrap()
}

#[test]
fn the_clip_is_the_one_its_artist_uploaded() {
    let t = T::new("clip");
    prepare(&t);
    let ids = t.app.remember(&[full("a", "Una"), full("b", "Dos"), clip("v", "Cuatro", "Otro", 200_000)]).unwrap();
    t.net.artist.lock().unwrap().as_mut().unwrap().videos =
        vec![clip("vivo", "Una (Live)", "Grupo", 0), clip("bueno", "Una (Official Video)", "Grupo", 0)];
    *t.net.catalog.lock().unwrap() =
        vec![clip("fan", "Dos", "Un fan", 200_000), clip("letra", "Grupo - Dos (Lyrics)", "Otro", 200_000)];
    assert_eq!(t.app.clip(ids[0]).unwrap().unwrap().url, "http://x/bueno", "ni directos ni de otros");
    assert_eq!(*t.net.searches.lock().unwrap(), 0, "la página del artista ya lo traía");
    assert!(clip_of(&t, ids[1]).is_null());
    // La que ya es un vídeo se enseña a sí misma, y va a la vez.
    let own = clip_of(&t, ids[2]);
    assert_eq!(own["synced"], true);
    assert!(own["url"].is_null(), "el enlace no sale de la lógica");
    let part = t.app.clip_part(ids[2], 1000).unwrap();
    assert_eq!((part.from, part.total as usize), (1000, SIZE));
    assert!(t.app.clip_part(ids[1], 0).is_none());
    // Ni se vuelve a buscar ni se vuelve a abrir.
    let (searches, opened) = (*t.net.searches.lock().unwrap(), t.net.resolved.lock().unwrap().len());
    clip_of(&t, ids[0]);
    assert!(clip_of(&t, ids[1]).is_null());
    assert_eq!((*t.net.searches.lock().unwrap(), t.net.resolved.lock().unwrap().len()), (searches, opened));
}

#[test]
fn without_network_there_is_no_clip_and_no_complaint() {
    let t = T::new("clip-sin-red");
    prepare(&t);
    let id = t.app.remember(&[full("a", "Una")]).unwrap()[0];
    *t.net.offline.lock().unwrap() = true;
    assert!(clip_of(&t, id).is_null());
}
