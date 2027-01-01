//! The pictures an author offers as the cover of a work, and the reader's
//! choice. Which addresses these are is found here, when a work is saved;
//! `crate::pictures::covers` loads them.
//!
//! In `pictures`, each address of a work is asked for once. `position` is its
//! place in the first chapter, NULL when it does not stand there any more: then
//! the picture is kept only as long as it is the cover. A row without a
//! `picture` and without a `due` time is not tried again. `twin`: what came was
//! the picture of that other row, which then stands for both.
//!
//! In `covers`, `picture` is the chosen one, NULL for the drawn cover
//! ("Threads"). `asked`: the question has come up by itself once, or the work
//! had no pictures at first. `changed`: since the book was last downloaded.

use super::works::{from_ms, to_ms};
use super::{Error, Library};
use crate::book::{self, Offered};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::HashMap;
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

/// The next picture to load.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub key: i64,
    pub address: String,
    /// Attempts that failed.
    pub tries: u32,
    /// Not before this time, also because of its site.
    pub due: SystemTime,
    /// So many times in a row the site has said that it is busy.
    pub refusals: u32,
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

/// Host, until when it is left alone, and how often it has refused. Without
/// what is long past, and what only a wrong clock can have written.
fn busy_sites(db: &Connection, now: i64) -> Result<HashMap<String, (i64, u32)>, Error> {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let sql = "SELECT host, until, refusals FROM busy_sites WHERE until BETWEEN ?1 AND ?2";
    let mut rows = db.prepare(sql)?;
    let rows = rows.query_map([now - 30 * DAY, now + 14 * DAY], |row| {
        Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The reader is asked without the pictures of busy sites.
fn nobody_waits(db: &Connection, now: i64) -> Result<(), Error> {
    let mut busy = busy_sites(db, now)?;
    busy.retain(|_, (until, _)| *until > now);
    if busy.is_empty() {
        return Ok(());
    }
    let fresh: Vec<(i64, String)> = {
        let mut rows = db.prepare("SELECT key, address FROM pictures WHERE fresh")?;
        let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    for (key, address) in fresh {
        if host(&address).is_some_and(|host| busy.contains_key(&host)) {
            db.execute("UPDATE pictures SET fresh = 0 WHERE key = ?1", [key])?;
        }
    }
    Ok(())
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
    let change = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let works: Vec<i64> = {
        let sql = "SELECT key FROM works WHERE key NOT IN (SELECT work FROM covers)";
        let mut rows = change.prepare(sql)?;
        let works = rows.query_map([], |row| row.get(0))?;
        works.collect::<Result<_, _>>()?
    };
    for work in works {
        find(&change, work, to_ms(SystemTime::now()))?;
        change.execute("UPDATE covers SET bare = 1 WHERE work = ?1", [work])?;
    }
    // The program ended in the middle of a first attempt.
    change.execute("UPDATE pictures SET fresh = 0 WHERE tries > 0", [])?;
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
            count(*) FILTER (WHERE fresh AND position IS NOT NULL)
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

/// The book was built, and with a cover.
pub(super) fn built(db: &Connection, site: &str, id: &str) -> Result<(), Error> {
    let sql = "UPDATE covers SET bare = 0
        WHERE bare AND work = (SELECT key FROM works WHERE site = ?1 AND id = ?2)";
    db.execute(sql, [site, id])?;
    Ok(())
}

impl Library {
    pub(crate) fn bell(&self) -> Arc<Bell> {
        self.bell.clone()
    }

    /// The one that is due first, perhaps later than now.
    pub fn next_picture(&self, now: SystemTime) -> Result<Option<Wanted>, Error> {
        let busy = busy_sites(&self.db, to_ms(now))?;
        let sql = "SELECT key, address, tries, due FROM pictures
            WHERE picture IS NULL AND due IS NOT NULL AND position IS NOT NULL";
        let mut rows = self.db.prepare(sql)?;
        let rows = rows.query_map([], |row| {
            let address: String = row.get(1)?;
            let (until, refusals) = host(&address)
                .and_then(|host| busy.get(&host).copied())
                .unwrap_or((i64::MIN, 0));
            let due = until.max(row.get(3)?);
            let wanted = Wanted {
                key: row.get(0)?,
                address,
                tries: row.get(2)?,
                due: from_ms(due),
                refusals,
            };
            Ok(((due, wanted.key), wanted))
        })?;
        let all: Vec<_> = rows.collect::<Result<_, _>>()?;
        Ok(all.into_iter().min_by_key(|(order, _)| *order).map(|w| w.1))
    }

    /// The file is there and is about to be looked at: an attempt, whatever
    /// happens now. If nothing more is heard of it, the next one is at `again`.
    pub fn picture_came(
        &mut self,
        wanted: &Wanted,
        again: Option<SystemTime>,
    ) -> Result<(), Error> {
        let sql = "UPDATE pictures SET tries = ?2, due = ?3 WHERE key = ?1";
        let again = again.map(to_ms);
        self.db
            .execute(sql, params![wanted.key, wanted.tries + 1, again])?;
        self.site_answers(wanted)
    }

    /// The site is not busy any more.
    pub fn site_answers(&mut self, wanted: &Wanted) -> Result<(), Error> {
        let sql = "DELETE FROM busy_sites WHERE host = ?1";
        self.db.execute(sql, [host(&wanted.address)])?;
        Ok(())
    }

    /// Nothing has come of [`Library::next_picture`]. None: no other attempt.
    pub fn no_picture(&mut self, wanted: &Wanted, again: Option<SystemTime>) -> Result<(), Error> {
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let sql = "UPDATE pictures SET tries = ?2, due = ?3, fresh = 0 WHERE key = ?1
            RETURNING work";
        let row = params![wanted.key, wanted.tries + 1, again.map(to_ms)];
        let work = change.query_row(sql, row, |row| row.get(0)).optional()?;
        if let Some(work) = work {
            tidy(&change, work)?;
        }
        Ok(change.commit()?)
    }

    /// The site of this picture is busy: nothing from it before this time,
    /// also for works that are saved meanwhile.
    pub fn leave_alone(
        &mut self,
        wanted: &Wanted,
        until: SystemTime,
        now: SystemTime,
    ) -> Result<(), Error> {
        let Some(host) = host(&wanted.address) else {
            return Ok(());
        };
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let sql = "INSERT OR REPLACE INTO busy_sites (host, until, refusals) VALUES (?1, ?2, ?3)";
        change.execute(sql, params![host, to_ms(until), wanted.refusals + 1])?;
        nobody_waits(&change, to_ms(now))?;
        Ok(change.commit()?)
    }

    /// The picture as `crate::pictures` has written it anew. Nothing happens
    /// when the work or the picture in it is gone meanwhile.
    pub fn keep_picture(&mut self, wanted: &Wanted, picture: &[u8]) -> Result<(), Error> {
        let key = wanted.key;
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let sql = "SELECT work FROM pictures WHERE key = ?1";
        let row = change.query_row(sql, [key], |row| row.get::<_, i64>(0));
        let Some(work) = row.optional()? else {
            return Ok(());
        };
        let sql = "SELECT key, position FROM pictures
            WHERE work = ?1 AND picture = ?2 ORDER BY position IS NOT NULL LIMIT 1";
        let same = change.query_row(sql, params![work, picture], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Option<i64>>(1)?))
        });
        match same.optional()? {
            None => {
                let sql = "UPDATE pictures SET picture = ?2, due = NULL, fresh = 0 WHERE key = ?1";
                change.execute(sql, params![key, picture])?;
            }
            // It only has another address now. The reader knows it.
            Some((old, None)) => moved(&change, key, old)?,
            // Twice in the chapter: once is enough.
            Some((twin, Some(_))) => {
                let sql = "UPDATE pictures SET twin = ?2, due = NULL, fresh = 0 WHERE key = ?1";
                change.execute(sql, [key, twin])?;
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
        let sql = "SELECT bare FROM covers WHERE work = ?1";
        let bare = self.db.query_row(sql, [work], |row| row.get(0));
        Ok(Some(Covers {
            chosen,
            bare: bare.optional()?.unwrap_or(false),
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

fn host(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    url.host_str().map(Into::into)
}
