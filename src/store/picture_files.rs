//! The pictures themselves. Each is a file, so that a copy of the database does
//! not hold them again; the rows in `pictures` and `illustrations` have its name.
//!
//! `pictures/SITE.ID/` has those of one work, and goes with it. A name is made
//! from the address and from the content: `ADDRESS-CONTENT.jpg`, the beginnings
//! of two SHA-256 sums. So a damaged file is noticed, and a file without a row
//! is found by its address ([`attach`]), without asking its site again.
//!
//! A file is whole on the disk before a row names it, and it is deleted only
//! after no row does. A stop in between leaves a file too many. A row whose file
//! is missing or damaged, such as in a copy of the database that was put back,
//! is [`lost`]: the book has the description and the link, and the picture is
//! loaded again. Files too many go when the work is saved the next time.

use super::books::sync_folder;
use super::loading::nobody_waits;
use super::works::to_ms;
use super::{at, covers, illustrations, Error, Library};
use crate::book;
use crate::update::sha256;
use rusqlite::{params, Connection, TransactionBehavior};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Where the content begins in a name, as SQL counts.
pub(super) const CONTENT: usize = 18;

/// Ends with the hyphen.
fn beginning(address: &str) -> String {
    format!("{}-", &sha256(address.as_bytes())[..16])
}

/// The part of a name that tells of the content.
pub(super) fn content(picture: &[u8]) -> String {
    format!("{}.jpg", &sha256(picture)[..32])
}

/// The folder of a work. `all` is the one of the library.
pub(super) fn folder(all: &Path, site: &str, id: &str) -> Result<PathBuf, Error> {
    let wrong = || Error::Work("the site or the work ID".into());
    let site = book::safe_name(site).ok_or_else(wrong)?;
    let id = book::safe_name(id).ok_or_else(wrong)?;
    Ok(all.join("pictures").join(format!("{site}.{id}")))
}

pub(super) fn folder_of(db: &Connection, all: &Path, work: i64) -> Result<PathBuf, Error> {
    let sql = "SELECT site, id FROM works WHERE key = ?1";
    let (site, id): (String, String) =
        db.query_row(sql, [work], |row| Ok((row.get(0)?, row.get(1)?)))?;
    folder(all, &site, &id)
}

/// Puts the picture on the disk for good and returns its name.
pub(super) fn write(folder: &Path, address: &str, picture: &[u8]) -> Result<String, Error> {
    let name = beginning(address) + &content(picture);
    if is_whole(folder, &name) {
        return Ok(name);
    }
    fs::create_dir_all(folder).map_err(at(folder))?;
    let path = folder.join(&name);
    let part = folder.join(format!("{name}.part"));
    let written = File::create(&part).and_then(|mut file| {
        file.write_all(picture)?;
        file.sync_all()
    });
    if let Err(error) = written.and_then(|()| fs::rename(&part, &path)) {
        let _ = fs::remove_file(&part);
        return Err(at(&path)(error));
    }
    // The folder itself may be new, and the one around it.
    folder.ancestors().take(3).for_each(sync_folder);
    Ok(name)
}

/// None when the file is missing or damaged. An error may pass: on Windows
/// another program can have the file open.
pub(super) fn read(folder: &Path, name: &str) -> Result<Option<Vec<u8>>, Error> {
    let path = folder.join(name);
    match fs::read(&path) {
        Ok(picture) => Ok(name.ends_with(&content(&picture)).then_some(picture)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(at(&path)(e)),
    }
}

pub(super) fn is_whole(folder: &Path, name: &str) -> bool {
    matches!(read(folder, name), Ok(Some(_)))
}

/// A whole file from this address that perhaps no row knows.
pub(super) fn find(folder: &Path, address: &str) -> Option<Vec<u8>> {
    find_in(folder, &names(folder).ok()?, address)
}

fn find_in(folder: &Path, there: &HashSet<String>, address: &str) -> Option<Vec<u8>> {
    let beginning = beginning(address);
    there.iter().find_map(|name| {
        let fits = name.starts_with(&beginning) && name.ends_with(".jpg");
        fits.then(|| read(folder, name).ok()).flatten().flatten()
    })
}

/// None are there when there is no folder.
fn names(folder: &Path) -> io::Result<HashSet<String>> {
    let entries = match fs::read_dir(folder) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(HashSet::new()),
        other => other?,
    };
    entries
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect()
}

