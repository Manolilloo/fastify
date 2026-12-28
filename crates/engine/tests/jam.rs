//! El motor cuando la música la lleva una jam: se pone a la par y devuelve la cola propia al salir.

mod common;
use common::*;
use mp_audio::player::Clock;
use mp_core::ErrorKind;
use mp_engine::{Command, Moment, Shared, Status, Tell, engine::Engine, queue::Item};
use mp_library::Library;
use std::{
    sync::{Arc, Mutex},
    thread::sleep,
    time::Duration,
};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

type Said = Arc<Mutex<Vec<(u64, Moment)>>>;
struct Jam {
    items: Vec<Item>,
    said: Said,
    fill: bool,
}
impl Jam {
    fn new(r: &Rig, ids: &[&str]) -> Self {
        let add = |id: &&str| r.lib.upsert(&track(id, &format!("Canción {id}"))).unwrap();
        let items = ids.iter().map(add).zip(1..).map(|(song, uid)| Item { uid, song, auto: false }).collect();
        Self { items, said: Said::default(), fill: false }
    }
    /// El servicio dice: toca esta, por aquí.
    fn now(&self, e: &Engine, uid: u64, at: f64, on: bool, hold: bool) {
        let said = self.said.clone();
        let tell = Tell(Arc::new(move |u, m| said.lock().unwrap().push((u, m))));
        let clock = Clock { position_ms: at, at_ms: Clock::now_ms(), rate: if on && !hold { 1.0 } else { 0.0 } };
        let current = Some(uid).filter(|u| *u > 0);
        e.send(Command::Share(Shared { items: self.items.clone(), current, clock, hold, fill: self.fill, tell }));
    }
    fn heard(&self, what: impl Fn(&(u64, Moment)) -> bool) -> bool {
        for _ in 0..200 {
            if self.said.lock().unwrap().iter().any(&what) {
                return true;
            }
            sleep(ms(10));
        }
        false
    }
}
fn off(r: &Rig, goal: f64) -> f64 {
    (r.engine.state().clock.position() - goal).abs()
}

#[test]
fn waits_for_everyone_then_starts() {
    let r = Rig::new("jam-espera");
    let j = Jam::new(&r, &["a", "b"]);
    j.now(&r.engine, 1, 0.0, true, true);
    assert!(j.heard(|m| *m == (1, Moment::Ready)));
    let s = r.engine.state();
    assert_eq!((s.status, s.clock.rate, s.uid), (Status::Loading, 0.0, Some(1)), "abierta, pero callada");
    j.now(&r.engine, 1, 0.0, true, false);
    let s = r.wait("que arranque", |s| s.status == Status::Playing && s.clock.rate == 1.0);
    assert!(s.clock.position() < 200.0);
    // La siguiente queda preparada, como siempre.
    r.prepared("b");
    // Otra vez la misma, desde el principio y esperando: vuelve atrás y avisa.
    sleep(ms(150));
    j.said.lock().unwrap().clear();
    j.now(&r.engine, 1, 0.0, true, true);
    assert!(j.heard(|m| *m == (1, Moment::Ready)));
    assert!(off(&r, 0.0) < 50.0);
}

#[test]
fn arriving_late_joins_at_the_right_second() {
    let r = Rig::new("jam-tarde");
    let j = Jam::new(&r, &["a", "b"]);
    *r.net.slow.lock().unwrap() = ms(300);
    let t = Clock::now_ms();
    j.now(&r.engine, 2, 60_000.0, true, false);
    r.playing("b");
    // Lo que tardó en abrir también cuenta.
    sleep(ms(2500));
    let goal = 60_000.0 + Clock::now_ms() - t;
    assert!(off(&r, goal) < 100.0, "se queda a {} ms", off(&r, goal));
}

#[test]
fn small_differences_are_left_alone_and_big_ones_fixed() {
    let r = Rig::new("jam-desvio");
    let j = Jam::new(&r, &["a"]);
    j.now(&r.engine, 1, 10_000.0, true, false);
    r.playing("a");
    sleep(ms(1200));
    let here = r.engine.state().clock;
    j.now(&r.engine, 1, here.position() + 50.0, true, false);
    sleep(ms(2500));
    assert_eq!(r.engine.state().clock, here, "50 ms no se notan: un salto, sí");
    let goal = here.position() + 700.0;
    let t = Clock::now_ms();
    j.now(&r.engine, 1, goal, true, false);
    sleep(ms(3000));
    assert!(off(&r, goal + Clock::now_ms() - t) < 100.0);
    // Pausa y salto en pausa: exactos.
    j.now(&r.engine, 1, 42_000.0, false, false);
    r.wait("pausa", |s| s.status == Status::Paused && (s.clock.position_ms - 42_000.0).abs() < 1.0);
}

#[test]
fn a_song_ends_and_the_next_follows_without_gap() {
    let r = Rig::new("jam-final");
    let j = Jam::new(&r, &["a", "b", "c"]);
    j.now(&r.engine, 1, 0.0, true, false);
    r.playing("a");
    r.prepared("b");
    r.player.end();
    r.playing("b");
    assert!(j.heard(|m| matches!(m, (1, Moment::Ended(_)))));
    // El servicio aún habla de la anterior, ya en su final: no se vuelve atrás.
    j.now(&r.engine, 1, 199_990.0, true, false);
    sleep(ms(150));
    assert_eq!(r.engine.state().uid, Some(2));
    j.now(&r.engine, 2, 60.0, true, false);
    sleep(ms(150));
    assert_eq!(r.player.log(), ["suena a", "encadenada", "suena b"], "nada se abre dos veces");
    // Alguien vuelve a la primera de verdad.
    j.now(&r.engine, 1, 0.0, true, false);
    r.playing("a");
}

