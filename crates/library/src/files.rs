//! Música propia del disco.

use crate::{DbError, Library, Result, SONG, now, song_at, upsert};
use lofty::{
    file::{AudioFile, TaggedFileExt},
    picture::PictureType,
    tag::{Accessor, ItemKey},
};
use mp_core::{
    AlbumRef, ArtistRef, SourceRef, Track,
    matching::{Verdict, Wanted, compare, split_artists},
    text::fold,
};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

const EXTENSIONS: &[&str] = &["mp3", "flac", "m4a", "aac", "ogg", "opus", "wav", "wma", "aiff", "aif", "ape", "wv"];
/// Suenan, pero no sabemos leer sus etiquetas: valen por su nombre. Aquí suele venir el multicanal y el Dolby Atmos.
const UNTAGGED: &[&str] = &["mka", "webm", "ac3", "eac3", "ec3", "thd"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ScanResult {
    pub added: u32,
    pub updated: u32,
    pub removed: u32,
    /// Archivos con extensión de música que no se han podido leer.
    pub unreadable: u32,
    pub total: u32,
}

pub fn is_audio(p: &Path) -> bool {
    has_extension(p, EXTENSIONS) || has_extension(p, UNTAGGED)
}
fn has_extension(p: &Path, of: &[&str]) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| of.contains(&e.to_lowercase().as_str()))
}

/// Ficha de un archivo a partir de sus etiquetas; si no tiene, de su nombre.
pub fn read_track(p: &Path) -> Option<Track> {
    let f = match lofty::read_from_path(p) {
        Ok(f) => Some(f),
        Err(_) if has_extension(p, UNTAGGED) && p.is_file() => None,
        Err(_) => return None,
    };
    let duration_ms = f.as_ref().and_then(|f| u32::try_from(f.properties().duration().as_millis()).ok()).filter(|d| *d > 0);
    let tag = f.as_ref().and_then(|f| f.primary_tag().or_else(|| f.first_tag()));
    let clean = |s: Option<std::borrow::Cow<str>>| s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let stem = p.file_stem()?.to_string_lossy().trim().to_string();
    let (by_name_artist, by_name_title) = match stem.split_once(" - ") {
        // «03 - Título»: el número de pista no es el artista.
        Some((n, t)) if n.trim().chars().all(|c| c.is_ascii_digit()) => (None, t.trim().to_string()),
        Some((a, t)) => (Some(a.trim().to_string()), t.trim().to_string()),
        None => (None, stem.clone()),
    };
    let title = clean(tag.and_then(|t| t.title()));
    let artist = clean(tag.and_then(|t| t.artist())).or(if title.is_none() { by_name_artist } else { None });
    Some(Track {
        title: title.unwrap_or(by_name_title),
        artists: artist
            .map(|a| split_artists(&a))
            .unwrap_or_default()
            .into_iter()
            .map(|name| ArtistRef { name, id: None })
            .collect(),
        album: clean(tag.and_then(|t| t.album())).map(|name| AlbumRef { name, id: None }),
        duration_ms,
        isrc: tag.and_then(|t| t.get_string(ItemKey::Isrc)).map(|s| s.trim().to_uppercase()).filter(|s| !s.is_empty()),
        cover: tag.filter(|t| t.picture_count() > 0).map(|_| format!("archivo:{}", p.display())),
        source: SourceRef::local(p.to_string_lossy()),
        video: false,
    })
}

/// Portada incrustada en un archivo, con su tipo.
pub fn cover(p: &Path) -> Option<(Vec<u8>, String)> {
    let f = lofty::read_from_path(p).ok()?;
    let tag = f.primary_tag().or_else(|| f.first_tag())?;
    let pic = tag.pictures().iter().find(|p| p.pic_type() == PictureType::CoverFront).or_else(|| tag.pictures().first())?;
    let mime = pic.mime_type().map_or("image/jpeg".to_string(), |m| m.as_str().to_string());
    Some((pic.data().to_vec(), mime))
}

/// Letra que acompaña al archivo: `Canción.lrc` al lado, o dentro de sus etiquetas.
pub fn lyrics_text(p: &Path) -> Option<String> {
    if let Ok(s) = fs::read_to_string(p.with_extension("lrc")) {
        return Some(s);
    }
    let f = lofty::read_from_path(p).ok()?;
    let tag = f.primary_tag().or_else(|| f.first_tag())?;
    tag.get_string(ItemKey::Lyrics)
        .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
        .map(str::to_string)
        .filter(|s| !s.trim().is_empty())
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) -> std::io::Result<()> {
    for e in fs::read_dir(dir)?.flatten() {
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        // Los enlaces no se siguen: pueden formar un círculo.
        if t.is_dir() && depth < 12 {
            let _ = walk(&p, out, depth + 1);
        } else if t.is_file() && is_audio(&p) {
            out.push(p);
        }
    }
    Ok(())
}

impl Library {
    /// Deja de usar los archivos de una carpeta. Las canciones siguen, por si están en listas.
    pub fn forget_folder(&self, dir: &Path) -> Result<()> {
        self.db().execute(
            "UPDATE source_ref SET available=0 WHERE source='local' AND substr(ext_id, 1, length(?1))=?1",
            [prefix(dir)],
        )?;
        Ok(())
    }

