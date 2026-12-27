//! El motor entero con red, catálogo y reproductor de mentira.

mod common;
use common::*;
use mp_audio::player::PlayerEvent;
use mp_core::{ErrorKind, SourceError, SourceRef};
use mp_engine::{Command, Event, Status, queue::Repeat};
use mp_library::Library;
use std::{sync::Arc, thread::sleep, time::Duration};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[test]
fn plays_a_queue_without_gaps() {
    let r = Rig::new("cola");
    r.play(&["a", "b", "c"]);
    let s = r.playing("a");
    assert!(s.has_next && s.duration_ms == Some(200_000) && s.problem.is_none());
    r.prepared("b");
    r.player.end();
    r.playing("b");
    r.prepared("c");
    r.player.end();
    assert!(!r.playing("c").has_next);
    r.player.end();
    let s = r.wait("que pare al acabar", |s| s.status == Status::Paused);
    assert_eq!((s.clock.position_ms, s.song.unwrap().title.as_str()), (0.0, "Canción c"));
    assert_eq!(r.player.log(), ["suena a", "encadenada", "suena b", "encadenada", "suena c"]);
    assert_eq!(*r.net.resolved.lock().unwrap(), ["a", "b", "c"], "cada enlace se pide una sola vez");
    // Darle a reproducir otra vez la repite.
    r.engine.send(Command::Resume);
    r.playing("c");
}

#[test]
fn changing_the_queue_changes_what_is_prepared() {
    let r = Rig::new("cambios");
    let s = r.play(&["a", "b", "c"]);
    r.playing("a");
    r.prepared("b");
    r.engine.send(Command::PlayNext(vec![s[2]]));
    r.prepared("c");
    r.engine.send(Command::Repeat(Repeat::One));
    r.prepared("a");
    r.player.end();
    r.playing("a");
    r.engine.send(Command::Next);
    r.playing("c");
    r.engine.send(Command::Repeat(Repeat::Off));
    r.engine.send(Command::ClearUpcoming);
    r.wait("sin siguiente", |s| !s.has_next && r.player.prepared().is_none());
    // Quitar la que suena, si es la última, para.
    let uid = r.engine.state().uid.unwrap();
    r.engine.send(Command::Remove(uid));
    r.wait("vacía", |s| s.status == Status::Stopped);
}

#[test]
fn controls() {
    let r = Rig::new("controles");
    r.play(&["a", "b"]);
    r.playing("a");
    r.engine.send(Command::Seek(50_000));
    let s = r.wait("salto", |s| s.clock.position_ms >= 50_000.0);
    assert!(s.clock.position() < 51_000.0);
    r.engine.send(Command::Toggle);
    r.wait("pausa", |s| s.status == Status::Paused && s.clock.rate == 0.0);
    r.engine.send(Command::Toggle);
    r.playing("a");
    // Con más de tres segundos, «anterior» vuelve al principio; si no, a la anterior.
    r.engine.send(Command::Next);
    r.playing("b");
    r.engine.send(Command::Seek(10_000));
    r.engine.send(Command::Previous);
    r.wait("al principio", |s| s.clock.position_ms < 1000.0 && s.song.as_ref().unwrap().title.ends_with('b'));
    r.engine.send(Command::Previous);
    r.playing("a");
    r.engine.send(Command::Volume(0.3));
    r.engine.send(Command::Mute(true));
    r.wait("silencio", |s| s.muted && s.volume == 0.3);
    assert_eq!(r.player.volume_now(), 0.0);
    r.engine.send(Command::Volume(7.0));
    assert!(r.wait("volumen", |s| !s.muted).volume == 1.0 && r.player.volume_now() == 1.0);
    r.engine.send(Command::Volume(f32::NAN));
    assert_eq!(r.engine.state().volume, 1.0);
}

