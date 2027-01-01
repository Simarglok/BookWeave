//! The pictures an author offers as the cover of a work, and the reader's
//! choice. Which addresses these are is found here, when a work is saved;
//! `crate::pictures::covers` loads them.
//!
//! In `pictures`, each address of a work is asked for once. `position` is its
//! place in the first chapter, NULL when it does not stand there any more: then
//! the picture is kept only as long as it is the cover. A row without a
//! `picture` and without a `due` time is not tried again.
//!
//! In `covers`, `picture` is the chosen one, NULL for the drawn cover
//! ("Threads"). `asked`: the question has come up by itself once, or the work
//! had no pictures at first. `changed`: since the book was last downloaded.

use super::works::{from_ms, to_ms};
use super::{Error, Library};
use crate::book::{self, Offered};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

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
}
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub key: i64,
    /// The author's description, plain text.
    pub about: String,
    /// The reader has not seen it.
    pub new: bool,
}

/// The next picture to load.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub key: i64,
    pub address: String,
    /// Attempts that failed.
    pub tries: u32,
    /// Not before this time.
    pub due: SystemTime,
}

/// Wakes who loads the pictures when there may be something to load, or when
/// the library is closed.
#[derive(Default)]
pub struct Bell {
    rung: Mutex<bool>,
    changed: Condvar,
}
impl Bell {
    pub(super) fn ring(&self) {
        *self.rung.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_all();
    }
    /// Until it rings or has rung since the last call, at most for this time.
    pub fn wait(&self, time: Duration) {
        let rung = self.rung.lock().unwrap_or_else(PoisonError::into_inner);
        let waited = self.changed.wait_timeout_while(rung, time, |rung| !*rung);
        *waited.unwrap_or_else(PoisonError::into_inner).0 = false;
    }
}

/// Takes note of the pictures the first chapter begins with. A part of each
/// saving.
pub(super) fn find(db: &Connection, work: i64) -> Result<(), Error> {
    let sql = "SELECT c.body, w.link FROM chapters c JOIN works w ON w.key = c.work
        WHERE c.work = ?1 AND c.removed_at IS NULL ORDER BY c.position, c.key LIMIT 1";
    let first = db.query_row(sql, [work], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    });
    let found = first
        .optional()?
        .map(|(body, link)| book::offered(&body, &link))
        .unwrap_or_default();
    let sql = "INSERT OR IGNORE INTO covers (work, picture, asked, changed)
        VALUES (?1, NULL, ?2, 0)";
    db.execute(sql, params![work, found.is_empty()])?;
    let sql = "UPDATE pictures SET position = NULL WHERE work = ?1";
    db.execute(sql, [work])?;
    for (i, Offered { address, about }) in found.iter().enumerate() {
        let sql = "INSERT INTO pictures (work, address, about, position, tries, due, seen)
            VALUES (?1, ?2, ?3, ?4, 0, 0, 0)
            ON CONFLICT (work, address) DO UPDATE
            SET about = excluded.about, position = excluded.position";
        db.execute(sql, params![work, address, about, i as i64])?;
    }
    tidy(db, work)
}

