use super::*;
use mp_sources::http::{Fake, FakeHttp, Response};
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};
use std::sync::mpsc::{Receiver, channel};

/// Clave de usar y tirar.
struct Author(EcdsaKeyPair);
impl Author {
    fn new() -> Self {
        let (rng, kind) = (SystemRandom::new(), &ECDSA_P256_SHA256_FIXED_SIGNING);
        let doc = EcdsaKeyPair::generate_pkcs8(kind, &rng).unwrap();
        Self(EcdsaKeyPair::from_pkcs8(kind, doc.as_ref(), &rng).unwrap())
    }
    fn key(&self) -> Key {
        self.0.public_key().as_ref()[1..].try_into().unwrap()
    }
    fn sign(&self, data: &[u8]) -> Vec<u8> {
        self.0.sign(&SystemRandom::new(), data).unwrap().as_ref().to_vec()
    }
}

fn card(version: &str, data: &[u8]) -> Vec<u8> {
    let sha: String = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
    serde_json::json!({ "version": version, "size": data.len(), "sha256": sha, "futuro": 1 }).to_string().into_bytes()
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp-update-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// Lo publicado, con las mismas direcciones que GitHub.
fn github(a: &Author, version: &str, promised: &[u8], served: &[u8]) -> FakeHttp {
    let text = card(version, promised);
    let sig = a.sign(&text);
    FakeHttp::default()
        .on("/latest/download/fastify.json.sig", Fake::Reply(200, sig))
        .on("/latest/download/fastify.json", Fake::Reply(200, text))
        .on(&format!("/download/v{version}/Fastify-Setup.exe"), Fake::Reply(200, served.to_vec()))
}

fn start(a: &Author, d: &Path, installed: bool, auto: bool, http: impl Http + 'static) -> (Updater, Receiver<Status>) {
    let mut o = Order::new("https://x/releases", Some(a.key()), d.join("obra"), "0.2.0", installed);
    (o.first, o.after_error) = (Duration::from_millis(5), Duration::from_secs(60));
    let (tx, rx) = channel();
    let u = Updater::start(o, Arc::new(http), move || auto, move |s| drop(tx.send(s.clone())));
    (u, rx)
}
fn until(rx: &Receiver<Status>, p: Phase) -> Status {
    loop {
        let s = rx.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| panic!("no llega a {p:?}"));
        if s.phase == p {
            return s;
        }
        assert!(s.phase != Phase::Error, "{}", s.message);
    }
}

#[test]
fn versions_are_numbers_and_the_key_is_whole() {
    assert!(version("0.10.0") > version("0.9.12") && version("1.0.0") > version("0.99.99"));
    for bad in ["", "1.2", "1.2.3.4", "1.2.x", "1.2.+3", "1.2.3/../x", " 1.2.3"] {
        assert_eq!(version(bad), None, "{bad}");
    }
    assert_eq!(key(&format!(" {}\r\n", "0a".repeat(64))), Some([10; 64]));
    assert!(key("").is_none() && key(&"zz".repeat(64)).is_none() && key(&"0a".repeat(63)).is_none());
}

#[test]
fn only_what_the_author_signed_is_believed() {
    let (a, other) = (Author::new(), Author::new());
    let text = card("0.3.0", b"x");
    let sig = a.sign(&text);
    let r = Release::read(&text, &sig, &a.key()).unwrap();
    assert!(r.newer_than("0.2.9") && !r.newer_than("0.3.0") && !r.newer_than("0.4.0") && !r.newer_than("?"));
    assert!(Release::read(&text, &sig, &other.key()).is_err());
    assert!(Release::read(&card("9.0.0", b"x"), &sig, &a.key()).is_err());
    assert!(Release::read(&text, &sig[..63], &a.key()).is_err() && Release::read(&text, &[], &a.key()).is_err());
    let bad = card("1.0.0/..", b"x");
    assert!(Release::read(&bad, &a.sign(&bad), &a.key()).is_err(), "firmada, pero no es una versión");
}

