//! Un servicio de mentira que corta, calla y dice que no. Sin internet ni sonido.

use mp_engine::{App, Command, Paths};
use mp_friends::{Ask as F, Friends};
use mp_jam::{Ask, Jams, Phase};
use mp_sources::http::RealHttp;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex, OnceLock,
        mpsc::{Receiver, Sender, channel},
    },
    thread::sleep,
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket, accept_hdr, handshake::server};

type Said = Arc<Mutex<Vec<Value>>>;

/// Contesta a crear el perfil y entrega cada conexión de jam, con lo que se pedía en la dirección.
fn service() -> (String, Receiver<(String, WebSocket<TcpStream>)>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}", l.local_addr().unwrap());
    let (tx, rx): (Sender<(String, WebSocket<TcpStream>)>, _) = channel();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut head = [0; 4];
            s.peek(&mut head).unwrap();
            if &head == b"POST" {
                // Cabecera y cuerpo pueden llegar por separado.
                s.set_read_timeout(Some(Duration::from_millis(150))).unwrap();
                while s.read(&mut [0; 4096]).is_ok_and(|n| n > 0) {}
                let b = r#"{"me":{"code":"AAAA2","name":"Ana"},"friends":[],"received":[],"sent":[]}"#;
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
                continue;
            }
            let mut path = String::new();
            #[allow(clippy::result_large_err)]
            let look = |r: &server::Request, a: server::Response| {
                assert!(r.headers()["Authorization"].to_str().unwrap().starts_with("Bearer "));
                path = r.uri().to_string();
                Ok(a)
            };
            if let Ok(ws) = accept_hdr(s, look) {
                let _ = tx.send((path, ws));
            }
        }
    });
    (at, rx)
}
fn say(ws: &mut WebSocket<TcpStream>, v: Value) {
    ws.send(Message::text(v.to_string())).unwrap();
}
fn welcome(ws: &mut WebSocket<TcpStream>) {
    say(ws, json!({ "t": "hello", "id": "0123456789abcdef0123456789abcdef", "me": "AAAA2", "time": 1e12 }));
    say(ws, json!({ "t": "queue", "items": [] }));
    say(ws, json!({ "t": "now", "uid": null, "ms": 0, "at": 0, "on": false, "hold": false, "done": true, "time": 1e12 }));
    say(
        ws,
        json!({ "t": "people", "host": "AAAA2", "open": true, "people": [{ "code": "AAAA2", "name": "Ana", "here": true }] }),
    );
}
/// Lo siguiente que manda la app, sin contar las preguntas por la hora.
fn next(ws: &mut WebSocket<TcpStream>) -> Value {
    loop {
        if let Message::Text(t) = ws.read().unwrap() {
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["t"] != "ping" {
                return v;
            }
        }
    }
}
fn until(what: &str, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(8), "no llega: {what}");
        sleep(Duration::from_millis(10));
    }
}

