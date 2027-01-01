//! El ecualizador de verdad: tonos generados que pasan por libmpv y se miden en el WAV que sale.

use super::*;
use crate::eq::{Gains, peak, response};
use mp_sources::{Playable, Resolver, http::FakeHttp};
use std::{
    f64::consts::PI,
    path::PathBuf,
    sync::mpsc::{Receiver, channel},
    time::Instant,
};

const RATE: f64 = 48_000.0;
/// El centro de cada banda, con un número entero de vueltas en los 2 s que se miden.
const TONES: [f64; 10] = [31.0, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

/// Entrega un archivo al ritmo al que sonaría, de poco en poco y con medio segundo de ventaja.
pub struct Paced {
    file: File,
    rate: u32,
    given: u64,
    start: Instant,
}
impl Paced {
    pub fn new(p: &str, rate: u32) -> Self {
        Self { file: File::open(p).unwrap(), rate, given: 0, start: Instant::now() }
    }
}
impl Read for Paced {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let due = Duration::from_secs_f64((self.given as f64 / f64::from(self.rate) - 0.5).max(0.0));
        std::thread::sleep(due.saturating_sub(self.start.elapsed()));
        let few = b.len().min(self.rate as usize / 100);
        let n = self.file.read(&mut b[..few])?;
        self.given += n as u64;
        Ok(n)
    }
}
impl Seek for Paced {
    fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
        self.file.seek(p)
    }
}

/// Las que miden tiempos, de una en una. Con el procesador saturado varios pasos llegan juntos y no miden lo que dicen:
/// tienen tres intentos. Lo que no depende del ritmo se exige siempre.
fn calmly(f: impl Fn() -> Result<(), String>) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let tries: Vec<String> = (0..3).map_while(|_| f().err()).collect();
    assert!(tries.len() < 3, "{tries:?}");
}

struct Nobody;
impl Resolver for Nobody {
    fn resolve(&self, _: &str) -> Result<Playable, SourceError> {
        unreachable!()
    }
}

/// `None` si en este PC no está libmpv: la app la trae, el repositorio no.
pub fn dll() -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../herramientas/libmpv/libmpv-2.dll");
    p.exists().then_some(p)
}
pub fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp-eq-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
pub fn open(d: &Path, out: Output) -> (Mpv, Receiver<PlayerEvent>) {
    let (tx, rx) = channel();
    let cache = AudioCache::new(d.join("audio"), 1 << 20, Arc::new(FakeHttp::default()), Arc::new(Nobody)).unwrap();
    let m = Mpv::new(&dll().unwrap(), Arc::new(cache), Box::new(move |e| drop(tx.send(e))), out).unwrap();
    // Aquí el archivo llega despacio a propósito: que no se pare a llenar el colchón.
    m.shared.set("cache-pause", "no");
    (m, rx)
}

