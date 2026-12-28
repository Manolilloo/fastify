//! Importaciones que se pueden cortar y seguir, y la lista «Revisar».

use crate::{
    Library, Result, now,
    playlists::{GAP, last_position},
    upsert,
};
use mp_core::Track;
use mp_sources::import::{Candidate, Entry};
use rusqlite::{OptionalExtension, params};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ImportProgress {
    pub playlist: i64,
    pub name: String,
    pub total: u32,
    pub pending: u32,
    pub added: u32,
    pub review: u32,
    pub missing: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PendingEntry {
    pub id: i64,
    pub playlist: i64,
    pub entry: Entry,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReviewItem {
    pub id: i64,
    pub playlist: i64,
    pub playlist_name: String,
    pub entry: Entry,
    /// Vacío: no se ha encontrado nada parecido.
    pub candidates: Vec<Candidate>,
}

impl Library {
    /// Deja las canciones apuntadas, en su orden, para buscarlas después.
    pub fn queue_import(&self, playlist: i64, entries: &[Entry]) -> Result<()> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let mut pos = last_position(&tx, playlist)?;
        for e in entries {
            pos += GAP;
            tx.execute(
                "INSERT INTO import_item(playlist_id, position, entry) VALUES (?1, ?2, ?3)",
                params![playlist, pos, serde_json::to_string(e)?],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Las siguientes canciones por buscar, sin contar las de `skip`.
    pub fn next_imports(&self, n: usize, skip: &[i64]) -> Result<Vec<PendingEntry>> {
        let db = self.db();
        let mut q = db.prepare_cached(
            "SELECT id, playlist_id, entry FROM import_item WHERE state='pending' \
             AND id NOT IN (SELECT value FROM json_each(?1)) ORDER BY playlist_id, position LIMIT ?2",
        )?;
        let rows: Vec<(i64, i64, String)> = q
            .query_map(params![serde_json::to_string(skip)?, n as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        rows.into_iter().map(|(id, playlist, e)| Ok(PendingEntry { id, playlist, entry: serde_json::from_str(&e)? })).collect()
    }

    /// ¿Sigue haciendo falta buscarla? Puede que la lista ya no esté.
    pub fn import_pending(&self, item: i64) -> Result<bool> {
        let q = "SELECT EXISTS(SELECT 1 FROM import_item WHERE id=?1 AND state='pending')";
        Ok(self.db().query_row(q, [item], |r| r.get(0))?)
    }

    /// Vuelve a dejar por buscar las dudosas y las que no aparecieron. `fresh`: lo que dice ahora su sitio de origen, que
    /// puede traer más datos que la primera vez.
    pub fn retry_import(&self, playlist: i64, fresh: &[Entry]) -> Result<usize> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let old: Vec<(i64, String)> = tx
            .prepare("SELECT id, entry FROM import_item WHERE playlist_id=?1 AND state IN ('review','missing')")?
            .query_map([playlist], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (id, e) in &old {
            let was: Entry = serde_json::from_str(e)?;
            let same = |f: &&Entry| f.wanted.title == was.wanted.title && f.wanted.artists == was.wanted.artists;
            let e = fresh.iter().find(same).map_or_else(|| Ok(e.clone()), serde_json::to_string)?;
            tx.execute("UPDATE import_item SET state='pending', candidates=NULL, entry=?2 WHERE id=?1", params![id, e])?;
        }
        tx.commit()?;
        Ok(old.len())
    }

    /// El enlace del que vino una lista.
    pub fn playlist_origin(&self, playlist: i64) -> Result<Option<String>> {
        let row = self.db().query_row("SELECT origin FROM playlist WHERE id=?1", [playlist], |r| r.get(0)).optional()?;
        Ok(row.flatten())
    }

    /// Pone la canción en el sitio que le tocaba en la lista. Vale para la importación y para «Revisar».
    pub fn accept_import(&self, item: i64, track: &Track) -> Result<Option<i64>> {
        let mut db = self.db();
        let tx = db.transaction()?;
        let row: Option<(i64, i64, String)> = tx
            .query_row("SELECT playlist_id, position, entry FROM import_item WHERE id=?1 AND state<>'done'", [item], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .optional()?;
        let Some((playlist, position, entry)) = row else { return Ok(None) };
        let mut t = track.clone();
        // El código de la grabación venía en el archivo: se guarda.
        t.isrc = t.isrc.or(serde_json::from_str::<Entry>(&entry).ok().and_then(|e| e.wanted.isrc));
        let id = upsert(&tx, &t)?;
        tx.execute("UPDATE recording SET saved_at=coalesce(saved_at, ?2) WHERE id=?1", params![id, now()])?;
        tx.execute(
            "INSERT INTO playlist_item(playlist_id, position, recording_id) VALUES (?1, ?2, ?3)",
            params![playlist, position, id],
        )?;
        tx.execute("UPDATE import_item SET state='done', candidates=NULL WHERE id=?1", [item])?;
        tx.commit()?;
        Ok(Some(id))
    }

    pub fn doubt_import(&self, item: i64, candidates: &[Candidate]) -> Result<()> {
        let state = if candidates.is_empty() { "missing" } else { "review" };
        self.db().execute(
            "UPDATE import_item SET state=?2, candidates=?3 WHERE id=?1",
            params![item, state, serde_json::to_string(candidates)?],
        )?;
        Ok(())
    }

    /// El usuario no la quiere, o no hay ninguna que valga.
    pub fn dismiss_import(&self, item: i64) -> Result<()> {
        self.db().execute("UPDATE import_item SET state='dismissed', candidates=NULL WHERE id=?1 AND state<>'done'", [item])?;
        Ok(())
    }

    /// Deja de buscar lo que quede de una lista. Lo ya encontrado se conserva.
    pub fn cancel_import(&self, playlist: i64) -> Result<()> {
        self.db().execute("DELETE FROM import_item WHERE playlist_id=?1 AND state='pending'", [playlist])?;
        Ok(())
    }

    pub fn review(&self) -> Result<Vec<ReviewItem>> {
        let db = self.db();
        let mut q = db.prepare_cached(
            "SELECT m.id, m.playlist_id, p.name, m.entry, m.candidates FROM import_item m JOIN playlist p ON p.id=m.playlist_id \
             WHERE m.state IN ('review','missing') ORDER BY m.playlist_id, m.position",
        )?;
        let rows: Vec<(i64, i64, String, String, Option<String>)> =
            q.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
        rows.into_iter()
            .map(|(id, playlist, playlist_name, e, c)| {
                let candidates = c.map(|c| serde_json::from_str(&c)).transpose()?.unwrap_or_default();
                Ok(ReviewItem { id, playlist, playlist_name, entry: serde_json::from_str(&e)?, candidates })
            })
            .collect()
    }

    pub fn import_progress(&self, playlist: i64) -> Result<Option<ImportProgress>> {
        Ok(self
            .db()
            .query_row(
                "SELECT p.name, count(m.id), coalesce(sum(m.state='pending'),0), coalesce(sum(m.state='done'),0), coalesce(sum(m.state='review'),0), coalesce(sum(m.state='missing'),0) \
                 FROM playlist p LEFT JOIN import_item m ON m.playlist_id=p.id WHERE p.id=?1 GROUP BY p.id",
                [playlist],
                |r| Ok(ImportProgress { playlist, name: r.get(0)?, total: r.get(1)?, pending: r.get(2)?, added: r.get(3)?, review: r.get(4)?, missing: r.get(5)? }),
            )
            .optional()?)
    }
}