#[test]
fn skipping_fast_asks_only_for_the_last() {
    let r = Rig::new("saltos");
    let ids: Vec<String> = (0..20).map(|i| format!("s{i}")).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    r.play(&ids);
    for _ in 0..15 {
        r.engine.send(Command::Next);
        sleep(ms(5));
    }
    r.playing("s15");
    let asked = r.net.resolved.lock().unwrap().clone();
    assert!(asked.len() <= 3 && asked.contains(&"s15".to_string()), "{asked:?}");
}

#[test]
fn dead_video_is_replaced_by_the_same_recording() {
    let r = Rig::new("repuesto");
    r.net.break_id("a", Some(ErrorKind::Unavailable));
    // Hay una en directo, que no vale, y otra subida de la misma.
    *r.net.catalog.lock().unwrap() = vec![track("a", "Canción a"), track("vivo", "Canción a (Live)"), track("a2", "Canción a")];
    let s = r.play(&["a", "b"]);
    r.playing("a");
    assert_eq!(r.player.log(), ["suena a2"]);
    assert_eq!(r.notices(), ["replaced"]);
    assert_eq!(r.lib.song(s[0]).unwrap().unwrap().sources, [SourceRef::youtube("a2")]);
    // La próxima vez ya va directa.
    r.net.resolved.lock().unwrap().clear();
    r.cache.clear();
    r.engine.send(Command::Play { songs: vec![s[0]], start: Some(0), from: None });
    r.playing("a");
    assert!(!r.net.resolved.lock().unwrap().contains(&"a".to_string()));
}

#[test]
fn dead_next_video_is_replaced_before_its_turn() {
    let r = Rig::new("repuesto-siguiente");
    r.net.break_id("b", Some(ErrorKind::Unavailable));
    *r.net.catalog.lock().unwrap() = vec![track("b2", "Canción b")];
    r.play(&["a", "b"]);
    r.playing("a");
    r.prepared("b2");
    r.player.end();
    r.playing("b");
    assert_eq!(r.player.log(), ["suena a", "encadenada", "suena b2"]);
}

#[test]
fn without_replacement_it_skips_but_not_forever() {
    let r = Rig::new("sin-repuesto");
    r.net.break_id("a", Some(ErrorKind::Unavailable));
    let s = r.play(&["a", "b"]);
    r.playing("b");
    assert_eq!(r.notices(), ["skipped"]);
    let s0 = s[0];
    assert!(r.lib.song(s0).unwrap().unwrap().unavailable);
    // Si no suena ninguna, se para y lo dice.
    let ids = ["m1", "m2", "m3", "m4", "m5", "m6", "m7"];
    for i in ids {
        r.net.break_id(i, Some(ErrorKind::Unavailable));
    }
    r.play(&ids);
    let s = r.wait("que se rinda", |s| s.status == Status::Paused && s.problem.is_some());
    assert_eq!(s.problem.unwrap().kind, ErrorKind::Unavailable);
    assert!(!r.net.resolved.lock().unwrap().contains(&"m6".to_string()));
    // Y si vuelve, se puede poner otra vez.
    r.net.break_id("a", None);
    r.play(&["a"]);
    r.playing("a");
    assert!(!r.lib.song(s0).unwrap().unwrap().unavailable);
}

#[test]
fn network_drops_and_comes_back() {
    let r = Rig::new("red");
    *r.net.offline.lock().unwrap() = true;
    r.play(&["a"]);
    let s = r.wait("esperar a la red", |s| s.status == Status::Waiting);
    assert_eq!(s.problem.unwrap().kind, ErrorKind::Offline);
    sleep(ms(200));
    *r.net.offline.lock().unwrap() = false;
    assert!(r.playing("a").problem.is_none());
    // Se va mientras suena una que ya está entera: ni se nota, y la siguiente espera.
    r.wait("entera", |_| r.cache.is_cached("a"));
    *r.net.offline.lock().unwrap() = true;
    // Se añade ya sin red: si no, podría haberse bajado su principio, y entonces suena.
    r.engine.send(Command::Append(r.songs(&["b"])));
    r.engine.send(Command::Next);
    r.wait("esperar", |s| s.status == Status::Waiting);
    r.engine.send(Command::Previous);
    r.playing("a");
    // En pausa no se queda insistiendo en sonar.
    r.engine.send(Command::Next);
    r.wait("esperar", |s| s.status == Status::Waiting);
    r.engine.send(Command::Pause);
    *r.net.offline.lock().unwrap() = false;
    sleep(ms(250));
    assert_eq!(r.engine.state().status, Status::Paused);
    r.engine.send(Command::Resume);
    r.playing("b");
}

