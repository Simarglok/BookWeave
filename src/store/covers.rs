//! The pictures an author offers as the cover of a work, and the reader's
//! choice. Which addresses these are is found here, when a work is saved;
//! `crate::pictures::loader` loads them.
//!
//! In `pictures`, each address of a work is asked for once. `position` is its
//! place in the first chapter, NULL when it does not stand there any more: then
//! the picture is kept only as long as it is the cover. A row without a
//! `picture` and without a `due` time is not tried again. `twin`: what came was
//! the picture of that other row, which then stands for both. `picture` is the
//! name of a file, see `picture_files.rs`.
//!
//! In `covers`, `picture` is the chosen one, NULL for the drawn cover
//! ("Threads"). `asked`: the question has come up by itself once, or the work
//! had no pictures at first. `changed`: since the book was last downloaded.

use super::loading::{loads_pictures, nobody_waits};
use super::works::to_ms;
use super::{picture_files, Error, Library};
use crate::book::{self, Offered};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::path::Path;
use std::time::SystemTime;

/// How the choice of a cover stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// The author offers none that could be loaded.
    Nothing,
    /// The reader has not been asked yet, and all have come that will soon.
    Ask,
    /// There is one the reader has not seen.
    New,
    /// The reader knows them and can choose again.
    There,
}

/// In [`super::Listed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverState {
    pub offer: Offer,
    /// A picture is about to be loaded for the first time.
    pub loading: bool,
    /// The book has another cover than the one last downloaded.
    pub changed: bool,
}

/// What the reader can choose from, besides the drawn cover.
#[derive(Clone, Debug, PartialEq)]
pub struct Covers {
    /// None: the drawn one.
    pub chosen: Option<i64>,
    pub pictures: Vec<Picture>,
    /// The book of now has no cover at all.
    pub bare: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub key: i64,
    /// The author's description, plain text.
    pub about: String,
    /// The reader has not seen it.
    pub new: bool,
}

/// Takes note of the pictures the first chapter begins with. A part of each
/// saving.
pub(super) fn find(db: &Connection, work: i64, now: i64) -> Result<(), Error> {
    let sql = "SELECT c.body, w.link FROM chapters c JOIN works w ON w.key = c.work
        WHERE c.work = ?1 AND c.removed_at IS NULL ORDER BY c.position, c.key LIMIT 1";
    let first = db.query_row(sql, [work], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    });
    let found = first
        .optional()?
        .map(|(body, link)| book::offered(&body, &link))
        .unwrap_or_default();
    let sql = "INSERT OR IGNORE INTO covers (work, picture, asked, bare, changed)
        VALUES (?1, NULL, ?2, 0, 0)";
    db.execute(sql, params![work, found.is_empty()])?;
    let sql = "UPDATE pictures SET position = NULL WHERE work = ?1";
    db.execute(sql, [work])?;
    for (i, Offered { address, about }) in found.iter().enumerate() {
        let sql = "INSERT INTO pictures (work, address, about, position, tries, due, fresh, seen)
            VALUES (?1, ?2, ?3, ?4, 0, 0, 1, 0)
            ON CONFLICT (work, address) DO UPDATE
            SET about = excluded.about, position = excluded.position";
        db.execute(sql, params![work, address, about, i as i64])?;
    }
    nobody_waits(db, now)?;
    // A picture that has left one address but not the other stays what it is.
    let sql = "SELECT t.key, t.twin FROM pictures t JOIN pictures p ON p.key = t.twin
        WHERE t.work = ?1 AND t.position IS NOT NULL AND p.position IS NULL
        ORDER BY t.position LIMIT 1";
    while let Some((twin, picture)) = db
        .query_row(sql, [work], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?
    {
        moved(db, twin, picture)?;
    }
    tidy(db, work)
}

