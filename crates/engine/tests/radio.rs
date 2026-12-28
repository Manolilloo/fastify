//! Qué suena después: música parecida, ni otras versiones ni títulos iguales, y con pocas peticiones.

mod common;
use common::*;
use mp_audio::player::{Clock, PlayerEvent};
use mp_core::{ArtistRef, ErrorKind, Track};
use mp_engine::{Command, Status, app::QueueView};
use serde_json::json;
use std::time::Duration;

fn by(id: &str, title: &str, artist: &str) -> Track {
    Track { artists: vec![ArtistRef { name: artist.into(), id: None }], ..track(id, title) }
}
fn many(prefix: &str, n: usize) -> Vec<Track> {
    (0..n).map(|i| by(&format!("{prefix}{i}"), &format!("{prefix} número {i}"), &format!("grupo {prefix}{i}"))).collect()
}
fn relate(t: &T, id: &str, v: Vec<Track>) {
    t.net.related.lock().unwrap().insert(id.into(), v);
}
fn asked(t: &T) -> Vec<String> {
    t.net.related_calls.lock().unwrap().clone()
}
fn titles(q: &QueueView) -> Vec<&str> {
    q.items.iter().map(|i| i.song.title.as_str()).collect()
}
fn playing(t: &T, title: &str) {
    t.until(title, |a| {
        let s = a.player();
        s.status == Status::Playing && s.song.is_some_and(|s| s.title == title)
    });
}
fn filled(t: &T, n: usize) -> QueueView {
    t.until("cola", |a| a.queue().items.len() >= n);
    t.app.queue()
}

#[test]
fn a_song_goes_on_with_music_like_it() {
    let t = T::new("radio");
    let mut v = vec![
        by("x1", "Una", "Otro grupo"),                 // Se llama igual.
        by("x2", "Una (Live)", "Grupo"),               // Un directo suyo.
        by("x3", "Fiesta (Karaoke Version)", "Nadie"), // Una versión.
        by("x4", "Fiesta", "Karaoke Stars"),
        by("x5", "Verano", "Grupo"), // Del mismo, pero no justo detrás.
        by("x6", "Lluvia", "B"),
        by("x7", "Trueno", "B"),
        by("x8", "Nieve", "C"),
        by("x9", "Hielo", "D"),
        Track { duration_ms: Some(3_600_000), ..by("x10", "Una hora de música", "E") },
    ];
    v.extend(many("p", 30));
    relate(&t, "una", v);
    t.app.call(json!({"cmd": "play_track", "args": {"track": by("una", "Una", "Grupo")}})).unwrap();
    playing(&t, "Una");
    let q = filled(&t, 21);
    assert_eq!(q.items.len(), 21);
    assert!(!q.items[0].auto && q.items[1..].iter().all(|i| i.auto) && !q.searching);
    assert_eq!(titles(&q)[..6], ["Una", "Lluvia", "Nieve", "Hielo", "Verano", "Trueno"]);
    assert_eq!(asked(&t), ["una"]);
    // Lo del usuario va antes que lo automático.
    let mine = t.app.remember(&[by("m", "Mía", "Yo")]).unwrap();
    t.app.enqueue(mine, false).unwrap();
    assert_eq!(titles(&t.app.queue())[..3], ["Una", "Mía", "Lluvia"]);
    t.player.end();
    playing(&t, "Mía");
    t.player.end();
    playing(&t, "Lluvia");
    assert_eq!(asked(&t).len(), 1);
}

#[test]
fn next_right_away_waits_for_it_and_passing_by_asks_nothing() {
    let t = T::new("radio-deprisa");
    relate(&t, "una", many("p", 30));
    *t.net.slow.lock().unwrap() = Duration::from_millis(150);
    t.app.play_track(&by("una", "Una", "Grupo")).unwrap();
    playing(&t, "Una");
    assert!(t.app.player().has_next);
    t.app.send(Command::Next);
    // Mientras llega sigue sonando la que estaba.
    assert_eq!(t.app.player().song.unwrap().title, "Una");
    playing(&t, "p número 0");
    assert_eq!(asked(&t), ["una"]);
    // Las que se pasan de largo no piden nada, aunque queden pocas.
    for _ in 0..18 {
        t.app.send(Command::Next);
    }
    assert_eq!(asked(&t), ["una"]);
}

