//! El pulso de una canción: lo que empujan sus bajos y cada parte de su sonido en cada momento, y cuándo se viene arriba. No es un compás calculado: si el
//! bombo calla, aquí no hay nada, y si el bajo se queda sonando, se queda. Se mide una vez, con la canción ya en el disco, y la
//! pantalla se mueve con ello sin escuchar nada en directo.

use crate::shape;
use serde::{Deserialize, Serialize};
use std::{
    f64::consts::{PI, SQRT_2},
    fs,
    io::Read,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

/// De sobra para un bombo, y se lee en medio segundo.
const RATE: usize = 8_000;
/// Ochenta trozos por segundo.
const HOP: usize = RATE / 80;
/// De cada dos sale un valor: cuarenta por segundo, que es a lo que se mueve la pantalla en un móvil.
const PAIR: usize = 2;
/// De lo que no son bajos basta la mitad: veinte por segundo.
const QUAD: usize = 4;
/// Dónde acaba cada parte del sonido por encima de los bajos, en Hz: cuerpo, voz por abajo, voz, por arriba, caja y platillos.
const EDGES: [f64; BANDS + 1] = [130.0, 260.0, 480.0, 850.0, 1_450.0, 2_350.0, 3_800.0];
pub const BANDS: usize = 6;
/// Trozos que hay en un segundo.
const SECOND: usize = RATE / HOP;

/// Todo va en letras seguidas, de «0» (nada) a «o» (63): una canción entera ocupa unos 40 KB.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pulse {
    /// Cuarenta por segundo: lo que empujan el bombo y el bajo.
    pub bass: String,
    /// Veinte veces por segundo, seis seguidos: cada parte del sonido, de lo grave a lo agudo.
    pub bands: String,
    /// Una por segundo: lo arriba que está la canción.
    pub lift: String,
}

/// `None` si no se puede leer o es un silencio.
pub fn pulse(dll: &Path, song: &Path) -> Option<Pulse> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let n = SERIAL.fetch_add(1, Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("fastify-pulso-{}-{n}.wav", std::process::id()));
    let done = shape::decode(dll, song, &out, RATE, 1);
    let p = done.and_then(|()| {
        let mut all = Vec::new();
        shape::pcm(&out)?.read_to_end(&mut all).ok()?;
        measure(&all.as_chunks::<2>().0.iter().map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0).collect::<Vec<_>>())
    });
    let _ = fs::remove_file(&out);
    p
}

const fn letter(v: u32) -> char {
    (b'0' + if v > 63 { 63 } else { v as u8 }) as char
}
fn letters(v: impl Iterator<Item = f64>) -> String {
    v.map(|x| letter((x.clamp(0.0, 1.0) * 63.0).round() as u32)).collect()
}
/// El valor por debajo del cual queda esa parte de todos.
fn rank(v: &[f64], part: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s.get(((s.len() as f64 - 1.0) * part) as usize).copied().unwrap_or(0.0)
}

/// Hasta dónde llegan los golpes alrededor de cada trozo, con siete segundos a cada lado. Nunca menos que `least` de los más fuertes.
fn reach(v: &[f64], least: f64, floor: f64) -> Vec<f64> {
    let tops: Vec<f64> = v.chunks(SECOND).map(|c| c.iter().fold(0f64, |a, b| a.max(*b))).collect();
    let floor = floor.max(rank(&tops, 0.9) * least);
    let marks: Vec<f64> =
        (0..tops.len()).map(|i| rank(&tops[i.saturating_sub(7)..(i + 8).min(tops.len())], 0.75).max(floor)).collect();
    (0..v.len())
        .map(|i| {
            let (k, f) = (i / SECOND, (i % SECOND) as f64 / SECOND as f64);
            marks[k] + (marks[(k + 1).min(marks.len() - 1)] - marks[k]) * f
        })
        .collect()
}

