use super::*;
use mp_sources::http::{Fake, FakeHttp};

const AT: &str = "https://amigos.prueba";
const ANA: &str =
    r#"{"me":{"code":"K7M2P","name":"Ana"},"friends":[{"code":"B4R7T","name":"Berto","at":5}],"received":[],"sent":[]}"#;

struct Room(PathBuf);
impl Room {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("mp-amigos-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn file(&self) -> PathBuf {
        self.0.join("amigos.json")
    }
    fn open(&self, http: &Arc<FakeHttp>) -> Friends {
        Friends::open(AT, http.clone(), self.file())
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn ok(s: &str) -> Fake {
    Fake::Reply(200, s.into())
}
fn ana() -> Ask {
    Ask::Create { name: "Ana".into() }
}
fn secret(r: &Room) -> String {
    serde_json::from_slice::<Saved>(&fs::read(r.file()).unwrap()).unwrap().secret
}

#[test]
fn without_a_service_there_is_nothing() {
    let (r, h) = (Room::new("nada"), Arc::new(FakeHttp::default()));
    for bad in ["", "http://amigos.prueba", "ftp://x"] {
        assert!(Friends::open(bad, h.clone(), r.file()).answer(ana()).unwrap().is_null());
    }
    assert!(!r.file().exists());
}

#[test]
fn a_profile_survives_a_lost_answer_and_a_restart() {
    let (r, h) = (Room::new("crear"), Arc::new(FakeHttp::default().on("/v1/create", Fake::Fail(ErrorKind::Transient))));
    assert!(r.open(&h).answer(ana()).is_err());
    let first = secret(&r);
    assert_eq!(first.len(), 64);
    // Otra vez, tras reiniciar: la misma clave, así el servicio devuelve el mismo perfil.
    h.set("/v1/create", ok(ANA));
    let f = r.open(&h);
    assert_eq!(f.answer(ana()).unwrap()["me"]["code"], "K7M2P");
    assert_eq!(secret(&r), first);
    // Sin red se sigue viendo lo último.
    let off = r.open(&Arc::new(FakeHttp::default()));
    assert_eq!(off.answer(Ask::State).unwrap()["friends"][0]["name"], "Berto");
    assert_eq!(off.answer(Ask::Refresh).unwrap_err().kind, ErrorKind::Offline);
    assert_eq!(off.answer(Ask::State).unwrap()["friends"][0]["name"], "Berto");
}

#[test]
fn the_key_only_goes_to_its_service() {
    let (r, h) = (Room::new("otro"), Arc::new(FakeHttp::default().on("/v1/create", ok(ANA))));
    r.open(&h).answer(ana()).unwrap();
    let other = Friends::open("https://otro.prueba", h, r.file());
    assert!(other.answer(Ask::State).unwrap()["me"].is_null());
    assert_eq!(other.answer(Ask::Refresh).unwrap_err().message, "todavía no tienes perfil");
}

#[test]
fn refusals_are_told_as_they_come() {
    let (r, h) = (Room::new("no"), Arc::new(FakeHttp::default().on("/v1/create", ok(ANA))));
    let f = r.open(&h);
    f.answer(ana()).unwrap();
    let find = || f.answer(Ask::Find { code: "ZZZZ9".into() }).unwrap_err();
    h.set("/v1/find", Fake::Reply(404, r#"{"error":"nobody","message":"no hay nadie"}"#.into()));
    assert_eq!(find(), SourceError::new(ErrorKind::Unavailable, "no hay nadie"));
    h.set("/v1/find", Fake::Reply(429, r#"{"error":"slow","message":"espera"}"#.into()));
    assert_eq!(find().kind, ErrorKind::RateLimited);
    h.set("/v1/find", Fake::Reply(502, "<html>secreto</html>".into()));
    assert!(find().kind == ErrorKind::Transient && !find().message.contains("html"));
    // Una respuesta rota no pisa lo que se sabía.
    h.set("/v1/state", ok("{}x"));
    assert!(f.answer(Ask::Refresh).is_err());
    assert_eq!(f.answer(Ask::State).unwrap()["me"]["name"], "Ana");
}

#[test]
fn a_profile_erased_elsewhere_is_gone_but_keeps_its_key() {
    let (r, h) = (Room::new("ido"), Arc::new(FakeHttp::default().on("/v1/create", ok(ANA))));
    let f = r.open(&h);
    f.answer(ana()).unwrap();
    let key = secret(&r);
    h.set("/v1/state", Fake::Reply(401, r#"{"error":"unknown","message":"ya no existe"}"#.into()));
    assert!(f.answer(Ask::Refresh).is_err());
    assert_eq!(f.answer(Ask::State).unwrap(), json!(View::default()));
    assert_eq!(secret(&r), key);
}

#[test]
fn erasing_leaves_nothing_and_only_if_the_service_agrees() {
    let (r, h) = (Room::new("borrar"), Arc::new(FakeHttp::default().on("/v1/create", ok(ANA))));
    let f = r.open(&h);
    f.answer(ana()).unwrap();
    assert!(f.answer(Ask::Erase).is_err());
    assert!(r.file().exists());
    h.set("/v1/erase", ok("{}"));
    assert_eq!(f.answer(Ask::Erase).unwrap(), json!(View::default()));
    assert!(!r.file().exists());
    assert_eq!(f.answer(Ask::Refresh).unwrap_err().message, "todavía no tienes perfil");
}