/// The file is not there: the picture is loaded again, as if for the first time.
/// A chosen cover stays chosen meanwhile.
fn lost(db: &Connection, work: i64, name: &str) -> Result<(), Error> {
    for table in ["pictures", "illustrations"] {
        let sql = format!(
            "UPDATE {table} SET picture = NULL, tries = 0, due = 0, fresh = 1
            WHERE work = ?1 AND picture = ?2"
        );
        if table == "pictures" {
            // The same picture at another address may still be there. If it was
            // chosen, that one is now.
            let sql = "UPDATE covers SET picture = coalesce((SELECT min(t.key) FROM pictures t
                    WHERE t.twin = covers.picture), picture)
                WHERE picture IN (SELECT key FROM pictures WHERE work = ?1 AND picture = ?2)";
            db.execute(sql, params![work, name])?;
            let sql = "UPDATE pictures SET twin = NULL, tries = 0, due = 0, fresh = 1
                WHERE twin IN (SELECT key FROM pictures WHERE work = ?1 AND picture = ?2)";
            db.execute(sql, params![work, name])?;
        }
        db.execute(&sql, params![work, name])?;
    }
    Ok(())
}

/// Gives the rows of a work without a picture the files that are there from
/// their addresses. No site is asked, so the reader's setting does not matter.
fn attach(db: &Connection, all: &Path, work: i64) -> Result<(), Error> {
    let folder = folder_of(db, all, work)?;
    let there = names(&folder).map_err(at(&folder))?;
    if there.is_empty() {
        return Ok(());
    }
    let missing = |sql: &str| -> Result<Vec<(i64, Vec<u8>)>, Error> {
        let mut rows = db.prepare(sql)?;
        let mut rows = rows.query([work])?;
        let mut found = vec![];
        while let Some(row) = rows.next()? {
            let file = find_in(&folder, &there, &row.get::<_, String>(1)?);
            found.extend(file.map(|file| (row.get(0), file)));
        }
        let found = found.into_iter().map(|(key, file)| Ok((key?, file)));
        found.collect()
    };
    let sql = "SELECT key, address FROM pictures WHERE work = ?1 AND picture IS NULL
        AND twin IS NULL AND (position IS NOT NULL OR key IN (SELECT picture FROM covers))
        ORDER BY position, key";
    for (key, file) in missing(sql)? {
        let size = image::ImageReader::new(io::Cursor::new(&file)).with_guessed_format();
        let size = size.ok().and_then(|picture| picture.into_dimensions().ok());
        if size.is_some_and(|(width, height)| book::fits_cover(width, height)) {
            covers::keep(db, all, key, &file)?;
        }
    }
    let sql = "SELECT key, address FROM illustrations
        WHERE work = ?1 AND picture IS NULL AND NOT over ORDER BY position, key";
    for (key, file) in missing(sql)? {
        illustrations::keep(db, all, key, &file)?;
    }
    Ok(())
}

impl Library {
    /// Whether the disk takes a picture and what is noted of it. Asked before a
    /// site is, once something could not be kept: it would be loaded for nothing.
    pub fn has_room(&mut self) -> bool {
        if !self.refused {
            return true;
        }
        let folder = self.folder.join("pictures");
        let probe = folder.join("room.part");
        let written = fs::create_dir_all(&folder)
            .and_then(|()| File::create(&probe))
            .and_then(|mut file| {
                // More than a picture has.
                file.write_all(&vec![1; 8_000_000])?;
                file.sync_all()
            });
        let _ = fs::remove_file(&probe);
        // The same value, but it is written.
        let sql = "UPDATE works SET saved_at = saved_at WHERE key = (SELECT min(key) FROM works)";
        self.refused = written.is_err() || self.db.execute(sql, []).is_err();
        !self.refused
    }

    /// What was loaded could not be kept.
    pub fn refused(&mut self) {
        self.refused = true;
    }

    /// The picture that a row names. None: it is [`lost`]. After an error it may
    /// be read later.
    pub(super) fn picture_file(&self, work: i64, name: &str) -> Result<Option<Vec<u8>>, Error> {
        let picture = read(&folder_of(&self.db, &self.folder, work)?, name)?;
        if picture.is_none() {
            // No reason not to go on without it. The next start notes it then.
            let _ = lost(&self.db, work, name);
            let _ = nobody_waits(&self.db, to_ms(SystemTime::now()));
            self.bell.ring();
        }
        Ok(picture)
    }