#[test]
fn a_new_version_is_downloaded_and_checked() {
    let (a, d) = (Author::new(), folder("nueva"));
    let (u, rx) = start(&a, &d, true, true, github(&a, "0.3.0", b"nuevo", b"nuevo"));
    let s = until(&rx, Phase::Ready);
    assert_eq!((s.version.as_str(), s.done, s.total), ("0.3.0", 5, 5));
    assert_eq!(fs::read(d.join("obra/Fastify-Setup.exe")).unwrap(), b"nuevo");
    assert!(u.may_install_alone() && u.0.checked_setup(&u.status()).is_ok());
    // Lo cambian después de comprobarlo: no se ejecuta.
    fs::write(d.join("obra/Fastify-Setup.exe"), b"malo!").unwrap();
    assert!(u.install(true).unwrap_err().contains("ha cambiado"));
    assert_eq!(u.status().phase, Phase::Error);
    fs::write(d.join("obra/intentos.txt"), "0.3.0 2").unwrap();
    assert_eq!((tries(&d.join("obra"), "0.3.0"), tries(&d.join("obra"), "0.4.0")), (2, 0));
    drop(u);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_wrong_download_is_thrown_away() {
    for (served, why) in [(&b"falso"[..], "no coincide"), (b"demasiado grande", "más grande"), (b"", "se corta")] {
        let (a, d) = (Author::new(), folder(&format!("mala-{}", served.len())));
        let (_u, rx) = start(&a, &d, true, true, github(&a, "0.3.0", b"nuevo", served));
        let s = rx.iter().find(|s| s.phase == Phase::Error).unwrap();
        assert!(s.message.contains(why), "{}", s.message);
        fs::remove_dir_all(d).unwrap();
    }
}

/// Entrega de dos en dos bytes y corta.
struct Cut(Vec<u8>, FakeHttp, Mutex<Vec<String>>);
impl Http for Cut {
    fn open(&self, r: &Request) -> Result<Response, SourceError> {
        if !r.url.contains("Setup") {
            return self.1.open(r);
        }
        let range = r.headers.iter().find(|h| h.0 == "Range").map(|h| h.1.clone()).unwrap_or_default();
        let from: usize = range.trim_start_matches("bytes=").trim_end_matches('-').parse().unwrap_or(0);
        self.2.lock().unwrap().push(range);
        let body = self.0[from..(from + 2).min(self.0.len())].to_vec();
        Ok(Response { status: if from > 0 { 206 } else { 200 }, headers: vec![], body: Box::new(std::io::Cursor::new(body)) })
    }
}

#[test]
fn a_cut_download_goes_on_where_it_was() {
    let (a, d) = (Author::new(), folder("corte"));
    let net = Cut(b"nuevo".to_vec(), github(&a, "0.3.0", b"nuevo", b""), Mutex::default());
    let (_u, rx) = start(&a, &d, true, true, net);
    until(&rx, Phase::Ready);
    assert_eq!(fs::read(d.join("obra/Fastify-Setup.exe")).unwrap(), b"nuevo");
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn it_respects_who_does_not_want_them_and_who_has_the_project() {
    let (a, d) = (Author::new(), folder("quien"));
    let (u, rx) = start(&a, &d, true, false, github(&a, "0.3.0", b"n", b"n"));
    assert!(rx.recv_timeout(Duration::from_millis(80)).is_err(), "apagadas: ni se pregunta");
    u.check_now();
    until(&rx, Phase::Ready);
    assert!(!u.may_install_alone());
    drop(u);
    // Compilada desde el proyecto: avisa y no baja nada.
    let (_u, rx) = start(&a, &d.join("otra"), false, true, github(&a, "0.3.0", b"n", b"n"));
    assert_eq!(until(&rx, Phase::Manual).version, "0.3.0");
    assert!(!d.join("otra").exists());
    // La que ya está puesta limpia lo que dejó.
    let (_u, rx) = start(&a, &d, true, true, github(&a, "0.2.0", b"n", b"n"));
    until(&rx, Phase::Current);
    assert!(!d.join("obra").exists());
    // Sin nada publicado, o sin clave.
    let (_u, rx) = start(&a, &d, true, true, FakeHttp::default().on("fastify.json", Fake::Reply(404, vec![])));
    assert!(rx.iter().find(|s| s.phase == Phase::Error).unwrap().message.contains("ninguna versión"));
    let o = Order::new("https://x", None, d.join("obra"), "0.2.0", true);
    let u = Updater::start(o, Arc::new(FakeHttp::default()), || true, |_| panic!("sin clave no hace nada"));
    u.check_now();
    assert_eq!(u.status().phase, Phase::Off);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn on_the_phone_it_waits_for_wifi_and_the_system_installs() {
    let (a, d) = (Author::new(), folder("movil"));
    let text = card("0.3.0", b"nuevo");
    let net = FakeHttp::default()
        .on("/latest/download/fastify-android.json.sig", Fake::Reply(200, a.sign(&text)))
        .on("/latest/download/fastify-android.json", Fake::Reply(200, text))
        .on("/download/v0.3.0/Fastify-Android.apk", Fake::Reply(200, b"nuevo".to_vec()));
    let mut o = Order::new("https://x/releases", Some(a.key()), d.join("obra"), "0.2.0", true);
    (o.first, o.after_error) = (Duration::from_millis(5), Duration::from_secs(60));
    (o.names, o.free) = (ANDROID, Box::new(|| false));
    let (tx, rx) = channel();
    let u = Updater::start(o, Arc::new(net), || true, move |s| drop(tx.send(s.clone())));
    let s = until(&rx, Phase::Waiting);
    assert_eq!((s.version.as_str(), s.total), ("0.3.0", 5));
    assert!(!d.join("obra/Fastify-Android.apk").exists(), "con datos no se baja sola");
    u.check_now();
    until(&rx, Phase::Ready);
    // Se dice que no, y sigue ahí.
    let file = u.checked().unwrap();
    assert_eq!((fs::read(&file).unwrap().as_slice(), u.status().phase), (&b"nuevo"[..], Phase::Installing));
    u.not_installed("");
    assert_eq!(u.status().phase, Phase::Ready);
    fs::write(&file, b"malo!").unwrap();
    assert!(u.checked().unwrap_err().contains("ha cambiado"));
    drop(u);
    fs::remove_dir_all(d).unwrap();
}
