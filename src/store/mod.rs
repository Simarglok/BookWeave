//! Works, chapters and their earlier texts on the disk, and the finished books.
//!
//! [`Library::open`] is the way in. A folder belongs to one [`Library`] at a
//! time: a second program gets [`Error::InUse`]. Texts are kept as the
//! site gave them, and no text of a chapter, title, summary or note that was
//! saved is ever deleted, unless the user removes the whole work (`remove.rs`).
//!
//! In the folder: `bookweave.db` (SQLite, see `schema.rs`), `bookweave.lock`,
//! `backups/` (copies made before the database was brought up to date),
//! `pictures/` (see `picture_files.rs`) and `books/`. The server adds `server.json`, see `src/server/running.rs`.

mod books;
mod covers;
mod folder;
mod follow;
mod illustrations;
mod loading;
mod news;
mod picture_files;
mod remove;
mod saved_file;
mod schema;
mod waiting;
mod works;

#[cfg(test)]
mod tests;

pub use books::{BookState, Draft, Placed};
pub use covers::{CoverState, Covers, Offer, Picture};
pub use folder::{default_folder, FOLDER_VARIABLE};
pub use follow::{Follow, Outline, OutlineChapter, Seen, Wish};
pub use illustrations::Illustrated;
pub use loading::{Bell, Wanted};
pub use news::{News, Place};
pub use waiting::Loaded;
pub(crate) use works::{from_ms, status_name, to_ms};
pub use works::{Changes, Earlier, Listed, SavedChapter, SavedWork};

use crate::book::{self, Lang};
use rusqlite::Connection;
use std::collections::HashSet;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Why something was not saved or read. What was saved before is still there.
#[derive(Debug)]
pub enum Error {
    /// Another BookWeave is using the folder.
    InUse,
    /// The database was written by a newer BookWeave.
    Newer {
        found: i64,
        known: i64,
    },
    /// The file is not a database of BookWeave, or it holds something wrong.
    Damaged(String),
    /// The disk is too full to bring the database up to date, or to make one.
    NoRoom {
        /// So much free room is enough.
        megabytes: u64,
    },
    /// The system does not say where the data of programs belong.
    NoFolder,
    /// The work lacks something or its chapters contradict the saved ones.
    Work(String),
    /// The finished book did not pass the check.
    Book(book::Error),
    Database(rusqlite::Error),
    /// What could not be read or written.
    File(PathBuf, io::Error),
}

impl Error {
    fn is_full_disk(&self) -> bool {
        use io::ErrorKind::{QuotaExceeded, StorageFull};
        match self {
            Error::NoRoom { .. } => true,
            Error::Database(e) => e.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull),
            Error::File(_, e) => matches!(e.kind(), StorageFull | QuotaExceeded),
            _ => false,
        }
    }

    /// For the user. The detail after the colon is in English.
    pub fn message(&self, lang: Lang) -> String {
        let (ru, en) = match self {
            Error::NoRoom { megabytes } => (
                format!("На диске не хватает места, и BookWeave не может начать работу. Освободите место: нужно не меньше {megabytes} МБ. Потом откройте BookWeave снова. Ваши работы и книги на месте."),
                format!("The disk is too full for BookWeave to start. Free some room: it needs at least {megabytes} MB. Then open BookWeave again. Your works and books are still there."),
            ),
            e if e.is_full_disk() => (
                "На диске не хватает места. Освободите место и попробуйте ещё раз. То, что было сохранено раньше, на месте.".into(),
                "The disk is full. Free some room and try again. What was saved before is still there.".into(),
            ),
            Error::InUse => (
                "BookWeave уже запущен и работает с этой папкой.".into(),
                "BookWeave is already running and uses this folder.".into(),
            ),
            Error::Newer { found, known } => (
                format!("Данные сохранены более новой версией BookWeave (формат {found}, эта версия знает формат {known}). Обновите BookWeave. Данные не изменены."),
                format!("The data was saved by a newer BookWeave (format {found}, this version knows format {known}). Update BookWeave. The data has not been changed."),
            ),
            Error::Damaged(s) => (
                format!("База данных BookWeave повреждена: {s}"),
                format!("The database of BookWeave is damaged: {s}"),
            ),
            Error::NoFolder => (
                "Система не сообщает, где хранить данные программ.".into(),
                "The system does not say where programs keep their data.".into(),
            ),
            Error::Work(s) => (
                format!("Эту работу нельзя сохранить: {s}"),
                format!("This work cannot be saved: {s}"),
            ),
            Error::Book(e) => (e.message(Lang::Ru), e.message(Lang::En)),
            Error::Database(e) => (
                format!("Ошибка базы данных: {e}"),
                format!("The database failed: {e}"),
            ),
            Error::File(path, e) => (
                format!("Нет доступа к {}: {e}", path.display()),
                format!("Cannot use {}: {e}", path.display()),
            ),
        };
        match lang {
            Lang::Ru => ru,
            Lang::En => en,
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message(Lang::En))
    }
}
impl std::error::Error for Error {}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Database(e)
    }
}
impl From<book::Error> for Error {
    fn from(e: book::Error) -> Self {
        Error::Book(e)
    }
}

/// For `map_err`: names the file.
fn at(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    |e| Error::File(path.to_path_buf(), e)
}

impl Drop for Library {
    fn drop(&mut self) {
        self.bell.ring();
    }
}

/// All that BookWeave has saved in one folder.
pub struct Library {
    db: Connection,
    folder: PathBuf,
    /// Something loaded could not be kept: see [`Library::has_room`].
    refused: bool,
    /// Works whose book waits for a file that could not be read.
    unread: HashSet<i64>,
    /// Rings when there may be pictures to load.
    bell: Arc<Bell>,
    // Declared last: the folder is free only after the database is closed.
    _lock: File,
}

impl Library {
    /// Makes the folder when it is missing and brings an older database up to
    /// date. For the user's own data the folder is [`default_folder`].
    pub fn open(folder: &Path) -> Result<Self, Error> {
        Self::open_with(folder, schema::STEPS)
    }

    fn open_with(folder: &Path, steps: &[&str]) -> Result<Self, Error> {
        fs::create_dir_all(folder).map_err(at(folder))?;
        let path = folder.join("bookweave.lock");
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(at(&path))?;
        lock.try_lock().map_err(|e| match e {
            TryLockError::WouldBlock => Error::InUse,
            TryLockError::Error(e) => Error::File(path, e),
        })?;
        let mut library = Self {
            db: schema::open(folder, steps)?,
            folder: folder.to_path_buf(),
            refused: false,
            unread: HashSet::new(),
            bell: Arc::default(),
            _lock: lock,
        };
        // Nor must pictures. Without them the books have their drawn covers.
        let _ = covers::find_in_old_works(&mut library.db);
        let _ = illustrations::find_in_old_works(&mut library.db);
        let _ = library.note_lost_pictures();
        // First: a book of a removed work must not be put in place.
        let _ = library.clear_removed();
        // Books must not keep the program from starting: what cannot be put
        // in place now stays where it is and is tried again.
        let _ = library.place_waiting_books();
        Ok(library)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// An ID for a chapter whose ID on the site is not known, to be put into
    /// [`crate::work::Chapter::own_id`]. It is random: it is not repeated
    /// either when an old copy of the database is put back.
    pub fn new_own_id(&self) -> Result<String, Error> {
        let sql = "SELECT lower(hex(randomblob(16)))";
        Ok(self.db.query_row(sql, [], |row| row.get(0))?)
    }
}