#[test]
fn replacement_search_survives_a_network_drop() {
    let r = Rig::new("red-repuesto");
    let s = r.songs(&["a"]);
    r.lib.set_available(&SourceRef::youtube("a"), false).unwrap();
    r.net.break_id("a", Some(ErrorKind::Unavailable));
    *r.net.catalog.lock().unwrap() = vec![track("a2", "Canción a")];
    *r.net.offline.lock().unwrap() = true;
    r.engine.send(Command::Play { songs: s, start: Some(0), from: None });
    r.wait("esperar", |s| s.status == Status::Waiting);
    *r.net.offline.lock().unwrap() = false;
    r.playing("a");
}

#[test]
fn old_tool_is_updated_and_the_song_plays() {
    let r = Rig::new("caducado");
    r.net.break_id("a", Some(ErrorKind::Outdated));
    r.net.break_id("b", Some(ErrorKind::Outdated));
    *r.net.updates.lock().unwrap() = vec![Ok(Some("2099.01.01".into())), Err(SourceError::new(ErrorKind::Offline, "sin red"))];
    r.play(&["a", "b"]);
    r.playing("a");
    assert_eq!(*r.net.update_calls.lock().unwrap(), 2, "el primer intento no llegó a la red");
    assert_eq!(r.notices(), ["tool_updated"]);
    r.engine.send(Command::Next);
    r.playing("b");
}

#[test]
fn no_newer_tool_stops_without_insisting() {
    let r = Rig::new("sin-arreglo");
    let ids = ["a", "b", "c", "d", "e", "f"];
    for i in ids {
        r.net.break_id(i, Some(ErrorKind::Outdated));
    }
    r.play(&ids);
    let s = r.wait("que pare", |s| s.status == Status::Paused && s.problem.is_some());
    assert_eq!(s.problem.unwrap().kind, ErrorKind::Outdated);
    assert_eq!(*r.net.update_calls.lock().unwrap(), 1);
}

#[test]
fn too_many_requests_waits_and_resumes_alone() {
    let r = Rig::new("freno");
    r.net.break_id("a", Some(ErrorKind::RateLimited));
    r.play(&["a", "b"]);
    let s = r.wait("esperar", |s| s.status == Status::Waiting);
    assert_eq!(s.problem.unwrap().kind, ErrorKind::RateLimited);
    r.net.break_id("a", None);
    r.playing("a");
}

#[test]
fn local_file_that_vanishes_falls_back_to_the_internet() {
    let r = Rig::new("local");
    let path = r.dir.join("mia.mp3");
    std::fs::write(&path, b"no se lee").unwrap();
    let s = r.songs(&["a", "b"]);
    r.lib.add_source(s[0], &SourceRef::local(path.to_str().unwrap())).unwrap();
    r.engine.send(Command::Play { songs: s.clone(), start: Some(0), from: None });
    r.playing("a");
    assert_eq!(r.player.log(), ["suena mia.mp3"]);
    std::fs::remove_file(&path).unwrap();
    r.engine.send(Command::Next);
    r.playing("b");
    r.engine.send(Command::Previous);
    r.playing("a");
    assert_eq!(r.player.log(), ["suena mia.mp3", "suena b", "suena a"]);
}

#[test]
fn damaged_cache_file_is_downloaded_again() {
    let r = Rig::new("dañada");
    r.play(&["a"]);
    r.playing("a");
    r.wait("entera", |_| r.cache.is_cached("a"));
    r.engine.send(Command::Seek(60_000));
    r.wait("salto", |s| s.clock.position_ms >= 60_000.0);
    // mpv no entiende el archivo guardado.
    r.player.event(PlayerEvent::Failed { token: 1, message: "formato desconocido".into() });
    r.wait("otra vez", |s| s.status == Status::Playing && r.player.log().len() == 2);
    assert_eq!(r.net.resolved.lock().unwrap().len(), 2);
    assert!(r.engine.state().clock.position_ms >= 60_000.0, "sigue por donde iba");
}