/// For works saved before BookWeave looked for pictures.
pub(super) fn find_in_old_works(db: &mut Connection) -> Result<(), Error> {
    let change = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let works: Vec<i64> = {
        let sql = "SELECT key FROM works WHERE key NOT IN (SELECT work FROM covers)";
        let mut rows = change.prepare(sql)?;
        let works = rows.query_map([], |row| row.get(0))?;
        works.collect::<Result<_, _>>()?
    };
    for work in works {
        find(&change, work)?;
    }
    Ok(change.commit()?)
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
            count(due) FILTER (WHERE picture IS NULL AND position IS NOT NULL AND tries = 0)
        FROM pictures WHERE work = ?1";
    let (there, new, loading): (u32, u32, u32) = db.query_row(sql, [work], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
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

/// The reader has the book with its cover of now. True if that was another one
/// than in the book before.
pub(super) fn downloaded(db: &Connection, site: &str, id: &str) -> Result<bool, Error> {
    let sql = "UPDATE covers SET changed = 0 WHERE changed
        AND work = (SELECT key FROM works WHERE site = ?1 AND id = ?2)";
    Ok(db.execute(sql, [site, id])? > 0)
}

impl Library {
    pub(crate) fn bell(&self) -> Arc<Bell> {
        self.bell.clone()
    }

    /// The one that is due first, perhaps later than now.
    pub fn next_picture(&self) -> Result<Option<Wanted>, Error> {
        let sql = "SELECT key, address, tries, due FROM pictures
            WHERE picture IS NULL AND due IS NOT NULL AND position IS NOT NULL
            ORDER BY due, key LIMIT 1";
        let wanted = self.db.query_row(sql, [], |row| {
            Ok(Wanted {
                key: row.get(0)?,
                address: row.get(1)?,
                tries: row.get(2)?,
                due: from_ms(row.get(3)?),
            })
        });
        Ok(wanted.optional()?)
    }

    /// What has come of [`Library::next_picture`]: the picture as
    /// `crate::pictures` has written it anew, or when to try again. Nothing
    /// happens when the work or the picture in it is gone meanwhile.
    pub fn keep_picture(
        &mut self,
        key: i64,
        result: Result<Vec<u8>, Option<SystemTime>>,
    ) -> Result<(), Error> {
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let sql = "SELECT work, address, position, about FROM pictures WHERE key = ?1";
        let row = change.query_row(sql, [key], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, String>(3)?,
            ))
        });
        let Some((work, address, position, about)) = row.optional()? else {
            return Ok(());
        };
        match result {
            Err(again) => {
                let sql = "UPDATE pictures SET tries = tries + 1, due = ?2 WHERE key = ?1";
                change.execute(sql, params![key, again.map(to_ms)])?;
            }
            Ok(picture) => {
                let sql = "SELECT key, position FROM pictures
                    WHERE work = ?1 AND picture = ?2 ORDER BY position IS NOT NULL LIMIT 1";
                let same = change.query_row(sql, params![work, picture], |row| {
                    Ok((row.get::<_, i64>(0)?, row.get::<_, Option<i64>>(1)?))
                });
                match same.optional()? {
                    None => {
                        let sql = "UPDATE pictures SET picture = ?2, due = NULL WHERE key = ?1";
                        change.execute(sql, params![key, picture])?;
                    }
                    // It only has another address now. The reader knows it.
                    Some((old, None)) => {
                        change.execute("DELETE FROM pictures WHERE key = ?1", [key])?;
                        let sql = "UPDATE pictures SET address = ?2, position = ?3, about = ?4
                            WHERE key = ?1";
                        change.execute(sql, params![old, address, position, about])?;
                    }
                    // Twice in the chapter: once is enough.
                    Some(_) => {
                        let sql = "UPDATE pictures SET due = NULL WHERE key = ?1";
                        change.execute(sql, [key])?;
                    }
                }
            }
        }
        tidy(&change, work)?;
        Ok(change.commit()?)
    }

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
        Ok(Some(Covers {
            chosen,
            pictures: pictures.collect::<Result<_, _>>()?,
        }))
    }

    /// The file of a picture, if it belongs to this work.
    pub fn picture(&self, site: &str, id: &str, key: i64) -> Result<Option<Vec<u8>>, Error> {
        let sql = "SELECT p.picture FROM pictures p JOIN works w ON w.key = p.work
            WHERE w.site = ?1 AND w.id = ?2 AND p.key = ?3 AND p.picture IS NOT NULL";
        let found = self
            .db
            .query_row(sql, params![site, id, key], |row| row.get(0));
        Ok(found.optional()?)
    }

    /// The file of the picture that is the cover. None: the drawn one is.
    pub(super) fn chosen_picture(&self, site: &str, id: &str) -> Result<Option<Vec<u8>>, Error> {
        match chosen(&self.db, site, id)? {
            Some((_, Some(key))) => self.picture(site, id, key),
            _ => Ok(None),
        }
    }

    /// The reader's choice; None is the drawn cover. False when the work has no
    /// such picture. If this changes the cover, the work counts as saved anew,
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
        if before != key {
            let sql = "UPDATE covers SET picture = ?2, changed = 1 WHERE work = ?1";
            change.execute(sql, params![work, key])?;
            // A second at least: some callers see only whole ones.
            let sql = "UPDATE works SET saved_at = max(?2, saved_at + 1000) WHERE key = ?1";
            change.execute(sql, [work, to_ms(now)])?;
        }
        seen(&change, work)?;
        tidy(&change, work)?;
        change.commit()?;
        Ok(true)
    }

    /// The reader has the pictures of this work before them.
    pub fn saw_covers(&mut self, site: &str, id: &str) -> Result<(), Error> {
        if let Some((work, _)) = chosen(&self.db, site, id)? {
            seen(&self.db, work)?;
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

fn seen(db: &Connection, work: i64) -> Result<(), Error> {
    db.execute("UPDATE covers SET asked = 1 WHERE work = ?1", [work])?;
    let sql = "UPDATE pictures SET seen = 1 WHERE work = ?1 AND picture IS NOT NULL";
    db.execute(sql, [work])?;
    Ok(())
}
