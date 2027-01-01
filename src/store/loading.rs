//! Which picture is asked for next, and what has become of it. The covers on
//! offer (`covers.rs`) and the pictures of the text (`illustrations.rs`) each
//! have a table of their own; an address that stands in both is asked for once.

use super::works::{from_ms, to_ms};
use super::{covers, illustrations, picture_files, Error, Library};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::HashMap;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

pub(super) const HOUR: Duration = Duration::from_secs(60 * 60);
/// The setting that lets BookWeave ask the sites that pictures are on.
const PICTURES: &str = "pictures";

/// By time, then purpose, place and key.
type Order = (i64, i64, i64, i64);

/// The next picture to load.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    /// What it is for: a cover on offer, a picture in the text, or both.
    pub cover: Option<i64>,
    pub illustration: Option<i64>,
    pub address: String,
    /// The file, when it is already here: for the other purpose or another work.
    pub kept: Option<Vec<u8>>,
    /// Attempts that failed.
    pub tries: u32,
    /// Not before this time, also because of its site.
    pub due: SystemTime,
    /// So many times in a row the site has said that it is busy.
    pub refusals: u32,
    /// When it was given out.
    pub now: SystemTime,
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

pub(super) fn host(address: &str) -> Option<String> {
    let url = url::Url::parse(address).ok()?;
    url.host_str().map(Into::into)
}

pub(super) fn loads_pictures(db: &Connection) -> Result<bool, Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM settings WHERE name = ?1 AND value = 'no')";
    Ok(!db.query_row(sql, [PICTURES], |row| row.get::<_, bool>(0))?)
}

