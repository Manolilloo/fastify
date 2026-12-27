use crate::{Library, Result, SONG, Song, now, song_at};
use rusqlite::{OptionalExtension, Row, params};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    Queued,
    Done,
    /// No se ha podido. Se queda apuntada para reintentarla o quitarla.
    Failed,
}

impl DownloadState {
    fn text(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub id: i64,
    pub song: i64,
    pub ext_id: Option<String>,
    pub state: DownloadState,
    pub bytes: u64,
    pub size: Option<u64>,
    pub error: Option<String>,
    /// SHA-256 del archivo entero.
    pub hash: Option<String>,
}

const ROW: &str = "SELECT d.id, d.recording_id, d.ext_id, d.state, d.bytes, d.size, d.error, d.hash";

fn row(r: &Row) -> rusqlite::Result<Download> {
    let state: String = r.get(3)?;
    Ok(Download {
        id: r.get(0)?,
        song: r.get(1)?,
        ext_id: r.get(2)?,
        state: match state.as_str() {
            "done" => DownloadState::Done,
            "failed" => DownloadState::Failed,
            _ => DownloadState::Queued,
        },
        bytes: r.get::<_, i64>(4)? as u64,
        size: r.get::<_, Option<i64>>(5)?.map(|n| n as u64),
        error: r.get(6)?,
        hash: r.get(7)?,
    })
}

impl Library {
    /// Apunta canciones para descargar. Las que ya estaban no se repiten; las que fallaron se reintentan.
    /// Lo que se descarga entra en la biblioteca.
    pub fn queue_downloads(&self, songs: &[i64]) -> Result<u32> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let mut n = 0;
        for s in songs {
            n += tx.execute(
                "INSERT INTO download(recording_id) VALUES (?1) ON CONFLICT(recording_id) DO UPDATE SET state='queued', error=NULL \
                 WHERE state='failed'",
                [s],
            )?;
            tx.execute("UPDATE recording SET saved_at=coalesce(saved_at, ?2) WHERE id=?1", params![s, now()])?;
        }
        tx.commit()?;
        Ok(n as u32)
    }

    pub fn next_download(&self) -> Result<Option<Download>> {
        let sql = format!("{ROW} FROM download d WHERE state='queued' ORDER BY id LIMIT 1");
        Ok(self.db().query_row(&sql, [], row).optional()?)
    }

    pub fn download(&self, song: i64) -> Result<Option<Download>> {
        Ok(self.db().query_row(&format!("{ROW} FROM download d WHERE recording_id=?1"), [song], row).optional()?)
    }

    /// Todas, en el orden en que se pidieron.
    pub fn downloads(&self) -> Result<Vec<(Download, Song)>> {
        let db = self.db();
        let song = SONG.trim_start_matches("SELECT ");
        let mut q =
            db.prepare_cached(&format!("{ROW}, {song} FROM download d JOIN recording r ON r.id=d.recording_id ORDER BY d.id"))?;
        Ok(q.query_map([], |r| Ok((row(r)?, song_at(r, 8)?)))?.collect::<rusqlite::Result<_>>()?)
    }

    /// Anota cómo va. Falso si entretanto la han quitado.
    pub fn update_download(&self, d: &Download) -> Result<bool> {
        let n = self.db().execute(
            "UPDATE download SET ext_id=?2, state=?3, bytes=?4, size=?5, error=?6, hash=?7 WHERE id=?1",
            params![d.id, d.ext_id, d.state.text(), d.bytes as i64, d.size.map(|n| n as i64), d.error, d.hash],
        )?;
        Ok(n > 0)
    }

    pub fn remove_download(&self, id: i64) -> Result<bool> {
        Ok(self.db().execute("DELETE FROM download WHERE id=?1", [id])? > 0)
    }

    /// Canción descargada a la que aún le falta buscar portada y letra.
    pub fn download_without_extras(&self) -> Result<Option<Download>> {
        let sql = format!("{ROW} FROM download d WHERE state='done' AND extras=0 ORDER BY id LIMIT 1");
        Ok(self.db().query_row(&sql, [], row).optional()?)
    }

    pub fn extras_done(&self, id: i64) -> Result<()> {
        self.db().execute("UPDATE download SET extras=1 WHERE id=?1", [id])?;
        Ok(())
    }
}
