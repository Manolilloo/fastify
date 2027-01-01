//! Lo fuerte que suena cada canción para el oído (ITU-R BS.1770, en LUFS) y cuánto hay que subirla o bajarla para que
//! todas suenen parecido. Medido el 1-1-2027 en 190 canciones: de −24 a −4,4, unos 20 dB entre la más floja y la más fuerte.

use crate::{eq::db, shape};
use std::{
    f64::consts::PI,
    fs,
    io::Read,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

/// A dónde se llevan todas. Cerca de como ya sonaba la mayoría (−7,4 de mediana): bajar más dejaría corto un altavoz flojo.
const TARGET: f64 = -9.0;
/// Lo que pueden pasarse los picos al subirla: eso lo recoge el limitador sin que se note.
const ROOM: f64 = 4.0;
const MOST: f64 = 18.0;
/// Mientras no se sabe, lo que le tocaría a una canción corriente.
pub(crate) const USUAL: f64 = -1.5;
/// Basta para medir con décimas de error, y el archivo intermedio ocupa la tercera parte.
const RATE: usize = 16_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loud {
    pub lufs: f64,
    /// El pico más alto, en dB bajo el máximo.
    pub peak: f64,
}

/// Lo ya medido, para no repetirlo. La clave es el identificador en la caché o la ruta del archivo.
pub trait Book: Send + Sync {
    fn read(&self, key: &str) -> Option<Loud>;
    fn write(&self, key: &str, l: Loud);
}

impl Loud {
    /// Cuánto subirla o bajarla, en dB.
    pub fn gain(&self) -> f64 {
        if !self.lufs.is_finite() || !self.peak.is_finite() || self.lufs < -60.0 {
            return 0.0;
        }
        (TARGET - self.lufs).min((ROOM - self.peak).max(0.0)).clamp(-MOST, MOST)
    }
}

/// Mide una canción entera del disco. `None` si no se puede leer, si es un silencio o si `stop` dice que lo deje.
pub fn measure(dll: &Path, song: &Path, stop: &dyn Fn() -> bool) -> Option<Loud> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let n = SERIAL.fetch_add(1, Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("fastify-nivel-{}-{n}.wav", std::process::id()));
    let done = shape::decode_until(dll, song, &out, RATE, 2, stop);
    let l = done.and_then(|()| {
        let (mut f, mut b) = (shape::pcm(&out)?, [0; 4]);
        let next = || {
            f.read_exact(&mut b).ok()?;
            Some([i16::from_le_bytes([b[0], b[1]]), i16::from_le_bytes([b[2], b[3]])].map(|v| f64::from(v) / 32768.0))
        };
        loudness(std::iter::from_fn(next), RATE)
    });
    let _ = fs::remove_file(&out);
    l
}

/// Un filtro de segundo orden.
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}
impl Biquad {
    fn step(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z = [self.b[1] * x - self.a[0] * y + self.z[1], self.b[2] * x - self.a[1] * y];
        y
    }
}
/// Cómo oye una persona: algo más los agudos y casi nada lo más grave. Los números son los de la norma, para cualquier ritmo.
fn ear(rate: f64) -> [Biquad; 2] {
    let k = (PI * 1_681.974_450_955_533 / rate).tan();
    let (q, vh) = (0.707_175_236_955_419_6, 10f64.powf(3.999_843_853_973_347 / 20.0));
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b: [(vh + vb * k / q + k * k) / a, 2.0 * (k * k - vh) / a, (vh - vb * k / q + k * k) / a],
        a: [2.0 * (k * k - 1.0) / a, (1.0 - k / q + k * k) / a],
        z: [0.0; 2],
    };
    let k = (PI * 38.135_470_876_024_44 / rate).tan();
    let q = 0.500_327_037_323_877_3;
    let a = 1.0 + k / q + k * k;
    let low = Biquad { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / a, (1.0 - k / q + k * k) / a], z: [0.0; 2] };
    [shelf, low]
}

fn loudness(samples: impl Iterator<Item = [f64; 2]>, rate: usize) -> Option<Loud> {
    let hop = rate / 10;
    let mut ears = [ear(rate as f64); 2];
    // Energía de cada décima de segundo; la norma junta cuatro seguidas.
    let (mut tenths, mut sum, mut n, mut peak) = (Vec::new(), 0.0, 0, 0f64);
    for s in samples {
        for (x, e) in s.into_iter().zip(&mut ears) {
            peak = peak.max(x.abs());
            let y = e[0].step(x);
            let y = e[1].step(y);
            sum += y * y;
        }
        n += 1;
        if n == hop {
            tenths.push(sum / hop as f64);
            (sum, n) = (0.0, 0);
        }
    }
    let blocks: Vec<f64> = tenths.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
    let lufs = |e: f64| -0.691 + 10.0 * e.log10();
    // Ni los silencios ni las partes mucho más flojas que el resto cuentan.
    let over = |floor: f64| {
        let v: Vec<f64> = blocks.iter().copied().filter(|e| lufs(*e) > floor).collect();
        (!v.is_empty()).then(|| lufs(v.iter().sum::<f64>() / v.len() as f64))
    };
    let lufs = over(over(-70.0)? - 10.0)?;
    Some(Loud { lufs, peak: 20.0 * peak.log10() })
}