/// The row with the picture takes the place of the other one.
fn moved(db: &Connection, from: i64, to: i64) -> Result<(), Error> {
    let sql = "DELETE FROM pictures WHERE key = ?1 RETURNING address, position, about";
    let (address, position, about): (String, Option<i64>, String) =
        db.query_row(sql, [from], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
    let sql = "UPDATE pictures SET address = ?2, position = ?3, about = ?4 WHERE key = ?1";
    db.execute(sql, params![to, address, position, about])?;
    Ok(())
}

/// For works saved before BookWeave looked for pictures.
pub(super) fn find_in_old_works(db: &mut Connection) -> Result<(), Error> {
    // The program ended in the middle of a first attempt.
    db.execute("UPDATE pictures SET fresh = 0 WHERE tries > 0", [])?;
    let works: Vec<i64> = {
        let sql = "SELECT key FROM works WHERE key NOT IN (SELECT work FROM covers)";
        let mut rows = db.prepare(sql)?;
        let works = rows.query_map([], |row| row.get(0))?;
        works.collect::<Result<_, _>>()?
    };
    for work in works {
        let change = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // One that cannot be read must not hold up the others.
        if find(&change, work, to_ms(SystemTime::now())).is_ok() {
            change.execute("UPDATE covers SET bare = 1 WHERE work = ?1", [work])?;
            change.commit()?;
        }
    }
    Ok(())
}

/// Deletes pictures that are of no use any more. As long as one is on its way,
/// those that have left the chapter stay: it may be one of them under another
/// address.
fn tidy(db: &Connection, work: i64) -> Result<(), Error> {
    let sql = "DELETE FROM pictures WHERE work = ?1 AND position IS NULL
        AND key IS NOT (SELECT picture FROM covers WHERE work = ?1)
        AND (picture IS NULL OR NOT EXISTS (SELECT 1 FROM pictures p WHERE p.work = ?1
            AND p.position IS NOT NULL AND p.picture IS NULL AND p.due IS NOT NULL))";
    db.execute(sql, [work])?;
    Ok(())
}

pub(super) fn state(db: &Connection, work: i64) -> Result<CoverState, Error> {
    let sql = "SELECT asked, changed FROM covers WHERE work = ?1";
    let known = db.query_row(sql, [work], |row| Ok((row.get(0)?, row.get(1)?)));
    let (asked, changed) = known.optional()?.unwrap_or((true, false));
    let sql = "SELECT count(picture), count(picture) FILTER (WHERE NOT seen),
            count(*) FILTER (WHERE fresh AND position IS NOT NULL)
        FROM pictures WHERE work = ?1";
    let (there, new, loading): (u32, u32, u32) = db.query_row(sql, [work], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    let loading = if loads_pictures(db)? { loading } else { 0 };
    let offer = match (there, asked) {
        (0, _) => Offer::Nothing,
        (_, false) if loading == 0 => Offer::Ask,
        (_, false) => Offer::Nothing,
        _ if new > 0 => Offer::New,
        _ => Offer::There,
    };
    Ok(CoverState {
        offer,
        loading: loading > 0,
        changed,
    })
}

/// The attempt has brought nothing.
pub(super) fn failed(db: &Connection, key: i64) -> Result<(), Error> {
    let sql = "UPDATE pictures SET fresh = 0 WHERE key = ?1 RETURNING work";
    let work = db.query_row(sql, [key], |row| row.get(0)).optional()?;
    work.map_or(Ok(()), |work| tidy(db, work))
}

/// The picture has come.
pub(super) fn keep(db: &Connection, all: &Path, key: i64, picture: &[u8]) -> Result<(), Error> {
    let sql = "SELECT work, address FROM pictures WHERE key = ?1";
    let row = db.query_row(sql, [key], |row| Ok((row.get(0)?, row.get(1)?)));
    let Some((work, address)): Option<(i64, String)> = row.optional()? else {
        return Ok(());
    };
    let sql = "SELECT key, position FROM pictures
        WHERE work = ?1 AND substr(picture, ?2) = ?3 ORDER BY position IS NOT NULL LIMIT 1";
    let content = picture_files::content(picture);
    let same = params![work, picture_files::CONTENT as i64, content];
    let same = db.query_row(sql, same, |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, Option<i64>>(1)?))
    });
    match same.optional()? {
        None => {
            let folder = picture_files::folder_of(db, all, work)?;
            let name = picture_files::write(&folder, &address, picture)?;
            let sql = "UPDATE pictures SET picture = ?2, due = NULL, fresh = 0 WHERE key = ?1";
            db.execute(sql, params![key, name])?;
            // It was chosen before its file was lost: the book lacks it.
            let sql = "UPDATE illustrated SET build_at = 0
                WHERE work = ?1 AND work IN (SELECT work FROM covers WHERE picture = ?2)";
            db.execute(sql, [work, key])?;
        }
        // It only has another address now. The reader knows it.
        Some((old, None)) => {
            moved(db, key, old)?;
            whole(db, all, work, old, picture)?;
        }
        // Twice in the chapter: once is enough.
        Some((twin, Some(_))) => {
            let sql = "UPDATE pictures SET twin = ?2, due = NULL, fresh = 0 WHERE key = ?1";
            db.execute(sql, [key, twin])?;
            whole(db, all, work, twin, picture)?;
            // Chosen before its file was lost, and now there as the other one.
            let sql = "UPDATE covers SET picture = ?2 WHERE work = ?3 AND picture = ?1";
            if db.execute(sql, [key, twin, work])? > 0 {
                let sql = "UPDATE illustrated SET build_at = 0 WHERE work = ?1";
                db.execute(sql, [work])?;
            }
        }
    }
    tidy(db, work)
}

