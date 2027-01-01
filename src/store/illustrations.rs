//! The pictures of the text, for the book of a work: which addresses these are
//! is found here whenever a work is saved; `crate::pictures::loader` loads them
//! and builds the book anew when they have come.
//!
//! In `illustrations`, each address of a work stands once. A row without a
//! `picture` and without a `due` time is tried again when the work is saved the
//! next time, unless it is `over` the limit for one work or `useless`: too large
//! or no picture that can be read, which another attempt would not change. A picture stays as
//! long as its address stands in a text of the book, whatever its site says.
//!
//! In `illustrated`, `more` counts the addresses beyond [`MOST`], for which
//! there is no row. `build_at`: pictures have come that the book lacks, and it
//! is built anew from then on. `changed`: it was, since it was last downloaded.

use super::books::Draft;
use super::loading::{busy_sites, host, loads_pictures, HOUR};
use super::works::{self, to_ms};
use super::{picture_files, Error, Library};
use crate::book;
use crate::work::Work;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

/// The most pictures of one work, and the most bytes they may have together as
/// they are kept. A book stays well below the 200 MB that Amazon takes by
/// "Send to Kindle", and can be built in the memory of a small computer.
pub const MOST: usize = 300;
pub const BYTES: i64 = 50_000_000;
/// The book waits for a picture that is tried again so soon, and is then built
/// once for all of them.
const SOON: Duration = Duration::from_secs(5 * 60);

/// In [`super::Listed`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Illustrated {
    /// Pictures are about to come into the book.
    pub loading: bool,
    /// So many could not be loaded, for now or for good.
    pub missing: u32,
    /// So many are beyond the limits for one work.
    pub left_out: u32,
    /// The book has pictures that the one last downloaded lacks.
    pub changed: bool,
}

/// Takes note of the pictures in all texts of the book. A part of each saving.
pub(super) fn find(db: &Connection, work: i64, now: i64) -> Result<(), Error> {
    let sql = "SELECT link, summary, notes, end_notes FROM works WHERE key = ?1";
    let mut texts = db.query_row(sql, [work], |row| {
        Ok(Work {
            link: row.get(0)?,
            summary: row.get(1)?,
            notes: row.get(2)?,
            end_notes: row.get(3)?,
            ..Work::default()
        })
    })?;
    // Also those that are gone from the site: they are in the book.
    let chapters = works::chapters(db, work)?;
    texts.chapters = chapters.into_iter().map(|c| c.chapter).collect();
    let found = book::addresses(&texts);
    drop(texts);

    let wanted: HashSet<&str> = found.iter().map(String::as_str).collect();
    let known: Vec<(i64, String)> = {
        let mut rows = db.prepare("SELECT key, address FROM illustrations WHERE work = ?1")?;
        let rows = rows.query_map([work], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<Result<_, _>>()?
    };
    let mut keys = HashMap::new();
    let mut room = false;
    for (key, address) in known {
        if wanted.contains(address.as_str()) {
            keys.insert(address, key);
        } else {
            let sql = "DELETE FROM illustrations WHERE key = ?1 RETURNING picture IS NOT NULL";
            room |= db.query_row(sql, [key], |row| row.get::<_, bool>(0))?;
        }
    }
    let (mut count, mut more) = (keys.len(), 0);
    for (i, address) in found.iter().enumerate() {
        if let Some(key) = keys.get(address) {
            let sql = "UPDATE illustrations SET position = ?2 WHERE key = ?1";
            db.execute(sql, [*key, i as i64])?;
        } else if count < MOST {
            let sql = "INSERT INTO illustrations (work, address, position, tries, due, fresh, over)
                VALUES (?1, ?2, ?3, 0, 0, 1, 0)";
            db.execute(sql, params![work, address, i as i64])?;
            count += 1;
        } else {
            more += 1;
        }
    }
    if room {
        let sql = "UPDATE illustrations SET over = 0, due = 0, fresh = 1 WHERE work = ?1 AND over";
        db.execute(sql, [work])?;
    }
    // Once more with each update, but not at once after the last attempt.
    let sql = "UPDATE illustrations SET due = min(max(?2, coalesce(asked_at, 0) + ?3), ?2 + ?3)
        WHERE work = ?1 AND picture IS NULL AND due IS NULL AND NOT over AND NOT useless";
    db.execute(sql, params![work, now, HOUR.as_millis() as i64])?;
    let sql = "INSERT INTO illustrated (work, more, changed) VALUES (?1, ?2, 0)
        ON CONFLICT (work) DO UPDATE SET more = excluded.more";
    db.execute(sql, params![work, more])?;
    Ok(())
}

/// For works saved before BookWeave put pictures into the books.
pub(super) fn find_in_old_works(db: &mut Connection) -> Result<(), Error> {
    // The program ended in the middle of a first attempt.
    db.execute("UPDATE illustrations SET fresh = 0 WHERE tries > 0", [])?;
    let works: Vec<i64> = {
        let sql = "SELECT key FROM works WHERE key NOT IN (SELECT work FROM illustrated)";
        let mut rows = db.prepare(sql)?;
        let works = rows.query_map([], |row| row.get(0))?;
        works.collect::<Result<_, _>>()?
    };
    for work in works {
        let change = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // One that cannot be read must not hold up the others.
        if find(&change, work, to_ms(SystemTime::now())).is_ok() {
            change.commit()?;
        }
    }
    Ok(())
}

pub(super) fn state(db: &Connection, work: i64) -> Result<Illustrated, Error> {
    let sql = "SELECT more, build_at IS NOT NULL, changed FROM illustrated WHERE work = ?1";
    let known = db.query_row(sql, [work], |row| {
        Ok((row.get::<_, u32>(0)?, row.get(1)?, row.get(2)?))
    });
    let (more, waits, changed) = known.optional()?.unwrap_or_default();
    let sql = "SELECT count(*) FILTER (WHERE fresh), count(*) FILTER (WHERE over),
            count(*) FILTER (WHERE picture IS NULL AND NOT fresh AND NOT over)
        FROM illustrations WHERE work = ?1";
    let (fresh, over, missing): (u32, u32, u32) = db.query_row(sql, [work], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
    })?;
    // The reader wants none: then none is missing either.
    let on = loads_pictures(db)?;
    let of = |count| if on { count } else { 0 };
    Ok(Illustrated {
        loading: of(fresh) > 0 || waits,
        missing: of(missing),
        left_out: of(over + more),
        changed,
    })
}

