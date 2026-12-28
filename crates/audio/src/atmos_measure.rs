//! Dolby Atmos con la libmpv de verdad: qué se detecta, qué se manda sin tocar y qué pasa si el equipo no puede.
//! `muestras/marca-atmos.*` son tonos generados aquí en 5.1, con la marca de Atmos escrita a mano en la cabecera:
//! sirve para la detección y el transporte, no para oír alturas.

use super::{
    measure::{dir, dll, open, sine, write},
    *,
};
use crate::eq::Gains;
use std::{path::PathBuf, sync::mpsc::Receiver, time::Instant};

fn sample(name: &str) -> String {
    let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("muestras").join(name);
    p.to_string_lossy().into_owned()
}
fn play(m: &Mpv, token: u64, file: &str) {
    m.load(&Media { token, kind: MediaKind::File(file.into()) }, 0, false);
}
/// Espera a que suene esa y a que la salida esté decidida y quieta.
fn sound(m: &Mpv, rx: &Receiver<PlayerEvent>, token: u64) -> Sound {
    let t = Instant::now();
    let mut on = false;
    while t.elapsed() < Duration::from_secs(8) {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(PlayerEvent::Started { token: n, .. }) => on = n == token,
            Ok(PlayerEvent::Failed { message, .. }) => panic!("{message}"),
            _ => {}
        }
        if on && m.shared.string("audio-out-params/format").is_some() {
            std::thread::sleep(Duration::from_millis(150));
            return m.sound().unwrap();
        }
    }
    panic!("no suena");
}
fn half() -> Option<Gains> {
    Some(Gains::new(-6.0, [0.0; 10]))
}
fn chain(m: &Mpv) -> String {
    m.shared.string("af").unwrap_or_default()
}