/// The row has this picture. Its file may be damaged, and here is a good one.
fn whole(db: &Connection, all: &Path, work: i64, key: i64, picture: &[u8]) -> Result<(), Error> {
    let folder = picture_files::folder_of(db, all, work)?;
    let sql = "SELECT address, picture FROM pictures WHERE key = ?1";
    let (address, name): (String, String) =
        db.query_row(sql, [key], |row| Ok((row.get(0)?, row.get(1)?)))?;
    if !picture_files::is_whole(&folder, &name) {
        let name = picture_files::write(&folder, &address, picture)?;
        let sql = "UPDATE pictures SET picture = ?2 WHERE key = ?1";
        db.execute(sql, params![key, name])?;
    }
    Ok(())
}

/// The reader has the book with its cover of now. True if that was another one
/// than in the book before.
pub(super) fn downloaded(db: &Connection, site: &str, id: &str) -> Result<bool, Error> {
    let sql = "UPDATE covers SET changed = 0 WHERE changed
        AND work = (SELECT key FROM works WHERE site = ?1 AND id = ?2)";
    Ok(db.execute(sql, [site, id])? > 0)
}

/// The book was built, and with a cover.
pub(super) fn built(db: &Connection, site: &str, id: &str) -> Result<(), Error> {
    let sql = "UPDATE covers SET bare = 0
        WHERE bare AND work = (SELECT key FROM works WHERE site = ?1 AND id = ?2)";
    db.execute(sql, [site, id])?;
    Ok(())
}

impl Library {
    /// None when there is no such work.
    pub fn covers(&self, site: &str, id: &str) -> Result<Option<Covers>, Error> {
        let Some((work, chosen)) = chosen(&self.db, site, id)? else {
            return Ok(None);
        };
        // First those of now, then a chosen one that has left the chapter.
        let sql = "SELECT key, about, NOT seen FROM pictures
            WHERE work = ?1 AND picture IS NOT NULL ORDER BY position IS NULL, position, key";
        let mut rows = self.db.prepare(sql)?;
        let pictures = rows.query_map([work], |row| {
            Ok(Picture {
                key: row.get(0)?,
                about: row.get(1)?,
                new: row.get(2)?,
            })
        })?;
        let pictures: Vec<Picture> = pictures.collect::<Result<_, _>>()?;
        let sql = "SELECT bare FROM covers WHERE work = ?1";
        let bare = self.db.query_row(sql, [work], |row| row.get(0));
        Ok(Some(Covers {
            // While a lost file is on its way again, the book has the drawn one.
            chosen: chosen.filter(|key| pictures.iter().any(|p| p.key == *key)),
            bare: bare.optional()?.unwrap_or(false),
            pictures,
        }))
    }

