use crate::{DAY, LAST_HEARD, Library, Playlist, Result, SONG, Song, cover, now, song_at};
use mp_core::{ArtistRef, Track, matching::parse_title, text::fold};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use std::collections::HashSet;

const SEARCHES: i64 = 50;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Searched {
    pub id: i64,
    pub query: String,
    /// La canción que se eligió. `None`: solo se buscó.
    pub song: Option<Song>,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AlbumCard {
    pub id: String,
    pub name: String,
    pub artist: String,
    pub cover: Option<String>,
    pub color: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Heard {
    Song { at: i64, song: Box<Song> },
    Album { at: i64, album: AlbumCard },
    Playlist { at: i64, playlist: Playlist },
}

/// Lo que identifica a una canción aunque esté en otro vídeo: título sin adornos y primer artista.
pub fn name_key(title: &str, artist: &str) -> String {
    format!("{}\n{}", parse_title(title).base, fold(artist))
}

pub fn track_key(t: &Track) -> String {
    name_key(&t.title, t.artists.first().map_or("", |a| a.name.as_str()))
}

impl Library {
    /// Apunta una búsqueda, con la canción elegida si la hay. Ni textos ni canciones se repiten.
    pub fn searched(&self, query: &str, song: Option<i64>) -> Result<()> {
        let (query, key) = (query.trim(), fold(query));
        if key.is_empty() {
            return Ok(());
        }
        let mut db = self.db();
        let tx = db.transaction()?;
        // Volver a buscar lo mismo sin elegir nada sube lo que se eligió la otra vez.
        let song = match song {
            Some(s) => Some(s),
            None => tx
                .query_row("SELECT recording_id FROM search_history WHERE key=?1 ORDER BY id DESC LIMIT 1", [&key], |r| r.get(0))
                .optional()?
                .flatten(),
        };
        tx.execute("DELETE FROM search_history WHERE recording_id=?1 OR (key=?2 AND recording_id IS NULL)", params![song, key])?;
        tx.execute(
            "INSERT INTO search_history(query, key, recording_id, at) VALUES (?1, ?2, ?3, ?4)",
            params![query, key, song, now()],
        )?;
        tx.execute(
            "DELETE FROM search_history WHERE id NOT IN (SELECT id FROM search_history ORDER BY id DESC LIMIT ?1)",
            [SEARCHES],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn searches(&self, limit: u32) -> Result<Vec<Searched>> {
        let db = self.db();
        let song = SONG.trim_start_matches("SELECT ");
        let mut q = db.prepare_cached(&format!(
            "SELECT h.id, h.query, h.at, h.recording_id IS NOT NULL, {song} FROM search_history h \
             LEFT JOIN recording r ON r.id=h.recording_id ORDER BY h.id DESC LIMIT ?1"
        ))?;
        let rows = q.query_map([limit], |r| {
            let song = if r.get(3)? { Some(song_at(r, 4)?) } else { None };
            Ok(Searched { id: r.get(0)?, query: r.get(1)?, at: r.get(2)?, song })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Olvida una búsqueda, o todas.
    pub fn forget_search(&self, id: Option<i64>) -> Result<()> {
        self.db().execute("DELETE FROM search_history WHERE ?1 IS NULL OR id=?1", [id])?;
        Ok(())
    }

    /// Recuerda cómo es un álbum que se ha abierto.
    pub fn keep_album(&self, id: &str, name: &str, artist: &str, cover: Option<&str>) -> Result<()> {
        self.db().execute("INSERT OR REPLACE INTO album_card VALUES (?1, ?2, ?3, ?4)", params![id, name, artist, cover])?;
        Ok(())
    }

    /// Canciones, álbumes y listas escuchados, lo último primero; de cada clase, como mucho `limit`.
    pub fn heard(&self, limit: u32) -> Result<Vec<Heard>> {
        let mut all: Vec<(i64, Heard)> = Vec::new();
        let lists = self.playlists()?;
        let db = self.db();
        {
            let mut q = db.prepare_cached(&format!(
                "{SONG}, h.id AS last, h.at AS at FROM {LAST_HEARD} l JOIN history h ON h.id=l.m \
                 JOIN recording r ON r.id=h.recording_id ORDER BY h.id DESC"
            ))?;
            let rows = q.query_map([limit], |r| {
                let song = Box::new(song_at(r, 0)?);
                Ok((r.get("last")?, Heard::Song { at: r.get("at")?, song }))
            })?;
            for r in rows {
                all.push(r?);
            }
        }
        let mut q = db.prepare_cached(
            concat!("SELECT h.source, h.id, h.at, coalesce(a.name, r.album), coalesce(a.artist, json_extract(r.artists, '$[0].name'), ''), \
             coalesce(a.cover, ", cover!("r"), "), (SELECT color FROM cover_color c WHERE c.cover=coalesce(a.cover, ", cover!("r"), ")) \
             FROM (SELECT max(id) m FROM history WHERE source IS NOT NULL GROUP BY source) l JOIN history h ON h.id=l.m \
             JOIN recording r ON r.id=h.recording_id \
             LEFT JOIN album_card a ON h.source LIKE 'album:%' AND a.id=substr(h.source, 7) ORDER BY h.id DESC"),
        )?;
        let mut rows = q.query([])?;
        let (mut albums, mut played) = (0, 0);
        while let Some(r) = rows.next()? {
            let (source, last, at): (String, i64, i64) = (r.get(0)?, r.get(1)?, r.get(2)?);
            match source.split_once(':') {
                Some(("album", id)) if albums < limit => {
                    let Some(name) = r.get(3)? else { continue };
                    let album = AlbumCard { id: id.into(), name, artist: r.get(4)?, cover: r.get(5)?, color: r.get(6)? };
                    all.push((last, Heard::Album { at, album }));
                    albums += 1;
                }
                Some(("playlist", id)) if played < limit => {
                    // Una lista borrada ya no sale.
                    let Some(p) = lists.iter().find(|p| Ok(p.id) == id.parse()) else { continue };
                    all.push((last, Heard::Playlist { at, playlist: p.clone() }));
                    played += 1;
                }
                _ => {}
            }
        }
        // Con el mismo número, la canción y la lista de la que salió: primero la lista.
        all.sort_by_key(|(last, h)| (std::cmp::Reverse(*last), matches!(h, Heard::Song { .. })));
        Ok(all.into_iter().map(|x| x.1).collect())
    }

    /// Lo más puesto en los últimos días.
    pub fn most_heard(&self, days: i64, limit: u32) -> Result<Vec<Song>> {
        let db = self.db();
        let mut q = db.prepare_cached(&format!(
            "{SONG} FROM recording r JOIN (SELECT recording_id, count(*) n, max(id) m FROM history WHERE at>?1 \
             GROUP BY recording_id HAVING n>1) h ON h.recording_id=r.id ORDER BY h.n DESC, h.m DESC LIMIT ?2"
        ))?;
        Ok(q.query_map([now() - days * DAY, limit.into()], |r| song_at(r, 0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Canciones de las que partir para sugerir otras: las que más dicen de lo que le gusta ahora.
    pub fn seeds(&self, limit: u32) -> Result<Vec<Song>> {
        let db = self.db();
        let mut q = db.prepare_cached(&format!(
            "{SONG}, (SELECT min(count(*), 5) FROM history h WHERE h.recording_id=r.id AND h.at>?1) \
              + 2*EXISTS (SELECT 1 FROM history h WHERE h.recording_id=r.id AND h.at>?2) \
              + 3*(r.liked_at IS NOT NULL) + 2*(coalesce(r.liked_at, 0)>?1) + (r.saved_at IS NOT NULL) \
              + EXISTS (SELECT 1 FROM search_history s WHERE s.recording_id=r.id) AS score \
             FROM recording r WHERE score>0 \
             AND EXISTS (SELECT 1 FROM source_ref s WHERE s.recording_id=r.id AND s.source='youtube' AND s.available) \
             ORDER BY score DESC, coalesce(r.liked_at, r.saved_at, 0) DESC, r.id DESC LIMIT ?3"
        ))?;
        let t = now();
        Ok(q.query_map([t - 30 * DAY, t - 3 * DAY, limit.into()], |r| song_at(r, 0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Sus artistas, de más a menos puestos. Solo cuenta el primero de cada canción.
    pub fn top_artists(&self) -> Result<Vec<ArtistRef>> {
        let db = self.db();
        let mut q = db.prepare_cached(
            "SELECT json_extract(artists, '$[0].name') name, max(json_extract(artists, '$[0].id')) id, \
             sum(3*(liked_at IS NOT NULL) + (saved_at IS NOT NULL) \
              + (SELECT min(count(*), 5) FROM history h WHERE h.recording_id=r.id)) AS score \
             FROM recording r WHERE name IS NOT NULL AND (saved_at IS NOT NULL OR liked_at IS NOT NULL \
              OR EXISTS (SELECT 1 FROM history h WHERE h.recording_id=r.id)) GROUP BY name ORDER BY score DESC, max(r.id) DESC",
        )?;
        let rows = q.query_map([], |r| Ok(ArtistRef { name: r.get(0)?, id: r.get(1)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Guardadas que nunca ha puesto o que no suenan desde hace días, otras cada día.
    pub fn forgotten(&self, days: i64, limit: u32) -> Result<Vec<Song>> {
        let db = self.db();
        let mut q = db.prepare_cached(&format!(
            "{SONG} FROM recording r WHERE r.saved_at IS NOT NULL \
             AND NOT EXISTS (SELECT 1 FROM history h WHERE h.recording_id=r.id AND h.at>?1) \
             ORDER BY r.liked_at IS NULL, (r.id*7919 + ?2) % 101, r.id LIMIT ?3"
        ))?;
        let t = now();
        Ok(q.query_map([t - days * DAY, t / DAY, limit.into()], |r| song_at(r, 0))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Todo lo que ya tiene o ha escuchado, por nombre.
    pub fn known_names(&self) -> Result<HashSet<String>> {
        let db = self.db();
        let mut q = db.prepare_cached(
            "SELECT title, json_extract(artists, '$[0].name') FROM recording r WHERE saved_at IS NOT NULL OR liked_at IS NOT NULL \
             OR EXISTS (SELECT 1 FROM history h WHERE h.recording_id=r.id)",
        )?;
        let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))?;
        rows.map(|r| r.map(|(t, a)| name_key(&t, &a.unwrap_or_default())).map_err(Into::into)).collect()
    }

    /// ¿Tiene o ha escuchado ya este vídeo? Rápido: se mira al pintar.
    pub fn knows_video(&self, id: &str) -> Result<bool> {
        let found = self
            .db()
            .prepare_cached(
                "SELECT 1 FROM source_ref s JOIN recording r ON r.id=s.recording_id WHERE s.source='youtube' AND s.ext_id=?1 \
                 AND (r.saved_at IS NOT NULL OR r.liked_at IS NOT NULL OR EXISTS (SELECT 1 FROM history h WHERE h.recording_id=r.id))",
            )?
            .query_row([id], |_| Ok(()))
            .optional()?;
        Ok(found.is_some())
    }

    pub fn color(&self, cover: &str) -> Result<Option<String>> {
        let db = self.db();
        let mut q = db.prepare_cached("SELECT color FROM cover_color WHERE cover=?1")?;
        Ok(q.query_row([cover], |r| r.get(0)).optional()?)
    }

    pub fn set_color(&self, cover: &str, color: &str) -> Result<()> {
        self.db().execute("INSERT OR REPLACE INTO cover_color VALUES (?1, ?2)", [cover, color])?;
        Ok(())
    }
}