fn measure(s: &[f32]) -> Option<Pulse> {
    let n = s.len() / HOP;
    if n < 3 * SECOND {
        return None;
    }
    // Lo fuerte que suena cada trozo: entero y solo sus graves, de 32 a 130 Hz.
    let all: Vec<f64> =
        s.as_chunks::<HOP>().0.iter().map(|f| f.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / HOP as f64).collect();
    let loud = rank(&all, 0.95);
    if loud < 1e-7 {
        return None;
    }
    let loud = loud.sqrt();
    let low = level(s, &mut [Pass::low(130.0), Pass::low(130.0), Pass::high(32.0)]);
    // Cada parte por su lado y a la vez: son independientes.
    let parts: Vec<Vec<f64>> = std::thread::scope(|t| {
        let each: Vec<_> = EDGES
            .windows(2)
            .map(|w| {
                t.spawn(move || {
                    let v = level(s, &mut [Pass::high(w[0]), Pass::high(w[0]), Pass::low(w[1]), Pass::low(w[1])]);
                    // Lo agudo suena con mucha menos fuerza que un bajo, y aun así se oye.
                    drive(&v, loud * 0.04, 90.0, QUAD)
                })
            })
            .collect();
        each.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    let bands = letters((0..n.div_ceil(QUAD)).flat_map(|i| parts.iter().map(move |p| p.get(i).copied().unwrap_or(0.0))));
    Some(Pulse { bass: letters(drive(&low, loud * 0.3, 110.0, PAIR).into_iter()), bands, lift: lift(&all) })
}

/// Lo fuerte que suena cada trozo después de pasar por esos filtros.
fn level(s: &[f32], pass: &mut [Pass]) -> Vec<f64> {
    s.as_chunks::<HOP>()
        .0
        .iter()
        .map(|f| {
            let sum: f64 = f.iter().map(|x| pass.iter_mut().fold(f64::from(*x), |x, p| p.step(x)).powi(2)).sum();
            (sum / HOP as f64).sqrt()
        })
        .collect()
}

/// Un filtro de segundo orden.
struct Pass {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Pass {
    fn new(hz: f64, side: f64) -> Self {
        let w = 2.0 * PI * hz / RATE as f64;
        let (c, q) = (w.cos(), w.sin() / SQRT_2);
        let (k, g) = (1.0 + q, 1.0 - side * c);
        Self { b: [g / 2.0 / k, side * g / k, g / 2.0 / k], a: [-2.0 * c / k, (1.0 - q) / k], z: [0.0; 2] }
    }
    fn low(hz: f64) -> Self {
        Self::new(hz, 1.0)
    }
    fn high(hz: f64) -> Self {
        Self::new(hz, -1.0)
    }
    fn step(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z = [self.b[1] * x - self.a[0] * y + self.z[1], self.b[2] * x - self.a[1] * y];
        y
    }
}

/// De lo que suena una parte a lo que empuja: cada golpe salta y cae, y una nota larga sostiene sin tapar a los que vienen encima.
/// `floor`: por debajo de eso no cuenta, para que lo que casi no está no mueva nada. `tail`: lo que tarda en caer un golpe.
/// Sale un valor por cada `group` trozos.
fn drive(low: &[f64], floor: f64, tail: f64, group: usize) -> Vec<f64> {
    let fall = |ms: f64| (-1000.0 / SECOND as f64 / ms).exp();
    let hold = |v: &mut dyn Iterator<Item = f64>, k: f64| {
        let mut at = 0f64;
        v.map(|x| {
            at = x.max(at * k);
            at
        })
        .collect::<Vec<_>>()
    };
    // Una onda de 40 Hz dura dos trozos: mirando uno solo, temblaría.
    let level = hold(&mut (0..low.len()).map(|i| low[i].max(*low.get(i + 1).unwrap_or(&0.0))), fall(130.0));
    // Cada parte se mide con lo que tiene alrededor: una estrofa floja también late, pero menos que el estribillo.
    let top = reach(&level, 0.55, floor);
    let mut slow = 0f64;
    let push: Vec<f64> = level
        .iter()
        .zip(&top)
        .map(|(x, t)| {
            let x = (x / t).min(1.15);
            let kick = (x - slow * 0.8).max(0.0);
            slow += (x - slow) * if x > slow { 0.045 } else { 0.075 };
            (0.3 * x + 1.1 * kick).min(1.0).powf(1.3)
        })
        .collect();
    let mut v: Vec<f64> =
        hold(&mut push.into_iter(), fall(tail)).chunks(group).map(|c| c.iter().fold(0f64, |a, b| a.max(*b))).collect();
    // Coge carrerilla justo antes: de quieto a arriba en un solo paso sería un tirón.
    for i in 1..v.len() {
        v[i - 1] = v[i - 1].max(v[i] * 0.4);
    }
    v
}

/// Lo arriba que está cada segundo, comparado con el resto de la canción y sin contar los golpes sueltos.
fn lift(all: &[f64]) -> String {
    let loud: Vec<f64> = all.chunks(SECOND).map(|c| (c.iter().sum::<f64>() / c.len() as f64 + 1e-11).log10() * 10.0).collect();
    let calm: Vec<f64> = (0..loud.len()).map(|i| rank(&loud[i.saturating_sub(3)..(i + 4).min(loud.len())], 0.5)).collect();
    let (low, top) = (rank(&calm, 0.25), rank(&calm, 0.95));
    // Una canción igual de principio a fin no se viene arriba nunca.
    letters(calm.iter().map(|v| (v - low) / (top - low).max(3.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpv::measure::{dir, dll};

    fn read(s: &str) -> Vec<f64> {
        s.bytes().map(|c| f64::from(c - b'0') / 63.0).collect()
    }
    /// Dónde salta, en milisegundos.
    fn hits(v: &[f64]) -> Vec<f64> {
        (1..v.len() - 1).filter(|i| v[*i] > 0.5 && v[*i] > v[i - 1] && v[*i] >= v[i + 1]).map(|i| i as f64 * 25.0).collect()
    }
    /// Un bombo en cada uno de esos segundos, con un colchón de acordes y un platillo que no para.
    fn song(kicks: &[f64], seconds: f64) -> Vec<f32> {
        (0..(seconds * RATE as f64) as usize)
            .map(|i| {
                let t = i as f64 / RATE as f64;
                let k = kicks.iter().map(|k| t - k).filter(|k| *k >= 0.0).fold(9.0, f64::min);
                let h = t.rem_euclid(0.21);
                let hat = (-h * 60.0).exp() * (i as f64 * 2.3).sin();
                ((-k * 18.0).exp() * (2.0 * PI * 60.0 * k).sin() * 0.6 + hat * 0.15 + (2.0 * PI * 330.0 * t).sin() * 0.1) as f32
            })
            .collect()
    }
    fn every(gap: f64, from: f64, to: f64) -> Vec<f64> {
        (0..).map(|i| from + f64::from(i) * gap).take_while(|t| *t < to).collect()
    }

    #[test]
    fn it_jumps_with_each_kick_wherever_it_falls() {
        // Un ritmo cojo, de reguetón, que ningún compás adivina.
        let kicks: Vec<f64> = every(2.0, 0.5, 29.0).into_iter().flat_map(|t| [0.0, 0.66, 1.0, 1.44].map(|d| t + d)).collect();
        let v = read(&measure(&song(&kicks, 30.0)).unwrap().bass);
        assert_eq!(v.len(), 1200);
        let h = hits(&v);
        assert_eq!(h.len(), kicks.len(), "{h:?}");
        for (h, k) in h.iter().zip(&kicks) {
            assert!((h - k * 1000.0).abs() <= 30.0, "{h} y no {k}");
        }
        assert!(v.iter().filter(|x| **x < 0.2).count() > v.len() / 3, "entre golpe y golpe descansa");
    }

    #[test]
    fn without_bass_nothing_moves() {
        let mut kicks = every(0.5, 0.5, 20.0);
        kicks.extend(every(0.5, 30.0, 60.0));
        let v = read(&measure(&song(&kicks, 60.0)).unwrap().bass);
        assert!(v[21 * 40..29 * 40].iter().all(|x| *x < 0.1), "en el parón");
        assert!(hits(&v[30 * 40..]).len() > 50);
        let v = read(&measure(&song(&[], 30.0)).unwrap().bass);
        assert!(v[20..].iter().all(|x| *x < 0.1), "sin bajos en toda la canción: {:?}", v.iter().fold(0f64, |a, b| a.max(*b)));
    }

    #[test]
    fn a_long_note_holds_and_kicks_show_over_it() {
        let note: Vec<f32> = song(&every(0.5, 0.5, 30.0), 30.0)
            .into_iter()
            .enumerate()
            .map(|(i, x)| x + (2.0 * PI * 50.0 * i as f64 / RATE as f64).sin() as f32 * 0.2)
            .collect();
        let v = read(&measure(&note).unwrap().bass);
        assert!(v[200..1100].iter().all(|x| *x > 0.03), "la nota se nota");
        assert!((50..=62).contains(&hits(&v).len()), "{}", hits(&v).len());
    }

    #[test]
    fn the_loud_part_lifts() {
        let v: Vec<f32> = song(&every(0.5, 0.3, 90.0), 90.0)
            .into_iter()
            .enumerate()
            .map(|(i, x)| x * if (40..65).contains(&(i / RATE)) { 1.0 } else { 0.35 })
            .collect();
        let p = measure(&v).unwrap();
        let at = |i: usize| p.lift.as_bytes()[i] - b'0';
        assert!(at(50) > 50 && at(20) < 15, "{}", p.lift);
        assert_eq!(p.lift.len(), 90);
        let v = read(&p.bass);
        let top = |r: std::ops::Range<usize>| v[r].iter().fold(0f64, |a, b| a.max(*b));
        assert!(
            top(400..800) > 0.4 && top(400..800) < top(1800..2400) * 0.9,
            "la parte floja late menos: {} y {}",
            top(400..800),
            top(1800..2400)
        );
    }

    #[test]
    fn each_part_of_the_sound_goes_on_its_own() {
        // Una nota que pica dos veces por segundo, cada vez en una parte distinta.
        let hz = [190.0, 350.0, 640.0, 1_100.0, 1_850.0, 3_000.0];
        let s: Vec<f32> = (0..RATE * 30)
            .map(|i| {
                let t = i as f64 / RATE as f64;
                let (n, d) = ((t * 2.0) as usize, t.rem_euclid(0.5));
                ((-d * 14.0).exp() * (2.0 * PI * hz[n % BANDS] * t).sin() * 0.4) as f32
            })
            .collect();
        let p = measure(&s).unwrap();
        assert_eq!(p.bands.len(), 30 * 20 * BANDS);
        let v = read(&p.bands);
        for n in 12..54 {
            let at = n * 10 + 1;
            let now = &v[at * BANDS..(at + 1) * BANDS];
            let top = (0..BANDS).max_by(|a, b| now[*a].total_cmp(&now[*b])).unwrap();
            assert_eq!(top, n % BANDS, "{now:?}");
            assert!(now[top] > 0.5, "{now:?}");
        }
    }

    #[test]
    fn nothing_to_measure() {
        assert_eq!(measure(&vec![0.0; RATE * 10]), None, "silencio");
        assert_eq!(measure(&vec![0.4; 100]), None, "demasiado corta");
    }

    #[test]
    fn a_real_file_is_read_and_nothing_is_left_behind() {
        let Some(dll) = dll() else { return };
        let d = dir("pulso");
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        for v in [RATE as u32, RATE as u32 * 2] {
            wav.extend(v.to_le_bytes());
        }
        wav.extend(b"\x02\0\x10\0data");
        let s = song(&every(0.5, 0.5, 20.0), 20.0);
        wav.extend((s.len() as u32 * 2).to_le_bytes());
        for v in s {
            wav.extend(((v * 32000.0) as i16).to_le_bytes());
        }
        let size = (wav.len() as u32 - 8).to_le_bytes();
        wav[4..8].copy_from_slice(&size);
        let file = d.join("niña 夜.wav");
        fs::write(&file, wav).unwrap();
        let h = hits(&read(&pulse(&dll, &file).unwrap().bass));
        assert!((37..=40).contains(&h.len()), "{h:?}");
        assert_eq!(pulse(&dll, &d.join("no está.wav")), None);
        let mine = format!("fastify-pulso-{}-", std::process::id());
        assert!(
            !fs::read_dir(std::env::temp_dir()).unwrap().flatten().any(|f| f.file_name().to_string_lossy().starts_with(&mine))
        );
        fs::remove_dir_all(d).unwrap();
    }
}