/// The picture has come. One too many for the work is not kept, and then the
/// others are not asked for either.
pub(super) fn keep(db: &Connection, all: &Path, key: i64, picture: &[u8]) -> Result<(), Error> {
    let sql = "SELECT i.work, (SELECT coalesce(sum(size), 0) FROM illustrations
            WHERE work = i.work AND key <> i.key AND picture IS NOT NULL), i.address
        FROM illustrations i WHERE i.key = ?1";
    let row = db.query_row(sql, [key], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get(2)?))
    });
    // The work or the picture in it is gone meanwhile.
    let Some((work, kept, address)): Option<(_, _, String)> = row.optional()? else {
        return Ok(());
    };
    // It was marked before the last attempt, in case that ended the program.
    db.execute("UPDATE illustrations SET useless = 0 WHERE key = ?1", [key])?;
    if kept + picture.len() as i64 > BYTES {
        let sql = "UPDATE illustrations SET over = 1, due = NULL, fresh = 0
            WHERE work = ?1 AND picture IS NULL AND NOT useless";
        db.execute(sql, [work])?;
        return Ok(());
    }
    let folder = picture_files::folder_of(db, all, work)?;
    let name = picture_files::write(&folder, &address, picture)?;
    let sql = "UPDATE illustrations SET picture = ?2, size = ?3, due = NULL, fresh = 0, over = 0
        WHERE key = ?1";
    db.execute(sql, params![key, name, picture.len() as i64])?;
    let sql = "UPDATE illustrated SET build_at = 0 WHERE work = ?1";
    db.execute(sql, [work])?;
    Ok(())
}

/// The book was built, with all pictures that are there.
pub(super) fn built(db: &Connection, work: i64) -> Result<(), Error> {
    let sql = "UPDATE illustrated SET changed = 1, build_at = NULL
        WHERE work = ?1 AND build_at IS NOT NULL";
    db.execute(sql, [work])?;
    Ok(())
}

/// The book was built without pictures that could not be read just now: once
/// more in an hour.
pub(super) fn unread(db: &Connection, work: i64, now: SystemTime) -> Result<(), Error> {
    let sql = "UPDATE illustrated SET build_at = ?2 WHERE work = ?1";
    db.execute(sql, [work, to_ms(now + HOUR)])?;
    Ok(())
}

/// The reader has the book with its pictures of now. True if the book before
/// lacked some of them.
pub(super) fn downloaded(db: &Connection, site: &str, id: &str) -> Result<bool, Error> {
    let sql = "UPDATE illustrated SET changed = 0 WHERE changed
        AND work = (SELECT key FROM works WHERE site = ?1 AND id = ?2)";
    Ok(db.execute(sql, [site, id])? > 0)
}