    /// Pone al día una carpeta de música. Solo lee los archivos nuevos o cambiados.
    pub fn scan(&self, dir: &Path, progress: &mut dyn FnMut(u32, u32)) -> Result<ScanResult> {
        let mut files = Vec::new();
        // Si la carpeta no se puede leer (un disco desconectado), no se toca nada de lo que había.
        walk(dir, &mut files, 0).map_err(|e| DbError(format!("no se puede leer {}: {e}", dir.display())))?;
        let mut r = ScanResult { total: files.len() as u32, ..Default::default() };
        let mut seen = HashSet::new();
        for (batch, chunk) in files.chunks(64).enumerate() {
            let mut rows = Vec::new();
            for p in chunk {
                let id = p.to_string_lossy().into_owned();
                let modified = fs::metadata(p)
                    .ok()
                    .and_then(|m| m.modified().ok()?.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis() as i64);
                let known: Option<Option<i64>> = self
                    .db()
                    .query_row("SELECT modified FROM source_ref WHERE source='local' AND ext_id=?1 AND available=1", [&id], |r| {
                        r.get(0)
                    })
                    .optional()?;
                seen.insert(id);
                if known == Some(Some(modified)) {
                    continue;
                }
                match read_track(p) {
                    Some(t) => rows.push((t, modified, known.is_some())),
                    None => r.unreadable += 1,
                }
            }
            let mut db = self.db();
            let tx = db.transaction()?;
            for (t, modified, known) in rows {
                let id = match (known, find_same(&tx, &t)?) {
                    // La misma grabación ya estaba por internet: el archivo se le suma.
                    (false, Some(id)) => {
                        tx.execute(
                            "INSERT OR IGNORE INTO source_ref(source, ext_id, recording_id) VALUES ('local', ?1, ?2)",
                            params![t.source.id, id],
                        )?;
                        id
                    }
                    _ => upsert(&tx, &t)?,
                };
                if known {
                    // Han cambiado sus etiquetas: valen las nuevas.
                    let key = crate::search_key(&t.title, &t.artists, t.album.as_ref().map(|a| a.name.as_str()));
                    tx.execute(
                        "UPDATE recording SET title=?2, artists=?3, album=?4, duration_ms=?5, key=?6 WHERE id=?1",
                        params![
                            id,
                            t.title,
                            serde_json::to_string(&t.artists)?,
                            t.album.as_ref().map(|a| &a.name),
                            t.duration_ms,
                            key
                        ],
                    )?;
                    r.updated += 1;
                } else {
                    r.added += 1;
                }
                tx.execute("UPDATE recording SET saved_at=coalesce(saved_at, ?2) WHERE id=?1", params![id, now()])?;
                tx.execute(
                    "UPDATE source_ref SET modified=?2, available=1 WHERE source='local' AND ext_id=?1",
                    params![t.source.id, modified],
                )?;
            }
            tx.commit()?;
            drop(db);
            progress(((batch as u32 + 1) * 64).min(r.total), r.total);
        }
        // Los borrados se marcan, no se eliminan: la canción puede estar en listas.
        let prefix = prefix(dir);
        let db = self.db();
        let gone: Vec<String> = db
            .prepare("SELECT ext_id FROM source_ref WHERE source='local' AND available=1 AND substr(ext_id, 1, length(?1))=?1")?
            .query_map([&prefix], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .filter(|p| !seen.contains(p))
            .collect();
        for p in &gone {
            db.execute("UPDATE source_ref SET available=0 WHERE source='local' AND ext_id=?1", [p])?;
        }
        r.removed = gone.len() as u32;
        Ok(r)
    }
}

fn prefix(dir: &Path) -> String {
    format!("{}{}", dir.to_string_lossy().trim_end_matches(['/', '\\']), std::path::MAIN_SEPARATOR)
}

/// Grabación ya conocida que es la misma sin ninguna duda.
fn find_same(tx: &rusqlite::Connection, t: &Track) -> Result<Option<i64>> {
    if t.artists.is_empty() || t.duration_ms.is_none() {
        return Ok(None);
    }
    let want = Wanted {
        title: t.title.clone(),
        artists: t.artists.iter().map(|a| a.name.clone()).collect(),
        album: None,
        duration_ms: t.duration_ms,
        isrc: t.isrc.clone(),
        aliases: Vec::new(),
    };
    // Las que empiezan por el mismo título y duran lo mismo.
    let mut q = tx.prepare_cached(&format!(
        "{SONG} FROM recording r WHERE r.key>=?1 AND r.key<?1 || char(0x10FFFF) AND abs(r.duration_ms-?2)<=3000 LIMIT 40"
    ))?;
    let songs: Vec<crate::Song> =
        q.query_map(params![fold(&t.title), t.duration_ms], |r| song_at(r, 0))?.collect::<rusqlite::Result<_>>()?;
    Ok(songs
        .into_iter()
        .find(|s| {
            let got = Track {
                title: s.title.clone(),
                artists: s.artists.clone(),
                album: s.album.clone(),
                duration_ms: s.duration_ms,
                isrc: None,
                cover: None,
                source: SourceRef::local(""),
                video: s.video,
            };
            compare(&want, &got).verdict == Verdict::Sure
        })
        .map(|s| s.id))
}
