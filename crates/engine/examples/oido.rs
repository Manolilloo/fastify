//! Pasa el oído de las letras por todas las canciones de una carpeta de datos que tengan letra y audio, y cuenta
//! cuántas casan y cuánto iban corridas. Usar con una copia: guarda lo que oye.
//!
//!   cargo run --release -p mp-engine --example oido -- <carpeta de datos>

use mp_engine::{
    Event,
    ear::Ear,
    words::{EAR, Words},
};
use mp_library::Library;
use mp_lyrics::lrclib::LrcLib;
use mp_sources::{gate::Gate, http::RealHttp, youtube::YouTube};
use std::{path::PathBuf, sync::Arc, time::Instant};

fn main() {
    let data = PathBuf::from(std::env::args().nth(1).expect("falta la carpeta de datos"));
    let lib = Arc::new(Library::open(data.join("biblioteca.db")).unwrap().0);
    let http = Arc::new(RealHttp::default());
    let words = Arc::new(Words::new(
        lib.clone(),
        LrcLib::new(http.clone()),
        Arc::new(YouTube::new(http.clone(), Arc::new(Gate::default()))),
    ));
    lib.set_setting(EAR, &true).unwrap();
    let audio = |id: i64, lib: &Library, data: &PathBuf| {
        let s = lib.song(id).ok()??;
        s.sources.iter().map(|s| data.join("audio").join(format!("{}.audio", s.id))).find(|f| f.is_file())
    };
    // Solo las que ya tienen letra guardada: aquí no se pide nada a nadie.
    let all: Vec<i64> = (1..5000).filter(|id| audio(*id, &lib, &data).is_some() && !words.missing(*id)).collect();
    let todo: Vec<i64> = all.iter().copied().filter(|id| words.to_hear(*id).ok().flatten().is_some()).collect();
    let before: Vec<_> = todo.iter().map(|id| words.to_hear(*id).unwrap().unwrap()).collect();
    println!("{} con audio y letra, {} por escuchar", all.len(), todo.len());
    let tools = PathBuf::from("herramientas");
    let (l, d, t) = (lib.clone(), data.clone(), todo.clone());
    let start = Instant::now();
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
    let (mut good, mut last) = (0, start);
    for (id, (l, _)) in todo.iter().zip(before) {
        while words.to_hear(*id).unwrap().is_some() && last.elapsed().as_secs() < 40 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let (v, song) = (words.get(*id).unwrap(), lib.song(*id).unwrap().unwrap());
        let mut moved: Vec<i64> = (l.lines.iter().zip(&v.lines))
            .filter(|x| !x.1.line.words.is_empty())
            .filter_map(|(a, b)| Some(i64::from(b.line.start_ms?) - i64::from(a.start_ms?)))
            .collect();
        moved.sort_unstable();
        let lag = moved.get(moved.len() / 2).copied().unwrap_or(0);
        let took = last.elapsed().as_millis();
        println!("{} {took:>6} ms {:?} {lag:>6} ms  {}", if v.heard { "sí" } else { "no" }, l.sync, song.title);
        good += u32::from(v.heard);
        last = Instant::now();
    }
    println!("{good} de {} casan, {:.0} s en total", todo.len(), start.elapsed().as_secs_f32());
    ear.close();
}
