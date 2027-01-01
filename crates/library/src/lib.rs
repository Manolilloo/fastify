//! Biblioteca del usuario en SQLite: canciones, listas, me gusta, historial, letras y ajustes.

mod downloads;
pub mod files;
pub mod home;
mod imports;
mod loudness;
mod lyrics;
mod pages;
mod playlists;

pub use downloads::{Download, DownloadState};
pub use imports::{ImportProgress, PendingEntry, ReviewItem};
pub use lyrics::StoredLyrics;
pub use playlists::{Playlist, PlaylistEntry};

use mp_core::{AlbumRef, ArtistRef, ErrorKind, SourceError, SourceRef, Track, text::fold};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    fmt, fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MIGRATIONS: &[&str] = &[
    include_str!("schema.sql"),
    include_str!("downloads.sql"),
    include_str!("names.sql"),
    include_str!("home.sql"),
    include_str!("index.sql"),
    include_str!("pages.sql"),
    include_str!("heard.sql"),
    include_str!("fine.sql"),
    include_str!("loudness.sql"),
];
const BACKUPS: usize = 3;
const DAY: i64 = 86_400;

#[derive(Debug)]
pub struct DbError(pub String);

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "biblioteca: {}", self.0)
    }
}
impl std::error::Error for DbError {}
impl From<DbError> for SourceError {
    fn from(e: DbError) -> Self {
        Self::new(ErrorKind::Fatal, e.0)
    }
}
impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        Self(e.to_string())
    }
}
impl From<serde_json::Error> for DbError {
    fn from(e: serde_json::Error) -> Self {
        Self(e.to_string())
    }
}
pub type Result<T> = std::result::Result<T, DbError>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub id: i64,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration_ms: Option<u32>,
    pub isrc: Option<String>,
    pub cover: Option<String>,
    pub video: bool,
    pub liked: bool,
    pub saved: bool,
    /// De dónde se puede sacar, lo mejor primero: un archivo propio antes que internet.
    pub sources: Vec<SourceRef>,
    /// Ninguna fuente responde ya.
    pub unavailable: bool,
    /// Descargada: suena sin conexión.
    #[serde(default)]
    pub offline: bool,
    /// Color de su portada, legible sobre oscuro. `None`: aún no se ha calculado.
    #[serde(default)]
    pub color: Option<String>,
}

impl Song {
    pub fn artist_line(&self) -> String {
        self.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
    }
}

/// Qué ha pasado al abrir, por si hay que contárselo al usuario.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    Normal,
    /// Estaba dañada: se ha apartado y se ha vuelto a la última copia.
    Restored {
        damaged: PathBuf,
    },
    /// Estaba dañada y no había copia buena.
    Reset {
        damaged: PathBuf,
    },
}

pub struct Library {
    db: Mutex<Connection>,
    path: PathBuf,
}

pub(crate) fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

/// La portada que va dentro de un archivo se da por su número de canción: la app la sirve ahí, sin enseñar rutas del disco.
pub const OWN_COVER: &str = "http://cover.localhost/";
macro_rules! cover {
    ($r:literal) => {
        concat!("CASE WHEN ", $r, ".cover LIKE 'archivo:%' THEN 'http://cover.localhost/' || ", $r, ".id ELSE ", $r, ".cover END")
    };
}
pub(crate) use cover;

const SONG: &str = concat!(
    "SELECT r.id, \
    coalesce((SELECT value FROM correction c WHERE c.recording_id=r.id AND field='title'), r.title), \
    coalesce((SELECT value FROM correction c WHERE c.recording_id=r.id AND field='artists'), r.artists), \
    coalesce((SELECT value FROM correction c WHERE c.recording_id=r.id AND field='album'), r.album), \
    r.album_id, r.duration_ms, r.isrc, ",
    cover!("r"),
    ", r.video, r.liked_at IS NOT NULL, r.saved_at IS NOT NULL, \
    (SELECT json_group_array(json_array(source, ext_id, available)) FROM source_ref s WHERE s.recording_id=r.id), \
    EXISTS (SELECT 1 FROM download x WHERE x.recording_id=r.id AND x.state='done'), \
    (SELECT color FROM cover_color c WHERE c.cover=coalesce(",
    cover!("r"),
    ", 'song:' || r.id))"
);

