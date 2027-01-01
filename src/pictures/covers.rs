//! Loads the pictures that stand at the beginning of the saved works, one at a
//! time with a pause, each once. `src/store/covers.rs` keeps which ones and
//! what has become of them.
//!
//! The book never waits for this: it is there with its drawn cover, and the
//! reader is asked when the picture has come.

use super::{still, Trouble, Web};
use crate::book::{fits_cover, COVER};
use crate::store::Library;
use std::io;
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
            Next::Wait(time) => bell.wait(time),
            Next::End => return,
        }
    };
    let thread = std::thread::Builder::new().name("pictures".into());
    thread.spawn(work).map(|_| ())
}

/// Loads the next picture, if one is due. The library is free meanwhile.
pub fn step(library: &Weak<Mutex<Library>>, web: &dyn Web, now: SystemTime) -> Next {
    let wanted = {
        let Some(library) = library.upgrade() else {
            return Next::End;
        };
        let library = library.lock().unwrap_or_else(PoisonError::into_inner);
        library.next_picture()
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
    let loaded = web.load(&wanted.address).and_then(|data| cover(&data));
    let result = loaded.map_err(|trouble| {
        let wait = WAITS.get(wanted.tries as usize);
        Some(now + trouble.again?.max(*wait?))
    });
    let Some(library) = library.upgrade() else {
        return Next::End;
    };
    let mut library = library.lock().unwrap_or_else(PoisonError::into_inner);
    match library.keep_picture(wanted.key, result) {
        Ok(()) => Next::Pause,
        // Not at once again and again.
        Err(_) => Next::Wait(LONGEST),
    }
}

/// The file as it is kept, if the picture can be a cover.
fn cover(data: &[u8]) -> Result<Vec<u8>, Trouble> {
    let none = || Trouble::lasting("no picture for a cover");
    let picture = still::read(data, COVER.0, COVER.1).ok_or_else(none)?;
    if !fits_cover(picture.width(), picture.height()) {
        return Err(none());
    }
    still::jpeg(&picture).ok_or_else(none)
}
