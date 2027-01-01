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
pub(super) const STEPS: &[&str] = &[
    "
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
",
    "
-- Until here the end notes stood in the column notes, after the first notes. They stay
-- there until the work is loaded again: a line between the two may also be the
-- author's own.
ALTER TABLE works ADD COLUMN end_notes TEXT NOT NULL DEFAULT '';
ALTER TABLE earlier_works ADD COLUMN end_notes TEXT NOT NULL DEFAULT '';
",
    "
-- What is new since the book was last downloaded, see news.rs. Nobody knows what was
-- downloaded before this step, so it begins empty.
CREATE TABLE news (
    chapter INTEGER NOT NULL REFERENCES chapters (key),
    kind TEXT NOT NULL, -- added, corrected, removed, returned
    PRIMARY KEY (chapter, kind)
) STRICT, WITHOUT ROWID;
",
    "
-- What BookWeave knows of a work on its site, see follow.rs. A work stands here once the
-- user has followed, checked or loaded it, perhaps before it is in the table works.
CREATE TABLE follows (
    site TEXT NOT NULL,
    id TEXT NOT NULL,
    followed INTEGER NOT NULL, -- 0 or 1
    wanted TEXT, -- check, load: the order of the user that waits
    wanted_at INTEGER NOT NULL,
    lang TEXT NOT NULL, -- ru, en: for the book that is built then
    retry_at INTEGER NOT NULL, -- the order is not tried before
    tries INTEGER NOT NULL, -- attempts in a row that failed for a reason that may pass
    next_check INTEGER NOT NULL,
    asked_at INTEGER, -- the last request
    checked_at INTEGER, -- when seen_* were read
    seen_stamp INTEGER,
    seen_words INTEGER,
    seen_chapters TEXT, -- IDs with a space between them; NULL: the page did not name any
    compared_at INTEGER, -- when the saved texts were last those of the site
    stamp INTEGER, -- of that time
    words INTEGER,
    damaged_details INTEGER NOT NULL,
    damaged_chapters TEXT NOT NULL, -- keys of chapters with a space between them
    problem TEXT,
    problem_detail TEXT NOT NULL,
    PRIMARY KEY (site, id)
) STRICT, WITHOUT ROWID;
-- Loaded works that are not saved yet: the user has to say which chapter is which.
CREATE TABLE waiting_works (
    site TEXT NOT NULL,
    id TEXT NOT NULL,
    loaded TEXT NOT NULL, -- JSON, see waiting.rs
    PRIMARY KEY (site, id)
) STRICT;
CREATE TABLE settings (
    name TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT, WITHOUT ROWID;
",
    "
-- Works the user has removed whose books still have to be deleted, see remove.rs.
CREATE TABLE removed_works (
    site TEXT NOT NULL,
    id TEXT NOT NULL,
    PRIMARY KEY (site, id)
) STRICT, WITHOUT ROWID;
",
    "
-- Where the book of a work was last saved for the reader, see saved_file.rs.
CREATE TABLE saved_files (
    work INTEGER PRIMARY KEY REFERENCES works (key),
    path TEXT NOT NULL
) STRICT;
",
    "
-- Pictures at the beginning of a work, offered as its cover, and the choice: covers.rs.
CREATE TABLE pictures (
    key INTEGER PRIMARY KEY AUTOINCREMENT, -- never given out twice
    work INTEGER NOT NULL REFERENCES works (key),
    address TEXT NOT NULL,
    about TEXT NOT NULL, -- the author's description
    position INTEGER, -- in the first chapter; NULL: not there any more
    picture TEXT, -- the name of its file, see picture_files.rs; NULL: not loaded
    tries INTEGER NOT NULL, -- attempts that failed
    due INTEGER, -- the next attempt not before; NULL: none
    fresh INTEGER NOT NULL, -- 0 or 1: the first attempt is still to come
    twin INTEGER, -- the key of the same picture at another address of this work
    seen INTEGER NOT NULL, -- 0 or 1: by the reader
    UNIQUE (work, address)
) STRICT;
CREATE TABLE covers (
    work INTEGER PRIMARY KEY REFERENCES works (key),
    picture INTEGER REFERENCES pictures (key), -- NULL: the drawn cover
    asked INTEGER NOT NULL, -- 0 or 1
    bare INTEGER NOT NULL, -- 0 or 1: the book was built before books had covers
    changed INTEGER NOT NULL -- 0 or 1: since the last download
) STRICT;
-- Sites with pictures that wanted to be left alone.
CREATE TABLE busy_sites (
    host TEXT PRIMARY KEY,
    until INTEGER NOT NULL,
    refusals INTEGER NOT NULL -- one after the other
) STRICT, WITHOUT ROWID;
",
    "
-- IDs of the chapters the user was told about before they were loaded, with a space
-- between them. One that vanishes from the site and comes back is not told again.
ALTER TABLE follows ADD COLUMN announced TEXT NOT NULL DEFAULT '';
",
    "
-- The pictures in the texts of a work, for its book: illustrations.rs.
CREATE TABLE illustrations (
    key INTEGER PRIMARY KEY AUTOINCREMENT, -- never given out twice
    work INTEGER NOT NULL REFERENCES works (key),
    address TEXT NOT NULL,
    position INTEGER NOT NULL, -- in the book
    tries INTEGER NOT NULL, -- attempts that failed
    asked_at INTEGER, -- the last attempt
    due INTEGER, -- the next attempt not before; NULL: none before the next update
    fresh INTEGER NOT NULL, -- 0 or 1: the first attempt is still to come
    over INTEGER NOT NULL, -- 0 or 1: left out, the work has reached its limit
    useless INTEGER NOT NULL DEFAULT 0, -- 0 or 1: the file came, and no book can have it
    picture TEXT, -- the name of its file, see picture_files.rs; NULL: not loaded
    size INTEGER, -- of that file, in bytes
    UNIQUE (work, address)
) STRICT;
CREATE INDEX illustrations_address ON illustrations (address);
CREATE TABLE illustrated (
    work INTEGER PRIMARY KEY REFERENCES works (key),
    more INTEGER NOT NULL, -- pictures beyond the limit, which have no row
    build_at INTEGER, -- the book lacks pictures that are there: build it then
    changed INTEGER NOT NULL -- 0 or 1: pictures have come into the book since the last download
) STRICT;
",
];

fn number(db: &Connection, pragma: &str) -> Result<i64, Error> {
    Ok(db.query_row(&format!("PRAGMA {pragma}"), [], |row| row.get(0))?)
}

/// Opens the database in the folder. The caller holds the folder's lock.
pub(super) fn open(folder: &Path, steps: &[&str]) -> Result<Connection, Error> {
    let path = folder.join("bookweave.db");
    open_file(folder, &path, steps).map_err(|error| {
        if !error.is_full_disk() {
            return error;
        }
        // For the copy, and for a step that writes every row anew.
        let size = fs::metadata(&path).map_or(0, |m| m.len());
        Error::NoRoom {
            megabytes: 2 * size.div_ceil(1_000_000) + 50,
        }
    })
}

fn open_file(folder: &Path, path: &Path, steps: &[&str]) -> Result<Connection, Error> {
    let mut db = Connection::open(path)?;
    // For other programs that look into the file, such as a virus scanner.
    db.busy_timeout(Duration::from_secs(5))?;
    // On macOS an ordinary sync does not reach the disk itself.
    db.execute_batch("PRAGMA synchronous = EXTRA; PRAGMA fullfsync = ON;")?;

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
    let filled = |name, ending| {
        let mut files = fs::read_dir(folder.join(name)).into_iter().flatten();
        files.any(|f| f.is_ok_and(|f| f.file_name().to_string_lossy().contains(ending)))
    };
    if empty && (filled("books", ".epub") || filled("backups", ".db")) {
        // Not a first start. A new database would replace the books by ones
        // without the chapters that only they still have.
        let text = "bookweave.db is missing or empty, but there are finished books or copies of it; put back the latest copy from the folder backups, or move both folders away to start anew";
        return Err(Error::Damaged(text.into()));
    }
    if found < known {
        let copy = if empty {
            None
        } else {
            Some(back_up(&db, folder, found)?)
        };
        let done = bring_up_to_date(&mut db, &steps[found as usize..], known);
        if let Err(error) = done {
            drop(db);
            // Every new attempt would add a copy. But it goes only when the
            // database itself is sure to be whole and unchanged.
            if let Some(copy) = copy.filter(|_| is_whole(path, found)) {
                let _ = fs::remove_file(copy);
            }
            return Err(error);
        }
    }
    db.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(db)
}

fn is_whole(path: &Path, version: i64) -> bool {
    let state = || -> Result<bool, Error> {
        let db = Connection::open(path)?;
        let state: String = db.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
        Ok(state == "ok" && number(&db, "user_version")? == version)
    };
    state().unwrap_or(false)
}

/// All steps or none.
fn bring_up_to_date(db: &mut Connection, steps: &[&str], version: i64) -> Result<(), Error> {
    // A step may build a table anew, which drops the old one. The bundled
    // SQLite has the keys on from the start, and in a transaction they cannot
    // be switched.
    db.execute_batch("PRAGMA foreign_keys = OFF;")?;
    let change = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for step in steps {
        change.execute_batch(step)?;
    }
    change.execute_batch(&format!(
        "PRAGMA application_id = {APPLICATION}; PRAGMA user_version = {version};"
    ))?;
    if change.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(Error::Damaged("a step left rows without their work".into()));
    }
    Ok(change.commit()?)
}

/// A whole, checked copy of the database, beside earlier ones. The pictures are
/// not in it: they are files of their own (`picture_files.rs`).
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
    let write = || {
        db.execute("VACUUM INTO ?1", [name])?;
        if !is_whole(&part, version) {
            return Err(Error::Damaged("no whole copy could be made".into()));
        }
        let file = fs::File::options().write(true).open(&part);
        file.and_then(|f| f.sync_all()).map_err(at(&part))?;
        fs::rename(&part, &copy).map_err(at(&copy))
    };
    if let Err(error) = write() {
        // It may have taken the last room on the disk.
        let _ = fs::remove_file(&part);
        let _ = fs::remove_file(backups.join("unfinished.part-journal"));
        return Err(error);
    }
    super::books::sync_folder(&backups);
    Ok(copy)
}