#[test]
fn fills_up_again_before_the_end_from_what_was_heard() {
    let t = T::new("radio-sigue");
    relate(&t, "una", many("p", 6));
    relate(&t, "p0", many("q", 30));
    t.app.play_track(&by("una", "Una", "Grupo")).unwrap();
    playing(&t, "Una");
    filled(&t, 7);
    t.player.end();
    playing(&t, "p número 0");
    // Escuchada de verdad: de ella salen las siguientes.
    let late = Clock { position_ms: 190_000.0, at_ms: Clock::now_ms() + 190_000.0, rate: 1.0 };
    t.player.event(PlayerEvent::Clock(late));
    t.player.end();
    for i in 1..4 {
        playing(&t, &format!("p número {i}"));
        if i < 3 {
            t.app.send(Command::Next);
        }
    }
    let q = filled(&t, 20);
    let mut unique = titles(&q);
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), q.items.len(), "nada se repite");
    assert_eq!(asked(&t)[..2], ["una", "p0"]);
    assert!(titles(&q)[7].starts_with("q número"));
}

#[test]
fn after_a_list_and_when_it_is_off() {
    let t = T::new("radio-lista");
    let ids = t
        .app
        .remember(&(0..6).map(|i| by(&format!("l{i}"), &format!("Lista {i}"), &format!("L{i}"))).collect::<Vec<_>>())
        .unwrap();
    relate(&t, "l5", many("p", 30));
    relate(&t, "l2", many("q", 30));
    t.app.play(ids.clone(), Some(5));
    playing(&t, "Lista 5");
    // De la que suena y de otra de la lista, por turnos.
    let q = filled(&t, 26);
    assert_eq!(titles(&q)[6..10], ["p número 0", "q número 0", "p número 1", "q número 1"]);
    // Apagarlo quita lo automático y la cola se acaba donde acaba.
    let off = mp_engine::app::Settings { autoplay: false, ..t.app.settings() };
    t.app.set_settings(&off).unwrap();
    assert_eq!(t.app.queue().items.len(), 6);
    assert!(!t.app.player().has_next);
    t.player.end();
    t.until("parar", |a| a.player().status == Status::Paused);
    assert_eq!(asked(&t).len(), 2);
}

#[test]
fn repeating_the_queue_leaves_only_what_was_chosen() {
    let t = T::new("radio-repetir");
    relate(&t, "una", many("p", 30));
    t.app.play_track(&by("una", "Una", "Grupo")).unwrap();
    playing(&t, "Una");
    filled(&t, 21);
    t.app.set_repeat(mp_engine::queue::Repeat::All);
    assert_eq!(t.app.queue().items.len(), 1);
}

#[test]
fn without_network_it_uses_what_is_at_hand_or_stops() {
    let t = T::new("radio-sin-red");
    let ids = t.app.remember(&[by("a", "Una", "Grupo"), by("b", "Dos", "B"), by("c", "Tres", "Grupo")]).unwrap();
    // Escuchadas y en la caché; otra que le gusta, pero que sin red no sonaría.
    t.app.play(ids.clone(), Some(0));
    for i in ["a", "b", "c"] {
        t.until("bajada", |_| t.net.resolved.lock().unwrap().iter().any(|x| x == i));
        std::thread::sleep(Duration::from_millis(60));
        t.app.send(Command::Next);
    }
    let far = t.app.remember(&[by("z", "Lejos", "Z")]).unwrap();
    ids.iter().chain(&far).for_each(|i| t.app.like(*i, true).unwrap());
    *t.net.offline.lock().unwrap() = true;
    t.app.play(vec![ids[0]], Some(0));
    playing(&t, "Una");
    let q = filled(&t, 3);
    assert_eq!(titles(&q), ["Una", "Dos", "Tres"]);
    // Si la red se va con la cola ya llena de música parecida, también.
    *t.net.offline.lock().unwrap() = false;
    relate(&t, "m", many("p", 30));
    t.app.play_track(&by("m", "Nueva", "M")).unwrap();
    playing(&t, "Nueva");
    filled(&t, 21);
    *t.net.offline.lock().unwrap() = true;
    let q = t.app.queue();
    t.app.send(Command::Jump(q.items[9].uid));
    t.until("algo suyo", |a| a.player().status == Status::Playing && ids.contains(&a.player().song.unwrap().id));
    // Sin nada a mano se acaba, y no es un error.
    let t = T::new("radio-nada");
    t.net.broken.lock().unwrap().insert("nada".into(), ErrorKind::Unavailable);
    t.app.play_track(&by("a", "Una", "Grupo")).unwrap();
    playing(&t, "Una");
    t.player.end();
    t.until("parar", |a| a.player().status == Status::Paused);
    assert!(t.app.player().problem.is_none());
}
