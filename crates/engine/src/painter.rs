//! Calcula de fondo el color de las portadas, de una en una y una sola vez.

use crate::{color, event::Event};
use mp_core::ErrorKind;
use mp_library::{Library, OWN_COVER, Song};
use mp_sources::http::{Http, Request, fetch};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
    time::{Duration, Instant},
};

const GAP: Duration = Duration::from_millis(100);
const RETRY: Duration = Duration::from_secs(10 * 60);

type Disk = Box<dyn Fn(i64) -> Option<Vec<u8>> + Send>;

/// Portada que falta por mirar: su dirección o, si no tiene, `song:<id>`; y la canción, si se sabe.
struct Job {
    key: String,
    song: Option<i64>,
}

pub struct Painter {
    lib: Arc<Library>,
    tx: Sender<Job>,
}

impl Painter {
    /// `disk`: portada guardada en el PC. `done`: ya está el color de esa canción.
    pub fn new(
        lib: Arc<Library>,
        http: Arc<dyn Http>,
        disk: Disk,
        emit: Arc<dyn Fn(Event) + Send + Sync>,
        done: Box<dyn Fn(i64) + Send>,
    ) -> Self {
        let (tx, rx) = channel::<Job>();
        let l = lib.clone();
        let _ = std::thread::Builder::new().name("colores".into()).spawn(move || {
            let mut failed: HashMap<String, Instant> = HashMap::new();
            let mut ready = HashMap::new();
            while let Ok(first) = rx.recv() {
                let mut next = Some(first);
                while let Some(j) = next.take().or_else(|| rx.try_recv().ok()) {
                    if failed.get(&j.key).is_some_and(|t| t.elapsed() < RETRY) || !matches!(l.color(&j.key), Ok(None)) {
                        continue;
                    }
                    match look(&*http, &disk, &j) {
                        Some(c) => {
                            if l.set_color(&j.key, &c).is_ok() {
                                j.song.iter().for_each(|s| done(*s));
                                ready.insert(j.key, c);
                            }
                        }
                        None => {
                            failed.insert(j.key, Instant::now());
                        }
                    }
                    // En tandas: la pantalla no se repinta con cada una.
                    if ready.len() >= 10 {
                        emit(Event::Colors { colors: std::mem::take(&mut ready) });
                    }
                }
                if !ready.is_empty() {
                    emit(Event::Colors { colors: std::mem::take(&mut ready) });
                }
            }
        });
        Self { lib, tx }
    }

    pub fn song(&self, s: &Song) {
        if s.color.is_none() {
            let key = s.cover.clone().unwrap_or_else(|| format!("song:{}", s.id));
            let _ = self.tx.send(Job { key, song: Some(s.id) });
        }
    }

    /// Los que ya se saben; los demás se apuntan y llegan luego.
    pub fn covers<'a>(&self, covers: impl IntoIterator<Item = &'a str>) -> HashMap<String, String> {
        let mut known = HashMap::new();
        for c in covers {
            match self.lib.color(c) {
                Ok(Some(color)) => {
                    known.insert(c.to_string(), color);
                }
                Ok(None) if c.starts_with(OWN_COVER) => {
                    let song = c[OWN_COVER.len()..].parse().ok();
                    let _ = self.tx.send(Job { key: c.into(), song });
                }
                Ok(None) if c.starts_with("https://") => {
                    let _ = self.tx.send(Job { key: c.into(), song: None });
                }
                _ => {}
            }
        }
        known
    }
}

/// `None`: ahora no se puede y conviene volver a probar.
fn look(http: &dyn Http, disk: &Disk, j: &Job) -> Option<String> {
    let known = |b: &[u8]| color::of_image(b).unwrap_or_else(|| color::NEUTRAL.into());
    if let Some(b) = j.song.and_then(disk) {
        return Some(known(&b));
    }
    if !j.key.starts_with("https://") {
        return Some(color::NEUTRAL.into());
    }
    std::thread::sleep(GAP);
    // Para un color basta una portada pequeña.
    let small = j.key.replace("=w544-h544-", "=w120-h120-");
    match fetch(http, &Request::get(small)) {
        Ok(b) => Some(known(&b)),
        Err(e) if e.kind == ErrorKind::Unavailable => Some(color::NEUTRAL.into()),
        Err(_) => None,
    }
}
