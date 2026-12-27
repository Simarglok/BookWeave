//! What a queue remembers over a restart of the program.

use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Times are milliseconds since 1970 (UTC).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    /// Number of the day (UTC) that `count` belongs to.
    pub day: u64,
    /// Requests sent on that day.
    pub count: u64,
    /// When `until` was set. Shows that the clock was moved back.
    pub since: u64,
    /// No request before this time.
    pub until: u64,
    /// Refusals in a row.
    pub refusals: u64,
    /// Time of the first of them.
    pub first_refusal: u64,
    pub given_up: bool,
}

/// Keeps the state of one site's queue. One store belongs to one queue only.
pub trait Store: Send {
    /// `None` if nothing has been saved yet. Unreadable data is an error, not `None`: it may hold a
    /// waiting time.
    fn load(&self) -> io::Result<Option<Saved>>;
    fn save(&self, saved: &Saved) -> io::Result<()>;
}

/// A small text file. While it is open no other queue can use it, also not in a second BookWeave.
pub struct FileStore {
    path: PathBuf,
    _lock: File,
}

impl FileStore {
    /// `folder` is made if it is missing; `key` is the site's.
    pub fn open(folder: &Path, key: &str) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join(format!("{key}.lock")))?;
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => io::Error::new(
                io::ErrorKind::WouldBlock,
                format!("the queue for {key} is already running"),
            ),
            TryLockError::Error(error) => error,
        })?;
        Ok(Self {
            path: folder.join(format!("{key}.queue")),
            _lock: lock,
        })
    }
}

impl Store for FileStore {
    fn load(&self) -> io::Result<Option<Saved>> {
        match fs::read_to_string(&self.path) {
            Ok(text) => read(&text).map(Some).ok_or_else(|| {
                let text = format!("{} is damaged", self.path.display());
                io::Error::new(io::ErrorKind::InvalidData, text)
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn save(&self, saved: &Saved) -> io::Result<()> {
        let new = self.path.with_extension("new");
        let mut file = File::create(&new)?;
        file.write_all(write(saved).as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(new, &self.path)
    }
}

const FIRST_LINE: &str = "BookWeave queue 1";
const NAMES: [&str; 7] = [
    "day",
    "count",
    "since",
    "until",
    "refusals",
    "first_refusal",
    "given_up",
];

fn write(s: &Saved) -> String {
    let values = [
        s.day,
        s.count,
        s.since,
        s.until,
        s.refusals,
        s.first_refusal,
        s.given_up.into(),
    ];
    let mut text = format!("{FIRST_LINE}\n");
    for (name, value) in NAMES.iter().zip(values) {
        text += &format!("{name} {value}\n");
    }
    text
}

fn read(text: &str) -> Option<Saved> {
    let mut lines = text.lines();
    if lines.next()? != FIRST_LINE {
        return None;
    }
    let mut values = [0; NAMES.len()];
    for (name, value) in NAMES.iter().zip(&mut values) {
        *value = lines.next()?.strip_prefix(name)?.trim().parse().ok()?;
    }
    let [day, count, since, until, refusals, first_refusal, given_up] = values;
    Some(Saved {
        day,
        count,
        since,
        until,
        refusals,
        first_refusal,
        given_up: given_up != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_keeps_the_state_for_one_queue() {
        let folder = std::env::temp_dir().join(format!("bookweave-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let store = FileStore::open(&folder, "test").unwrap();
        assert_eq!(store.load().unwrap(), None);
        let saved = Saved {
            day: 20_000,
            count: 7,
            since: 1,
            until: 1_800_000_000_123,
            refusals: 3,
            first_refusal: 5,
            given_up: true,
        };
        store.save(&Saved::default()).unwrap();
        store.save(&saved).unwrap();

        let second = FileStore::open(&folder, "test").err().unwrap();
        assert_eq!(second.kind(), io::ErrorKind::WouldBlock);
        FileStore::open(&folder, "other").unwrap();

        drop(store);
        let store = FileStore::open(&folder, "test").unwrap();
        assert_eq!(store.load().unwrap(), Some(saved));
        fs::write(folder.join("test.queue"), "BookWeave queue 1\nday 5\n").unwrap();
        assert_eq!(store.load().unwrap_err().kind(), io::ErrorKind::InvalidData);
        drop(store);
        fs::remove_dir_all(&folder).unwrap();
    }
}
