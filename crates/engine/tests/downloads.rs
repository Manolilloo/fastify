//! Descargas para escuchar sin conexión, con todo lo que puede salir mal.

mod common;
use common::*;
use mp_core::ErrorKind;
use mp_engine::{Event, Status, downloads::DownloadItem};
use mp_library::DownloadState::{self, Done, Failed, Queued};
use mp_sources::http::Fake;
use std::{fs, path::Path, sync::Arc, thread::sleep, time::Duration};

const CHUNK: usize = 512 << 10;

impl T {
    fn add(&self, ids: &[&str]) -> Vec<i64> {
        self.app.remember(&ids.iter().map(|i| track(i, &format!("Canción {i}"))).collect::<Vec<_>>()).unwrap()
    }
    fn items(&self) -> Vec<DownloadItem> {
        self.app.downloads().unwrap().items
    }
    fn states(&self) -> Vec<DownloadState> {
        self.items().iter().map(|i| i.state).collect()
    }
    fn all_done(&self, n: usize) {
        self.until("bajarlas todas", |_| self.states() == vec![Done; n]);
    }
    fn asked(&self) -> Vec<(String, usize)> {
        self.net.ranges.lock().unwrap().clone()
    }
    fn offline(&self, on: bool) {
        *self.net.offline.lock().unwrap() = on;
    }
    fn notice(&self, c: &str) -> bool {
        self.events.lock().unwrap().iter().any(|e| matches!(e, Event::Notice { code, .. } if *code == c))
    }
}
fn whole(d: &Path, id: &str) -> bool {
    fs::read(d.join("descargas").join(format!("{id}.audio"))).is_ok_and(|b| b == audio(0, SIZE))
}
fn files(d: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(d.join("descargas")).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
    v.sort();
    v
}

#[test]
fn downloaded_music_plays_without_network() {
    let d = dir("d-uso");
    let t = open(&d, Arc::default());
    let mut a = track("a", "Canción a");
    a.cover = Some("http://x/portada".into());
    let ids = t.app.remember(&[a, track("b", "Canción b")]).unwrap();
    let r = t.app.download(&ids, false).unwrap();
    assert_eq!((r.fits, r.added, r.already), (true, 2, 0));
    t.all_done(2);
    assert!(whole(&d, "a") && whole(&d, "b"));
    t.until("la portada", |a| a.file_cover(ids[0]).is_some_and(|c| c.1 == "image/png"));
    // Pedirla otra vez no baja nada.
    let n = t.asked().len();
    let r = t.app.download(&[ids[0], ids[0]], false).unwrap();
    assert_eq!((r.added, r.already), (0, 2));
    t.offline(true);
    let resolved = t.net.resolved.lock().unwrap().len();
    t.app.play(ids.clone(), Some(0));
    t.until("que suene", |a| a.player().status == Status::Playing);
    assert_eq!(t.player.log(), ["suena a.audio"]);
    assert!(t.app.player().song.unwrap().offline);
    assert_eq!((t.asked().len(), t.net.resolved.lock().unwrap().len()), (n, resolved), "nada por internet");
    // La siguiente también sale del disco.
    t.until("preparar", |_| t.player.prepared().is_some());
    t.player.end();
    t.until("la segunda", |_| t.player.log().last().unwrap() == "suena b.audio");
    // Vaciar la caché no toca las descargas; borrarlas, sí, y vuelve a depender de la red.
    t.app.clear_cache();
    assert!(whole(&d, "a"));
    t.app.delete_downloads(&ids).unwrap();
    assert!(files(&d).is_empty(), "{:?}", files(&d));
    assert!(!t.app.song(ids[0]).unwrap().unwrap().offline);
    assert_eq!(t.app.downloads().unwrap().used_bytes, 0);
}

#[test]
fn lyrics_come_with_the_download() {
    let t = open(&dir("d-letra"), Arc::default());
    // Texto inventado para la prueba.
    let one = serde_json::json!({
        "id": 7, "trackName": "Canción a", "artistName": "Artista de prueba", "albumName": "", "duration": 200.0,
        "instrumental": false, "plainLyrics": "x", "syncedLyrics": "[00:01.00]primera línea\n[00:05.00]segunda línea"
    });
    t.web.set("/api/get", Fake::Reply(200, one.to_string().into_bytes()));
    t.web.set("/api/search", Fake::Reply(200, format!("[{one}]").into_bytes()));
    let ids = t.add(&["a"]);
    t.app.download(&ids, false).unwrap();
    t.until("pedir la letra", |_| t.web.calls.load(std::sync::atomic::Ordering::SeqCst) > 0);
    sleep(Duration::from_millis(200));
    for u in ["/api/get", "/api/search"] {
        t.web.set(u, Fake::Fail(ErrorKind::Offline));
    }
    assert_eq!(t.app.lyrics(ids[0]).unwrap().lines.len(), 2, "se bajó sin haberla puesto nunca");
}

