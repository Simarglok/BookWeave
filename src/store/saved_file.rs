//! Where the reader has the book: the file the program saved last for a work,
//! in the folder for downloads. Only its path is kept. Whether the book has
//! changed since is told by the news ([`super::News`]): saving the file empties
//! them, and what comes later is not in it. So only chapters count, a cover the
//! reader has chosen ([`super::CoverState`]), and pictures that have come into
//! the text ([`super::Illustrated`]), which are no news otherwise: a new
//! status or summary alone makes no file old, as the list calls it no change.

use super::{Error, Library};
use rusqlite::{Connection, OptionalExtension};
use std::path::{Path, PathBuf};

impl Library {
    /// Remembers the file in place of an earlier one. Call it after
    /// [`Library::downloaded`]. Nothing happens when the work was removed
    /// meanwhile, or when the path is no Unicode (possible only on Windows and
    /// Linux): then the file is there, and only the way to it is not offered.
    pub fn keep_saved_file(&mut self, site: &str, id: &str, file: &Path) -> Result<(), Error> {
        let Some(path) = file.to_str() else {
            return forget(&self.db, site, id);
        };
        let sql = "INSERT OR REPLACE INTO saved_files (work, path)
            SELECT key, ?3 FROM works WHERE site = ?1 AND id = ?2";
        self.db.execute(sql, [site, id, path])?;
        Ok(())
    }

    /// The path as it was kept. The file may be gone.
    pub fn saved_file(&self, site: &str, id: &str) -> Result<Option<PathBuf>, Error> {
        let sql = "SELECT path FROM saved_files
            WHERE work = (SELECT key FROM works WHERE site = ?1 AND id = ?2)";
        let path = self.db.query_row(sql, [site, id], |row| row.get(0));
        Ok(path.optional()?.map(|path: String| path.into()))
    }
}

pub(super) fn forget(db: &Connection, site: &str, id: &str) -> Result<(), Error> {
    let sql = "DELETE FROM saved_files
        WHERE work = (SELECT key FROM works WHERE site = ?1 AND id = ?2)";
    db.execute(sql, [site, id])?;
    Ok(())
}