// ---- el filtro ----

pub(crate) const LABEL: &str = "nivel";
/// Lo que tarda en llegar a su sitio si se sabe con la canción ya sonando.
const SLIDE: f64 = 1.5;

/// Sube o baja, y detrás un limitador que solo actúa si algún pico se pasa.
pub(crate) fn chain(gain: f64) -> String {
    format!(
        "@{LABEL}:lavfi=[volume@n=volume={}:precision=double:eval=frame,\
         alimiter=limit=0.98:attack=5:release=80:level=0:latency=1,aformat=sample_fmts=fltp]",
        db(gain)
    )
}
/// De un nivel a otro, poco a poco y por igual para el oído.
pub(crate) fn slide(from: f64, to: f64) -> String {
    // En 1, el momento en que empieza; en 2, que ya se ha apuntado. `nb_samples` no vale: este filtro no lo rellena.
    format!("if(ld(2),0,st(1,t)+st(2,1));pow(10,({from:.4}+({:.4})*clip((t-ld(1))/{SLIDE},0,1))/20)", to - from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpv::measure::{dir, dll, sine, write};

    #[test]
    fn a_reference_tone_reads_what_the_standard_says() {
        // 997 Hz a tope por un solo canal: −3,01 LUFS. Por los dos, 0.
        for rate in [16_000, 48_000] {
            let tone = |right: f64| {
                (0..rate * 5).map(move |i| {
                    let x = (2.0 * PI * 997.0 * i as f64 / rate as f64).sin();
                    [x, x * right]
                })
            };
            let one = loudness(tone(0.0), rate).unwrap();
            assert!((one.lufs + 3.01).abs() < 0.1 && one.peak.abs() < 0.01, "{rate}: {one:?}");
            assert!(loudness(tone(1.0), rate).unwrap().lufs.abs() < 0.1);
        }
        assert!(loudness(std::iter::repeat_n([0.0; 2], 50_000), RATE).is_none(), "silencio");
        assert!(loudness(std::iter::repeat_n([0.5; 2], 10), RATE).is_none(), "demasiado corta");
    }

    #[test]
    fn silences_do_not_count() {
        let tone = |amp: f64| (0..RATE * 5).map(move |i| [amp * (i as f64 * 0.4).sin(); 2]);
        let alone = loudness(tone(0.3), RATE).unwrap().lufs;
        let with = loudness(tone(0.3).chain(tone(0.0)).chain(tone(0.003)), RATE).unwrap().lufs;
        assert!((alone - with).abs() < 0.3, "{alone} {with}");
    }

    #[test]
    fn gains_bring_them_together_without_going_too_far() {
        let g = |lufs, peak| Loud { lufs, peak }.gain();
        assert_eq!(g(-24.0, -13.9), 15.0);
        assert_eq!(g(-5.0, 0.0), -4.0);
        assert_eq!(g(-20.0, -1.0), 5.0, "con picos altos se sube solo lo que aguanta");
        assert_eq!(g(-50.0, -30.0), MOST);
        assert_eq!(g(f64::NEG_INFINITY, 0.0), 0.0);
    }

    #[test]
    fn a_real_file_is_measured_and_nothing_is_left_behind() {
        let Some(dll) = dll() else { return };
        let d = dir("nivel");
        let song = write(&d.join("niña 夜.wav"), sine(997.0, 0.1, 4.0));
        let l = measure(&dll, Path::new(&song), &|| false).unwrap();
        assert!((l.lufs + 20.0).abs() < 0.3 && (l.peak + 20.0).abs() < 0.1, "{l:?}");
        assert_eq!(measure(&dll, Path::new(&song), &|| true), None, "se deja a medias si se pide");
        let mine = format!("fastify-nivel-{}-", std::process::id());
        // Otra prueba puede estar midiendo a la vez: los suyos también se van.
        let left =
            || fs::read_dir(std::env::temp_dir()).unwrap().flatten().any(|f| f.file_name().to_string_lossy().starts_with(&mine));
        assert!((0..100).any(|_| !left() || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            false
        }));
        fs::remove_dir_all(d).unwrap();
    }
}
