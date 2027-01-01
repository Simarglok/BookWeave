//! Loads the pictures of the saved works, one at a time with a pause, each once:
//! those on offer as covers and those in the text. `src/store/loading.rs` keeps
//! which ones and what has become of them.
//!
//! The book never waits for this: it is there with its drawn cover and links in
//! place of the pictures. The reader is asked when a picture for the cover has
//! come, and when those of the text have come, the book is built anew here.

use super::{still, Trouble, Web};
use crate::book::{fits_cover, COVER};
use crate::store::{Error, Library};
use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, SystemTime};

/// Between two requests, also to different sites.
pub const PAUSE: Duration = Duration::from_secs(3);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// After an attempt that failed for a reason that may pass. After the last one
/// the drawn cover stays.
const WAITS: [Duration; 3] = [
    HOUR,
    Duration::from_secs(24 * 60 * 60),
    Duration::from_secs(7 * 24 * 60 * 60),
];
/// The clock goes on while the computer sleeps, the timer of a thread may not.
const LONGEST: Duration = Duration::from_secs(10 * 60);

/// What to do after a step.
#[derive(Debug, PartialEq)]
pub enum Next {
    /// A picture was asked for: look again after the pause.
    Pause,
    /// No site was asked: go on at once.
    Go,
    /// Nothing before this time, or before a work is saved.
    Wait(Duration),
    /// The library is closed.
    End,
}

/// Loads in the background for as long as the library is open.
pub fn start(library: &Arc<Mutex<Library>>, web: Box<dyn Web>) -> io::Result<()> {
    let bell = {
        let library = library.lock().unwrap_or_else(PoisonError::into_inner);
        library.bell()
    };
    let library = Arc::downgrade(library);
    let work = move || loop {
        match step(&library, &*web, SystemTime::now()) {
            Next::Pause => std::thread::sleep(PAUSE),
            Next::Go => {}
            Next::Wait(time) => bell.wait(time),
            Next::End => return,
        }
    };
    let thread = std::thread::Builder::new().name("pictures".into());
    thread.spawn(work).map(|_| ())
}

/// Builds the book that is next for it, or loads the next picture, if one is
/// due. The library is free meanwhile.
pub fn step(library: &Weak<Mutex<Library>>, web: &dyn Web, now: SystemTime) -> Next {
    if illustrate(library, now) {
        return Next::Go;
    }
    let wanted = {
        let Some(library) = library.upgrade() else {
            return Next::End;
        };
        let library = library.lock().unwrap_or_else(PoisonError::into_inner);
        library.next_picture(now)
    };
    // If the database fails, nothing is asked: the result would be lost.
    let Ok(Some(wanted)) = wanted else {
        return Next::Wait(LONGEST);
    };
    if let Ok(rest) = wanted.due.duration_since(now) {
        // Farther ahead than any wait: the clock was wrong then.
        if !rest.is_zero() && rest <= 2 * WAITS[2] {
            return Next::Wait(rest.min(LONGEST));
        }
    }
    let wait = WAITS.get(wanted.tries as usize);
    let later = |least: Duration| Some(now + least.max(*wait?));
    let keep = |change: &dyn Fn(&mut Library) -> Result<(), Error>| {
        let Some(library) = library.upgrade() else {
            return Some(Next::End);
        };
        let mut library = library.lock().unwrap_or_else(PoisonError::into_inner);
        // Not at once again and again.
        change(&mut library).err().map(|_| {
            library.refused();
            Next::Wait(LONGEST)
        })
    };
    let loaded = match &wanted.kept {
        Some(file) => Ok(file.clone()),
        None => {
            {
                // Not held during the request.
                let Some(library) = library.upgrade() else {
                    return Next::End;
                };
                let mut library = library.lock().unwrap_or_else(PoisonError::into_inner);
                if !library.has_room() {
                    return Next::Wait(LONGEST);
                }
            }
            web.load(&wanted.address)
        }
    };
    let result = match loaded {
        Ok(data) => {
            // Should a picture ever bring down the whole program, the next
            // start must not begin with the same one.
            if let Some(next) = keep(&|l| l.picture_came(&wanted, later(Duration::ZERO))) {
                return next;
            }
            read(&data).map(|(file, is_cover)| {
                // Written by us before: it does not get worse a second time.
                let file = if wanted.kept.is_some() { data } else { file };
                (file, is_cover)
            })
        }
        Err(trouble) => Err(trouble),
    };
    let kept = keep(&|library| match &result {
        Ok((picture, is_cover)) => {
            let kept = library.keep_picture(&wanted, picture, *is_cover);
            if kept.is_err() {
                let _ = library.not_kept(&wanted, now + HOUR);
            }
            kept
        }
        Err(trouble) => {
            let again = trouble.again.and_then(later);
            library.no_picture(&wanted, again, trouble.useless)?;
            if !trouble.busy {
                // "Not found" is an answer too.
                return match trouble.again {
                    None => library.site_answers(&wanted),
                    Some(_) => Ok(()),
                };
            }
            // Longer each time, whichever of its pictures was asked for.
            let wait = WAITS[WAITS.len().min(wanted.refusals as usize + 1) - 1];
            let until = now + wait.max(trouble.again.unwrap_or_default());
            library.leave_alone(&wanted, until, now)
        }
    });
    kept.unwrap_or(match wanted.kept {
        Some(_) => Next::Go,
        None => Next::Pause,
    })
}

/// Builds the next book that lacks pictures which have come. False when there
/// is none. One that fails has its turn again later.
fn illustrate(library: &Weak<Mutex<Library>>, now: SystemTime) -> bool {
    let draft = library.upgrade().and_then(|library| {
        let mut library = library.lock().unwrap_or_else(PoisonError::into_inner);
        library.next_illustrated(now).ok().flatten()
    });
    let Some(draft) = draft else {
        return false;
    };
    let epub = catch_unwind(AssertUnwindSafe(|| draft.build()));
    if let (Ok(Ok(epub)), Some(library)) = (epub, library.upgrade()) {
        let library = library.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = library.put_illustrated(&draft, &epub, now);
    }
    true
}

/// The file as it is kept, and whether the picture can be a cover. A picture in
/// the text needs no more points than one.
pub(super) fn read(data: &[u8]) -> Result<(Vec<u8>, bool), Trouble> {
    // A short page in place of the picture may be gone the next time.
    let why = "no picture, or too large";
    let is_file = data.len() > 1_000_000 || image::guess_format(data).is_ok();
    let none = || match is_file {
        true => Trouble::useless(why),
        false => Trouble::lasting(why),
    };
    let picture = still::read(data, COVER.0, COVER.1).ok_or_else(none)?;
    let is_cover = fits_cover(picture.width(), picture.height());
    Ok((still::jpeg(&picture).ok_or_else(none)?, is_cover))
}
