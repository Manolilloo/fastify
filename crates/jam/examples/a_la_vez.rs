//! Tres personas con el sonido de verdad, mudo, contra el servicio en local: mide cuánto se separan.
//! Uso: cargo run --release -p mp-jam --example a_la_vez -- <carpeta> <herramientas>
//! En `<carpeta>/audio` tiene que haber audio ya bajado: así no se le pide nada a YouTube.

use mp_core::{ArtistRef, SourceRef, Track};
use mp_engine::{App, Command, Paths, Status};
use mp_friends::{Ask as F, Friends};
use mp_jam::{Ask, Jams, Phase};
use mp_sources::http::RealHttp;
use std::{
    path::Path,
    sync::{Arc, Mutex, OnceLock},
    thread::sleep,
    time::{Duration, Instant},
};

/// El servicio en local, u otro con `MP_FRIENDS`.
fn service() -> String {
    std::env::var("MP_FRIENDS").unwrap_or_else(|_| "http://127.0.0.1:8790".into())
}

struct Person {
    app: Arc<OnceLock<App>>,
    friends: Arc<OnceLock<Friends>>,
    jam: Jams,
    said: Arc<Mutex<Vec<String>>>,
    code: String,
}
impl Person {
    fn new(root: &Path, tools: &Path, name: &str) -> Self {
        let data = root.join(name);
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(data.join("audio")).unwrap();
        for f in std::fs::read_dir(root.join("audio")).unwrap().flatten() {
            std::fs::copy(f.path(), data.join("audio").join(f.file_name())).unwrap();
        }
        let app: Arc<OnceLock<App>> = Arc::default();
        let p = Paths {
            data: data.clone(),
            tools: tools.join("yt-dlp-app"),
            ytdlp: vec![],
            libmpv: vec![tools.join("libmpv/libmpv-2.dll")],
            ear: None,
            silent: true,
            no_update: true,
        };
        let _ = app.set(App::open(&p, |_| {}).unwrap());
        let friends: Arc<OnceLock<Friends>> = Arc::default();
        let _ = friends.set(Friends::open(&service(), Arc::new(RealHttp::default()), data.join("amigos.json")));
        let me = friends.get().unwrap().answer(F::Create { name: name.into() }).unwrap();
        let said: Arc<Mutex<Vec<String>>> = Arc::default();
        let s = said.clone();
        let jam = Jams::new(app.clone(), friends.clone(), move |e| {
            if e["type"] != "view" {
                s.lock().unwrap().push(e.to_string());
            }
        });
        Self { app, friends, jam, said, code: me["me"]["code"].as_str().unwrap().into() }
    }
    fn app(&self) -> &App {
        self.app.get().unwrap()
    }
    fn uid(&self) -> Option<u64> {
        self.app().player().uid
    }
}

/// Pase lo que pase, no se dejan perfiles de prueba.
impl Drop for Person {
    fn drop(&mut self) {
        self.jam.leave();
        println!("perfil borrado: {}", self.friends.get().unwrap().answer(F::Erase).is_ok());
    }
}

fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(12), "no llega: {what}");
        sleep(Duration::from_millis(10));
    }
}
/// Lo que se separan ahora mismo el que más va por delante y el que más por detrás.
fn spread(all: &[&Person]) -> f64 {
    let at: Vec<f64> = all.iter().map(|p| p.app().clock().position()).collect();
    at.iter().copied().fold(f64::MIN, f64::max) - at.iter().copied().fold(f64::MAX, f64::min)
}
fn measure(what: &str, all: &[&Person], settle: u64) {
    sleep(Duration::from_millis(settle));
    let mut v: Vec<f64> = (0..20)
        .map(|_| {
            sleep(Duration::from_millis(50));
            spread(all)
        })
        .collect();
    v.sort_by(f64::total_cmp);
    println!("{what:<34} separación normal {:>4.0} ms, peor {:>4.0} ms", v[10], v[19]);
    assert!(v[10] < 150.0, "se oye");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (root, tools) = (Path::new(&args[1]), Path::new(&args[2]));
    let ids: Vec<String> = args[3..].to_vec();
    let song = |i: usize| Track {
        title: format!("Canción {i}"),
        artists: vec![ArtistRef { name: "Alguien".into(), id: None }],
        album: None,
        duration_ms: None,
        isrc: None,
        cover: None,
        source: SourceRef::youtube(ids[i].clone()),
        video: false,
    };
    let [a, b, c] = ["ana", "berto", "clara"].map(|n| Person::new(root, tools, n));
    for p in [&b, &c] {
        a.friends.get().unwrap().answer(F::Add { code: p.code.clone() }).unwrap();
        p.friends.get().unwrap().answer(F::Accept { code: a.code.clone() }).unwrap();
    }
    let playing = |p: &Person| p.app().player().status == Status::Playing && p.app().player().clock.rate > 0.0;

    // Ana ya está escuchando algo: al abrir la jam se lo lleva, por donde iba.
    let list = a.app().remember(&[song(0), song(1), song(2)]).unwrap();
    let mut settings = a.app().settings();
    settings.autoplay = false;
    a.app().set_settings(&settings).unwrap();
    a.app().play(list, Some(0));
    until("que suene Ana", || playing(&a));
    a.app().send(Command::Seek(40_000));
    sleep(Duration::from_millis(600));
    let t = Instant::now();
    a.jam.answer(Ask::Open).unwrap();
    until("que siga en la jam", || a.uid().is_some() && playing(&a));
    println!("abrir la jam: {} ms, sigue por {:.1} s", t.elapsed().as_millis(), a.app().clock().position() / 1000.0);
    assert!((40_000.0..45_000.0).contains(&a.app().clock().position()));

    let t = Instant::now();
    b.jam.answer(Ask::Join { code: a.code.clone() }).unwrap();
    until("que suene Berto", || playing(&b));
    println!("entrar y oírla: {} ms", t.elapsed().as_millis());
    c.jam.answer(Ask::Join { code: a.code.clone() }).unwrap();
    until("que suene Clara", || playing(&c));
    let all = [&a, &b, &c];
    measure("al entrar a mitad", &all, 4000);

    b.app().send(Command::Seek(90_000));
    measure("Berto salta en la canción", &all, 1500);
    c.app().send(Command::Pause);
    until("la pausa de Clara", || all.iter().all(|p| p.app().player().status == Status::Paused));
    println!("en pausa, separación {:.0} ms", spread(&all));
    a.app().send(Command::Resume);
    measure("Ana la reanuda", &all, 1500);
    let old = a.uid();
    let t = Instant::now();
    (b.app().send(Command::Next), c.app().send(Command::Next));
    until("la siguiente", || all.iter().all(|p| p.uid() != old && playing(p)));
    println!("siguiente, pulsada por dos a la vez: {} ms", t.elapsed().as_millis());
    assert!(all.iter().all(|p| p.uid() == a.uid()));
    assert_eq!(a.app().queue().index, Some(1), "se salta una sola");
    measure("recién cambiada", &all, 300);

    // Al final de la canción, la siguiente entra sola para todos.
    let (old, long) = (a.uid(), a.app().player().duration_ms.unwrap());
    b.app().send(Command::Seek(long - 6000));
    until("el cambio solo", || all.iter().all(|p| p.uid() != old && playing(p)));
    measure("al encadenar sola", &all, 700);

    // Lo que añade uno lo ven todos, con su nombre.
    c.app().enqueue(c.app().remember(&[song(0)]).unwrap(), false).unwrap();
    until("la cola de todos", || all.iter().all(|p| p.app().queue().items.len() == 4));
    let last = a.app().queue().items[3].uid;
    assert_eq!(a.jam.view().by[&last], c.code);

    // Ana se va: su cola vuelve, y los demás siguen.
    a.jam.answer(Ask::Leave).unwrap();
    until("la cola de Ana", || a.app().player().status == Status::Paused && a.app().queue().items.len() == 3);
    println!("Ana sale: su cola vuelve por {:.1} s", a.app().player().clock.position_ms / 1000.0);
    until("que la herede Berto", || b.jam.view().host == b.code);
    measure("los que quedan", &[&b, &c], 300);
    b.jam.answer(Ask::Kick { code: c.code.clone() }).unwrap();
    until("Clara, fuera", || c.jam.view().phase == Phase::Off);
    b.jam.leave();
    for p in all {
        println!("avisos: {}", p.said.lock().unwrap().len());
        p.app().close();
    }
    println!("{}", c.said.lock().unwrap().last().unwrap());
    println!("todo bien");
}