#[test]
fn says_atmos_only_when_the_file_does() {
    if dll().is_none() {
        return;
    }
    let d = dir("atmos-dice");
    let wav = write(&d.join("tono.wav"), sine(440.0, 0.2, 1.0));
    let (m, rx) = open(&d, Output::Silent);
    assert_eq!(m.sound(), None);
    for (i, (f, codec, channels, atmos)) in [
        (sample("marca-atmos.eac3"), "eac3", 6, true),
        (sample("marca-atmos.m4a"), "eac3", 6, true),
        (sample("marca-atmos.mka"), "eac3", 6, true),
        (sample("sin-marca.eac3"), "eac3", 6, false),
        (wav, "pcm_f32le", 2, false),
    ]
    .into_iter()
    .enumerate()
    {
        let t = i as u64 + 1;
        play(&m, t, &f);
        let s = sound(&m, &rx, t);
        assert_eq!((s.codec.as_str(), s.channels, s.atmos, s.direct), (codec, channels, atmos, false), "{f}");
        // Los canales llegan todos: no se fuerza estéreo.
        assert_eq!(m.shared.number("audio-out-params/channel-count"), Some(f64::from(channels)), "{f}");
    }
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn direct_only_for_own_atmos_and_the_equalizer_comes_back() {
    if dll().is_none() {
        return;
    }
    let d = dir("atmos-directo");
    let (m, rx) = open(&d, Output::Silent);
    m.equalizer(half());
    // Apagado de serie.
    play(&m, 1, &sample("marca-atmos.eac3"));
    assert!(!sound(&m, &rx, 1).direct);
    assert!(chain(&m).contains("equalizer"));
    m.direct(true);
    for (i, f) in ["marca-atmos.eac3", "marca-atmos.mka", "marca-atmos.m4a"].into_iter().enumerate() {
        play(&m, 20 + i as u64, &sample(f));
        let s = sound(&m, &rx, 20 + i as u64);
        assert_eq!((s.direct, s.atmos, s.channels, s.out_channels), (true, true, 6, None), "{f}");
        assert_eq!(chain(&m), "", "{f}");
    }
    // Mover el ecualizador mientras tanto no mete nada en medio, pero vale para la siguiente.
    m.equalizer(Some(Gains::new(-9.0, [0.0; 10])));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(chain(&m), "");
    play(&m, 3, &sample("sin-marca.eac3"));
    assert!(!sound(&m, &rx, 3).direct);
    assert!(chain(&m).contains("-9.0000dB"), "{}", chain(&m));
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn direct_does_not_touch_a_byte() {
    if dll().is_none() {
        return;
    }
    let d = dir("atmos-intacto");
    let to = d.join("sale.wav");
    let (m, rx) = open(&d, Output::File(to.to_string_lossy().into_owned()));
    m.equalizer(half());
    m.volume(0.3);
    m.direct(true);
    play(&m, 1, &sample("marca-atmos.eac3"));
    let t = Instant::now();
    while !matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(PlayerEvent::Finished { .. })) {
        assert!(t.elapsed() < Duration::from_secs(10));
    }
    drop(m);
    let (from, out) = (std::fs::read(sample("marca-atmos.eac3")).unwrap(), std::fs::read(&to).unwrap());
    let at = out.windows(4).position(|w| w == b"data").unwrap() + 8;
    // Por el cable va en palabras de 16 bits con los bytes al revés.
    let out: Vec<u8> = out[at..].chunks_exact(2).flat_map(|p| [p[1], p[0]]).collect();
    let (mut k, mut pos, mut whole, mut total) = (0, 0, 0, 0);
    while k + 4 < from.len() {
        let size = ((usize::from(from[k + 2] & 7) << 8 | usize::from(from[k + 3])) + 1) * 2;
        let frame = &from[k..k + size];
        if let Some(p) = out[pos..].windows(size).position(|w| w == frame) {
            pos += p + size;
            whole += 1;
        }
        (k, total) = (k + size, total + 1);
    }
    println!("{whole} de {total} tramas intactas");
    // La última puede quedarse sin salir: al WAV no le llega el final.
    assert!(total > 20 && whole + 1 >= total);
    let _ = std::fs::remove_dir_all(d);
}

/// Una salida que no lo acepta: `MP_SALIDA='wasapi/{…}' cargo test … --ignored`. Que sea una que no se esté usando:
/// se le pide el uso exclusivo.
#[test]
#[ignore = "necesita elegir una salida de este PC"]
fn falls_back_when_the_device_refuses() {
    let (Some(_), Ok(device)) = (dll(), std::env::var("MP_SALIDA")) else { return };
    let d = dir("atmos-vuelta");
    let (m, rx) = open(&d, Output::Windows);
    m.volume(0.0);
    m.set_device(Some(&device));
    m.equalizer(half());
    m.direct(true);
    play(&m, 1, &sample("marca-atmos.eac3"));
    let s = sound(&m, &rx, 1);
    std::thread::sleep(Duration::from_millis(300));
    println!("{s:?} {}", chain(&m));
    assert!(s.atmos && !s.direct && s.out_channels.is_some() && chain(&m).contains("-6.0000dB"));
    let t = Instant::now();
    while !matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(PlayerEvent::Finished { .. })) {
        assert!(t.elapsed() < Duration::from_secs(10));
    }
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn surround_goes_with_the_equalizer_and_leaves_real_multichannel_alone() {
    if dll().is_none() {
        return;
    }
    let d = dir("envolvente");
    let wav = write(&d.join("tono.wav"), sine(440.0, 0.2, 3.0));
    let (m, rx) = open(&d, Output::Silent);
    m.surround(Surround::Wide);
    m.equalizer(half());
    play(&m, 1, &wav);
    assert_eq!(sound(&m, &rx, 1).out_channels, None);
    let af = chain(&m);
    assert!(af.contains("equalizer") && af.contains("@env"), "{af}");
    // Un 5.1 ya viene repartido: entra entero y sin él.
    play(&m, 2, &sample("sin-marca.eac3"));
    sound(&m, &rx, 2);
    assert!(!chain(&m).contains("@env"), "{}", chain(&m));
    assert_eq!(m.shared.number("audio-out-params/channel-count"), Some(6.0));
    // Y vuelve con la siguiente en estéreo. Apagarlo lo quita sin tocar el ecualizador.
    play(&m, 3, &wav);
    sound(&m, &rx, 3);
    assert!(chain(&m).contains("@env"));
    m.surround(Surround::Off);
    assert!(!chain(&m).contains("@env") && chain(&m).contains("equalizer"));
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn eight_channels_come_out_when_windows_places_them() {
    if dll().is_none() {
        return;
    }
    let d = dir("envolvente-71");
    let wav = write(&d.join("tono.wav"), sine(440.0, 0.2, 3.0));
    let (m, rx) = open(&d, Output::Silent);
    *lock(&m.shared.tail) = Surround::Wide.chain(Spatial::AtmosHeadphones);
    m.equalizer(half());
    play(&m, 1, &wav);
    sound(&m, &rx, 1);
    assert_eq!(m.shared.number("audio-out-params/channel-count"), Some(8.0));
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn the_top_of_the_volume_is_the_one_chosen() {
    if dll().is_none() {
        return;
    }
    let d = dir("tope");
    let (m, _rx) = open(&d, Output::Silent);
    let now = || m.shared.number("volume").unwrap();
    m.ceiling(0.5);
    m.volume(1.0);
    assert!((now() - 50.0).abs() < 0.01);
    m.volume(0.4);
    assert!((now() - 20.0).abs() < 0.01);
    m.ceiling(1.0);
    assert!((now() - 40.0).abs() < 0.01);
    drop(m);
    let _ = std::fs::remove_dir_all(d);
}
