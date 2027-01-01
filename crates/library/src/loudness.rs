use crate::{Library, Result};
use rusqlite::{OptionalExtension, params};

impl Library {
    /// Lo fuerte que suena ese archivo y su pico más alto, si ya se ha medido.
    pub fn loudness(&self, key: &str) -> Option<(f64, f64)> {
        let db = self.db();
        let mut q = db.prepare_cached("SELECT lufs, peak FROM loudness WHERE key=?1").ok()?;
        q.query_row([key], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok()?
    }
    pub fn keep_loudness(&self, key: &str, lufs: f64, peak: f64) -> Result<()> {
        self.db().execute("INSERT OR REPLACE INTO loudness VALUES (?1, ?2, ?3)", params![key, lufs, peak])?;
        Ok(())
    }
}
