//! Pasa «Máxima precisión» por unas canciones de una carpeta de datos: la descarga con su pausa, la espera si hay algo a
//! pantalla completa y lo que cambia cada letra. Usar con una copia: guarda lo que saca.
//!
//!   MP_FINE=http://127.0.0.1:8977/ cargo run -p mp-engine --example fino -- <carpeta de datos> <cuántas>
//!
//! Con MP_NO_WAIT=1 no espera a que se cierre un juego.

use mp_engine::{
    Event,
    ear::{Ear, EarState},
    words::{EAR, FINE, Words},
};
use mp_library::Library;
use mp_lyrics::lrclib::LrcLib;
use mp_sources::{gate::Gate, http::RealHttp, youtube::YouTube};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

fn main() {
    let mut args = std::env::args().skip(1);
    let data = PathBuf::from(args.next().expect("falta la carpeta de datos"));
    let many: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(1);
    let lib = Arc::new(Library::open(data.join("biblioteca.db")).unwrap().0);
    let http = Arc::new(RealHttp::default());
    let tube = Arc::new(YouTube::new(http.clone(), Arc::new(Gate::default())));
    let words = Arc::new(Words::new(lib.clone(), LrcLib::new(http.clone()), tube));
    lib.set_setting(EAR, &true).unwrap();
    lib.set_setting(FINE, &false).unwrap();
    let audio = |id: i64, lib: &Library, data: &PathBuf| {
        let s = lib.song(id).ok()??;
        s.sources.iter().map(|s| data.join("audio").join(format!("{}.audio", s.id))).find(|f| f.is_file())
    };
    let new = |id: &i64| words.to_hear(*id).ok().flatten().is_some() || words.to_refine(*id).ok().flatten().is_some();
    let songs: Vec<i64> =
        (1..5000).filter(|id| audio(*id, &lib, &data).is_some() && !words.missing(*id)).filter(new).take(many).collect();
    let tools = PathBuf::from("herramientas");
    let (l, d, t) = (lib.clone(), data.clone(), songs.clone());
    let ear = Ear::new(
        tools.join("oido/fastify-oido.exe"),
        tools.join("libmpv/libmpv-2.dll"),
        data.join("oido"),
        http,
        lib.clone(),
        words.clone(),
        move || t.clone(),
        move |id| audio(id, &l, &d),
        Arc::new(|_: Event| {}),
    );
    let nap = |ms| std::thread::sleep(Duration::from_millis(ms));
    let start = Instant::now();
    let (mut last, mut paused) = (String::new(), false);
    println!("{} canciones; gráfica: {} de {} GB", songs.len(), ear.view().fine.gpu, ear.view().fine.gpu_gb);
    ear.set_fine(true).unwrap();
    while start.elapsed().as_secs() < 100 && songs.iter().any(new) {
        let f = ear.view().fine;
        let now = format!(
            "{:?} {} % {} MB, canción {:?}, espera {}",
            f.state,
            f.percent / 25 * 25,
            f.kept_mb / 256 * 256,
            f.song,
            f.waiting
        );
        if now != last {
            println!("{:>5.1} s  {now} {}", start.elapsed().as_secs_f32(), f.problem.unwrap_or_default());
            last = now;
        }
        if !paused && f.state == EarState::Downloading && f.percent > 30 {
            paused = true;
            ear.set_fine(false).unwrap();
            nap(700);
            let a = ear.view().fine;
            nap(700);
            let b = ear.view().fine;
            println!("en pausa: {:?} con {} MB; sigue quieta: {}", b.state, b.kept_mb, a.kept_mb == b.kept_mb);
            ear.set_fine(true).unwrap();
        }
        // MP_CUT=1: solo ver que, al apagarla a mitad, el programa de la gráfica se cierra. Tres segundos.
        if std::env::var_os("MP_CUT").is_some() && f.song.is_some() {
            nap(3000);
            let t = Instant::now();
            ear.set_fine(false).unwrap();
            while ear.view().fine.song.is_some() && t.elapsed().as_secs() < 10 {
                nap(10);
            }
            println!("cortada en {} ms; queda sin preparar: {}", t.elapsed().as_millis(), songs.iter().any(new));
            break;
        }
        if f.waiting && start.elapsed().as_secs() > 60 {
            break;
        }
        nap(50);
    }
    let line = |v: &mp_engine::words::LyricsView| -> Vec<u32> {
        v.lines.iter().flat_map(|x| x.line.words.iter().map(|w| w.start_ms)).collect()
    };
    for id in &songs {
        let fine = line(&words.get(*id).unwrap());
        lib.set_setting(FINE, &false).unwrap();
        let light = line(&words.get(*id).unwrap());
        lib.set_setting(FINE, &true).unwrap();
        let near = |ms: u32| fine.iter().zip(&light).filter(|(a, b)| a.abs_diff(**b) <= ms).count() * 100 / fine.len().max(1);
        println!("{id}: {} palabras; a menos de 100 ms del ligero {} %, de 300 ms {} %", fine.len(), near(100), near(300));
    }
    println!("{:.0} s en total; preparadas {}", start.elapsed().as_secs_f32(), songs.iter().filter(|x| !new(x)).count());
    ear.close();
}
