//! Finished books. A new one takes the place of the old one only after it was
//! read back from the disk and checked.
//!
//! `NAME.epub.part` is being written, `NAME.epub.new` is checked and waits
//! for its place, `NAME.epub` is the book. Each step is one renaming, so that
//! a stop at any moment leaves the old book or the new one, never a half.

use super::{at, Error, Library, Listed};
use crate::book;
use crate::work::Work;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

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

impl Library {
    /// Where the book of a work is, or will be once it is built. The name has
    /// nothing of the title and never changes.
    pub fn book_path(&self, site: &str, id: &str) -> Result<PathBuf, Error> {
        let wrong = || Error::Work("the site or the work ID".into());
        let site = book::safe_name(site).ok_or_else(wrong)?;
        let id = book::safe_name(id).ok_or_else(wrong)?;
        Ok(self.folder.join("books").join(format!("{site}.{id}.epub")))
    }

    /// Puts a book from [`book::build`] in the place of the old one. After an
    /// error the old book is as it was.
    pub fn put_book(&self, work: &Work, epub: &[u8]) -> Result<Placed, Error> {
        let path = self.book_path(&work.site, &work.id)?;
        let folder = self.folder.join("books");
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        let part = with(&path, "part");
        if let Err(error) = write_checked(&part, work, epub) {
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
        let path = self.book_path(&work.site, &work.id)?;
        let new = with(&path, "new");
        if new.exists() {
            match place(&new) {
                Ok(()) => sync_folder(&self.folder.join("books")),
                // A damaged one is no book. The next one takes its place.
                Err(Error::Book(_)) => {}
                Err(reason) => return Ok(BookState::Waiting(reason)),
            }
        }
        let written = match fs::metadata(&path).and_then(|m| m.modified()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BookState::Missing),
            other => other.map_err(at(&path))?,
        };
        // The clock of a file system is less exact than the one of the program.
        let old = written + Duration::from_secs(2) < work.saved;
        Ok(if old {
            BookState::Outdated
        } else {
            BookState::Ready
        })
    }

    /// The newest whole EPUB of a work, also one that waits for its place.
    /// None when there is none.
    pub fn read_book(&self, work: &Listed) -> Result<Option<Vec<u8>>, Error> {
        let mut path = self.book_path(&work.site, &work.id)?;
        match self.book_state(work)? {
            BookState::Missing => return Ok(None),
            BookState::Waiting(_) => path = with(&path, "new"),
            BookState::Ready | BookState::Outdated => {}
        }
        fs::read(&path).map(Some).map_err(at(&path))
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

fn with(path: &Path, ending: &str) -> PathBuf {
    path.with_extension(format!("epub.{ending}"))
}

fn place(new: &Path) -> Result<(), Error> {
    book::check(&fs::read(new).map_err(at(new))?)?;
    let path = new.with_extension("");
    fs::rename(new, &path).map_err(at(&path))
}

fn write_checked(part: &Path, work: &Work, epub: &[u8]) -> Result<(), Error> {
    let mut file = File::create(part).map_err(at(part))?;
    file.write_all(epub).map_err(at(part))?;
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