struct Me {
    app: Arc<OnceLock<App>>,
    jam: Jams,
    said: Said,
    calls: Receiver<(String, WebSocket<TcpStream>)>,
}
fn me(name: &str) -> Me {
    let (at, calls) = service();
    let d = std::env::temp_dir().join(format!("mp-jam-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let app: Arc<OnceLock<App>> = Arc::default();
    let p = Paths { data: d.clone(), tools: d.join("x"), no_update: true, silent: true, ..Paths::default() };
    let _ = app.set(App::open(&p, |_| {}).unwrap());
    let friends: Arc<OnceLock<Friends>> = Arc::default();
    let _ = friends.set(Friends::open(&at, Arc::new(RealHttp::default()), d.join("amigos.json")));
    friends.get().unwrap().answer(F::Create { name: "Ana".into() }).unwrap();
    let said = Said::default();
    let s = said.clone();
    let jam = Jams::new(app.clone(), friends, move |e| s.lock().unwrap().push(e));
    Me { app, jam, said, calls }
}
impl Me {
    fn enter(&self, ask: Ask) -> (String, WebSocket<TcpStream>) {
        let j = self.jam.clone();
        let t = std::thread::spawn(move || j.answer(ask));
        let (path, mut ws) = self.calls.recv_timeout(Duration::from_secs(5)).unwrap();
        welcome(&mut ws);
        assert_eq!(t.join().unwrap().unwrap().phase, Phase::On);
        (path, ws)
    }
    fn heard(&self, kind: &str) -> bool {
        self.said.lock().unwrap().iter().any(|e| e["type"] == kind)
    }
}

#[test]
fn a_cut_is_mended_by_itself() {
    let m = me("corte");
    let (path, ws) = m.enter(Ask::Join { code: "Berto#BBBB3".into() });
    assert_eq!(path, "/v1/jam?of=BBBB3");
    drop(ws);
    until("que se note", || m.jam.view().phase == Phase::Lost);
    let e = m.app.get().unwrap().order(Command::Pause).unwrap_err();
    assert!(e.message.contains("volviendo"), "{e}");
    let (path, mut ws) = m.calls.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(path, "/v1/jam?id=0123456789abcdef0123456789abcdef");
    welcome(&mut ws);
    until("que vuelva", || m.jam.view().phase == Phase::On);
    m.app.get().unwrap().order(Command::Seek(5)).unwrap();
    assert_eq!(next(&mut ws), json!({ "t": "seek", "ms": 5 }));
    // Mientras se estaba fuera, ha terminado.
    drop(ws);
    let (_, mut ws) = m.calls.recv_timeout(Duration::from_secs(5)).unwrap();
    say(&mut ws, json!({ "t": "bye", "error": "over", "message": "esa jam ya ha terminado" }));
    until("el adiós", || m.heard("bye") && m.jam.view().phase == Phase::Off);
    // La app vuelve a mandar en lo suyo.
    m.app.get().unwrap().order(Command::Pause).unwrap();
}

#[test]
fn a_no_is_told_and_nothing_changes() {
    let m = me("no");
    let j = m.jam.clone();
    let t = std::thread::spawn(move || j.answer(Ask::Join { code: "BBBB3".into() }));
    let (_, mut ws) = m.calls.recv_timeout(Duration::from_secs(5)).unwrap();
    say(&mut ws, json!({ "t": "bye", "error": "stranger", "message": "solo puedes entrar en las jams de tus amigos" }));
    assert!(t.join().unwrap().unwrap_err().message.starts_with("solo puedes"));
    assert_eq!(m.jam.view().phase, Phase::Off);
    assert!(!m.heard("bye"), "ya se ha contestado a quien lo pidió");
    // Se corta sin decir nada.
    let j = m.jam.clone();
    let t = std::thread::spawn(move || j.answer(Ask::Open));
    drop(m.calls.recv_timeout(Duration::from_secs(5)).unwrap());
    assert!(t.join().unwrap().is_err());
    until("que quede libre", || m.jam.view().phase == Phase::Off);
}

#[test]
fn leaving_says_goodbye_even_while_cut() {
    let m = me("salir");
    let (path, mut ws) = m.enter(Ask::Open);
    assert_eq!(path, "/v1/jam?of=AAAA2");
    // Lo raro o lo nuevo no rompe nada.
    for v in [json!({ "t": "mañana" }), json!({ "t": "now" }), json!([]), json!({ "t": "queue", "items": 3 })] {
        say(&mut ws, v);
    }
    let j = m.jam.clone();
    let t = std::thread::spawn(move || j.answer(Ask::Leave));
    assert_eq!(next(&mut ws)["t"], "leave");
    assert_eq!(t.join().unwrap().unwrap().phase, Phase::Off);
    drop(ws);
    let (_, ws) = m.enter(Ask::Open);
    drop(ws);
    until("que se note", || m.jam.view().phase == Phase::Lost);
    m.jam.leave();
    assert_eq!(m.jam.view().phase, Phase::Off);
}
