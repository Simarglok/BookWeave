//! The database: its tables, its version and the way from an older one.

use super::{at, Error};
use rusqlite::{Connection, TransactionBehavior};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Marks the file as BookWeave's: "BkWv".
const APPLICATION: i64 = 0x426b_5776;

/// Step N brings version N to N + 1. A released step never changes; what
/// later tasks need comes as a new step at the end.
///
/// Times are milliseconds since 1970 (UTC). Texts are as the site gave them.
pub(super) const STEPS: &[&str] = &["
CREATE TABLE works (
    key INTEGER PRIMARY KEY,
    site TEXT NOT NULL,
    id TEXT NOT NULL,
    link TEXT NOT NULL,
    title TEXT NOT NULL,
    language TEXT NOT NULL,
    summary TEXT NOT NULL,
    notes TEXT NOT NULL,
    rating TEXT NOT NULL,
    status TEXT NOT NULL,
    published TEXT NOT NULL,
    updated TEXT NOT NULL,
    saved_at INTEGER NOT NULL, -- the last time a loaded version was saved
    UNIQUE (site, id)
) STRICT;
-- authors, fandoms, characters, relationships, tags, warnings
CREATE TABLE work_lists (
    work INTEGER NOT NULL REFERENCES works (key),
    kind TEXT NOT NULL,
    position INTEGER NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (work, kind, position)
) STRICT, WITHOUT ROWID;
CREATE TABLE series (
    work INTEGER NOT NULL REFERENCES works (key),
    position INTEGER NOT NULL,
    title TEXT NOT NULL,
    number INTEGER,
    link TEXT NOT NULL,
    PRIMARY KEY (work, position)
) STRICT, WITHOUT ROWID;
-- What the author wrote about the work before changing it.
CREATE TABLE earlier_works (
    key INTEGER PRIMARY KEY,
    work INTEGER NOT NULL REFERENCES works (key),
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    notes TEXT NOT NULL,
    replaced_at INTEGER NOT NULL
) STRICT;
CREATE INDEX earlier_works_of ON earlier_works (work);
CREATE TABLE chapters (
    key INTEGER PRIMARY KEY,
    work INTEGER NOT NULL REFERENCES works (key),
    site_id TEXT,
    own_id TEXT UNIQUE,
    position INTEGER NOT NULL, -- removed chapters keep a place too
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    notes TEXT NOT NULL,
    body TEXT NOT NULL,
    end_notes TEXT NOT NULL,
    saved_at INTEGER NOT NULL, -- when this text came
    removed_at INTEGER, -- when it was first missing on the site
    UNIQUE (work, site_id),
    CHECK (site_id IS NOT NULL OR own_id IS NOT NULL)
) STRICT;
CREATE TABLE earlier_texts (
    key INTEGER PRIMARY KEY,
    chapter INTEGER NOT NULL REFERENCES chapters (key),
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    notes TEXT NOT NULL,
    body TEXT NOT NULL,
    end_notes TEXT NOT NULL,
    saved_at INTEGER NOT NULL,
    replaced_at INTEGER NOT NULL
) STRICT;
CREATE INDEX earlier_texts_of ON earlier_texts (chapter);
"];

fn number(db: &Connection, pragma: &str) -> Result<i64, Error> {
    Ok(db.query_row(&format!("PRAGMA {pragma}"), [], |row| row.get(0))?)
}

/// Opens the database in the folder. The caller holds the folder's lock.
pub(super) fn open(folder: &Path, steps: &[&str]) -> Result<Connection, Error> {
    let mut db = Connection::open(folder.join("bookweave.db"))?;
    // For other programs that look into the file, such as a virus scanner.
    db.busy_timeout(Duration::from_secs(5))?;
    // On macOS an ordinary sync does not reach the disk itself.
    db.execute_batch("PRAGMA synchronous = FULL; PRAGMA fullfsync = ON;")?;

    let known = steps.len() as i64;
    let found = number(&db, "user_version")?;
    let tables: i64 = db.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
    let empty = found == 0 && tables == 0;
    if !empty && number(&db, "application_id")? != APPLICATION {
        return Err(Error::Damaged(
            "bookweave.db is from another program".into(),
        ));
    }
    if found > known {
        return Err(Error::Newer { found, known });
    }
    if found < 0 || found == 0 && !empty {
        return Err(Error::Damaged(format!("version {found}")));
    }
    if found < known {
        let copy = if empty {
            None
        } else {
            Some(back_up(&db, folder, found)?)
        };
        let done = bring_up_to_date(&mut db, &steps[found as usize..], known);
        if let (Err(_), Some(copy)) = (&done, copy) {
            // Nothing has changed, and every new attempt would add a copy.
            let _ = fs::remove_file(copy);
        }
        done?;
    }
    db.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(db)
}

/// All steps or none.
fn bring_up_to_date(db: &mut Connection, steps: &[&str], version: i64) -> Result<(), Error> {
    let change = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for step in steps {
        change.execute_batch(step)?;
    }
    change.execute_batch(&format!(
        "PRAGMA application_id = {APPLICATION}; PRAGMA user_version = {version};"
    ))?;
    Ok(change.commit()?)
}

/// A whole, checked copy of the database, beside earlier ones.
fn back_up(db: &Connection, folder: &Path, version: i64) -> Result<std::path::PathBuf, Error> {
    let backups = folder.join("backups");
    fs::create_dir_all(&backups).map_err(at(&backups))?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let mut time = now.unwrap_or_default().as_millis();
    let mut copy;
    loop {
        copy = backups.join(format!("bookweave-v{version}-{time}.db"));
        if !copy.exists() {
            break;
        }
        time += 1;
    }
    let part = backups.join("unfinished.part");
    if part.exists() {
        fs::remove_file(&part).map_err(at(&part))?;
    }
    let name = part.to_str().ok_or_else(|| {
        let text = "the name of the folder is not Unicode".to_string();
        Error::File(part.clone(), std::io::Error::other(text))
    })?;
    db.execute("VACUUM INTO ?1", [name])?;
    let made = Connection::open(&part)?;
    let state: String = made.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
    if state != "ok" || number(&made, "user_version")? != version {
        return Err(Error::Damaged(format!("the copy is not whole: {state}")));
    }
    made.close().map_err(|(_, e)| e)?;
    let file = fs::File::options().write(true).open(&part);
    file.and_then(|f| f.sync_all()).map_err(at(&part))?;
    fs::rename(&part, &copy).map_err(at(&copy))?;
    super::books::sync_folder(&backups);
    Ok(copy)
}