#[test]
fn network_drop_resumes_where_it_was() {
    let d = dir("d-red");
    let t = open(&d, Arc::default());
    *t.net.left.lock().unwrap() = Some(1);
    let ids = t.add(&["a"]);
    t.app.download(&ids, false).unwrap();
    t.until("quedarse sin red", |a| a.downloads().unwrap().problem.is_some_and(|p| p.kind == ErrorKind::Offline));
    let i = &t.items()[0];
    assert_eq!((i.state, i.bytes, i.size), (Queued, CHUNK as u64, Some(SIZE as u64)));
    assert_eq!(files(&d), ["a.part"], "a medias no cuenta como buena");
    assert!(!t.app.song(ids[0]).unwrap().unwrap().offline);
    *t.net.left.lock().unwrap() = None;
    t.offline(false);
    t.all_done(1);
    assert!(whole(&d, "a"));
    // El primer trozo no se ha pedido dos veces.
    assert_eq!(t.asked().iter().filter(|r| r.1 == 0).count(), 1);
    assert!(t.app.downloads().unwrap().problem.is_none());
}

#[test]
fn cut_in_the_middle_of_a_piece() {
    let d = dir("d-corte");
    let t = open(&d, Arc::default());
    *t.net.cut.lock().unwrap() = Some(1000);
    t.app.download(&t.add(&["a"]), false).unwrap();
    t.until("notar el corte", |a| a.downloads().unwrap().problem.is_some());
    *t.net.cut.lock().unwrap() = None;
    t.all_done(1);
    assert!(whole(&d, "a"));
}

#[test]
fn sudden_close_goes_on_after_opening() {
    let d = dir("d-cierre");
    let ids = {
        let t = open(&d, Arc::default());
        *t.net.left.lock().unwrap() = Some(1);
        let ids = t.add(&["a", "b"]);
        t.app.download(&ids, false).unwrap();
        t.until("un trozo", |_| t.items()[0].bytes > 0 && *t.net.offline.lock().unwrap());
        ids
    };
    // Tras un corte de luz el archivo puede traer basura detrás de lo apuntado, y sobrar trozos de otras.
    let part = d.join("descargas/a.part");
    let mut b = fs::read(&part).unwrap();
    b.extend([0; 5000]);
    fs::write(&part, b).unwrap();
    fs::write(d.join("descargas/perdida.part"), "x").unwrap();
    let t = open(&d, Arc::default());
    t.all_done(2);
    assert!(whole(&d, "a") && whole(&d, "b"));
    assert_eq!(t.asked()[0], ("a".into(), CHUNK), "sigue por donde iba");
    assert!(!files(&d).iter().any(|f| f.ends_with(".part")));
    assert!(t.app.song(ids[1]).unwrap().unwrap().offline);
}

#[test]
fn closed_between_finishing_and_writing_it_down() {
    let d = dir("d-justo");
    {
        let t = open(&d, Arc::default());
        t.app.pause_downloads(true).unwrap();
        t.app.download(&t.add(&["a"]), false).unwrap();
    }
    fs::write(d.join("descargas/a.audio"), audio(0, SIZE)).unwrap();
    let t = open(&d, Arc::default());
    sleep(Duration::from_millis(60));
    assert_eq!(t.states(), [Queued], "la pausa también sobrevive");
    t.app.pause_downloads(false).unwrap();
    t.all_done(1);
    assert!(t.asked().is_empty() && whole(&d, "a"));
}

#[test]
fn full_disk() {
    let d = dir("d-lleno");
    let t = open(&d, Arc::default());
    let ids = t.add(&["a"]);
    *t.net.free.lock().unwrap() = Some(1 << 30);
    let r = t.app.download(&ids, false).unwrap();
    assert_eq!((r.fits, r.added), (false, 0));
    assert!(r.estimated_bytes > 0 && t.items().is_empty());
    // Aunque se insista, nunca se llena del todo: espera a que haya sitio.
    assert_eq!(t.app.download(&ids, true).unwrap().added, 1);
    t.until("esperar sitio", |a| a.downloads().unwrap().problem.is_some_and(|p| p.kind == ErrorKind::NoSpace));
    assert_eq!((t.states(), t.items()[0].bytes), (vec![Queued], 0));
    *t.net.free.lock().unwrap() = Some(100 << 30);
    t.all_done(1);
    assert!(whole(&d, "a"));
}

