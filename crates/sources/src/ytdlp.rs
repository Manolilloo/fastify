//! yt-dlp como programa aparte: abre un vídeo y devuelve su enlace de audio.
//! Es la pieza que más se rompe, así que se puede actualizar sin sacar versión nueva de la app.

use crate::{
    Playable, Resolver,
    http::{Http, Request, fetch},
};
use mp_core::{ErrorKind, SourceError};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const RELEASES: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/";
const ASSET: &str = "yt-dlp_win.zip";
const CURRENT: &str = "actual.txt";

pub struct YtDlp {
    /// Carpeta donde viven las versiones descargadas por la app.
    managed: PathBuf,
    /// Copias de reserva, por orden: la que acompaña a la app y, en desarrollo, la del sistema.
    fallbacks: Vec<PathBuf>,
    timeout: Duration,
    /// Una actualización a la vez.
    updating: Mutex<()>,
    /// Preguntar la versión arranca el programa entero: basta con una vez por ejecutable.
    version: Mutex<Option<(PathBuf, String)>>,
}

impl YtDlp {
    pub fn new(managed: impl Into<PathBuf>, fallbacks: Vec<PathBuf>) -> Self {
        Self {
            managed: managed.into(),
            fallbacks,
            timeout: Duration::from_secs(25),
            updating: Mutex::default(),
            version: Mutex::default(),
        }
    }

    /// Ejecutable que se usaría ahora mismo.
    pub fn exe(&self) -> Result<PathBuf, SourceError> {
        let own = fs::read_to_string(self.managed.join(CURRENT)).ok().map(|v| self.managed.join(v.trim()).join("yt-dlp.exe"));
        own.into_iter()
            .chain(self.fallbacks.iter().cloned())
            .find(|p| p.is_file())
            .ok_or_else(|| SourceError::new(ErrorKind::Missing, "no se encuentra yt-dlp"))
    }

    pub fn version(&self) -> Result<String, SourceError> {
        let exe = self.exe()?;
        let mut known = self.version.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, v)) = known.as_ref().filter(|k| k.0 == exe) {
            return Ok(v.clone());
        }
        let v = run_version(&exe)?;
        *known = Some((exe, v.clone()));
        Ok(v)
    }

    fn extract(&self, exe: &Path, id: &str, format: &str, with_js: bool) -> Result<Playable, SourceError> {
        let mut c = Command::new(exe);
        c.args(["--ignore-config", "--no-playlist", "--no-progress", "--no-update", "--color", "never", "--encoding", "utf-8"])
            .args(["--socket-timeout", "10", "--retries", "1", "--extractor-retries", "1"])
            .args(["-f", format, "-j"]);
        if !with_js {
            // Sin motor de JavaScript abre en 2,3 s en vez de 3,6 y no obliga a instalar Deno.
            c.arg("--no-js-runtimes");
        }
        if fs::create_dir_all(&self.managed).is_ok() {
            c.arg("--cache-dir").arg(self.managed.join("cache"));
        }
        c.arg("--").arg(format!("https://music.youtube.com/watch?v={id}"));
        let out = run(c, self.timeout)?;
        if !out.ok {
            return Err(classify(&out.stderr));
        }
        parse(&out.stdout)
    }

    /// Descarga la última versión oficial, comprueba su huella y que arranca, y solo entonces la usa.
    /// Devuelve la versión nueva, o `None` si ya estaba al día.
    pub fn update(&self, http: &dyn Http) -> Result<Option<String>, SourceError> {
        let _one = self.updating.lock().unwrap_or_else(|e| e.into_inner());
        let sums = fetch(http, &Request::get(format!("{RELEASES}SHA2-256SUMS")).header("User-Agent", "musicplayer"))?;
        let sums = String::from_utf8_lossy(&sums).into_owned();
        let want = sums
            .lines()
            .filter_map(|l| l.split_once(' '))
            .find(|(_, n)| n.trim().trim_start_matches('*') == ASSET)
            .map(|(h, _)| h.trim().to_lowercase())
            .ok_or_else(|| SourceError::new(ErrorKind::Fatal, "la lista de huellas no incluye yt-dlp"))?;
        let folder = &want[..want.len().min(16)];
        if fs::read_to_string(self.managed.join(CURRENT)).is_ok_and(|v| v.trim() == folder)
            && self.managed.join(folder).join("yt-dlp.exe").is_file()
        {
            return Ok(None);
        }
        let zip = fetch(
            http,
            &Request::get(format!("{RELEASES}{ASSET}")).header("User-Agent", "musicplayer").timeout(Duration::from_secs(300)),
        )?;
        let got: String = Sha256::digest(&zip).iter().map(|b| format!("{b:02x}")).collect();
        if got != want {
            return Err(SourceError::new(ErrorKind::Fatal, "la huella de yt-dlp no coincide: no se instala"));
        }
        let io = |e: std::io::Error| SourceError::new(ErrorKind::Fatal, format!("no se puede guardar yt-dlp: {e}"));
        let tmp = self.managed.join(format!("{folder}.tmp"));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).map_err(io)?;
        let mut z =
            zip::ZipArchive::new(Cursor::new(zip)).map_err(|e| SourceError::new(ErrorKind::Fatal, format!("zip dañado: {e}")))?;
        z.extract(&tmp).map_err(|e| SourceError::new(ErrorKind::Fatal, format!("no se puede descomprimir yt-dlp: {e}")))?;
        let version = run_version(&tmp.join("yt-dlp.exe"));
        let version = match version {
            Ok(v) => v,
            Err(e) => {
                let _ = fs::remove_dir_all(&tmp);
                return Err(SourceError::new(ErrorKind::Fatal, format!("la versión nueva de yt-dlp no arranca: {e}")));
            }
        };
        let dest = self.managed.join(folder);
        let _ = fs::remove_dir_all(&dest);
        fs::rename(&tmp, &dest).map_err(io)?;
        let old = fs::read_to_string(self.managed.join(CURRENT)).ok();
        let mark = self.managed.join("actual.tmp");
        fs::write(&mark, folder).map_err(io)?;
        fs::rename(&mark, self.managed.join(CURRENT)).map_err(io)?;
        if let Some(old) = old.filter(|o| o.trim() != folder && !o.trim().is_empty()) {
            // Puede estar en uso: si no se deja borrar, no pasa nada.
            let _ = fs::remove_dir_all(self.managed.join(old.trim()));
        }
        Ok(Some(version))
    }
}