/// WAV estéreo de 32 bits en coma flotante.
pub fn write(p: &Path, s: impl IntoIterator<Item = f64>) -> String {
    let data: Vec<u8> = s.into_iter().flat_map(|x| [(x as f32).to_le_bytes(); 2].concat()).collect();
    let mut b = Vec::with_capacity(data.len() + 44);
    b.extend(b"RIFF");
    b.extend((data.len() as u32 + 36).to_le_bytes());
    b.extend(b"WAVEfmt \x10\0\0\0\x03\0\x02\0");
    b.extend((RATE as u32).to_le_bytes());
    b.extend((RATE as u32 * 8).to_le_bytes());
    b.extend(b"\x08\0\x20\0data");
    b.extend((data.len() as u32).to_le_bytes());
    b.extend(data);
    std::fs::write(p, b).unwrap();
    p.to_string_lossy().into()
}
/// El canal izquierdo de lo que ha sacado mpv.
fn read(p: &str) -> Vec<f64> {
    let b = std::fs::read(p).unwrap();
    let at = b.windows(4).position(|w| w == b"data").unwrap() + 8;
    let kind = u16::from_le_bytes([b[20], b[21]]);
    let bits = u16::from_le_bytes([b[34], b[35]]);
    assert!((kind == 3 || kind == 0xfffe) && bits == 32, "formato {kind}, {bits} bits");
    b[at..].as_chunks::<8>().0.iter().map(|c| f64::from(f32::from_le_bytes([c[0], c[1], c[2], c[3]]))).collect()
}
fn wait(rx: &Receiver<PlayerEvent>, last: u64) {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        match rx.recv_timeout(end - Instant::now()).expect("no termina") {
            PlayerEvent::Finished { token } if token == last => return,
            PlayerEvent::Failed { message, .. } => panic!("{message}"),
            _ => {}
        }
    }
}
/// Pasa ese sonido por el ecualizador, puesto desde antes.
fn through(d: &Path, name: &str, g: Option<Gains>, s: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let (from, to) =
        (write(&d.join(format!("{name}.wav")), s), d.join(format!("{name}-sale.wav")).to_string_lossy().into_owned());
    let (m, rx) = open(d, Output::File(to.clone()));
    m.equalizer(g);
    while lock(&m.shared.eq).moving {
        std::thread::sleep(Duration::from_millis(1));
    }
    m.load(&Media { token: 1, kind: MediaKind::File(from) }, 0, false);
    wait(&rx, 1);
    drop(m);
    read(&to)
}
pub fn sine(f: f64, amp: f64, secs: f64) -> impl Iterator<Item = f64> {
    (0..(secs * RATE) as usize).map(move |i| amp * (2.0 * PI * f * i as f64 / RATE).sin())
}
/// Amplitud de un tono dentro de un trozo.
fn tone(s: &[f64], f: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, x) in s.iter().enumerate() {
        let (sin, cos) = (2.0 * PI * f * i as f64 / RATE).sin_cos();
        (re, im) = (re + x * cos, im + x * sin);
    }
    2.0 * re.hypot(im) / s.len() as f64
}
fn top(s: &[f64]) -> f64 {
    s.iter().fold(0.0, |a, x| a.max(x.abs()))
}
/// Lo que no es el tono: un corte o un chasquido asoma aquí, y un cambio suave de volumen casi no.
fn click(s: &[f64], f: f64) -> f64 {
    let c = 2.0 * (2.0 * PI * f / RATE).cos();
    top(&s.windows(3).map(|w| w[2] - c * w[1] + w[0]).collect::<Vec<_>>())
}

