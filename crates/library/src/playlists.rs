use crate::{Library, Result, SONG, Song, cover, now, song_at};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub(crate) const GAP: i64 = 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
    pub count: u32,
    pub duration_ms: u64,
    pub cover: Option<String>,
    pub color: Option<String>,
    pub origin: Option<String>,
    /// Canciones de la importación que esperan una decisión.
    pub to_review: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaylistEntry {
    /// Identifica el sitio en la lista: la misma canción puede estar dos veces.
    pub item: i64,
    pub song: Song,
}

pub(crate) fn last_position(db: &Connection, playlist: i64) -> rusqlite::Result<i64> {
    db.query_row(
        "SELECT max(coalesce((SELECT max(position) FROM playlist_item WHERE playlist_id=?1), 0), coalesce((SELECT max(position) FROM import_item WHERE playlist_id=?1), 0))",
        [playlist],
        |r| r.get(0),
    )
}

impl Library {
    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let db = self.db();
        let mut q = db.prepare_cached(
            concat!("SELECT p.id, p.name, p.origin, count(i.id), coalesce(sum(r.duration_ms), 0), \
             (SELECT ", cover!("r2"), " FROM playlist_item i2 JOIN recording r2 ON r2.id=i2.recording_id WHERE i2.playlist_id=p.id AND r2.cover IS NOT NULL ORDER BY i2.position LIMIT 1), \
             (SELECT count(*) FROM import_item m WHERE m.playlist_id=p.id AND m.state IN ('review','missing')) \
             FROM playlist p LEFT JOIN playlist_item i ON i.playlist_id=p.id LEFT JOIN recording r ON r.id=i.recording_id \
             GROUP BY p.id ORDER BY p.name COLLATE NOCASE"),
        )?;
        let rows = q.query_map([], |r| {
            Ok(Playlist {
                id: r.get(0)?,
                name: r.get(1)?,
                origin: r.get(2)?,
                count: r.get(3)?,
                duration_ms: r.get::<_, i64>(4)? as u64,
                cover: r.get(5)?,
                color: None,
                to_review: r.get(6)?,
            })
        })?;
        let mut lists: Vec<Playlist> = rows.collect::<rusqlite::Result<_>>()?;
        let mut color = db.prepare_cached("SELECT color FROM cover_color WHERE cover=?1")?;
        for p in lists.iter_mut() {
            p.color = color.query_row([&p.cover], |r| r.get(0)).optional()?;
        }
        Ok(lists)
    }

    pub fn create_playlist(&self, name: &str, origin: Option<&str>) -> Result<i64> {
        let name = if name.trim().is_empty() { "Lista sin nombre" } else { name.trim() };
        let db = self.db();
        db.execute("INSERT INTO playlist(name, created_at, origin) VALUES (?1, ?2, ?3)", params![name, now(), origin])?;
        Ok(db.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<()> {
        if !name.trim().is_empty() {
            self.db().execute("UPDATE playlist SET name=?2 WHERE id=?1", params![id, name.trim()])?;
        }
        Ok(())
    }

    /// Borra la lista. Las canciones siguen en la biblioteca.
    pub fn delete_playlist(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM playlist WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn playlist(&self, id: i64) -> Result<Vec<PlaylistEntry>> {
        let db = self.db();
        // `item` va detrás de las 12 columnas de la canción.
        let sql = format!(
            "{SONG}, i.id AS item FROM playlist_item i JOIN recording r ON r.id=i.recording_id WHERE i.playlist_id=?1 ORDER BY i.position, i.id"
        );
        let mut q = db.prepare_cached(&sql)?;
        Ok(q.query_map([id], |r| Ok(PlaylistEntry { song: song_at(r, 0)?, item: r.get("item")? }))?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Añade al final. Lo que entra en una lista entra en la biblioteca.
    pub fn add_to_playlist(&self, playlist: i64, songs: &[i64]) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let mut pos = last_position(&tx, playlist)?;
        for s in songs {
            pos += GAP;
            tx.execute(
                "INSERT INTO playlist_item(playlist_id, position, recording_id) VALUES (?1, ?2, ?3)",
                params![playlist, pos, s],
            )?;
            tx.execute("UPDATE recording SET saved_at=coalesce(saved_at, ?2) WHERE id=?1", params![s, now()])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn remove_from_playlist(&self, item: i64) -> Result<()> {
        self.db().execute("DELETE FROM playlist_item WHERE id=?1", [item])?;
        Ok(())
    }

    /// Lleva una entrada a otro sitio de su lista, contando desde cero.
    pub fn move_in_playlist(&self, item: i64, to: usize) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let Some(list) =
            tx.query_row("SELECT playlist_id FROM playlist_item WHERE id=?1", [item], |r| r.get::<_, i64>(0)).optional()?
        else {
            return Ok(());
        };
        for attempt in 0..2 {
            let rest: Vec<(i64, i64)> = tx
                .prepare_cached("SELECT id, position FROM playlist_item WHERE playlist_id=?1 AND id<>?2 ORDER BY position, id")?
                .query_map([list, item], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let to = to.min(rest.len());
            let before = if to == 0 { 0 } else { rest[to - 1].1 };
            let after = rest.get(to).map_or(before + 2 * GAP, |r| r.1);
            if after - before >= 2 || attempt == 1 {
                tx.execute("UPDATE playlist_item SET position=?2 WHERE id=?1", params![item, before + (after - before) / 2])?;
                break;
            }
            // No queda hueco: se vuelven a repartir, lo pendiente de revisar incluido.
            renumber(&tx, list)?;
        }
        tx.commit()?;
        Ok(())
    }
}

fn renumber(tx: &Connection, list: i64) -> Result<()> {
    let all: Vec<(bool, i64)> = tx
        .prepare(
            "SELECT 0, id, position FROM playlist_item WHERE playlist_id=?1 UNION ALL \
             SELECT 1, id, position FROM import_item WHERE playlist_id=?1 ORDER BY 3, 2",
        )?
        .query_map([list], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (i, (import, id)) in all.iter().enumerate() {
        let sql = if *import {
            "UPDATE import_item SET position=?2 WHERE id=?1"
        } else {
            "UPDATE playlist_item SET position=?2 WHERE id=?1"
        };
        tx.execute(sql, params![id, (i as i64 + 1) * GAP])?;
    }
    Ok(())
}