/// Última escucha de cada canción, las `?1` más recientes. Sale entera del índice, sin leer el historial.
const LAST_HEARD: &str = "(SELECT max(id) m FROM history GROUP BY recording_id ORDER BY m DESC LIMIT ?1)";

pub(crate) fn song_at(r: &Row, o: usize) -> rusqlite::Result<Song> {
    let artists: String = r.get(o + 2)?;
    let album: Option<String> = r.get(o + 3)?;
    let sources: String = r.get(o + 11)?;
    let mut sources: Vec<(String, String, bool)> = serde_json::from_str::<Vec<(String, String, i64)>>(&sources)
        .unwrap_or_default()
        .into_iter()
        .map(|(a, b, c)| (a, b, c != 0))
        .collect();
    // Primero lo que funciona; a igualdad, el archivo propio.
    let offline: bool = r.get(o + 12)?;
    let unavailable = !sources.iter().any(|s| s.2);
    // Si ninguna responde, se dejan todas: puede que alguna haya vuelto.
    sources.retain(|s| s.2 || unavailable);
    sources.sort_by_key(|(s, _, _)| s != "local");
    let album_id: Option<String> = r.get(o + 4)?;
    Ok(Song {
        id: r.get(o)?,
        title: r.get(o + 1)?,
        artists: serde_json::from_str(&artists).unwrap_or_default(),
        album: album.map(|name| AlbumRef { name, id: album_id }),
        duration_ms: r.get(o + 5)?,
        isrc: r.get(o + 6)?,
        cover: r.get(o + 7)?,
        video: r.get(o + 8)?,
        liked: r.get(o + 9)?,
        saved: r.get(o + 10)?,
        unavailable: unavailable && !offline,
        offline,
        color: r.get(o + 13)?,
        sources: sources.into_iter().map(|(source, id, _)| SourceRef { source, id }).collect(),
    })
}

fn search_key(title: &str, artists: &[ArtistRef], album: Option<&str>) -> String {
    let a = artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(" ");
    fold(&format!("{title} {a} {}", album.unwrap_or_default()))
}

