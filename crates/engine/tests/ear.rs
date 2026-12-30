//! El oído de las letras: qué se escucha, qué se guarda y qué pasa si no se puede bajar.

mod common;
use common::*;
use mp_core::ErrorKind;
use mp_engine::{
    Event,
    ear::{Ear, EarState},
    words::{EAR, FINE, Words},
};
use mp_library::Library;
use mp_lyrics::{Line, Lyrics, Sync as Quality, Word, format::parse_lrc, lrclib::LrcLib};
use mp_sources::http::{Fake, FakeHttp};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Texto inventado para las pruebas.
const TEXT: &str = "[00:01.00]uno dos tres\n[00:05.00]cuatro cinco\n[00:09.00]seis siete";

fn words() -> (Arc<Library>, Arc<Words>, i64) {
    let lib = Arc::new(Library::in_memory().unwrap());
    let net: Arc<Net> = Arc::default();
    let w = Words::new(lib.clone(), LrcLib::new(Arc::new(FakeHttp::default())), net);
    let id = lib.upsert(&track("a", "Canción a")).unwrap();
    lib.set_lyrics(id, "lrclib", Some("7"), Some(&parse_lrc(TEXT).finish()), false).unwrap();
    (lib, Arc::new(w), id)
}

/// La misma letra, con cada palabra medio segundo después de la anterior.
fn heard(l: &Lyrics) -> Lyrics {
    let text = l.lines.iter().map(|x| {
        let at = x.start_ms.unwrap() + 200;
        let w = x.text.split_inclusive(' ').enumerate();
        let stamp = |ms: u32| format!("{:02}:{:02}.{:02}", ms / 60_000, ms / 1000 % 60, ms % 1000 / 10);
        format!("[{}]", stamp(at)) + &w.map(|(i, w)| format!("<{}>{w}", stamp(at + i as u32 * 500))).collect::<String>()
    });
    parse_lrc(&text.collect::<Vec<_>>().join("\n")).finish()
}

#[test]
fn what_is_heard_is_shown_until_the_lyrics_change() {
    let (lib, w, id) = words();
    let (l, offset) = w.to_hear(id).unwrap().unwrap();
    assert!(w.heard(id, &l, Some(heard(&l)), offset).unwrap());
    assert!(w.to_hear(id).unwrap().is_none(), "solo una vez por letra");
    let v = w.get(id).unwrap();
    assert_eq!((v.heard, v.guessed, v.sync), (false, true, Quality::Line.max(v.sync)), "apagado, no se usa");
    lib.set_setting(EAR, &true).unwrap();
    let v = w.get(id).unwrap();
    assert_eq!((v.heard, v.guessed, v.sync), (true, false, Quality::Word));
    assert_eq!((v.lines[0].line.start_ms, v.lines[0].line.words[1].start_ms), (Some(1200), 1700));
    // Lo guardado sigue siendo lo original: es lo que se corrige y se exporta.
    assert!(w.text(id).unwrap().contains("[00:01.00]"));

    // Con otra letra, lo oído ya no vale. A mano no se toca nunca.
    let v = w.write(id, "[00:02.00]uno dos tres\n[00:06.00]cuatro cinco").unwrap();
    assert!(!v.heard && w.to_hear(id).unwrap().is_none());
}

#[test]
fn a_shift_by_the_user_is_not_counted_twice() {
    let (lib, w, id) = words();
    lib.set_setting(EAR, &true).unwrap();
    w.offset(id, 300).unwrap();
    let (l, offset) = w.to_hear(id).unwrap().unwrap();
    assert_eq!(offset, 300);
    w.heard(id, &l, Some(heard(&l)), offset).unwrap();
    let v = w.get(id).unwrap();
    assert_eq!(v.lines[0].line.start_ms.unwrap() as i32 + v.offset_ms, 1200, "sale cuando se ha oído");
}

