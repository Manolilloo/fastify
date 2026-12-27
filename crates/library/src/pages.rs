use crate::{Library, Result, now};
use rusqlite::{OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};

/// Cuántas se guardan. Cada una ocupa unos 20 KB.
const KEEP: u32 = 400;

impl Library {
    /// Una respuesta guardada y los segundos que tiene.
    pub fn page<T: DeserializeOwned>(&self, key: &str) -> Option<(T, i64)> {
        let db = self.db();
        let mut q = db.prepare_cached("SELECT data, at FROM page WHERE key=?1").ok()?;
        let (data, at): (String, i64) = q.query_row([key], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok()??;
        // Si el formato ha cambiado, es como si no estuviera.
        Some((serde_json::from_str(&data).ok()?, (now() - at).max(0)))
    }

    pub fn keep_page<T: Serialize>(&self, key: &str, page: &T) -> Result<()> {
        let data = serde_json::to_string(page)?;
        let db = self.db();
        db.execute("INSERT OR REPLACE INTO page VALUES (?1, ?2, ?3)", params![key, now(), data])?;
        db.execute("DELETE FROM page WHERE key IN (SELECT key FROM page ORDER BY at DESC LIMIT -1 OFFSET ?1)", [KEEP])?;
        Ok(())
    }
}
