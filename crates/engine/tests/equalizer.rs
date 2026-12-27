//! El ecualizador por la misma puerta que usa la interfaz: qué se oye, qué se guarda y los preajustes.

mod common;
use common::*;
use serde_json::{Value, json};
use std::time::Duration;

fn call(t: &T, cmd: &str, args: Value) -> Value {
    t.app.call(json!({"cmd": cmd, "args": args})).unwrap()
}
fn view(t: &T) -> Value {
    t.app.call(json!({"cmd": "equalizer"})).unwrap()
}

#[test]
fn off_until_asked_and_never_too_loud() {
    let t = T::new("eq");
    let v = view(&t);
    assert_eq!((v["enabled"].as_bool(), v["preset"].as_str(), v["gain"].as_f64()), (Some(false), Some("flat"), Some(0.0)));
    assert_eq!((v["frequencies"].as_array().unwrap().len(), v["range"].as_f64()), (10, Some(12.0)));
    assert!(v["presets"].as_array().unwrap().len() >= 10);
    // Elegir uno con él apagado lo deja preparado, sin tocar el sonido.
    call(&t, "set_equalizer", json!({"preset": "bass"}));
    assert_eq!(t.player.eq_now(), None);
    let v = call(&t, "set_equalizer", json!({"enabled": true}));
    let g = t.player.eq_now().unwrap();
    assert_eq!((v["preset"].as_str(), g.bands[0]), (Some("bass"), 6.0));
    assert!(g.volume < -6.0 && (v["gain"].as_f64().unwrap() - g.volume).abs() < 0.06);
    // Todos los de serie caben sin pasar del máximo.
    for p in v["presets"].as_array().unwrap() {
        call(&t, "set_equalizer", json!({"preset": p["id"]}));
        let g = t.player.eq_now().unwrap();
        assert!(mp_audio::eq::peak(&g.bands) + g.volume < 1e-6, "{p}");
        assert_eq!(view(&t)["preset"], p["id"]);
    }
    // A mano deja de ser un preajuste. Lo que se sale del margen se recorta.
    let v = call(&t, "set_equalizer", json!({"bands": [0, 0, 0, 0, 0, 99, 0, 0, 0, 0], "preamp": -3.004}));
    assert!(v["preset"].is_null());
    assert_eq!((v["bands"][5].as_f64(), v["preamp"].as_f64(), v["gain"].as_f64()), (Some(12.0), Some(-3.0), Some(-12.0)));
    call(&t, "set_equalizer", json!({"enabled": false}));
    assert_eq!(t.player.eq_now(), None);
    for bad in [json!({"preset": "nada"}), json!({"bands": [1, 2]}), json!({"otro": 1})] {
        assert!(t.app.call(json!({"cmd": "set_equalizer", "args": bad})).is_err());
    }
}

#[test]
fn own_presets_and_what_survives() {
    let d = dir("eq-guardado");
    let t = open(&d, Default::default());
    let bands = json!([1, 2, 3, 0, 0, 0, 0, 0, 0, -2.5]);
    call(&t, "set_equalizer", json!({"enabled": true, "bands": bands}));
    let v = call(&t, "save_equalizer_preset", json!({"name": "  Coche "}));
    let id = v["preset"].as_str().unwrap().to_string();
    let mine = |v: &Value| v["presets"].as_array().unwrap().iter().filter(|p| p["custom"] == true).cloned().collect::<Vec<_>>();
    assert_eq!((mine(&v).len(), mine(&v)[0]["name"].as_str(), &mine(&v)[0]["bands"][9]), (1, Some("Coche"), &json!(-2.5)));
    let fails = |cmd: &str, args: Value| t.app.call(json!({"cmd": cmd, "args": args})).unwrap_err().message;
    assert!(fails("save_equalizer_preset", json!({"name": "coche"})).contains("ya hay"));
    assert!(fails("save_equalizer_preset", json!({"name": " "})).contains("falta"));
    assert!(fails("rename_equalizer_preset", json!({"id": "rock", "name": "Otro"})).contains("no es tuyo"));
    assert!(fails("delete_equalizer_preset", json!({"id": "rock"})).contains("no es tuyo"));
    call(&t, "rename_equalizer_preset", json!({"id": id, "name": "coche"}));
    // Guardar encima del mismo.
    call(&t, "set_equalizer", json!({"preamp": -1}));
    let v = call(&t, "save_equalizer_preset", json!({"name": "Coche viejo", "id": id}));
    assert_eq!((v["preset"].as_str(), mine(&v).len(), mine(&v)[0]["preamp"].as_f64()), (Some(&id[..]), 1, Some(-1.0)));

    // Un arrastre se escribe solo, sin cerrar bien la app.
    for i in 0..50 {
        call(&t, "set_equalizer", json!({"bands": [f64::from(i) / 10.0, 0, 0, 0, 0, 0, 0, 0, 0, 0]}));
    }
    std::thread::sleep(Duration::from_millis(900));
    let kept = mp_library::Library::open(d.join("b.db")).unwrap().0.setting::<Value>("equalizer").unwrap();
    assert_eq!((kept["bands"][0].as_f64(), kept["enabled"].as_bool()), (Some(4.9), Some(true)));

    // Y al cerrar justo después de tocarlo, también. Al abrir suena igual desde el principio.
    call(&t, "set_equalizer", json!({"preset": id}));
    let (net, before) = (t.net.clone(), view(&t));
    t.app.close();
    drop(t);
    let t = open(&d, net);
    assert_eq!(view(&t), before);
    assert_eq!(t.player.eq_now().unwrap().bands[2], 3.0);
    let v = call(&t, "delete_equalizer_preset", json!({"id": id}));
    assert!(mine(&v).is_empty() && v["preset"].is_null());
    assert_eq!(t.player.eq_now().unwrap().bands[2], 3.0, "borrarlo no cambia lo que suena");
    // El número no se reutiliza.
    assert_ne!(call(&t, "save_equalizer_preset", json!({"name": "Coche"}))["preset"], json!(id));
}

#[test]
fn sound_says_only_what_is_known() {
    let d = dir("sonido");
    let t = open(&d, Default::default());
    let v = t.app.call(json!({"cmd": "sound"})).unwrap();
    assert!(v["playing"].is_null() && v["spatial"].is_string());
    let six = mp_audio::player::Sound {
        codec: "eac3".into(),
        channels: 6,
        layout: "5.1".into(),
        atmos: true,
        direct: false,
        out_channels: Some(2),
    };
    t.player.sounds(six);
    let v = t.app.call(json!({"cmd": "sound"})).unwrap();
    let want = json!({"codec": "eac3", "channels": 6, "layout": "5.1", "atmos": true, "direct": false, "out_channels": 2});
    assert_eq!(v["playing"], want);
    let told = || t.events.lock().unwrap().iter().any(|e| matches!(e, mp_engine::event::Event::Sound));
    let from = std::time::Instant::now();
    while !told() {
        assert!(from.elapsed() < Duration::from_secs(5), "no avisa");
        std::thread::sleep(Duration::from_millis(5));
    }

    // Mandarlo sin tocar: apagado de serie, y se recuerda.
    assert!(!t.player.direct_now());
    let mut s = t.app.call(json!({"cmd": "settings"})).unwrap();
    assert_eq!(s["atmos_direct"], false);
    s["atmos_direct"] = true.into();
    call(&t, "set_settings", json!({"settings": s}));
    assert!(t.player.direct_now());
    let net = t.net.clone();
    t.app.close();
    drop(t);
    assert!(open(&d, net).player.direct_now());
}
