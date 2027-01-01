//! Finished books. A new one takes the place of the old one only after it was
//! read back from the disk and checked.
//!
//! `NAME.epub.part` is being written, `NAME.epub.new` is checked and waits
//! for its place, `NAME.epub` is the book. Each step is one renaming, so that
//! a stop at any moment leaves the old book or the new one, never a half.

use super::works::to_ms;
use super::{at, covers, illustrations, Error, Library, Listed};
use crate::book::{self, Illustration, Lang, Options};
use crate::work::Work;
use rusqlite::params;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Where the new book is.
#[derive(Debug)]
pub enum Placed {
    /// In its place; the old one is gone.
    Done(PathBuf),
    /// The old book could not be replaced and is still there. On Windows this
    /// happens while a program has it open. The new one is whole and waits
    /// beside it, until [`Library::place_waiting_books`] or the next start.
    Waiting { new: PathBuf, reason: io::Error },
}

/// Whether a work has its book.
#[derive(Debug)]
pub enum BookState {
    /// It holds the work as it was last saved.
    Ready,
    /// The new book is whole, but the old one could not be replaced yet.
    Waiting(Error),
    /// The work was saved after the book was built. The old book is there.
    Outdated,
    Missing,
}

/// Everything a book is built from, so that the library is free meanwhile.
pub struct Draft {
    /// Of the work in the database.
    pub(super) key: i64,
    pub(super) work: Work,
    /// When this state of the work was saved.
    pub(super) saved: SystemTime,
    cover: Option<Vec<u8>>,
    illustrations: Vec<Illustration>,
    /// Pictures are there that could not be read just now.
    pub(super) unread: bool,
    lang: Lang,
}
impl Draft {
    pub fn build(&self) -> Result<Vec<u8>, Error> {
        let picture = self.cover.as_deref();
        let cover = picture.and_then(|p| book::cover(&self.work, Some(p)));
        let options = Options {
            lang: self.lang,
            modified: SystemTime::now(),
            cover: cover.as_deref(),
            illustrations: &self.illustrations,
        };
        Ok(book::build(&self.work, &options)?)
    }
}

impl Library {
    /// Where the book of a work is, or will be once it is built. The name has
    /// nothing of the title and never changes.
    pub fn book_path(&self, site: &str, id: &str) -> Result<PathBuf, Error> {
        let wrong = || Error::Work("the site or the work ID".into());
        let site = book::safe_name(site).ok_or_else(wrong)?;
        let id = book::safe_name(id).ok_or_else(wrong)?;
        Ok(self.folder.join("books").join(format!("{site}.{id}.epub")))
    }

    /// Builds the book of a saved work and puts it in place.
    pub fn build_book(&self, site: &str, id: &str, lang: Lang) -> Result<(), Error> {
        let Some(draft) = self.draft(site, id, lang)? else {
            return Ok(());
        };
        let epub = draft.build()?;
        self.put_book(&draft.work, draft.saved, &epub)?;
        illustrations::built(&self.db, draft.key)?;
        if draft.unread {
            illustrations::unread(&self.db, draft.key, SystemTime::now())?;
        }
        covers::built(&self.db, site, id)
    }

    /// The work as it is saved, with its pictures. None when there is none.
    pub(super) fn draft(&self, site: &str, id: &str, lang: Lang) -> Result<Option<Draft>, Error> {
        let Some(saved) = self.load(site, id)? else {
            return Ok(None);
        };
        let sql = "SELECT key FROM works WHERE site = ?1 AND id = ?2";
        let key = self
            .db
            .query_row(sql, params![site, id], |row| row.get(0))?;
        let (illustrations, mut unread) = self.illustrations(key)?;
        let cover = match self.chosen_picture(site, id) {
            Err(Error::File(..)) => {
                unread = true;
                None
            }
            cover => cover?,
        };
        Ok(Some(Draft {
            key,
            work: saved.work(),
            saved: saved.saved,
            cover,
            illustrations,
            unread,
            lang,
        }))
    }

    /// Puts a book from [`book::build`] in the place of the old one. After an
    /// error the old book is as it was. `saved` is when the work it holds was
    /// saved ([`super::SavedWork::saved`]): the file gets this time, and
    /// [`Library::book_state`] compares it.
    pub fn put_book(&self, work: &Work, saved: SystemTime, epub: &[u8]) -> Result<Placed, Error> {
        let path = self.book_path(&work.site, &work.id)?;
        let folder = self.folder.join("books");
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        let part = with(&path, "part");
        if let Err(error) = write_checked(&part, work, saved, epub) {
            let _ = fs::remove_file(&part);
            return Err(error);
        }
        let new = with(&path, "new");
        fs::rename(&part, &new).map_err(at(&new))?;
        sync_folder(&folder);
        Ok(match fs::rename(&new, &path) {
            Ok(()) => {
                sync_folder(&folder);
                Placed::Done(path)
            }
            Err(reason) => Placed::Waiting { new, reason },
        })
    }