#[test]
fn what_does_not_match_is_left_alone_and_not_tried_again() {
    let (lib, w, id) = words();
    lib.set_setting(EAR, &true).unwrap();
    let (l, _) = w.to_hear(id).unwrap().unwrap();
    assert!(!w.heard(id, &l, None, 0).unwrap());
    assert!(w.to_hear(id).unwrap().is_none() && !w.get(id).unwrap().heard);
    // Una que ya trae los tiempos medidos se queda con los suyos.
    let good = heard(&l);
    lib.set_lyrics(id, "lrclib", Some("8"), Some(&good), false).unwrap();
    let (l, _) = w.to_hear(id).unwrap().unwrap();
    assert!(!w.heard(id, &l, Some(good), 0).unwrap());
}

#[test]
fn measured_words_that_run_late_are_moved_as_they_are() {
    let (lib, w, id) = words();
    lib.set_setting(EAR, &true).unwrap();
    let (plain, _) = w.to_hear(id).unwrap().unwrap();
    // Veintiuna palabras de tiempos buenos, pero de otra copia de la canción: todo sale 460 ms antes de lo que suena.
    let line = |i: u32| {
        let at = 1000 + i * 4000;
        let mut from = at;
        let words = ["uno ", "dos ", "tres ", "cuatro"].iter().enumerate().map(|(k, w)| {
            let start = from;
            from += 180 + (i * 130 + k as u32 * 270) % 610;
            Word { text: (*w).into(), start_ms: start, end_ms: from }
        });
        let words: Vec<Word> = words.collect();
        Line { start_ms: Some(at), text: "uno dos tres cuatro".into(), words, ..Default::default() }
    };
    let theirs = Lyrics { lines: (0..7).map(line).collect(), ..Default::default() }.finish();
    assert!(theirs.sync >= Quality::Word);
    let mut ours = theirs.clone();
    for x in &mut ours.lines {
        x.start_ms = x.start_ms.map(|m| m + 460);
        x.words.iter_mut().for_each(|w| (w.start_ms, w.end_ms) = (w.start_ms + 460, w.end_ms + 460));
    }
    // Lo oído, con sus pequeños fallos: no se copian.
    ours.lines[2].words[1].start_ms += 90;
    lib.set_lyrics(id, "lrclib", Some("9"), Some(&theirs), false).unwrap();
    let (l, _) = w.to_hear(id).unwrap().unwrap();
    assert!(w.heard(id, &l, Some(ours), 0).unwrap());
    let v = w.get(id).unwrap();
    let all = |l: &Lyrics| l.lines.iter().flat_map(|x| x.words.iter().map(|w| w.start_ms)).collect::<Vec<_>>();
    let shown: Vec<u32> = v.lines.iter().flat_map(|x| x.line.words.iter().map(|w| w.start_ms)).collect();
    assert_eq!(shown, all(&theirs).iter().map(|t| t + 460).collect::<Vec<_>>());
    assert_ne!(plain.sync, l.sync);
}

#[test]
fn the_shift_is_shown_while_the_rest_is_heard() {
    let (lib, w, id) = words();
    let (l, _) = w.to_hear(id).unwrap().unwrap();
    assert!(!w.leans(id, &l, 40), "eso no se nota");
    assert!(w.leans(id, &l, -700));
    let start = |w: &Words| w.get(id).unwrap().lines[1].line.start_ms;
    assert_eq!(start(&w), Some(5000), "apagado, no se usa");
    lib.set_setting(EAR, &true).unwrap();
    assert_eq!((start(&w), w.get(id).unwrap().heard), (Some(4300), false));
    // Al final no casaba: vuelve a como estaba, y hay que avisar.
    assert!(w.heard(id, &l, None, 0).unwrap());
    assert_eq!(start(&w), Some(5000));
}

