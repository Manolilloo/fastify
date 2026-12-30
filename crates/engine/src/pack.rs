//! Piezas grandes que solo se bajan si el usuario las pide: se comprueba su huella y, si se corta, se sigue por donde iba.

use mp_core::{ErrorKind, SourceError};
use mp_sources::http::{Http, Request, check_status};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

/// Cada petición se corta a los diez minutos y se sigue: así una conexión colgada no se queda para siempre.
const TURN: Duration = Duration::from_secs(600);
/// Intentos seguidos sin recibir nada.
const TRIES: u32 = 3;

#[derive(Clone, Debug, Deserialize)]
pub struct Piece {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

pub struct Pack {
    pub dir: PathBuf,
    /// De dónde: a esto se le añade el nombre de cada pieza.
    from: String,
    pieces: Vec<Piece>,
}

impl Pack {
    pub fn new(dir: PathBuf, from: String, pieces: Vec<Piece>) -> Self {
        Self { dir, from, pieces }
    }
    fn part(&self, p: &Piece) -> PathBuf {
        self.dir.join(format!("{}.parte", p.name))
    }
    fn has(&self, p: &Piece) -> bool {
        size(&self.dir.join(&p.name)) == p.size
    }
    pub fn ready(&self) -> bool {
        self.pieces.iter().all(|p| self.has(p))
    }
    pub fn total(&self) -> u64 {
        self.pieces.iter().map(|p| p.size).sum()
    }
    /// Lo que ya hay en el disco, contando lo que se quedó a medias.
    pub fn kept(&self) -> u64 {
        self.pieces.iter().map(|p| if self.has(p) { p.size } else { size(&self.part(p)).min(p.size) }).sum()
    }

    /// Cuánto es eso del total. El 100 se deja para cuando esté todo comprobado.
    pub fn percent(&self, got: u64) -> u8 {
        (got * 100 / self.total().max(1)).min(99) as u8
    }

    /// Baja lo que falte. `go` recibe lo que hay ya, y si contesta que no, se para sin perderlo.
    pub fn fetch(&self, http: &dyn Http, go: &mut dyn FnMut(u64) -> bool) -> Result<(), SourceError> {
        fs::create_dir_all(&self.dir).map_err(disk)?;
        for p in self.pieces.iter().filter(|p| !self.has(p)) {
            let others = self.kept() - size(&self.part(p)).min(p.size);
            self.one(p, http, &mut |n| go(others + n))?;
        }
        Ok(())
    }

    fn one(&self, p: &Piece, http: &dyn Http, go: &mut dyn FnMut(u64) -> bool) -> Result<(), SourceError> {
        let part = self.part(p);
        let mut hash = Sha256::new();
        let mut got = 0u64;
        if size(&part) <= p.size
            && let Ok(mut f) = fs::File::open(&part)
        {
            got = std::io::copy(&mut f, &mut hash).map_err(disk)?;
        }
        let mut out = fs::OpenOptions::new().create(true).write(true).truncate(got == 0).open(&part).map_err(disk)?;
        std::io::Seek::seek(&mut out, std::io::SeekFrom::Start(got)).map_err(disk)?;
        let mut some = vec![0u8; 256 << 10];
        let mut tries = 0;
        while got < p.size {
            let before = got;
            let turn = (|| {
                let mut r = Request::get(format!("{}{}", self.from, p.name)).timeout(TURN);
                if got > 0 {
                    r = r.header("Range", format!("bytes={got}-"));
                }
                let r = http.open(&r)?;
                check_status(r.status)?;
                if got > 0 && r.status != 206 {
                    // No sabe seguir: desde el principio.
                    (got, hash) = (0, Sha256::new());
                    out.set_len(0).and_then(|()| std::io::Seek::rewind(&mut out)).map_err(disk)?;
                }
                let mut body = r.body.take(p.size - got);
                loop {
                    let n = body.read(&mut some).map_err(|e| lost(format!("se ha cortado la descarga: {e}")))?;
                    if n == 0 {
                        return if got == p.size { Ok(true) } else { Err(lost("se ha cortado la descarga".into())) };
                    }
                    out.write_all(&some[..n]).map_err(disk)?;
                    hash.update(&some[..n]);
                    got += n as u64;
                    if !go(got) {
                        return Ok(false);
                    }
                    if got == p.size {
                        return Ok(true);
                    }
                }
            })();
            match turn {
                Ok(true) => {}
                Ok(false) => return Err(lost("descarga parada".into())),
                Err(e) if matches!(e.kind, ErrorKind::Transient | ErrorKind::Offline) => {
                    tries = if got > before { 0 } else { tries + 1 };
                    if tries >= TRIES || !go(got) {
                        return Err(e);
                    }
                    std::thread::sleep(Duration::from_millis(700));
                }
                Err(e) => return Err(e),
            }
        }
        out.sync_all().map_err(disk)?;
        drop(out);
        let sum: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if sum != p.sha256 {
            let _ = fs::remove_file(&part);
            return Err(SourceError::new(ErrorKind::Fatal, "lo descargado no es lo que se esperaba"));
        }
        fs::rename(&part, self.dir.join(&p.name)).map_err(disk)
    }