pub const AUDIO: &str = "bestaudio[acodec=opus]/bestaudio[acodec^=mp4a]/bestaudio";
/// Sin sonido y a 720 líneas como mucho: es lo que cabe en una tarjeta.
pub const PICTURE: &str = "bv[height<=720][vcodec^=vp9][protocol=https]/bv[height<=720][vcodec^=avc1][protocol=https]";

/// Lo mismo, pero da la imagen de un vídeo, muda.
pub struct Pictures(pub Arc<YtDlp>);
impl Resolver for Pictures {
    fn resolve(&self, id: &str) -> Result<Playable, SourceError> {
        self.0.open(id, PICTURE)
    }
}

impl Resolver for YtDlp {
    fn resolve(&self, id: &str) -> Result<Playable, SourceError> {
        self.open(id, AUDIO)
    }
    fn another(&self, id: &str, refused: u32) -> Result<Playable, SourceError> {
        // Si la vía rápida falla tanto, se prueba la completa: con Deno en el PC, yt-dlp entra por otro sitio.
        if refused < 3 { self.resolve(id) } else { self.extract(&self.exe()?, id, AUDIO, true) }
    }
}

impl YtDlp {
    fn open(&self, id: &str, format: &str) -> Result<Playable, SourceError> {
        if id.len() != 11 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(SourceError::new(ErrorKind::Unavailable, "identificador de vídeo no válido"));
        }
        let exe = self.exe()?;
        match self.extract(&exe, id, format, false) {
            // Por si YouTube deja de responder a la vía rápida: se prueba la completa, que usa Deno si está.
            Err(e) if e.kind == ErrorKind::Outdated => self.extract(&exe, id, format, true).map_err(|_| e),
            r => r,
        }
    }
}

struct Output {
    ok: bool,
    stdout: Vec<u8>,
    stderr: String,
}