#[test]
fn every_band_does_what_it_says() {
    if dll().is_none() {
        return;
    }
    let d = dir("bandas");
    // Todos los tonos a la vez, cada uno en un número entero de vueltas: no se estorban al medir.
    let mix = || (0..(4.0 * RATE) as usize).map(|i| TONES.iter().map(|f| 0.03 * (2.0 * PI * f * i as f64 / RATE).sin()).sum());
    let flat = through(&d, "plano", None, mix());
    assert_eq!(flat.len(), (4.0 * RATE) as usize);
    // Apagado sale lo mismo que entra, muestra a muestra.
    assert!(flat.iter().zip(mix()).all(|(a, b): (&f64, f64)| *a == f64::from(b as f32)));
    for i in 0..10 {
        for gain in [12.0, -12.0] {
            let mut bands = [0.0; 10];
            bands[i] = gain;
            let g = Gains::new(0.0, bands);
            let s = through(&d, "banda", Some(g), mix());
            let s = &s[RATE as usize..3 * RATE as usize];
            for (k, f) in TONES.iter().enumerate() {
                let got = 20.0 * (tone(s, *f) / 0.03).log10() - g.volume;
                let want = response(&bands, RATE, *f);
                assert!((got - want).abs() < 0.1, "banda {i} a {gain}: en {f} Hz da {got:.2} y no {want:.2}");
                if k == i {
                    assert!((got - gain).abs() < 0.1, "{f} Hz: {got:.2} dB");
                }
                if k.abs_diff(i) >= 3 {
                    assert!(got.abs() < 0.6, "la banda {i} mueve {f} Hz {got:.2} dB");
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn never_louder_than_the_original() {
    if dll().is_none() {
        return;
    }
    let d = dir("saturar");
    let saw: [f64; 10] = std::array::from_fn(|i| if i % 2 == 0 { 12.0 } else { -12.0 });
    for (name, bands) in [("todo", [12.0; 10]), ("dientes", saw)] {
        let g = Gains::new(12.0, bands);
        assert!(peak(&g.bands) + g.volume < 1e-9);
        // Un barrido de 20 Hz a 20 kHz a tope de volumen: pasa por el punto que más sube.
        let (k, secs) = (1000f64.ln(), 6.0);
        let sweep = (0..(secs * RATE) as usize).map(|i| {
            let t = i as f64 / RATE;
            (2.0 * PI * 20.0 * secs / k * ((t / secs * k).exp() - 1.0)).sin()
        });
        let s = through(&d, name, Some(g), sweep);
        let t = top(&s);
        println!("{name}: volumen {:.1} dB, el barrido llega a {t:.3}", g.volume);
        assert!(t <= 1.01 && t > 0.9, "{name}: {t}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn changes_on_the_fly_leave_no_gap_and_no_click() {
    if dll().is_some() {
        calmly(changes);
    }
}
fn changes() -> Result<(), String> {
    let d = dir("marcha");
    let f = 220.0;
    let secs = 7.0;
    let from = write(&d.join("tono.wav"), sine(f, 0.5, secs));
    let to = d.join("sale.wav").to_string_lossy().into_owned();
    let (m, rx) = open(&d, Output::File(to.clone()));
    // El archivo llega en trozos de 5 ms, que es como los pide la salida de verdad (lo mide la prueba de abajo).
    m.shared.set("demuxer-lavf-o", "max_size=1920");
    m.load(&Media { token: 1, kind: MediaKind::Paced(from, RATE as u32 * 8) }, 0, false);
    let nap = |ms| std::thread::sleep(Duration::from_millis(ms));
    let alone = |i: usize, g| {
        let mut b = [0.0; 10];
        b[i] = g;
        Gains::new(0.0, b)
    };
    nap(1000);
    m.equalizer(Some(alone(3, 9.0)));
    nap(800);
    // Un control arrastrado deprisa, arriba y abajo.
    for i in 0..120 {
        m.equalizer(Some(alone(3, 12.0 * (f64::from(i) * 0.4).sin())));
        nap(12);
    }
    // Encender y apagar sin dejarle acabar.
    for i in 0..10 {
        m.equalizer((i % 2 == 0).then(|| alone(2, -12.0)));
        nap(90);
    }
    m.equalizer(None);
    nap(1200);
    let af = m.shared.string("af").unwrap();
    assert!(!af.contains("equalizer") && !af.contains("volume"), "apagado, fuera de la cadena: {af}");
    wait(&rx, 1);
    drop(m);
    let s = read(&to);
    println!("muestras {} de {}; chasquido {:.4}", s.len(), secs * RATE, click(&s, f));
    assert_eq!(s.len(), (secs * RATE) as usize, "no falta ni sobra una muestra");
    if click(&s, f) >= 0.012 {
        return Err(format!("chasquido {}", click(&s, f)));
    }
    let level: Vec<f64> = s.chunks_exact(4800).map(|c| 20.0 * (tone(c, f) / 0.5).log10()).collect();
    println!("nivel cada 100 ms: {level:.1?}");
    let end = &s[s.len() - 24_000..];
    assert!((tone(end, f) - 0.5).abs() < 0.001);
    let _ = std::fs::remove_dir_all(d);
    Ok(())
}

/// Los marcos largos de un FLAC no juntan pasos. Con los altavoces de verdad y el volumen a cero: a mano.
#[test]
#[ignore = "abre la salida de audio de este PC"]
fn long_frames_do_not_make_big_steps() {
    if dll().is_none() {
        return;
    }
    let d = dir("pasos");
    let from = write(&d.join("tono.wav"), sine(1000.0, 0.5, 5.0));
    let (m, rx) = open(&d, Output::Windows);
    m.volume(0.0);
    let log = d.join("niveles.txt").to_string_lossy().replace('\\', "/").replace(':', "\\\\:");
    *lock(&m.shared.tail) = Some(format!(
        "@log:lavfi=[asetnsamples=n=240,astats=metadata=1:reset=1:length=0.01,ametadata=mode=print:key=lavfi.astats.1.RMS_level:file={log}]"
    ));
    m.load(&Media { token: 1, kind: MediaKind::File(from) }, 0, false);
    std::thread::sleep(Duration::from_millis(1000));
    let mut b = [0.0; 10];
    b[5] = -12.0;
    m.equalizer(Some(Gains::new(0.0, b)));
    wait(&rx, 1);
    drop(m);
    let text = std::fs::read_to_string(d.join("niveles.txt")).unwrap();
    let level: Vec<f64> = text.lines().filter_map(|l| l.strip_prefix("lavfi.astats.1.RMS_level=")?.parse().ok()).collect();
    let steps: Vec<f64> = level.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    println!(
        "{} trozos; el paso mayor, {:.3} dB; de {:.1} a {:.1} dB",
        level.len(),
        top(&steps),
        level[0],
        level[level.len() - 20]
    );
    assert!(top(&steps) < 0.6);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn next_song_and_seek_keep_it() {
    if dll().is_some() {
        calmly(next_song);
    }
}
fn next_song() -> Result<(), String> {
    let d = dir("siguiente");
    let f = 250.0;
    let one = write(&d.join("una.wav"), sine(f, 0.4, 2.0));
    let two = write(&d.join("dos.wav"), sine(f, 0.4, 2.0));
    let to = d.join("sale.wav").to_string_lossy().into_owned();
    let (m, rx) = open(&d, Output::File(to.clone()));
    m.shared.set("demuxer-lavf-o", "max_size=1920");
    let paced = |token, p: &str| Media { token, kind: MediaKind::Paced(p.into(), RATE as u32 * 8) };
    m.load(&paced(1, &one), 0, false);
    m.prepare(Some(&paced(2, &two)));
    std::thread::sleep(Duration::from_millis(300));
    // Se cambia con la primera en marcha: la segunda tiene que nacer ya así.
    let mut b = [0.0; 10];
    b[3] = -12.0;
    m.equalizer(Some(Gains::new(-3.0, b)));
    wait(&rx, 1);
    std::thread::sleep(Duration::from_millis(500));
    m.seek(200);
    wait(&rx, 2);
    drop(m);
    let s = read(&to);
    let want = 0.4 * 10f64.powf(-15.0 / 20.0);
    // Desde el cambio hasta el final, también al pasar de una a otra y tras saltar.
    let after = &s[(1.8 * RATE) as usize..];
    let worst = after.chunks_exact(1920).map(|c| tone(c, f)).fold(0.0, f64::max);
    println!("entre canciones: {:.4} como mucho, y toca {want:.4}; tope {:.4}", worst, top(after));
    // El filtro arranca de cero en cada canción: unos milisegundos sin atenuar del todo, sin chasquido.
    let _ = std::fs::remove_dir_all(d);
    let good = (worst - want).abs() < 0.015 && click(after, f) < 0.012;
    if good { Ok(()) } else { Err(format!("{worst} {}", click(after, f))) }
}

/// Lo que cuesta, sin sonido y a su ritmo.
#[test]
#[ignore = "tarda, y solo da cifras"]
fn cost() {
    if dll().is_none() {
        return;
    }
    let d = dir("coste");
    let from = write(&d.join("tono.wav"), sine(1000.0, 0.5, 70.0));
    let bands = std::array::from_fn(|i| if i % 2 == 0 { 6.0 } else { -6.0 });
    for (name, g) in [("sin", None), ("con", Some(Gains::new(0.0, bands))), ("apagado después", None)] {
        let (m, _rx) = open(&d, Output::Windows);
        m.volume(0.0);
        if name.starts_with("apagado") {
            m.equalizer(Some(Gains::new(0.0, bands)));
            std::thread::sleep(Duration::from_millis(100));
        }
        m.equalizer(g);
        m.load(&Media { token: 1, kind: MediaKind::File(from.clone()) }, 0, false);
        std::thread::sleep(Duration::from_secs(3));
        let (a, t) = (cpu(), Instant::now());
        std::thread::sleep(Duration::from_secs(20));
        println!("{name}: {:.3} % de un núcleo", (cpu() - a) / t.elapsed().as_secs_f64() * 100.0);
    }
    let _ = std::fs::remove_dir_all(d);
}
/// Segundos de procesador gastados por este proceso.
fn cpu() -> f64 {
    let ask = format!(
        "$p=Get-Process -Id {}; [string]::Format([cultureinfo]::InvariantCulture,'{{0}} {{1}}',$p.CPU,$p.PrivateMemorySize64/1MB)",
        std::process::id()
    );
    let o = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ask]).output().unwrap();
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    let mut v = s.split(' ').map(|x| x.parse::<f64>().unwrap());
    let c = v.next().unwrap();
    println!("  memoria {:.1} MB", v.next().unwrap());
    c
}

/// WAV de 16 bits a cualquier ritmo y con los canales que sean.
fn write_as(p: &Path, rate: u32, channels: u16, secs: u32) -> String {
    let mut b = Vec::new();
    let n = rate * secs * u32::from(channels) * 2;
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(channels.to_le_bytes());
    b.extend(rate.to_le_bytes());
    b.extend((rate * u32::from(channels) * 2).to_le_bytes());
    b.extend((channels * 2).to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    for i in 0..rate * secs {
        let v = ((2.0 * PI * 300.0 * f64::from(i) / f64::from(rate)).sin() * 6000.0) as i16;
        for _ in 0..channels {
            b.extend(v.to_le_bytes());
        }
    }
    std::fs::write(p, b).unwrap();
    p.to_string_lossy().into_owned()
}

/// Un archivo antiguo o de voz tiene menos agudos que las bandas de arriba.
#[test]
fn any_sample_rate() {
    if dll().is_none() {
        return;
    }
    calmly(sample_rates);
}
fn sample_rates() -> Result<(), String> {
    let d = dir("ritmos");
    let (m, rx) = open(&d, Output::Silent);
    let bands = [6.0, 5.0, 3.0, 0.0, 0.0, 0.0, 0.0, -4.0, 3.0, 6.0];
    let mut token = 0;
    for rate in [8000, 11025, 22050, 32000, 44100, 192_000] {
        for channels in [1, 2] {
            let f = write_as(&d.join(format!("{rate}-{channels}.wav")), rate, channels, 2);
            // Encendido con la canción sonando, y otra que entra con él ya puesto.
            for already in [false, true] {
                token += 1;
                if !already {
                    m.stop();
                    m.equalizer(None);
                    std::thread::sleep(Duration::from_millis(50));
                }
                m.load(&Media { token, kind: MediaKind::File(f.clone()) }, 0, false);
                while !matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(PlayerEvent::Started { token: t, .. }) if t == token)
                {
                }
                std::thread::sleep(Duration::from_millis(100));
                let on = m.shared.string("af").is_some_and(|f| f.contains("equalizer"));
                assert_eq!(on, already, "{rate}");
                for up in [0.0, 1.0, 2.0] {
                    m.equalizer(Some(Gains::new(0.0, bands.map(|b| b - up))));
                    std::thread::sleep(Duration::from_millis(40));
                }
                std::thread::sleep(Duration::from_millis(300));
                // Sigue sonando, y el filtro está vivo: acepta órdenes.
                let g = Gains::new(0.0, bands);
                assert!(m.shared.number("audio-out-params/samplerate").is_some(), "{rate}");
                assert!(m.shared.send(&g, &g), "{rate} Hz, {channels} canales: el filtro no responde");
            }
        }
    }
    drop(m);
    let _ = std::fs::remove_dir_all(d);
    Ok(())
}

// ---- todas igual de fuertes ----

#[derive(Default)]
struct Notes(Mutex<HashMap<String, Loud>>);
impl Book for Notes {
    fn read(&self, key: &str) -> Option<Loud> {
        lock(&self.0).get(key).copied()
    }
    fn write(&self, key: &str, l: Loud) {
        lock(&self.0).insert(key.into(), l);
    }
}
fn open_even(d: &Path, to: &str, notes: &Arc<Notes>) -> (Mpv, Receiver<PlayerEvent>) {
    let (m, rx) = open(d, Output::File(to.into()));
    m.book(notes.clone());
    m.even(true);
    (m, rx)
}
fn level(s: &[f64], f: f64) -> f64 {
    20.0 * tone(s, f).log10()
}

/// Una floja y una fuerte, ya medidas: salen iguales, sin hueco ni chasquido entre las dos, y nada pasa del máximo.
#[test]
fn a_quiet_song_and_a_loud_one_come_out_even() {
    if dll().is_none() {
        return;
    }
    let d = dir("iguales");
    let f = 1000.0;
    let (soft, hard) = (write(&d.join("floja.wav"), sine(f, 0.05, 2.0)), write(&d.join("fuerte.wav"), sine(f, 0.9, 2.0)));
    let notes = Arc::new(Notes::default());
    for p in [&soft, &hard] {
        notes.write(p, loud::measure(&dll().unwrap(), Path::new(p), &|| false).unwrap());
    }
    let to = d.join("sale.wav").to_string_lossy().into_owned();
    let (m, rx) = open_even(&d, &to, &notes);
    m.load(&Media { token: 1, kind: MediaKind::File(soft) }, 0, false);
    m.prepare(Some(&Media { token: 2, kind: MediaKind::File(hard) }));
    wait(&rx, 2);
    drop(m);
    let s = read(&to);
    let (a, b) = (&s[RATE as usize / 2..RATE as usize * 3 / 2], &s[RATE as usize * 5 / 2..RATE as usize * 7 / 2]);
    println!("floja {:.2} dB, fuerte {:.2} dB, {} muestras", level(a, f), level(b, f), s.len());
    assert!((level(a, f) - level(b, f)).abs() < 0.3);
    assert!((s.len() as f64 - 4.0 * RATE).abs() < 500.0, "sin hueco: {}", s.len());
    assert!(click(&s, f) < 0.03, "{}", click(&s, f));
    // Picos que se pasan: los recoge el limitador.
    let peaks =
        write(&d.join("picos.wav"), (0..96_000).map(|i| if i % 9600 < 48 { 0.99 } else { 0.1 } * (0.13 * i as f64).sin()));
    notes.write(&peaks, Loud { lufs: -30.0, peak: 0.0 });
    let (m, rx) = open_even(&d, &to, &notes);
    m.load(&Media { token: 1, kind: MediaKind::File(peaks) }, 0, false);
    wait(&rx, 1);
    drop(m);
    assert!(top(&read(&to)) <= 0.985, "{}", top(&read(&to)));
    let _ = std::fs::remove_dir_all(d);
}

/// Sin medir: empieza como una corriente, se mide mientras suena y llega a su sitio poco a poco. Al saltar no se pierde.
#[test]
fn a_new_song_slides_to_its_place() {
    if dll().is_some() {
        calmly(new_song);
    }
}
fn new_song() -> Result<(), String> {
    let d = dir("nueva");
    let f = 1000.0;
    let song = write(&d.join("nueva.wav"), sine(f, 0.05, 5.0));
    let to = d.join("sale.wav").to_string_lossy().into_owned();
    let notes = Arc::new(Notes::default());
    let (m, rx) = open_even(&d, &to, &notes);
    m.shared.set("demuxer-lavf-o", "max_size=1920");
    m.load(&Media { token: 1, kind: MediaKind::Paced(song.clone(), RATE as u32 * 8) }, 0, false);
    std::thread::sleep(Duration::from_millis(3000));
    m.seek(3500);
    wait(&rx, 1);
    drop(m);
    let s = read(&to);
    let gain = notes.read(&song).ok_or("no se ha medido")?.gain();
    let want = 20.0 * 0.05f64.log10() + gain;
    let n = s.len();
    let (first, last) = (level(&s[2400..7200], f), level(&s[n - 24_000..], f));
    println!("empieza a {first:.1} dB y acaba a {last:.1}; toca {want:.1}");
    let _ = std::fs::remove_dir_all(d);
    let calm = click(&s[..RATE as usize * 2], f);
    if (last - want).abs() < 0.4 && first < want - 6.0 && calm < 0.03 {
        Ok(())
    } else {
        Err(format!("{first} {last} {want} {calm}"))
    }
}