#[test]
fn the_fine_ear_goes_after_the_light_one_and_over_it() {
    let (lib, w, id) = words();
    lib.set_setting(EAR, &true).unwrap();
    assert!(w.to_refine(id).unwrap().is_none(), "primero, el ligero");
    let (l, _) = w.to_hear(id).unwrap().unwrap();
    w.heard(id, &l, Some(heard(&l)), 0).unwrap();
    let (raw, offset, was) = w.to_refine(id).unwrap().unwrap();
    assert_eq!((&raw, offset, was.unwrap().lines[0].start_ms), (&l, 0, Some(1200)));
    let mut better = heard(&l);
    better.lines[0].start_ms = Some(1100);
    better.lines[0].words[0].start_ms = 1100;
    assert!(w.refined(id, &l, Some(better), 0).unwrap() && w.to_refine(id).unwrap().is_none());
    let start = || w.get(id).unwrap().lines[0].line.start_ms;
    assert_eq!(start(), Some(1200), "apagado, no se usa");
    lib.set_setting(FINE, &true).unwrap();
    assert_eq!((start(), w.get(id).unwrap().heard), (Some(1100), true));
    lib.set_setting(EAR, &false).unwrap();
    assert_eq!(start(), Some(1000), "sin oído, la letra tal cual");
    // Si no mejora, queda lo del ligero y no se repite.
    lib.set_setting(EAR, &true).unwrap();
    assert!(!w.refined(id, &l, None, 0).unwrap() && w.to_refine(id).unwrap().is_none());
    assert_eq!(start(), Some(1200));
}

#[test]
fn a_failed_download_says_so_and_can_be_repeated() {
    let (lib, w, _) = words();
    let d = dir("oido");
    let web = Arc::new(FakeHttp::default());
    web.set("ggml", Fake::Fail(ErrorKind::Offline));
    let events: Arc<Mutex<Vec<Event>>> = Arc::default();
    let e = events.clone();
    let emit = Arc::new(move |x| e.lock().unwrap().push(x));
    let ear = Ear::new(d.join("no.exe"), d.join("no.dll"), d.join("oido"), web.clone(), lib.clone(), w, Vec::new, |_| None, emit);
    let v = ear.view();
    if !v.available {
        return; // un procesador sin AVX2: no hay nada que encender
    }
    assert_eq!((v.on, v.state), (false, EarState::Off));
    let wait = |what: &str, want: EarState| {
        let t = Instant::now();
        while ear.view().state != want {
            assert!(t.elapsed() < Duration::from_secs(8), "{what}: {:?}", ear.view());
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    ear.set(true).unwrap();
    wait("sin red", EarState::Failed);
    assert!(ear.view().problem.is_some());
    web.set("ggml", Fake::Reply(200, vec![1; 32_152_673]));
    ear.set(true).unwrap();
    assert_eq!(ear.view().state, EarState::Downloading);
    wait("otra cosa", EarState::Failed);
    assert_eq!(std::fs::read_dir(d.join("oido")).unwrap().count(), 0, "lo que no es no se queda");
    // Lo del fino pesa alrededor de 1 GB y no se baja si no se pide.
    let f = ear.view().fine;
    assert!((900..1300).contains(&f.size_mb) && (f.kept_mb, f.on, f.state) == (0, false, EarState::Off));
    if f.available {
        web.set("maxima-precision", Fake::Fail(ErrorKind::Offline));
        ear.set_fine(true).unwrap();
        assert_eq!((ear.view().fine.on, ear.view().fine.state), (true, EarState::Downloading));
        // Empieza aunque no haya nada en la cola, y si no hay red lo dice.
        let t = Instant::now();
        while ear.view().fine.state != EarState::Failed {
            assert!(t.elapsed() < Duration::from_secs(8), "{:?}", ear.view());
            std::thread::sleep(Duration::from_millis(10));
        }
        // Pararla y seguirla de golpe no es un fallo.
        ear.set_fine(true).unwrap();
        ear.set_fine(false).unwrap();
        ear.set_fine(true).unwrap();
        assert_eq!(ear.view().fine.state, EarState::Downloading);
        ear.forget_fine().unwrap();
        assert!(!ear.view().fine.on && !d.join("oido/fino").exists());
    } else {
        assert!(ear.set_fine(true).is_err());
    }
    ear.set(false).unwrap();
    assert_eq!((ear.view().on, ear.view().state), (false, EarState::Off));
    assert!(events.lock().unwrap().iter().any(|e| matches!(e, Event::Ear)));
    ear.close();
    std::fs::remove_dir_all(d).unwrap();
}