#[test]
fn history_counts_only_what_was_heard() {
    let r = Rig::new("historial");
    let mut t = track("corta", "Corta");
    t.duration_ms = Some(300);
    let short = r.lib.upsert(&t).unwrap();
    let long = r.songs(&["larga"])[0];
    r.engine.send(Command::Play { songs: vec![short, long], start: Some(0), from: None });
    r.wait("suena", |s| s.status == Status::Playing);
    sleep(ms(200));
    r.engine.send(Command::Next);
    r.playing("larga");
    sleep(ms(50));
    // Saltar hasta el final no es escucharla.
    r.engine.send(Command::Seek(199_000));
    r.engine.send(Command::Stop);
    r.wait("parada", |s| s.status == Status::Stopped);
    let h: Vec<i64> = r.lib.recent(10).unwrap().iter().map(|s| s.id).collect();
    assert_eq!(h, [short]);
}

#[test]
fn session_comes_back_after_closing() {
    let r = Rig::new("sesion");
    let path = r.dir.join("b.db");
    let lib = Arc::new(Library::open(&path).unwrap().0);
    let one = Rig::with(r.dir.clone(), lib, r.net.clone(), fast());
    one.play(&["a", "b", "c"]);
    one.playing("a");
    one.engine.send(Command::Next);
    one.playing("b");
    one.engine.send(Command::Seek(90_000));
    one.engine.send(Command::Volume(0.2));
    one.wait("salto", |s| s.clock.position_ms >= 90_000.0);
    // Cierre brusco: solo cuenta lo que ya estuviera guardado.
    sleep(ms(150));
    // Avanzar no vuelve a escribir la cola, que puede ser de miles de canciones.
    let saved: serde_json::Value = one.lib.setting("session").unwrap();
    assert!(saved["position_ms"].as_u64().unwrap() < 90_000);
    let two = Rig::with(r.dir.join("2"), Arc::new(Library::open(&path).unwrap().0), r.net.clone(), fast());
    let s = two.engine.state();
    assert_eq!((s.status, s.volume, s.has_next), (Status::Paused, 0.2, true));
    assert!(s.clock.position_ms >= 90_000.0 && s.clock.position_ms < 92_000.0);
    assert!(two.player.log().is_empty(), "al abrir no suena nada solo");
    two.engine.send(Command::Resume);
    let s = two.playing("b");
    assert!(s.clock.position_ms >= 90_000.0);
}

#[test]
fn headphones_unplugged_and_back() {
    let r = Rig::new("auriculares");
    r.player.plug(&["altavoces", "cascos"]);
    r.engine.send(Command::Device(Some("cascos".into())));
    r.play(&["a"]);
    r.playing("a");
    assert_eq!(r.player.device_now().as_deref(), Some("cascos"));
    r.player.plug(&["altavoces"]);
    r.wait("sin cascos", |s| s.device_missing);
    assert_eq!((r.player.device_now(), r.engine.state().status), (None, Status::Playing));
    r.player.plug(&["altavoces", "cascos"]);
    r.wait("con cascos", |s| !s.device_missing);
    assert_eq!(r.player.device_now().as_deref(), Some("cascos"));
}

#[test]
fn quiet_when_nothing_changes() {
    let r = Rig::new("callado");
    r.play(&["a"]);
    r.playing("a");
    r.wait("entera", |_| r.cache.is_cached("a"));
    sleep(ms(150));
    let n = r.events.lock().unwrap().len();
    sleep(ms(300));
    let e = r.events.lock().unwrap();
    assert_eq!(e.len(), n, "{:?}", &e[n..]);
    assert!(n < 15 && e.iter().any(|e| matches!(e, Event::Queue)));
}
