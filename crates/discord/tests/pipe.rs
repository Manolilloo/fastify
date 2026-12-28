//! Un Discord de mentira al otro lado de una conexión de Windows de verdad.
#![cfg(windows)]

use mp_discord::{Listening, Presence, Timing};
use serde_json::{Value, json};
use std::{
    ffi::c_void,
    fs::File,
    io::{Read, Write},
    os::windows::io::FromRawHandle,
    time::Duration,
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateNamedPipeW(
        n: *const u16,
        open: u32,
        mode: u32,
        max: u32,
        out: u32,
        inp: u32,
        t: u32,
        s: *const c_void,
    ) -> *mut c_void;
    fn ConnectNamedPipe(h: *mut c_void, o: *mut c_void) -> i32;
}

fn server(name: &str) -> File {
    let w: Vec<u16> = name.encode_utf16().chain([0]).collect();
    // Ida y vuelta, bytes, una conexión.
    let h = unsafe { CreateNamedPipeW(w.as_ptr(), 3, 0, 1, 65536, 65536, 0, std::ptr::null()) };
    assert!(h as isize != -1);
    unsafe { File::from_raw_handle(h) }
}
fn read(f: &mut File) -> (u32, Value) {
    let mut h = [0u8; 8];
    f.read_exact(&mut h).unwrap();
    let mut b = vec![0; u32::from_le_bytes(h[4..].try_into().unwrap()) as usize];
    f.read_exact(&mut b).unwrap();
    (u32::from_le_bytes(h[..4].try_into().unwrap()), serde_json::from_slice(&b).unwrap())
}
fn write(f: &mut File, code: u32, v: Value) {
    let b = v.to_string();
    f.write_all(&[&code.to_le_bytes()[..], &(b.len() as u32).to_le_bytes(), b.as_bytes()].concat()).unwrap();
}

#[test]
fn says_hello_shows_the_song_and_takes_it_away() {
    let name = format!(r"\\.\pipe\mp-prueba-{}-", std::process::id());
    let mut f = server(&format!("{name}3"));
    let ms = Duration::from_millis;
    let p = Presence::with("123", &name, Timing { gap: ms(30), retry: ms(30) });
    let song = |t: &str, at| {
        Some(Listening {
            title: t.into(),
            artist: "Grupo".into(),
            position_ms: at,
            duration_ms: Some(200_000),
            ..Default::default()
        })
    };
    p.show(song("Una", 0));
    unsafe { ConnectNamedPipe(std::os::windows::io::AsRawHandle::as_raw_handle(&f), std::ptr::null_mut()) };
    let (code, hello) = read(&mut f);
    assert_eq!((code, &hello), (0, &json!({"v": 1, "client_id": "123"})));
    write(&mut f, 1, json!({"evt": "READY", "data": {"user": {"username": "ana", "global_name": "Ana"}}}));

    let (_, v) = read(&mut f);
    assert_eq!((v["cmd"].as_str(), v["args"]["activity"]["details"].as_str()), (Some("SET_ACTIVITY"), Some("Una")));
    // Discord pregunta si seguimos ahí antes de contestar.
    write(&mut f, 3, json!({"x": 1}));
    assert_eq!(read(&mut f), (4, json!({"x": 1})));
    write(&mut f, 1, json!({"nonce": v["nonce"], "evt": null}));

    // La misma no se repite; de varias seguidas, solo la última.
    p.show(song("Una", 0));
    p.show(song("Dos", 0));
    p.show(song("Tres", 0));
    let (_, v) = read(&mut f);
    assert_eq!(v["args"]["activity"]["details"], "Tres");
    write(&mut f, 1, json!({"nonce": v["nonce"]}));

    // Con quién estamos: se comprueba con Discord, sin tocar la tarjeta.
    std::thread::scope(|s| {
        let who = s.spawn(|| p.who());
        let (_, v) = read(&mut f);
        assert_eq!(v["args"]["activity"]["details"], "Tres");
        write(&mut f, 1, json!({"nonce": v["nonce"]}));
        assert_eq!(who.join().unwrap(), json!({"state": "on", "name": "Ana", "user": "ana"}));
    });
    p.show(None);
    let (_, v) = read(&mut f);
    assert!(v["args"]["activity"].is_null());
    write(&mut f, 1, json!({"nonce": v["nonce"]}));
}

#[test]
fn without_discord_it_says_so() {
    let p = Presence::with("123", &format!(r"\\.\pipe\mp-nadie-{}-", std::process::id()), Timing::default());
    assert_eq!(p.who(), json!({"state": "missing"}));
}