    /// Looks at the book of a work. One that waits is first tried again.
    pub fn book_state(&self, work: &Listed) -> Result<BookState, Error> {
        Ok(self.newest_book(work)?.0)
    }

    /// The newest whole EPUB of a work, also one that waits for its place,
    /// and its state. None when there is none.
    pub fn read_book(&self, work: &Listed) -> Result<Option<(BookState, Vec<u8>)>, Error> {
        match self.newest_book(work)? {
            (BookState::Missing, _) => Ok(None),
            (state, path) => {
                let epub = fs::read(&path).map_err(at(&path))?;
                Ok(Some((state, epub)))
            }
        }
    }

    pub(super) fn newest_book(&self, work: &Listed) -> Result<(BookState, PathBuf), Error> {
        let path = self.book_path(&work.site, &work.id)?;
        let new = with(&path, "new");
        if new.exists() {
            match place(&new) {
                Ok(()) => sync_folder(&self.folder.join("books")),
                // A damaged one is no book. The next one takes its place.
                Err(Error::Book(_)) => {}
                // The work may have been saved again since it was built.
                Err(reason) if holds(&new, work)? => return Ok((BookState::Waiting(reason), new)),
                Err(_) => return Ok((BookState::Outdated, new)),
            }
        }
        let state = match holds(&path, work) {
            Ok(true) => BookState::Ready,
            Ok(false) => BookState::Outdated,
            Err(Error::File(_, e)) if e.kind() == io::ErrorKind::NotFound => BookState::Missing,
            Err(e) => return Err(e),
        };
        Ok((state, path))
    }

    /// Tries again to put the books in place that are still waiting, and
    /// returns those that have to wait on, with the reason. One that was
    /// damaged meanwhile is [`Error::Book`]: build it again.
    pub fn place_waiting_books(&self) -> Result<Vec<(PathBuf, Error)>, Error> {
        let folder = self.folder.join("books");
        let entries = match fs::read_dir(&folder) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            other => other.map_err(at(&folder))?,
        };
        let mut waiting = vec![];
        for entry in entries {
            let file = entry.map_err(at(&folder))?.path();
            let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.ends_with(".epub.part") {
                // Left by a stop while writing; never a whole book.
                let _ = fs::remove_file(&file);
            } else if name.ends_with(".epub.new") {
                if let Err(reason) = place(&file) {
                    waiting.push((file, reason));
                }
            }
        }
        sync_folder(&folder);
        Ok(waiting)
    }
}

pub(super) fn with(path: &Path, ending: &str) -> PathBuf {
    path.with_extension(format!("epub.{ending}"))
}

/// Whether the file holds the work as it was last saved.
fn holds(file: &Path, work: &Listed) -> Result<bool, Error> {
    let time = fs::metadata(file).and_then(|m| m.modified());
    Ok(to_ms(time.map_err(at(file))?) == to_ms(work.saved))
}

fn place(new: &Path) -> Result<(), Error> {
    book::check(&fs::read(new).map_err(at(new))?)?;
    let path = new.with_extension("");
    fs::rename(new, &path).map_err(at(&path))
}

fn write_checked(part: &Path, work: &Work, saved: SystemTime, epub: &[u8]) -> Result<(), Error> {
    let mut file = File::create(part).map_err(at(part))?;
    file.write_all(epub).map_err(at(part))?;
    // Where a disk cannot do this, or keeps only seconds (FAT), the book is
    // whole but counts as outdated.
    let _ = file.set_modified(saved);
    file.sync_all().map_err(at(part))?;
    drop(file);
    let written = fs::read(part).map_err(at(part))?;
    let wrong = |s: &str| Err(Error::Book(book::Error::Damaged(s.into())));
    if written != epub {
        return wrong("the disk returned something else");
    }
    if book::check(&written)?.identifier != book::identifier(work) {
        return wrong("it is the book of another work");
    }
    Ok(())
}

/// Makes new names in a folder last through a loss of power. Windows has no
/// such call. A failure is no reason to report the work as not done.
pub(super) fn sync_folder(folder: &Path) {
    if cfg!(unix) {
        let _ = File::open(folder).and_then(|f| f.sync_all());
    }
}
