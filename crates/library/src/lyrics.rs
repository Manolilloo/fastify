use crate::{Library, Result, now};
use mp_core::{ArtistRef, text::fold};
use mp_lyrics::{Lyrics, reading::Fix};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StoredLyrics {
    pub source: String,
    pub ext_id: Option<String>,
    /// `None`: se buscó y no hay.
    pub lyrics: Option<Lyrics>,
    /// La ha elegido o escrito el usuario.
    pub chosen: bool,
    pub fetched_at: i64,
}

fn alias_key(a: &ArtistRef) -> String {
    a.id.clone().unwrap_or_else(|| fold(&a.name))
}

impl Library {
    pub fn lyrics(&self, song: i64) -> Result<Option<StoredLyrics>> {
        let row: Option<(String, Option<String>, Option<String>, bool, i64)> = self
            .db()
            .query_row("SELECT source, ext_id, data, chosen, fetched_at FROM lyrics WHERE recording_id=?1", [song], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .optional()?;
        Ok(row.map(|(source, ext_id, data, chosen, fetched_at)| StoredLyrics {
            source,
            ext_id,
            // Si el formato guardado ya no se entiende, es como no tenerla: se volverá a buscar.
            lyrics: data.and_then(|d| serde_json::from_str(&d).ok()),
            chosen,
            fetched_at,
        }))
    }

    /// Guarda la letra. Una búsqueda automática nunca pisa la que eligió el usuario.
    pub fn set_lyrics(&self, song: i64, source: &str, ext_id: Option<&str>, lyrics: Option<&Lyrics>, chosen: bool) -> Result<()> {
        let data = lyrics.map(serde_json::to_string).transpose()?;
        self.db().execute(
            "INSERT INTO lyrics VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(recording_id) DO UPDATE SET \
             source=excluded.source, ext_id=excluded.ext_id, data=excluded.data, chosen=excluded.chosen, fetched_at=excluded.fetched_at \
             WHERE excluded.chosen OR NOT lyrics.chosen",
            params![song, source, ext_id, data, chosen, now()],
        )?;
        Ok(())
    }

    /// Lo que salió de escuchar la canción con esa misma letra. `Some(None)`: no la mejora.
    pub fn lyrics_heard(&self, song: i64, key: &str) -> Result<Option<Option<Lyrics>>> {
        self.tuned("lyrics_heard", song, key)
    }
    pub fn set_lyrics_heard(&self, song: i64, key: &str, lyrics: Option<&Lyrics>) -> Result<()> {
        self.set_tuned("lyrics_heard", song, key, lyrics)
    }
    /// Lo mismo, con la voz apartada de la música.
    pub fn lyrics_fine(&self, song: i64, key: &str) -> Result<Option<Option<Lyrics>>> {
        self.tuned("lyrics_fine", song, key)
    }
    pub fn set_lyrics_fine(&self, song: i64, key: &str, lyrics: Option<&Lyrics>) -> Result<()> {
        self.set_tuned("lyrics_fine", song, key, lyrics)
    }

    fn tuned(&self, table: &'static str, song: i64, key: &str) -> Result<Option<Option<Lyrics>>> {
        let sql = &format!("SELECT data FROM {table} WHERE recording_id=?1 AND key=?2");
        let row: Option<Option<String>> = self.db().query_row(sql, params![song, key], |r| r.get(0)).optional()?;
        Ok(row.map(|d| d.and_then(|d| serde_json::from_str(&d).ok())))
    }

    fn set_tuned(&self, table: &'static str, song: i64, key: &str, lyrics: Option<&Lyrics>) -> Result<()> {
        let data = lyrics.map(serde_json::to_string).transpose()?;
        self.db().execute(&format!("INSERT OR REPLACE INTO {table} VALUES (?1, ?2, ?3)"), params![song, key, data])?;
        Ok(())
    }

    /// Olvida la letra guardada, para volver a buscarla.
    pub fn forget_lyrics(&self, song: i64) -> Result<()> {
        self.db().execute("DELETE FROM lyrics WHERE recording_id=?1", [song])?;
        Ok(())
    }

    /// Otros nombres de un artista.
    pub fn aliases(&self, artist: &ArtistRef) -> Result<Vec<String>> {
        let db = self.db();
        let mut q = db.prepare_cached("SELECT name FROM artist_alias WHERE artist=?1")?;
        Ok(q.query_map([alias_key(artist)], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_alias(&self, artist: &ArtistRef, name: &str) -> Result<()> {
        if fold(name) != fold(&artist.name) {
            self.db().execute("INSERT OR IGNORE INTO artist_alias VALUES (?1, ?2)", [&alias_key(artist), name])?;
        }
        Ok(())
    }

    /// Milisegundos que hay que sumar a los tiempos de la letra en esta canción.
    pub fn lyrics_offset(&self, song: i64) -> Result<i32> {
        Ok(self
            .db()
            .query_row("SELECT ms FROM lyrics_offset WHERE recording_id=?1", [song], |r| r.get(0))
            .optional()?
            .unwrap_or(0))
    }

    pub fn set_lyrics_offset(&self, song: i64, ms: i32) -> Result<()> {
        self.db().execute("INSERT OR REPLACE INTO lyrics_offset VALUES (?1, ?2)", params![song, ms.clamp(-60_000, 60_000)])?;
        Ok(())
    }

    pub fn reading_fixes(&self, song: i64) -> Result<Vec<Fix>> {
        let db = self.db();
        let mut q = db.prepare_cached("SELECT text, reading FROM reading_fix WHERE recording_id=?1")?;
        Ok(q.query_map([song], |r| Ok(Fix { text: r.get(0)?, reading: r.get(1)? }))?.collect::<rusqlite::Result<_>>()?)
    }

    /// En esta canción, `text` se lee `reading`. Vacío quita la corrección.
    pub fn fix_reading(&self, song: i64, text: &str, reading: &str) -> Result<()> {
        let (text, reading) = (text.trim(), reading.trim());
        if text.is_empty() {
            return Ok(());
        }
        let db = self.db();
        if reading.is_empty() {
            db.execute("DELETE FROM reading_fix WHERE recording_id=?1 AND text=?2", params![song, text])?;
        } else {
            db.execute("INSERT OR REPLACE INTO reading_fix VALUES (?1, ?2, ?3)", params![song, text, reading])?;
        }
        Ok(())
    }
}