fn run_version(exe: &Path) -> Result<String, SourceError> {
    let mut c = Command::new(exe);
    c.args(["--ignore-config", "--version"]);
    let o = run(c, Duration::from_secs(30))?;
    let v = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if o.ok && !v.is_empty() { Ok(v) } else { Err(SourceError::new(ErrorKind::Missing, "yt-dlp no responde")) }
}

fn run(mut c: Command, timeout: Duration) -> Result<Output, SourceError> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sin ventana de consola
    }
    let mut child = c
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| SourceError::new(ErrorKind::Missing, format!("no se puede abrir yt-dlp: {e}")))?;
    let reader = |mut r: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = r.read_to_end(&mut v);
            v
        })
    };
    let out = reader(Box::new(child.stdout.take().expect("stdout")));
    let err = reader(Box::new(child.stderr.take().expect("stderr")));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(SourceError::new(ErrorKind::Transient, "yt-dlp ha tardado demasiado"));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(e) => return Err(SourceError::new(ErrorKind::Transient, e.to_string())),
        }
    };
    let stderr = String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned();
    Ok(Output { ok: status.success(), stdout: out.join().unwrap_or_default(), stderr })
}

/// Traduce los mensajes de yt-dlp a algo que la app sepa tratar.
pub fn classify(stderr: &str) -> SourceError {
    let line = stderr.lines().rev().find(|l| l.contains("ERROR")).or_else(|| stderr.lines().last()).unwrap_or_default();
    // Sin el identificador del vídeo: «0GEoiLdCkUM» contiene «geo» y parecía un bloqueo por país.
    let text = line.split_once("[youtube] ").and_then(|(_, r)| r.split_once(": ")).map_or(line, |x| x.1);
    let low = text.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| low.contains(x));
    let (kind, msg) = if has(&[
        "getaddrinfo",
        "failed to resolve",
        "network is unreachable",
        "no address associated",
        "winerror 10051",
        "winerror 10061",
        "winerror 10065",
        "failed to establish a new connection",
    ]) {
        (ErrorKind::Offline, "sin conexión con YouTube")
    } else if has(&["not a bot", "429", "rate-limit", "rate limit", "too many requests"]) {
        (ErrorKind::RateLimited, "YouTube pide ir más despacio")
    } else if has(&["confirm your age", "age-restricted"]) {
        (ErrorKind::Unavailable, "vídeo con restricción de edad")
    } else if has(&[
        "not available in your country",
        "not made this video available",
        "blocked it in your country",
        "geo restrict",
        "geo-restrict",
    ]) {
        (ErrorKind::Unavailable, "bloqueado en este país")
    } else if has(&[
        "private video",
        "video unavailable",
        "video is unavailable",
        "video is not available",
        "has been removed",
        "no longer available",
        "terminated",
        "members-only",
        "join this channel",
        "premieres in",
        "live event will begin",
        "does not exist",
        "is drm protected",
        "requires payment",
    ]) {
        (ErrorKind::Unavailable, "ya no está disponible en YouTube")
    } else if has(&[
        "timed out",
        "timeout",
        "connection reset",
        "connection refused",
        "connection aborted",
        "remote end closed",
        "http error 5",
        "winerror 100",
        "ssl",
    ]) {
        (ErrorKind::Transient, "la conexión con YouTube ha fallado")
    } else if has(&[
        "unable to extract",
        "please report this issue",
        "requested format is not available",
        "nsig",
        "signature",
        "player response",
        "http error 403",
        "no video formats",
        "unsupported url",
    ]) {
        (ErrorKind::Outdated, "YouTube ha cambiado y yt-dlp necesita actualizarse")
    } else {
        (ErrorKind::Transient, "yt-dlp ha fallado")
    };
    let detail: String = line.trim_start_matches("ERROR:").trim().chars().take(160).collect();
    // El detalle, en inglés, solo cuando no se sabe bien qué ha pasado.
    let known = !(kind == ErrorKind::Outdated || msg == "yt-dlp ha fallado");
    SourceError::new(kind, if known || detail.is_empty() { msg.to_string() } else { format!("{msg} ({detail})") })
}