/// Host, until when it is left alone, and how often it has refused. Without
/// what is long past, and what only a wrong clock can have written.
pub(super) fn busy_sites(db: &Connection, now: i64) -> Result<HashMap<String, (i64, u32)>, Error> {
    const DAY: i64 = 24 * 60 * 60 * 1000;
    let sql = "SELECT host, until, refusals FROM busy_sites WHERE until BETWEEN ?1 AND ?2";
    let mut rows = db.prepare(sql)?;
    let rows = rows.query_map([now - 30 * DAY, now + 14 * DAY], |row| {
        Ok((row.get(0)?, (row.get(1)?, row.get(2)?)))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Neither the reader nor a book waits for the pictures of busy sites.
pub(super) fn nobody_waits(db: &Connection, now: i64) -> Result<(), Error> {
    let mut busy = busy_sites(db, now)?;
    busy.retain(|_, (until, _)| *until > now);
    if busy.is_empty() {
        return Ok(());
    }
    for table in ["pictures", "illustrations"] {
        let fresh: Vec<(i64, String)> = {
            let sql = format!("SELECT key, address FROM {table} WHERE fresh");
            let mut rows = db.prepare(&sql)?;
            let rows = rows.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        for (key, address) in fresh {
            if host(&address).is_some_and(|host| busy.contains_key(&host)) {
                let sql = format!("UPDATE {table} SET fresh = 0 WHERE key = ?1");
                db.execute(&sql, [key])?;
            }
        }
    }
    Ok(())
}

impl Library {
    pub(crate) fn bell(&self) -> std::sync::Arc<Bell> {
        self.bell.clone()
    }

    /// Whether the reader wants pictures from other sites. At first they do.
    pub fn loads_pictures(&self) -> Result<bool, Error> {
        loads_pictures(&self.db)
    }

    /// With a no, nothing is asked for any more; what is there stays.
    pub fn load_pictures(&mut self, yes: bool) -> Result<(), Error> {
        self.set(PICTURES, if yes { "yes" } else { "no" })?;
        self.bell.ring();
        Ok(())
    }

    /// The one that is due first, perhaps later than now. First the covers on
    /// offer: the reader waits for that question. Then the first pictures of
    /// all works, so that one work with many does not hold up the others.
    pub fn next_picture(&self, now: SystemTime) -> Result<Option<Wanted>, Error> {
        if !self.loads_pictures()? {
            return Ok(None);
        }
        let busy = busy_sites(&self.db, to_ms(now))?;
        let sql = "SELECT 0, 0, key, work, address, tries, due FROM pictures
                WHERE picture IS NULL AND due IS NOT NULL AND (position IS NOT NULL
                    OR key IN (SELECT picture FROM covers))
            UNION ALL SELECT 1, position, key, work, address, tries, due FROM illustrations
                WHERE picture IS NULL AND due IS NOT NULL";
        let mut rows = self.db.prepare(sql)?;
        let mut rows = rows.query([])?;
        let mut first: Option<(Order, i64, String, u32, u32)> = None;
        while let Some(row) = rows.next()? {
            let address: String = row.get(4)?;
            let (until, refusals) = host(&address)
                .and_then(|host| busy.get(&host).copied())
                .unwrap_or((i64::MIN, 0));
            let due = until.max(row.get(6)?);
            let order: Order = (due, row.get(0)?, row.get(1)?, row.get(2)?);
            if first.as_ref().is_none_or(|(o, ..)| order < *o) {
                let (work, tries): (i64, u32) = (row.get(3)?, row.get(5)?);
                first = Some((order, work, address, tries, refusals));
            }
        }
        let Some((order, work, address, tries, refusals)) = first else {
            return Ok(None);
        };
        let of = params![work, address];
        let sql = "SELECT key FROM pictures WHERE work = ?1 AND address = ?2
            AND picture IS NULL AND due IS NOT NULL AND (position IS NOT NULL
                OR key IN (SELECT picture FROM covers))";
        let cover = self.db.query_row(sql, of, |row| row.get(0)).optional()?;
        let sql = "SELECT key FROM illustrations WHERE work = ?1 AND address = ?2
            AND picture IS NULL AND due IS NOT NULL";
        let illustration = self.db.query_row(sql, of, |row| row.get(0)).optional()?;
        let kept = self.kept(work, &address)?;
        Ok(Some(Wanted {
            cover,
            illustration,
            address,
            kept,
            tries,
            due: from_ms(order.0),
            refusals,
            now,
        }))
    }

    /// The file from this address: one of any work, or one in the folder of
    /// this work that no row knows.
    fn kept(&self, work: i64, address: &str) -> Result<Option<Vec<u8>>, Error> {
        let sql = "SELECT work, picture FROM illustrations
                WHERE address = ?1 AND picture IS NOT NULL
            UNION SELECT p.work, p.picture FROM pictures p
                JOIN pictures a ON p.key IN (a.key, a.twin)
                WHERE a.address = ?1 AND p.picture IS NOT NULL";
        let mut rows = self.db.prepare(sql)?;
        let mut rows = rows.query([address])?;
        while let Some(row) = rows.next()? {
            let folder = picture_files::folder_of(&self.db, &self.folder, row.get(0)?)?;
            let file = picture_files::read(&folder, &row.get::<_, String>(1)?);
            if file.is_some() {
                return Ok(file);
            }
        }
        let folder = picture_files::folder_of(&self.db, &self.folder, work)?;
        Ok(picture_files::find(&folder, address))
    }

    /// The file is there and is about to be looked at: an attempt, whatever
    /// happens now. If nothing more is heard of it, the next one is at `again`.
    pub fn picture_came(
        &mut self,
        wanted: &Wanted,
        again: Option<SystemTime>,
    ) -> Result<(), Error> {
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tried(&change, wanted, again)?;
        if again.is_none() {
            // If this last attempt ends the program, no update begins again.
            useless(&change, wanted, true)?;
        }
        if wanted.kept.is_none() {
            answers(&change, wanted)?;
        }
        Ok(change.commit()?)
    }

    /// The site is not busy any more.
    pub fn site_answers(&mut self, wanted: &Wanted) -> Result<(), Error> {
        answers(&self.db, wanted)
    }

    /// Nothing has come of [`Library::next_picture`]. None: no other attempt,
    /// or for a picture in the text, one with the next update, unless it is
    /// `useless`.
    pub fn no_picture(
        &mut self,
        wanted: &Wanted,
        again: Option<SystemTime>,
        is_useless: bool,
    ) -> Result<(), Error> {
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tried(&change, wanted, again)?;
        useless(&change, wanted, is_useless)?;
        if let Some(key) = wanted.illustration {
            let sql = "UPDATE illustrations SET fresh = 0 WHERE key = ?1";
            change.execute(sql, [key])?;
        }
        if let Some(key) = wanted.cover {
            covers::failed(&change, key)?;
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

    /// The picture has come, but could not be kept, as on a full disk. That is
    /// not its fault: the attempt does not count.
    pub fn not_kept(&mut self, wanted: &Wanted, again: SystemTime) -> Result<(), Error> {
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        useless(&change, wanted, false)?;
        let keys = [
            ("pictures", wanted.cover),
            ("illustrations", wanted.illustration),
        ];
        for (table, key) in keys {
            let sql = format!("UPDATE {table} SET tries = ?2, due = ?3, fresh = 0 WHERE key = ?1");
            change.execute(&sql, params![key, wanted.tries, to_ms(again)])?;
        }
        Ok(change.commit()?)
    }

    /// The picture as `crate::pictures` has written it anew. Nothing happens
    /// when the work or the picture in it is gone meanwhile. `is_cover`:
    /// whether its size and form allow it to be one.
    pub fn keep_picture(
        &mut self,
        wanted: &Wanted,
        picture: &[u8],
        is_cover: bool,
    ) -> Result<(), Error> {
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(key) = wanted.cover {
            if is_cover {
                covers::keep(&change, &self.folder, key, picture)?;
            } else {
                change.execute("UPDATE pictures SET due = NULL WHERE key = ?1", [key])?;
                covers::failed(&change, key)?;
            }
        }
        if let Some(key) = wanted.illustration {
            illustrations::keep(&change, &self.folder, key, picture)?;
        }
        Ok(change.commit()?)
    }
}

fn answers(db: &Connection, wanted: &Wanted) -> Result<(), Error> {
    let sql = "DELETE FROM busy_sites WHERE host = ?1";
    db.execute(sql, [host(&wanted.address)])?;
    Ok(())
}

fn useless(db: &Connection, wanted: &Wanted, yes: bool) -> Result<(), Error> {
    let sql = "UPDATE illustrations SET useless = ?2 WHERE key = ?1";
    db.execute(sql, params![wanted.illustration, yes])?;
    Ok(())
}

fn tried(db: &Connection, wanted: &Wanted, again: Option<SystemTime>) -> Result<(), Error> {
    let (tries, again) = (wanted.tries + 1, again.map(to_ms));
    let sql = "UPDATE pictures SET tries = ?2, due = ?3 WHERE key = ?1";
    db.execute(sql, params![wanted.cover, tries, again])?;
    let sql = "UPDATE illustrations SET tries = ?2, due = ?3, asked_at = ?4 WHERE key = ?1";
    let asked = to_ms(wanted.now);
    db.execute(sql, params![wanted.illustration, tries, again, asked])?;
    Ok(())
}