/// Para usar un texto del usuario dentro de LIKE.
fn like(s: &str) -> String {
    format!("%{}%", s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

impl Library {
    /// Abre la biblioteca, la pone al día y hace una copia al día. Si está dañada, la aparta y recupera.
    pub fn open(path: impl Into<PathBuf>) -> Result<(Self, Opened)> {
        let path = path.into();
        if let Some(d) = path.parent() {
            fs::create_dir_all(d).map_err(|e| DbError(format!("no se puede crear {}: {e}", d.display())))?;
        }
        let e = match Self::try_open(&path) {
            Ok(l) => return Ok((l, Opened::Normal)),
            Err(e) => e,
        };
        // Un fallo por permisos o por estar en uso no es una base dañada: no se toca nada.
        if !damaged(&path) {
            return Err(e);
        }
        let aside = path.with_extension(format!("danada-{}", now()));
        fs::rename(&path, &aside).map_err(|e| DbError(format!("no se puede apartar la base dañada: {e}")))?;
        for ext in ["db-wal", "db-shm"] {
            let _ = fs::remove_file(path.with_extension(ext));
        }
        for b in backups(&path).into_iter().rev() {
            if !damaged(&b) && fs::copy(&b, &path).is_ok() {
                if let Ok(l) = Self::try_open(&path) {
                    return Ok((l, Opened::Restored { damaged: aside }));
                }
                let _ = fs::remove_file(&path);
            }
        }
        Ok((Self::try_open(&path)?, Opened::Reset { damaged: aside }))
    }

    pub fn in_memory() -> Result<Self> {
        let db = Connection::open_in_memory()?;
        prepare(&db)?;
        migrate(&db)?;
        Ok(Self { db: Mutex::new(db), path: PathBuf::new() })
    }

    fn try_open(path: &Path) -> Result<Self> {
        let existed = path.exists();
        let db = Connection::open(path)?;
        prepare(&db)?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > MIGRATIONS.len() as i64 {
            return Err(DbError("la base de datos es de una versión más nueva de la app".into()));
        }
        if existed && version > 0 {
            let ok: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
            if ok != "ok" {
                return Err(DbError(ok));
            }
            let last = backups(path).last().and_then(|p| fs::metadata(p).ok()?.modified().ok());
            let old = last.is_none_or(|t| t.elapsed().unwrap_or_default() > Duration::from_secs(DAY as u64));
            if old || version < MIGRATIONS.len() as i64 {
                backup(&db, path);
            }
        }
        migrate(&db)?;
        Ok(Self { db: Mutex::new(db), path: path.into() })
    }

    pub(crate) fn db(&self) -> MutexGuard<'_, Connection> {
        // Un pánico a mitad de una transacción la deshace SQLite: la conexión sigue sirviendo.
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    // ---- canciones ----

    /// Guarda la ficha y devuelve su número. Si ya se conocía la fuente, solo completa lo que faltaba.
    pub fn upsert(&self, t: &Track) -> Result<i64> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let id = upsert(&tx, t)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn song(&self, id: i64) -> Result<Option<Song>> {
        Ok(self
            .db()
            .prepare_cached(&format!("{SONG} FROM recording r WHERE r.id=?1"))?
            .query_row([id], |r| song_at(r, 0))
            .optional()?)
    }

    /// Muchas canciones de una vez, por su número.
    pub fn songs_by_id(&self, ids: impl IntoIterator<Item = i64>) -> Result<HashMap<i64, Song>> {
        let ids = serde_json::to_string(&ids.into_iter().collect::<Vec<_>>())?;
        let db = self.db();
        let mut q = db.prepare_cached(&format!("{SONG} FROM recording r WHERE r.id IN (SELECT value FROM json_each(?1))"))?;
        Ok(q.query_map([ids], |r| song_at(r, 0).map(|s| (s.id, s)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Canciones de la biblioteca, las últimas primero. `text` busca en título, artista y disco.
    pub fn songs(&self, text: &str, liked: bool, limit: u32, offset: u32) -> Result<Vec<Song>> {
        let which = if liked { "liked_at" } else { "saved_at" };
        let words: Vec<String> = fold(text).split(' ').filter(|w| !w.is_empty()).map(like).collect();
        let filter: String = (0..words.len()).map(|i| format!(" AND r.key LIKE ?{} ESCAPE '\\'", i + 3)).collect();
        let sql = format!(
            "{SONG} FROM recording r WHERE r.{which} IS NOT NULL{filter} ORDER BY r.{which} DESC, r.id DESC LIMIT ?1 OFFSET ?2"
        );
        let db = self.db();
        let mut q = db.prepare_cached(&sql)?;
        let mut p: Vec<&dyn rusqlite::ToSql> = vec![&limit, &offset];
        p.extend(words.iter().map(|w| w as &dyn rusqlite::ToSql));
        Ok(q.query_map(&p[..], |r| song_at(r, 0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save(&self, id: i64, saved: bool) -> Result<()> {
        // Quitarla de la biblioteca quita también el me gusta; las listas no se tocan.
        let sql = if saved {
            "UPDATE recording SET saved_at=coalesce(saved_at, ?2) WHERE id=?1"
        } else {
            "UPDATE recording SET saved_at=NULL, liked_at=NULL WHERE id=?1 AND ?2 IS NOT NULL"
        };
        self.db().execute(sql, params![id, now()])?;
        Ok(())
    }

    pub fn like(&self, id: i64, liked: bool) -> Result<()> {
        let sql = if liked {
            "UPDATE recording SET liked_at=coalesce(liked_at, ?2), saved_at=coalesce(saved_at, ?2) WHERE id=?1"
        } else {
            "UPDATE recording SET liked_at=NULL WHERE id=?1 AND ?2 IS NOT NULL"
        };
        self.db().execute(sql, params![id, now()])?;
        Ok(())
    }

    /// Corrige título, artistas o disco a mano. Un valor vacío quita la corrección.
    pub fn correct(&self, id: i64, field: &str, value: &str) -> Result<()> {
        let value = value.trim();
        let stored = match field {
            "title" | "album" => value.to_string(),
            "artists" => {
                let names =
                    value.split(',').map(|n| ArtistRef { name: n.trim().into(), id: None }).filter(|a| !a.name.is_empty());
                serde_json::to_string(&names.collect::<Vec<_>>())?
            }
            _ => return Err(DbError(format!("no se puede corregir «{field}»"))),
        };
        {
            let db = self.db();
            if value.is_empty() {
                db.execute("DELETE FROM correction WHERE recording_id=?1 AND field=?2", params![id, field])?;
            } else {
                db.execute("INSERT OR REPLACE INTO correction VALUES (?1, ?2, ?3)", params![id, field, stored])?;
            }
        }
        if let Some(s) = self.song(id)? {
            let key = search_key(&s.title, &s.artists, s.album.as_ref().map(|a| a.name.as_str()));
            self.db().execute("UPDATE recording SET key=?2 WHERE id=?1", params![id, key])?;
        }
        Ok(())
    }

    /// Apunta que una fuente concreta ya no funciona, o que ha vuelto.
    pub fn set_available(&self, s: &SourceRef, available: bool) -> Result<()> {
        self.db()
            .execute("UPDATE source_ref SET available=?3 WHERE source=?1 AND ext_id=?2", params![s.source, s.id, available])?;
        Ok(())
    }

    /// Añade otra fuente a una canción que ya existe: el repuesto de un vídeo borrado.
    pub fn add_source(&self, id: i64, s: &SourceRef) -> Result<()> {
        self.db().execute(
            "INSERT OR IGNORE INTO source_ref(source, ext_id, recording_id) VALUES (?1, ?2, ?3)",
            params![s.source, s.id, id],
        )?;
        Ok(())
    }

    // ---- historial ----

    /// `source`: de qué lista o álbum venía (`playlist:3`, `album:MPREb…`).
    pub fn played(&self, id: i64, ms: u64, source: Option<&str>) -> Result<()> {
        self.db().execute(
            "INSERT INTO history(recording_id, at, played_ms, source) VALUES (?1, ?2, ?3, ?4)",
            params![id, now(), ms as i64, source],
        )?;
        Ok(())
    }

    pub fn plays(&self, id: i64) -> Result<u32> {
        Ok(self.db().query_row("SELECT count(*) FROM history WHERE recording_id=?1", [id], |r| r.get(0))?)
    }

    /// Últimas canciones distintas que han sonado.
    pub fn recent(&self, limit: u32) -> Result<Vec<Song>> {
        let db = self.db();
        let sql = format!(
            "{SONG} FROM {LAST_HEARD} l JOIN history h ON h.id=l.m JOIN recording r ON r.id=h.recording_id ORDER BY h.id DESC"
        );
        let mut q = db.prepare_cached(&sql)?;
        Ok(q.query_map([limit], |r| song_at(r, 0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn clear_history(&self) -> Result<()> {
        self.db().execute("DELETE FROM history", [])?;
        Ok(())
    }

    // ---- ajustes ----

    pub fn setting<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let v: String = self.db().query_row("SELECT value FROM setting WHERE key=?1", [key], |r| r.get(0)).ok()?;
        serde_json::from_str(&v).ok()
    }

    pub fn set_setting<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        let v = serde_json::to_string(value)?;
        self.db().execute("INSERT OR REPLACE INTO setting VALUES (?1, ?2)", [key, &v])?;
        Ok(())
    }
}

fn upsert(tx: &Connection, t: &Track) -> Result<i64> {
    let artists = serde_json::to_string(&t.artists)?;
    let album = t.album.as_ref().map(|a| a.name.as_str());
    let album_id = t.album.as_ref().and_then(|a| a.id.as_deref());
    let key = search_key(&t.title, &t.artists, album);
    // Una dirección nuestra que vuelve de la ventana no es la portada, sino dónde se sirve: ya se sabe cuál es.
    let cover = t.cover.as_ref().filter(|c| !c.starts_with(OWN_COVER));
    let known: Option<i64> = tx
        .query_row("SELECT recording_id FROM source_ref WHERE source=?1 AND ext_id=?2", [&t.source.source, &t.source.id], |r| {
            r.get(0)
        })
        .optional()?;
    if let Some(id) = known {
        // Una fila de una lista trae menos datos que la de un disco: no se pierde lo que ya se sabía.
        tx.execute(
            "UPDATE recording SET album=coalesce(album, ?2), album_id=coalesce(album_id, ?3), duration_ms=coalesce(duration_ms, ?4), \
             isrc=coalesce(isrc, ?5), cover=coalesce(?6, cover) WHERE id=?1",
            params![id, album, album_id, t.duration_ms, t.isrc, cover],
        )?;
        tx.execute("UPDATE source_ref SET available=1 WHERE source=?1 AND ext_id=?2", [&t.source.source, &t.source.id])?;
        return Ok(id);
    }
    tx.execute(
        "INSERT INTO recording(title, artists, album, album_id, duration_ms, isrc, cover, video, key) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![t.title, artists, album, album_id, t.duration_ms, t.isrc, cover, t.video, key],
    )?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO source_ref(source, ext_id, recording_id) VALUES (?1, ?2, ?3)",
        params![t.source.source, t.source.id, id],
    )?;
    Ok(id)
}

fn prepare(db: &Connection) -> Result<()> {
    db.busy_timeout(Duration::from_secs(4))?;
    // WAL aguanta un cierre brusco sin perder más que el último instante. 2 MB de caché bastan.
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA cache_size=-2000;")?;
    db.set_prepared_statement_cache_capacity(24);
    Ok(())
}

fn migrate(db: &Connection) -> Result<()> {
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        db.execute_batch(&format!("BEGIN IMMEDIATE; {sql}; PRAGMA user_version={}; COMMIT;", i + 1)).inspect_err(|_| {
            let _ = db.execute_batch("ROLLBACK");
        })?;
    }
    Ok(())
}

fn damaged(path: &Path) -> bool {
    let Ok(db) = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE) else { return false };
    let bad = |e: &rusqlite::Error| {
        matches!(e.sqlite_error_code(), Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase))
    };
    match db.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)) {
        Ok(s) => s != "ok",
        Err(e) => bad(&e),
    }
}

fn backup_dir(path: &Path) -> PathBuf {
    path.parent().unwrap_or(Path::new(".")).join("copias")
}

/// Copias existentes, de la más antigua a la más nueva.
fn backups(path: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(backup_dir(path))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "db"))
        .collect();
    v.sort();
    v
}

/// Copia consistente aunque se esté escribiendo. Si falla, la app funciona igual.
fn backup(db: &Connection, path: &Path) {
    let dir = backup_dir(path);
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let to = dir.join(format!("biblioteca-{}.db", now()));
    if db.execute("VACUUM INTO ?1", [to.to_string_lossy()]).is_ok() {
        let all = backups(path);
        for old in all.iter().take(all.len().saturating_sub(BACKUPS)) {
            let _ = fs::remove_file(old);
        }
    }
}