/// Lee la ficha de una canción tal como la da yt-dlp.
pub fn parse(stdout: &[u8]) -> Result<Playable, SourceError> {
    let v: Value = serde_json::from_slice(stdout)
        .map_err(|e| SourceError::new(ErrorKind::Outdated, format!("yt-dlp ha respondido algo ilegible: {e}")))?;
    let url = v["url"].as_str().filter(|u| u.starts_with("https://"));
    let url = url.ok_or_else(|| SourceError::new(ErrorKind::Outdated, "yt-dlp no ha dado un enlace de audio"))?;
    if v["is_live"].as_bool() == Some(true) {
        return Err(SourceError::new(ErrorKind::Unavailable, "es una emisión en directo"));
    }
    if v["protocol"].as_str().is_some_and(|p| !p.starts_with("http")) {
        return Err(SourceError::new(ErrorKind::Outdated, "YouTube solo ofrece este audio en trozos"));
    }
    let headers = v["http_headers"].as_object().into_iter().flatten();
    Ok(Playable {
        url: url.into(),
        headers: headers.filter(|(k, _)| *k == "User-Agent").filter_map(|(k, v)| Some((k.clone(), v.as_str()?.into()))).collect(),
        size: v["filesize"].as_u64(),
        duration_ms: v["duration"].as_f64().map(|d| (d * 1000.0) as u32),
        ext: v["ext"].as_str().unwrap_or("webm").into(),
        codec: v["acodec"].as_str().unwrap_or_default().into(),
        bitrate: v["abr"].as_f64().map(|b| b as u32),
        available_at: v["available_at"].as_f64().map(|t| t as u64),
    })
}

