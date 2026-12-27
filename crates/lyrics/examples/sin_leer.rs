//! Palabras sueltas que no sabemos leer en la letra de una canción. Uso: sin_leer <título> <artista> <segundos>
use mp_core::matching::Wanted;
use mp_sources::http::RealHttp;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let w = Wanted {
        title: a[1].clone(),
        artists: vec![a[2].clone()],
        duration_ms: a[3].parse::<u32>().ok().map(|s| s * 1000),
        ..Default::default()
    };
    let c = mp_lyrics::lrclib::LrcLib::new(Arc::new(RealHttp::default())).find(&w).expect("LRCLIB");
    let l = &c[0].lyrics;
    println!("{} {:?} {:?} {} líneas", c[0].id, l.sync, l.language, l.lines.len());
    let bad: std::collections::BTreeSet<String> = l
        .lines
        .iter()
        .filter_map(|x| mp_lyrics::reading::read_line(&x.text, l.language.as_deref(), &[]))
        .flat_map(|r| r.pieces)
        .filter(|p| p.latin.chars().any(|c| c as u32 > 0x2FF))
        .map(|p| format!("{}→{}", p.text, p.latin))
        .collect();
    println!("{bad:?}");
}