impl Library {
    /// All pictures of the work that are there, for its book, and whether one
    /// could not be read just now.
    pub(super) fn illustrations(
        &self,
        work: i64,
    ) -> Result<(Vec<book::Illustration>, bool), Error> {
        let rows: Vec<(i64, String, String)> = {
            let sql = "SELECT key, address, picture FROM illustrations
                WHERE work = ?1 AND picture IS NOT NULL ORDER BY position, key";
            let mut rows = self.db.prepare(sql)?;
            let rows = rows.query_map([work], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
            rows.collect::<Result<_, _>>()?
        };
        let (mut all, mut unread) = (vec![], false);
        for (key, address, name) in rows {
            match self.picture_file(work, &name) {
                Ok(Some(file)) => all.push(book::Illustration { key, address, file }),
                Ok(None) => {}
                Err(Error::File(..)) => unread = true,
                Err(error) => return Err(error),
            }
        }
        Ok((all, unread))
    }

    /// A book that has to be built anew for its pictures, once no other one is
    /// about to come. Build it without the library, then call
    /// [`Library::put_illustrated`]. If that does not happen, its turn comes
    /// again in an hour.
    pub fn next_illustrated(&mut self, now: SystemTime) -> Result<Option<Draft>, Error> {
        let at = to_ms(now);
        let later = at + HOUR.as_millis() as i64;
        let waiting: Vec<(i64, String, String)> = {
            // Farther ahead than an hour: the clock was wrong then.
            let sql =
                "SELECT i.work, w.site, w.id FROM illustrated i JOIN works w ON w.key = i.work
                WHERE i.build_at IS NOT NULL AND i.build_at NOT BETWEEN ?1 + 1 AND ?2
                ORDER BY i.build_at, i.work";
            let mut rows = self.db.prepare(sql)?;
            let rows = rows.query_map([at, later], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })?;
            rows.collect::<Result<_, _>>()?
        };
        for (work, site, id) in waiting {
            if self.more_come_soon(work, at)? {
                continue;
            }
            let put_off = |until: Option<i64>| {
                let sql = "UPDATE illustrated SET build_at = ?2 WHERE work = ?1";
                self.db.execute(sql, params![work, until])
            };
            // Before anything can go wrong.
            put_off(Some(later))?;
            let Some(listed) = self.listed_work(&site, &id)? else {
                continue;
            };
            // One book that the disk refuses must not hold up the others.
            let Ok((state, path)) = self.newest_book(&listed) else {
                continue;
            };
            if matches!(state, super::BookState::Missing) {
                // The reader builds it, and then it has them.
                put_off(None)?;
                continue;
            }
            // Its headings stay in the language they are in.
            let lang = fs::read(path).ok().and_then(|b| book::language_of(&b));
            let lang = lang.or(self.language()?).unwrap_or(book::Lang::En);
            match self.draft(&site, &id, lang)? {
                // The book of now may have what cannot be read just now. The
                // second time the picture is loaded again.
                Some(draft) if draft.unread => {
                    if !self.unread.insert(work) {
                        self.unread.remove(&work);
                        self.give_up_unread(work)?;
                    }
                }
                draft => {
                    self.unread.remove(&work);
                    return Ok(draft);
                }
            }
        }
        Ok(None)
    }

    fn more_come_soon(&self, work: i64, now: i64) -> Result<bool, Error> {
        if !loads_pictures(&self.db)? {
            return Ok(false);
        }
        let busy = busy_sites(&self.db, now)?;
        let sql = "SELECT address, due FROM illustrations
            WHERE work = ?1 AND picture IS NULL AND due IS NOT NULL";
        let mut rows = self.db.prepare(sql)?;
        let mut rows = rows.query([work])?;
        while let Some(row) = rows.next()? {
            let (address, due): (String, i64) = (row.get(0)?, row.get(1)?);
            let until = host(&address).and_then(|h| busy.get(&h).map(|b| b.0));
            if due.max(until.unwrap_or(i64::MIN)) <= now + SOON.as_millis() as i64 {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Puts the book in place, and the work counts as saved anew, so that an
    /// earlier download is not taken for this one. Nothing happens when the
    /// work was removed, saved or built meanwhile. After an error the old book
    /// is as it was.
    pub fn put_illustrated(
        &self,
        draft: &Draft,
        epub: &[u8],
        now: SystemTime,
    ) -> Result<bool, Error> {
        let change = self.db.unchecked_transaction()?;
        // A second at least: some callers see only whole ones.
        let sql = "UPDATE works SET saved_at = max(?5, saved_at + 1000)
            WHERE key = ?1 AND site = ?2 AND id = ?3 AND saved_at = ?4
            AND key IN (SELECT work FROM illustrated WHERE build_at IS NOT NULL)
            RETURNING saved_at";
        let (key, work) = (draft.key, &draft.work);
        let values = params![key, work.site, work.id, to_ms(draft.saved), to_ms(now)];
        let saved = change.query_row(sql, values, |row| row.get(0)).optional()?;
        let Some(saved) = saved else {
            return Ok(false);
        };
        self.put_book(work, works::from_ms(saved), epub)?;
        super::covers::built(&change, &work.site, &work.id)?;
        built(&change, key)?;
        change.commit()?;
        Ok(true)
    }
}