#[test]
fn lost_or_damaged_files_are_fetched_again() {
    let d = dir("d-roto");
    let ids = {
        let t = open(&d, Arc::default());
        let ids = t.add(&["a", "b"]);
        t.app.download(&ids, false).unwrap();
        t.all_done(2);
        ids
    };
    // Una borrada a mano y otra cortada: se notan al abrir.
    fs::remove_file(d.join("descargas/a.audio")).unwrap();
    fs::write(d.join("descargas/b.audio"), "corta").unwrap();
    let t = open(&d, Arc::default());
    assert!(t.notice("download_lost"));
    t.all_done(2);
    assert!(whole(&d, "a") && whole(&d, "b"));
    // Borrada con la app abierta: suena por internet mientras vuelve.
    fs::remove_file(d.join("descargas/a.audio")).unwrap();
    t.app.play(vec![ids[0]], Some(0));
    t.until("que suene", |a| a.player().status == Status::Playing);
    assert_eq!(t.player.log(), ["suena a"]);
    t.until("recuperarla", |_| whole(&d, "a"));
}

#[test]
fn a_good_file_is_never_thrown_away() {
    let d = dir("d-bueno");
    let t = open(&d, Arc::default());
    let ids = t.add(&["a"]);
    t.app.download(&ids, false).unwrap();
    t.all_done(1);
    let fail = |n: usize| {
        t.app.play(vec![ids[0]], Some(0));
        t.until("la descarga", |_| t.player.log().len() == n && t.player.log()[n - 1] == "suena a.audio");
        t.player.fail("no hay salida de audio");
        t.until("seguir por internet", |_| t.player.log().len() == n + 1 && t.player.log()[n] == "suena a");
    };
    fail(1);
    assert!(whole(&d, "a") && t.states() == [Done] && !t.notice("download_lost"));
    // Mismo tamaño pero otro contenido: esa sí está dañada.
    fs::write(d.join("descargas/a.audio"), vec![0; SIZE]).unwrap();
    fail(3);
    assert!(t.notice("download_lost"));
    t.until("recuperarla", |_| whole(&d, "a"));
}

#[test]
fn pause_cancel_and_ask_again() {
    let d = dir("d-pausa");
    let t = open(&d, Arc::default());
    *t.net.drip.lock().unwrap() = Duration::from_millis(40);
    let ids = t.add(&["a", "b", "c"]);
    t.app.download(&ids, false).unwrap();
    t.until("empezar", |_| t.items()[0].bytes > 0);
    t.app.pause_downloads(true).unwrap();
    sleep(Duration::from_millis(100));
    let n = t.asked().len();
    sleep(Duration::from_millis(100));
    assert_eq!(t.asked().len(), n, "en pausa no pide nada");
    assert!(t.app.downloads().unwrap().paused);
    t.app.pause_downloads(false).unwrap();
    t.until("la primera", |_| t.states()[0] == Done);
    // Cancelar lo pendiente respeta lo ya descargado, aunque se pida por su nombre.
    t.app.cancel_downloads(None).unwrap();
    t.app.cancel_downloads(Some(&ids)).unwrap();
    sleep(Duration::from_millis(120));
    assert_eq!(t.states(), [Done]);
    assert_eq!(files(&d), ["a.audio"]);
    t.app.download(&ids, false).unwrap();
    t.all_done(3);
    assert!(whole(&d, "b") && whole(&d, "c"));
}

#[test]
fn one_that_cannot_be_does_not_stop_the_rest() {
    let d = dir("d-borrado");
    let t = open(&d, Arc::default());
    let ids = t.add(&["a", "b", "c"]);
    t.net.break_id("a", Some(ErrorKind::Unavailable));
    t.net.break_id("c", Some(ErrorKind::Unavailable));
    // «c» tiene otra subida igual; «a», no.
    *t.net.catalog.lock().unwrap() = vec![track("c2", "Canción c")];
    t.app.download(&ids, false).unwrap();
    t.until("acabar", |_| t.states() == [Failed, Done, Done]);
    assert!(t.items()[0].error.is_some() && whole(&d, "c2"));
    // Vuelve a estar: se reintenta al pedirla.
    t.net.break_id("a", None);
    assert_eq!(t.app.download(&ids, false).unwrap().added, 1);
    t.all_done(3);
}

#[test]
fn what_is_already_in_the_cache_is_not_asked_again() {
    let d = dir("d-cache");
    let t = open(&d, Arc::default());
    let ids = t.add(&["a"]);
    t.app.play(ids.clone(), Some(0));
    t.until("bajarla entera", |_| {
        d.join("audio/a.audio").exists()
            || fs::read_dir(d.join("audio"))
                .unwrap()
                .flatten()
                .any(|e| e.metadata().is_ok_and(|m| m.len() == SIZE as u64) && !e.path().to_string_lossy().ends_with(".part"))
    });
    let n = t.asked().len();
    t.app.download(&ids, false).unwrap();
    t.all_done(1);
    assert_eq!(t.asked().len(), n);
    assert!(whole(&d, "a"));
}