#[test]
fn without_a_next_song_it_waits_for_news() {
    let r = Rig::new("jam-sin-siguiente");
    let mut j = Jam::new(&r, &["a", "b"]);
    let b = j.items.pop().unwrap();
    j.now(&r.engine, 1, 0.0, true, false);
    r.playing("a");
    r.player.end();
    assert!(j.heard(|m| matches!(m, (1, Moment::Ended(_)))));
    j.now(&r.engine, 1, 0.0, false, false);
    r.wait("parada al principio", |s| s.status == Status::Paused && s.clock.position_ms == 0.0);
    j.items.push(b);
    j.now(&r.engine, 2, 0.0, true, true);
    assert!(j.heard(|m| *m == (2, Moment::Ready)));
}

#[test]
fn what_cannot_play_here_is_told_and_does_not_skip() {
    let r = Rig::new("jam-rota");
    r.net.break_id("a", Some(ErrorKind::Unavailable));
    let j = Jam::new(&r, &["a", "b"]);
    j.now(&r.engine, 1, 0.0, true, true);
    assert!(j.heard(|m| *m == (1, Moment::Broken)));
    let s = r.wait("el motivo", |s| s.problem.is_some());
    assert_eq!(s.uid, Some(1), "los demás la siguen oyendo");
    j.now(&r.engine, 1, 900.0, true, false);
    sleep(ms(200));
    assert_eq!(j.said.lock().unwrap().iter().filter(|m| m.1 == Moment::Broken).count(), 1, "no se insiste");
    j.now(&r.engine, 2, 0.0, true, false);
    r.playing("b");
}

#[test]
fn your_queue_comes_back_and_orders_do_not_touch_the_jam() {
    let r = Rig::new("jam-vuelta");
    let own = r.play(&["x", "y", "z"]);
    r.playing("x");
    r.engine.send(Command::Next);
    r.playing("y");
    r.engine.send(Command::Seek(70_000));
    r.wait("salto", |s| s.clock.position_ms >= 70_000.0);
    let j = Jam::new(&r, &["a", "b"]);
    j.now(&r.engine, 1, 0.0, true, false);
    r.playing("a");
    for c in [Command::Next, Command::Pause, Command::ClearUpcoming, Command::Stop] {
        r.engine.send(c);
    }
    r.engine.send(Command::Volume(0.4));
    let s = r.wait("volumen", |s| s.volume == 0.4);
    assert_eq!((s.uid, s.status), (Some(1), Status::Playing));
    // Si se corta la luz ahora, al abrir está la cola propia.
    sleep(ms(150));
    let kept: serde_json::Value = r.lib.setting("session").unwrap();
    assert_eq!(kept["queue"]["items"].as_array().unwrap().len(), 3);
    r.engine.send(Command::Unshare);
    let s = r.wait("la cola propia", |s| s.song.as_ref().is_some_and(|x| x.id == own[1]) && s.status == Status::Paused);
    assert!((70_000.0..73_000.0).contains(&s.clock.position_ms));
    assert_eq!(r.engine.queue().0.items().len(), 3);
    r.engine.send(Command::Resume);
    r.playing("y");
}

#[test]
fn an_empty_jam_is_silent_and_leaving_it_is_safe() {
    let r = Rig::new("jam-vacia");
    r.play(&["x"]);
    r.playing("x");
    let mut j = Jam::new(&r, &[]);
    j.now(&r.engine, 0, 0.0, false, false);
    r.wait("silencio", |s| s.status == Status::Stopped && s.uid.is_none());
    j.items = Jam::new(&r, &["a"]).items;
    j.now(&r.engine, 1, 0.0, true, false);
    r.playing("a");
    j.items.clear();
    j.now(&r.engine, 0, 0.0, false, false);
    r.wait("vacía", |s| s.status == Status::Stopped);
    r.engine.send(Command::Unshare);
    r.engine.send(Command::Unshare);
    r.wait("lo suyo", |s| s.status == Status::Paused && s.song.is_some());
}

#[test]
fn only_who_leads_looks_for_similar_music() {
    for fill in [false, true] {
        let r = Rig::new(if fill { "jam-parecidas" } else { "jam-sin-parecidas" });
        r.net.related.lock().unwrap().insert("a".into(), (0..5).map(|i| track(&format!("p{i}"), &format!("Otra {i}"))).collect());
        r.engine.send(Command::Autoplay(true));
        let mut j = Jam::new(&r, &["a"]);
        j.fill = fill;
        j.now(&r.engine, 1, 0.0, true, false);
        r.playing("a");
        if fill {
            assert!(j.heard(|m| matches!(m, (_, Moment::More(s)) if !s.is_empty())));
            sleep(ms(200));
            assert_eq!(r.net.related_calls.lock().unwrap().len(), 1, "se pide una vez y se espera la cola nueva");
        } else {
            sleep(ms(400));
            assert!(r.net.related_calls.lock().unwrap().is_empty());
        }
        assert_eq!(r.engine.queue().0.items().len(), 1, "la cola la cambia el servicio");
    }
}

#[test]
fn closing_inside_a_jam_keeps_your_session() {
    let r = Rig::new("jam-cierre");
    let path = r.dir.join("b.db");
    let one = Rig::with(r.dir.clone(), Arc::new(Library::open(&path).unwrap().0), r.net.clone(), fast());
    one.play(&["x", "y"]);
    one.playing("x");
    let j = Jam::new(&one, &["a"]);
    j.now(&one.engine, 1, 0.0, true, false);
    one.playing("a");
    one.engine.close();
    let two = Rig::with(r.dir.join("2"), Arc::new(Library::open(&path).unwrap().0), r.net.clone(), fast());
    assert_eq!(two.engine.state().song.unwrap().title, "Canción x");
}
