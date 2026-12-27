//! Cuánto tarda la lógica en contestar, sin red ni sonido. Se compila en modo final:
//! `cargo run --release -p mp-cli --example medidas -- <carpeta de datos> [veces] [carpeta de música]`
//! Con `crear` como segundo dato solo deja la biblioteca vacía, para llenarla con `pruebas/biblioteca-grande.py`.

use mp_engine::{App, Event, Paths};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// Sin yt-dlp salvo que se pida: así, al poner canciones inventadas, no se molesta a YouTube.
fn open(data: &str, tools: &str, events: &Arc<AtomicU64>) -> App {
    let e = events.clone();
    let p = Paths {
        data: data.into(),
        tools: PathBuf::from(tools),
        libmpv: vec!["herramientas/libmpv/libmpv-2.dll".into()],
        silent: true,
        no_update: true,
        ..Default::default()
    };
    App::open(&p, move |x: Event| {
        // Lo que cuesta mandarlo a la ventana también cuenta.
        let _ = serde_json::to_vec(&x);
        e.fetch_add(1, Ordering::Relaxed);
    })
    .expect("no se abre")
}

fn show(name: &str, mut t: Vec<Duration>, extra: &str) {
    t.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    println!("{name:<44}{:>9.2} ms{:>9.2} ms  {extra}", ms(t[t.len() / 2]), ms(t[t.len() - 1]));
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (data, n) = (a[0].as_str(), a.get(1).and_then(|n| n.parse().ok()).unwrap_or(15usize));
    let events = Arc::new(AtomicU64::new(0));
    if a.get(1).is_some_and(|x| x == "crear") {
        open(data, "no-hay", &events).close();
        return;
    }
    println!("{:<44}{:>12}{:>12}", "", "mediana", "peor");
    let mut t = Vec::new();
    for _ in 0..n.min(8) {
        let s = Instant::now();
        let app = open(data, "no-hay", &events);
        t.push(s.elapsed());
        app.close();
    }
    show("abrir la lógica", t, "");
    let app = open(data, "herramientas/yt-dlp-app", &events);
    let t = (0..5).map(|_| {
        let s = Instant::now();
        app.info();
        s.elapsed()
    });
    show("información (versión de yt-dlp)", t.collect(), "");
    app.close();

    let app = open(data, "no-hay", &events);
    let call = |r: &Value| serde_json::to_vec(&app.call(r.clone()).unwrap_or_else(|e| panic!("{r}: {e}"))).unwrap().len();
    let all: Vec<i64> = (1..=8000).collect();
    let track = |i: usize| {
        json!({"title": format!("Nueva {i}"), "artists": [{"name": "Alguien", "id": null}], "album": null, "duration_ms": 200000,
            "isrc": null, "cover": null, "source": {"source": "youtube", "id": format!("n{i:010}")}, "video": false})
    };
    let tracks: Vec<Value> = (0..200).map(track).collect();
    let time = |name: &str, times: usize, r: Value| {
        let mut size = 0;
        let t = (0..times)
            .map(|_| {
                let s = Instant::now();
                size = call(&r);
                s.elapsed()
            })
            .collect();
        show(name, t, &format!("{} KB", size / 1024));
    };
    time("inicio", n, json!({"cmd": "home"}));
    time("listas", n, json!({"cmd": "playlists"}));
    time("lista de 1.000", n, json!({"cmd": "playlist", "args": {"id": 1}}));
    for (name, text, liked, limit, offset) in [
        ("biblioteca, primeras 100", "", false, 100, 0),
        ("biblioteca, 100 a partir de la 7.000", "", false, 100, 7000),
        ("biblioteca, las 8.000", "", false, 10_000, 0),
        ("me gusta, primeras 100", "", true, 100, 0),
        ("buscar en la biblioteca (muchas)", "luna", false, 100, 0),
        ("buscar en la biblioteca (ninguna)", "zzz qqq", false, 100, 0),
    ] {
        time(name, n, json!({"cmd": "songs", "args": {"text": text, "liked": liked, "limit": limit, "offset": offset}}));
    }
    time("recientes, 50", n, json!({"cmd": "recent", "args": {"limit": 50}}));
    time("descargas (400)", n, json!({"cmd": "downloads"}));
    time("letra guardada, con lectura", n, json!({"cmd": "lyrics", "args": {"song": 3}}));
    time("apuntar 200 fichas (remember)", n, json!({"cmd": "remember", "args": {"tracks": tracks}}));
    time("me gusta", n, json!({"cmd": "like", "args": {"id": 50, "on": true}}));

    if let Some(dir) = a.get(2) {
        let dir = std::fs::canonicalize(dir).unwrap().to_string_lossy().into_owned();
        time("añadir una carpeta de música", 1, json!({"cmd": "add_folder", "args": {"path": dir}}));
        time("repasar esa carpeta sin cambios", 5, json!({"cmd": "add_folder", "args": {"path": dir}}));
        let songs = app.songs("", false, 50, 0).unwrap();
        let t = songs.iter().map(|x| {
            let s = Instant::now();
            app.file_cover(x.id).expect("sin portada");
            s.elapsed()
        });
        show("portada de un archivo propio", t.collect(), "");
        app.remove_folder(&dir).unwrap();
    }

    // Cola con toda la biblioteca. En pausa: sin red no llega a sonar nada.
    time("poner 8.000 canciones", 3, json!({"cmd": "play", "args": {"songs": all, "start": 0, "from": null}}));
    call(&json!({"cmd": "pause"}));
    time("cola de 8.000", 5, json!({"cmd": "queue"}));
    time("estado con esa cola", n, json!({"cmd": "player"}));
    let before = events.load(Ordering::Relaxed);
    let s = Instant::now();
    for i in 0..200 {
        call(&json!({"cmd": "volume", "args": {"value": f64::from(i) / 200.0}}));
    }
    call(&json!({"cmd": "player"}));
    println!(
        "{:<44}{:>9.2} ms{:>12}  {} avisos",
        "200 pasos de volumen, hasta atenderlos",
        s.elapsed().as_secs_f64() * 1000.0,
        "",
        events.load(Ordering::Relaxed) - before
    );
    time("cambiar a aleatorio y volver", 6, json!({"cmd": "shuffle", "args": {"on": true}}));
    let s = Instant::now();
    app.close();
    println!("{:<44}{:>9.2} ms", "cerrar", s.elapsed().as_secs_f64() * 1000.0);
}