    /// The file of a picture, if it belongs to this work.
    pub fn picture(&self, site: &str, id: &str, key: i64) -> Result<Option<Vec<u8>>, Error> {
        let sql = "SELECT w.key, p.picture FROM pictures p JOIN works w ON w.key = p.work
            WHERE w.site = ?1 AND w.id = ?2 AND p.key = ?3 AND p.picture IS NOT NULL";
        let found = self.db.query_row(sql, params![site, id, key], |row| {
            Ok((row.get(0)?, row.get::<_, String>(1)?))
        });
        match found.optional()? {
            Some((work, name)) => self.picture_file(work, &name),
            None => Ok(None),
        }
    }

    /// The file of the picture that is the cover. None: the drawn one is.
    pub(super) fn chosen_picture(&self, site: &str, id: &str) -> Result<Option<Vec<u8>>, Error> {
        match chosen(&self.db, site, id)? {
            Some((_, Some(key))) => self.picture(site, id, key),
            _ => Ok(None),
        }
    }

    /// The reader's choice; None is the drawn cover. False when the work has no
    /// such picture. If this changes the cover of the book, the work counts as saved anew,
    /// so that its book is outdated until it is built.
    pub fn choose_cover(
        &mut self,
        site: &str,
        id: &str,
        key: Option<i64>,
        now: SystemTime,
    ) -> Result<bool, Error> {
        if let Some(key) = key {
            if self.picture(site, id, key)?.is_none() {
                return Ok(false);
            }
        }
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let Some((work, before)) = chosen(&change, site, id)? else {
            return Ok(false);
        };
        let sql = "SELECT 1 FROM covers WHERE work = ?1 AND bare";
        let bare = change.query_row(sql, [work], |_| Ok(())).optional()?;
        if before != key || bare.is_some() {
            let sql = "UPDATE covers SET picture = ?2, changed = 1 WHERE work = ?1";
            change.execute(sql, params![work, key])?;
            // A second at least: some callers see only whole ones.
            let sql = "UPDATE works SET saved_at = max(?2, saved_at + 1000) WHERE key = ?1";
            change.execute(sql, [work, to_ms(now)])?;
        }
        seen(&change, work, key.as_slice())?;
        tidy(&change, work)?;
        change.commit()?;
        Ok(true)
    }

    /// The reader has these pictures of the work before them. One that came
    /// too late for that is still new.
    pub fn saw_covers(&mut self, site: &str, id: &str, keys: &[i64]) -> Result<(), Error> {
        if let Some((work, _)) = chosen(&self.db, site, id)? {
            seen(&self.db, work, keys)?;
        }
        Ok(())
    }

    /// The question comes up by itself now, and for none of the works that are
    /// ready for it a second time.
    pub fn asked_about_covers(&mut self) -> Result<(), Error> {
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let works: Vec<i64> = {
            let mut rows = change.prepare("SELECT work FROM covers WHERE NOT asked")?;
            let works = rows.query_map([], |row| row.get(0))?;
            works.collect::<Result<_, _>>()?
        };
        for work in works {
            if state(&change, work)?.offer == Offer::Ask {
                change.execute("UPDATE covers SET asked = 1 WHERE work = ?1", [work])?;
            }
        }
        Ok(change.commit()?)
    }
}

/// The key of the work and of its chosen picture.
fn chosen(db: &Connection, site: &str, id: &str) -> Result<Option<(i64, Option<i64>)>, Error> {
    let sql = "SELECT w.key, c.picture FROM works w LEFT JOIN covers c ON c.work = w.key
        WHERE w.site = ?1 AND w.id = ?2";
    let found = db.query_row(sql, [site, id], |row| Ok((row.get(0)?, row.get(1)?)));
    Ok(found.optional()?)
}

fn seen(db: &Connection, work: i64, keys: &[i64]) -> Result<(), Error> {
    db.execute("UPDATE covers SET asked = 1 WHERE work = ?1", [work])?;
    for key in keys {
        let sql = "UPDATE pictures SET seen = 1 WHERE work = ?1 AND key = ?2";
        db.execute(sql, [work, *key])?;
    }
    Ok(())
}