    /// Quita sus piezas del disco, y solo esas.
    pub fn remove(&self) -> Result<(), SourceError> {
        for f in self.pieces.iter().flat_map(|p| [self.dir.join(&p.name), self.part(p)]) {
            match fs::remove_file(&f) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(disk(e)),
                _ => {}
            }
        }
        // Solo si se ha quedado vacía.
        let _ = fs::remove_dir(&self.dir);
        Ok(())
    }
}

fn size(f: &Path) -> u64 {
    fs::metadata(f).map_or(0, |m| m.len())
}
fn disk(e: std::io::Error) -> SourceError {
    SourceError::new(ErrorKind::Fatal, format!("no se puede guardar: {e}"))
}
fn lost(m: String) -> SourceError {
    SourceError::new(ErrorKind::Transient, m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mp_sources::http::Response;
    use std::sync::Mutex;

    /// Un servidor que se corta cada `cut` bytes y que puede no saber seguir por la mitad.
    struct Server {
        data: Vec<u8>,
        cut: usize,
        resumes: bool,
        asked: Mutex<Vec<usize>>,
    }
    impl Http for Server {
        fn open(&self, r: &Request) -> Result<Response, SourceError> {
            let from = r.headers.iter().find(|h| h.0 == "Range").map_or(0, |h| h.1[6..h.1.len() - 1].parse().unwrap());
            self.asked.lock().unwrap().push(from);
            let start = if self.resumes { from } else { 0 };
            let end = (start + self.cut).min(self.data.len());
            let body = std::io::Cursor::new(self.data[start..end].to_vec());
            Ok(Response { status: if start > 0 { 206 } else { 200 }, headers: Vec::new(), body: Box::new(body) })
        }
    }
    fn setup(name: &str, cut: usize, resumes: bool) -> (Pack, Server) {
        let data: Vec<u8> = (0..900_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let sha256 = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        let dir = std::env::temp_dir().join(format!("fastify-piezas-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let piece = Piece { name: "a.bin".into(), size: data.len() as u64, sha256 };
        (Pack::new(dir, "http://x/".into(), vec![piece]), Server { data, cut, resumes, asked: Mutex::default() })
    }

    #[test]
    fn a_cut_download_goes_on_where_it_was() {
        let (p, s) = setup("corte", 400_000, true);
        // El usuario la para con la primera parte ya guardada.
        assert!(p.fetch(&s, &mut |n| n < 300_000).is_err());
        let kept = p.kept();
        assert!(kept >= 300_000 && !p.ready());
        let mut seen = Vec::new();
        p.fetch(&s, &mut |n| {
            seen.push(n);
            true
        })
        .unwrap();
        assert!(p.ready() && p.kept() == p.total() && seen.is_sorted() && seen[0] > kept);
        assert_eq!(s.asked.lock().unwrap()[1], kept as usize);
        assert_eq!(fs::read(p.dir.join("a.bin")).unwrap(), s.data);
        // Lo que haya puesto otro en la carpeta no se toca.
        fs::write(p.dir.join("otra cosa"), "x").unwrap();
        p.remove().unwrap();
        assert!(p.kept() == 0 && p.dir.join("otra cosa").exists());
        fs::remove_dir_all(&p.dir).unwrap();
    }

    #[test]
    fn a_server_that_cannot_go_on_starts_again() {
        let (p, mut s) = setup("entero", 500_000, false);
        assert!(p.fetch(&s, &mut |_| true).is_err(), "siempre se corta en el mismo sitio");
        s.cut = usize::MAX;
        p.fetch(&s, &mut |_| true).unwrap();
        assert!(p.ready());
        p.remove().unwrap();
        assert!(!p.dir.exists());
    }

    #[test]
    fn what_is_not_expected_does_not_stay() {
        let (p, mut s) = setup("huella", usize::MAX, true);
        s.data[1000] ^= 1;
        assert!(p.fetch(&s, &mut |_| true).is_err());
        assert_eq!(p.kept(), 0);
        p.remove().unwrap();
    }
}
