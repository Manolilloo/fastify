//! La silueta de una canción: lo fuerte que suena en cada momento, para dibujar su línea de tiempo.
//! La descodifica otra libmpv, muda y aparte, que tarda alrededor de un segundo y desaparece.

use crate::mpv::Api;
use std::{
    ffi::CString,
    fs::{self, File},
    io::{BufReader, Read},
    path::Path,
    ptr,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

/// Puntos de cada silueta.
pub const POINTS: usize = 200;
/// Con esto sobra para saber lo fuerte que suena, y ocupa unas 25 veces menos.
const RATE: usize = 8_000;
const HEADER: usize = 44;
const LIMIT: Duration = Duration::from_secs(60);
const EV_NONE: i32 = 0;
const EV_SHUTDOWN: i32 = 1;

/// Un valor de 0 a 255 por punto, o nada si no se ha podido leer.
pub fn shape(dll: &Path, song: &Path) -> Option<Vec<u8>> {
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    let n = SERIAL.fetch_add(1, Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("fastify-silueta-{}-{n}.wav", std::process::id()));
    let done = decode(dll, song, &out, RATE, 1);
    let wav = done.and_then(|()| fs::read(&out).ok());
    let _ = fs::remove_file(&out);
    measure(wav?.get(HEADER..)?.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)))
}

/// Deja la canción en un WAV de 16 bits con `rate` muestras por segundo, en una pista o en dos.
pub fn decode(dll: &Path, song: &Path, out: &Path, rate: usize, channels: usize) -> Option<()> {
    decode_until(dll, song, out, rate, channels, &|| false)
}

/// Lo mismo, pero lo deja en cuanto `stop` diga que sí.
pub(crate) fn decode_until(
    dll: &Path,
    song: &Path,
    out: &Path,
    rate: usize,
    channels: usize,
    stop: &dyn Fn() -> bool,
) -> Option<()> {
    let c = |s: &str| CString::new(s).ok();
    let (song, out) = (song.to_str()?, out.to_str()?);
    let options = [
        ("config", "no"),
        ("terminal", "no"),
        ("load-scripts", "no"),
        ("ytdl", "no"),
        ("vid", "no"),
        ("sid", "no"),
        ("audio-display", "no"),
        ("vo", "null"),
        ("ao", "pcm"),
        ("ao-pcm-file", out),
        ("audio-channels", if channels == 1 { "mono" } else { "stereo" }),
        ("audio-format", "s16"),
        ("audio-samplerate", &rate.to_string()),
        ("ad-lavc-threads", "1"),
        ("idle", "once"),
        // Solo archivos del disco: esto no puede salir a la red.
        ("demuxer-max-bytes", "4MiB"),
    ];
    // SAFETY: la misma libmpv que usa el reproductor; llamadas en el orden de client.h y todo se destruye al salir.
    unsafe {
        let api = Api::load(dll).ok()?;
        let h = (api.create)();
        if h.is_null() {
            return None;
        }
        for (k, v) in options {
            (api.set_option)(h, c(k)?.as_ptr(), c(v)?.as_ptr());
        }
        let args = [c("loadfile")?, c(song)?];
        let mut p = [args[0].as_ptr(), args[1].as_ptr(), ptr::null()];
        let mut ok = (api.initialize)(h) >= 0 && (api.command)(h, p.as_mut_ptr()) >= 0;
        let end = Instant::now() + LIMIT;
        // Al acabar el archivo se cierra sola.
        while ok {
            let e = &*(api.wait_event)(h, 0.1);
            if e.id == EV_SHUTDOWN {
                break;
            }
            ok = !stop() && (e.id != EV_NONE || Instant::now() < end);
        }
        (api.destroy)(h);
        ok.then_some(())
    }
}