/// yt-dlp del sistema, solo para desarrollo.
pub fn find_in_path() -> Vec<PathBuf> {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).map(|d| d.join("yt-dlp.exe")).filter(|p| p.is_file()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{Fake, FakeHttp};
    use std::io::Write;

    #[test]
    fn video_id_is_not_part_of_the_reason() {
        let net = "Unable to download API page: ('Unable to connect to proxy', NewConnectionError(\"[WinError 10061]\"))";
        assert_eq!(classify(&format!("ERROR: [youtube] 0GEoiLdCkUM: {net}")).kind, ErrorKind::Offline);
        assert_eq!(classify("ERROR: [youtube] x429sslgeo1: Private video. Sign in").kind, ErrorKind::Unavailable);
        assert_eq!(
            classify("ERROR: [youtube] aaaaaaaaaaa: This video is not available from your location due to geo restriction").kind,
            ErrorKind::Unavailable
        );
    }

    #[test]
    fn messages() {
        // Textos reales de yt-dlp 2026.12.12, y los de red de urllib.
        for (m, k) in [
            (
                "ERROR: [youtube] x8VYWazR5mE: Sign in to confirm your age. Error code: 152 - 18. Use --cookies",
                ErrorKind::Unavailable,
            ),
            (
                "ERROR: [youtube] ZRtdQ81jPUQ: Sign in to confirm you're not a bot. Use --cookies-from-browser",
                ErrorKind::RateLimited,
            ),
            ("ERROR: [youtube] aaaaaaaaaaa: Video unavailable", ErrorKind::Unavailable),
            ("ERROR: [youtube] 04WuoQMhhx_: This video is unavailable", ErrorKind::Unavailable),
            ("ERROR: [youtube] a: Private video. Sign in if you've been granted access to this video", ErrorKind::Unavailable),
            ("ERROR: [youtube] a: Unable to download API page: [Errno 11001] getaddrinfo failed", ErrorKind::Offline),
            ("ERROR: unable to download video data: HTTP Error 403: Forbidden", ErrorKind::Outdated),
            ("ERROR: [youtube] a: Requested format is not available. Use --list-formats", ErrorKind::Outdated),
            ("ERROR: [youtube] a: The read operation timed out", ErrorKind::Transient),
            ("", ErrorKind::Transient),
        ] {
            assert_eq!(classify(m).kind, k, "{m}");
        }
    }

    #[test]
    fn warnings_do_not_hide_the_error() {
        let e = classify("WARNING: your version is old\nERROR: [youtube] a: Video unavailable\nWARNING: bye");
        assert_eq!(e.kind, ErrorKind::Unavailable);
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mp-ytdlp-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn missing_program() {
        let d = dir("missing");
        assert_eq!(YtDlp::new(&d, vec![]).resolve("ZRtdQ81jPUQ").unwrap_err().kind, ErrorKind::Missing);
        // Un archivo que no es un programa: tampoco debe colgarse ni entrar en pánico.
        let bad = d.join("yt-dlp.exe");
        fs::write(&bad, b"no soy un programa").unwrap();
        assert_eq!(YtDlp::new(&d, vec![bad]).resolve("ZRtdQ81jPUQ").unwrap_err().kind, ErrorKind::Missing);
    }

    #[test]
    fn version_is_asked_once_per_program() {
        let d = dir("version");
        let (a, b, runs) = (d.join("a.cmd"), d.join("b.cmd"), d.join("veces"));
        for (p, v) in [(&a, "1"), (&b, "2")] {
            fs::write(p, format!("@echo x>>\"{}\"\r\n@echo {v}\r\n", runs.display())).unwrap();
        }
        let y = YtDlp::new(&d, vec![a.clone(), b]);
        assert_eq!([y.version().unwrap(), y.version().unwrap()], ["1", "1"]);
        // Al cambiar de programa se vuelve a preguntar.
        fs::remove_file(a).unwrap();
        assert_eq!([y.version().unwrap(), y.version().unwrap()], ["2", "2"]);
        assert_eq!(fs::read_to_string(runs).unwrap().lines().count(), 2);
    }

    #[test]
    fn hostile_ids_never_reach_the_command_line() {
        let y = YtDlp::new(dir("ids"), vec![]);
        for id in ["", "--exec=calc", "abc", "ZRtdQ81jPUQ&x"] {
            assert_eq!(y.resolve(id).unwrap_err().kind, ErrorKind::Unavailable, "{id}");
        }
    }

    #[test]
    fn hung_program_is_stopped() {
        let d = dir("hung");
        // `ping` hace de programa que no termina: yt-dlp falso que tarda 20 s.
        let cmd = d.join("lento.cmd");
        fs::write(&cmd, "@ping -n 20 127.0.0.1 >nul\r\n").unwrap();
        let t = Instant::now();
        let mut c = Command::new(&cmd);
        c.arg("x");
        assert!(run(c, Duration::from_millis(400)).is_err());
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    fn zip_with(name: &str, body: &[u8]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(body).unwrap();
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn update_rejects_wrong_hash_and_broken_program() {
        let d = dir("update");
        let zip = zip_with("yt-dlp.exe", b"esto no arranca");
        let good: String = Sha256::digest(&zip).iter().map(|b| format!("{b:02x}")).collect();

        let y = YtDlp::new(&d, vec![]);
        let http = FakeHttp::default()
            .on("SHA2-256SUMS", Fake::Reply(200, format!("{}  yt-dlp_win.zip\n", "0".repeat(64)).into_bytes()))
            .on("yt-dlp_win.zip", Fake::Reply(200, zip));
        let e = y.update(&http).unwrap_err();
        assert!(e.message.contains("huella"), "{e}");

        // Huella buena pero programa que no arranca: se descarta y se queda el que hubiera.
        http.set("SHA2-256SUMS", Fake::Reply(200, format!("{good}  yt-dlp_win.zip\n").into_bytes()));
        let e = y.update(&http).unwrap_err();
        assert!(e.message.contains("no arranca"), "{e}");
        assert!(!d.join(CURRENT).exists());

        http.set("SHA2-256SUMS", Fake::Fail(ErrorKind::Offline));
        assert_eq!(y.update(&http).unwrap_err().kind, ErrorKind::Offline);
    }

    #[test]
    fn reads_a_real_answer() {
        let p = parse(br#"{"url":"https://rr1.example/videoplayback?x=1","protocol":"https","filesize":3508864,"duration":214,"ext":"webm","acodec":"opus","abr":124.3,"http_headers":{"User-Agent":"UA","Accept":"*/*"}}"#).unwrap();
        assert_eq!((p.size, p.duration_ms, p.bitrate), (Some(3508864), Some(214_000), Some(124)));
        assert_eq!(p.headers, vec![("User-Agent".to_string(), "UA".to_string())]);
        assert_eq!(parse(b"no json").unwrap_err().kind, ErrorKind::Outdated);
        assert_eq!(parse(br#"{"url":null}"#).unwrap_err().kind, ErrorKind::Outdated);
    }
}