    /// Files of a work that could not be read for a while, as on a damaged disk,
    /// are [`lost`]. If they can be read again before the pictures have come,
    /// they are found by their address.
    pub(super) fn give_up_unread(&self, work: i64) -> Result<(), Error> {
        let folder = folder_of(&self.db, &self.folder, work)?;
        let sql = "SELECT picture FROM pictures WHERE work = ?1 AND picture IS NOT NULL
            UNION SELECT picture FROM illustrations WHERE work = ?1 AND picture IS NOT NULL";
        let names: Vec<String> = {
            let mut rows = self.db.prepare(sql)?;
            let names = rows.query_map([work], |row| row.get(0))?;
            names.collect::<Result<_, _>>()?
        };
        for name in names.iter().filter(|name| read(&folder, name).is_err()) {
            lost(&self.db, work, name)?;
        }
        nobody_waits(&self.db, to_ms(SystemTime::now()))
    }

    /// Notes which files are missing, and which are there without their row.
    /// Whether the others are whole is seen when they are read.
    pub(super) fn note_lost_pictures(&mut self) -> Result<(), Error> {
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut works: HashMap<i64, Vec<String>> = HashMap::new();
        {
            let sql = "SELECT work, picture FROM pictures WHERE picture IS NOT NULL
                UNION SELECT work, picture FROM illustrations WHERE picture IS NOT NULL";
            let mut rows = change.prepare(sql)?;
            let mut rows = rows.query([])?;
            while let Some(row) = rows.next()? {
                works.entry(row.get(0)?).or_default().push(row.get(1)?);
            }
        }
        for (work, wanted) in works {
            // A folder that cannot be read now is not an empty one.
            let Ok(there) = names(&folder_of(&change, &self.folder, work)?) else {
                continue;
            };
            for name in wanted.iter().filter(|name| !there.contains(*name)) {
                lost(&change, work, name)?;
            }
        }
        let works: Vec<i64> = {
            let sql = "SELECT work FROM pictures WHERE picture IS NULL
                UNION SELECT work FROM illustrations WHERE picture IS NULL";
            let mut rows = change.prepare(sql)?;
            let works = rows.query_map([], |row| row.get(0))?;
            works.collect::<Result<_, _>>()?
        };
        for work in works {
            // One that cannot be read must not hold up the others.
            let _ = attach(&change, &self.folder, work);
        }
        nobody_waits(&change, to_ms(SystemTime::now()))?;
        Ok(change.commit()?)
    }

    /// Attaches files to the rows of a work that lack them, and deletes those that
    /// are of no use any more. Only after it
    /// was saved: then the rows are those of its texts, also when the database
    /// is an older copy, and a picture that still has to come may be among the
    /// files.
    pub(super) fn tidy_pictures(&self, site: &str, id: &str) -> Result<(), Error> {
        let folder = folder(&self.folder, site, id)?;
        let there = names(&folder).map_err(at(&folder))?;
        if there.is_empty() {
            return Ok(());
        }
        let change = self.db.unchecked_transaction()?;
        let sql = "SELECT key FROM works WHERE site = ?1 AND id = ?2";
        let work = change.query_row(sql, [site, id], |row| row.get(0))?;
        attach(&change, &self.folder, work)?;
        change.commit()?;
        let (mut used, mut wanted) = (HashSet::new(), HashSet::new());
        for table in ["pictures", "illustrations"] {
            let sql = format!(
                "SELECT address, picture FROM {table}
                WHERE work = (SELECT key FROM works WHERE site = ?1 AND id = ?2)"
            );
            let mut rows = self.db.prepare(&sql)?;
            let mut rows = rows.query([site, id])?;
            while let Some(row) = rows.next()? {
                match row.get::<_, Option<String>>(1)? {
                    Some(name) => used.insert(name),
                    None => wanted.insert(beginning(&row.get::<_, String>(0)?)),
                };
            }
        }
        for name in there.difference(&used) {
            let waits = name.ends_with(".jpg") && wanted.iter().any(|w| name.starts_with(w));
            if !waits {
                let _ = fs::remove_file(folder.join(name));
            }
        }
        Ok(())
    }
}