/// Un WAV de los de `decode`, puesto donde empieza lo que suena. Su cabecera no siempre mide lo mismo: leerla como sonido daría un pico falso.
pub(crate) fn pcm(wav: &Path) -> Option<BufReader<File>> {
    let mut f = BufReader::with_capacity(64 << 10, File::open(wav).ok()?);
    let mut b = [0; 4];
    f.read_exact(&mut [0; 12]).ok()?;
    loop {
        f.read_exact(&mut b).ok()?;
        let found = &b == b"data";
        f.read_exact(&mut b).ok()?;
        if found {
            return Some(f);
        }
        f.seek_relative(i64::from(u32::from_le_bytes(b))).ok()?;
    }
}

/// Reparte el sonido en puntos iguales y los compara con lo más fuerte de la propia canción.
fn measure(samples: impl ExactSizeIterator<Item = i16>) -> Option<Vec<u8>> {
    let n = samples.len();
    if n < RATE {
        return None;
    }
    let (mut sum, mut count) = ([0f64; POINTS], [0u32; POINTS]);
    for (i, s) in samples.enumerate() {
        let k = i * POINTS / n;
        sum[k] += f64::from(s) * f64::from(s);
        count[k] += 1;
    }
    let loud: Vec<f64> = sum.iter().zip(count).map(|(s, c)| (s / f64::from(c.max(1))).sqrt()).collect();
    // Suavizado corto: se ve la forma de la canción, no cada golpe.
    let soft: Vec<f64> = (0..POINTS)
        .map(|i| {
            let near = &loud[i.saturating_sub(1)..(i + 2).min(POINTS)];
            near.iter().sum::<f64>() / near.len() as f64
        })
        .collect();
    let mut sorted = soft.clone();
    sorted.sort_by(f64::total_cmp);
    // Un golpe suelto no aplasta al resto, y la música muy comprimida también enseña sus partes flojas.
    let (low, top) = (sorted[POINTS / 20], sorted[POINTS * 19 / 20]);
    if top < 1.0 {
        return None;
    }
    let floor = low.min(top * 0.8) * 0.85;
    Some(soft.iter().map(|v| (((v - floor) / (top - floor)).clamp(0.0, 1.0) * 255.0) as u8).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mpv::measure::{dir, dll, sine, write};

    #[test]
    fn it_follows_how_loud_the_song_is() {
        let part = |amp: f64| (0..RATE * 10).map(move |i| ((i as f64 * 0.3).sin() * amp) as i16);
        let v = measure(part(2000.0).chain(part(20000.0)).chain(part(6000.0)).collect::<Vec<_>>().into_iter()).unwrap();
        assert_eq!(v.len(), POINTS);
        assert!(v[20] < 40 && v[100] > 240 && (v[20] + 20..v[100] - 60).contains(&v[180]), "{v:?}");
        assert!(measure(vec![0i16; RATE * 5].into_iter()).is_none(), "silencio");
        assert!(measure(vec![900i16; 10].into_iter()).is_none(), "demasiado corta");
        let flat = measure(part(9000.0).collect::<Vec<_>>().into_iter()).unwrap();
        assert!(flat.iter().all(|x| *x > 80), "siempre igual de fuerte: no se ve vacía");
    }

    #[test]
    fn a_real_file_is_read_and_nothing_is_left_behind() {
        let Some(dll) = dll() else { return };
        let d = dir("silueta");
        let song = write(&d.join("niña 夜.wav"), sine(440.0, 0.05, 3.0).chain(sine(440.0, 0.8, 3.0)));
        let v = shape(&dll, Path::new(&song)).unwrap();
        assert!(v[30] < 40 && v[160] > 230, "{v:?}");
        assert_eq!(shape(&dll, &d.join("no está.wav")), None);
        let left = fs::read_dir(std::env::temp_dir()).unwrap().flatten();
        let mine = format!("fastify-silueta-{}-", std::process::id());
        assert_eq!(left.filter(|f| f.file_name().to_string_lossy().starts_with(&mine)).count(), 0);
        fs::remove_dir_all(d).unwrap();
    }
}
