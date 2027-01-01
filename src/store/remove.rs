//! Removing a work with everything saved of it. Only the reader's own,
//! confirmed wish leads here: it is the one way in which saved text is deleted.
//!
//! The database forgets the work in one transaction and notes in
//! `removed_works` that its files have to go: the book and the pictures. They are deleted after that. What
//! a stop or an open file leaves behind goes at the next start or the next try.

use super::books::{sync_folder, with};
use super::{at, picture_files, Error, Library};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::{fs, io};

impl Library {
    /// Deletes the work, its chapters with the earlier texts, what is known of
    /// it on its site, a loaded version that waits, where its book was saved,
    /// its pictures and its book, but not the file the reader has. False when there was
    /// nothing of it. After an error everything is as it was.
    pub fn remove(&mut self, site: &str, id: &str) -> Result<bool, Error> {
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let sql = "SELECT key FROM works WHERE site = ?1 AND id = ?2";
        let key: Option<i64> = change
            .query_row(sql, [site, id], |row| row.get(0))
            .optional()?;
        let mut rows = 0;
        for table in ["waiting_works", "follows"] {
            let sql = format!("DELETE FROM {table} WHERE site = ?1 AND id = ?2");
            rows += change.execute(&sql, [site, id])?;
        }
        if let Some(key) = key {
            for table in ["earlier_texts", "news"] {
                let sql = format!(
                    "DELETE FROM {table} WHERE chapter IN (SELECT key FROM chapters WHERE work = ?1)"
                );
                change.execute(&sql, [key])?;
            }
            for table in [
                "chapters",
                "earlier_works",
                "series",
                "work_lists",
                "saved_files",
                "covers",
                "pictures",
                "illustrations",
                "illustrated",
            ] {
                change.execute(&format!("DELETE FROM {table} WHERE work = ?1"), [key])?;
            }
            // A table that is forgotten here makes this fail: it refers to the work.
            change.execute("DELETE FROM works WHERE key = ?1", [key])?;
            let sql = "INSERT OR IGNORE INTO removed_works (site, id) VALUES (?1, ?2)";
            change.execute(sql, [site, id])?;
        }
        change.commit()?;
        // The work is gone. A file that cannot be deleted now waits.
        let _ = self.clear_removed();
        Ok(key.is_some() || rows > 0)
    }

    /// Deletes the books and pictures of removed works that are still there. On Windows one
    /// that a program has open cannot be deleted; it is tried again later.
    pub fn clear_removed(&self) -> Result<(), Error> {
        let mut rows = self.db.prepare("SELECT site, id FROM removed_works")?;
        let all = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let all: Vec<(String, String)> = all.collect::<Result<_, _>>()?;
        let mut result = Ok(());
        for (site, id) in &all {
            match self.delete_files(site, id) {
                Ok(()) => forget(&self.db, site, id)?,
                Err(error) => result = Err(error),
            }
        }
        result
    }

    fn delete_files(&self, site: &str, id: &str) -> Result<(), Error> {
        let path = self.book_path(site, id)?;
        for file in [with(&path, "part"), with(&path, "new"), path] {
            match fs::remove_file(&file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(at(&file)(e)),
                _ => {}
            }
        }
        sync_folder(&self.folder.join("books"));
        let pictures = picture_files::folder(&self.folder, site, id)?;
        match fs::remove_dir_all(&pictures) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(at(&pictures)(e)),
            _ => {}
        }
        sync_folder(&self.folder.join("pictures"));
        Ok(())
    }
}

/// No file of this work has to go any more. Also when it is saved anew: the
/// book there is then its own.
pub(super) fn forget(db: &Connection, site: &str, id: &str) -> Result<(), Error> {
    let sql = "DELETE FROM removed_works WHERE site = ?1 AND id = ?2";
    db.execute(sql, params![site, id])?;
    Ok(())
}
