//! Where the program lies, and how a new one takes its place. The idea is from
//! BookSplice `src/update.rs`, commit 58ddd65; `system` is what differs
//! between macOS and Windows.
//!
//! The new program is unpacked and tried beside the old one, on the same disk.
//! Then the two change places by renaming, which takes a moment and either
//! happens or not. Both systems allow this while the old program runs: it goes
//! on from its file under the other name.

#[cfg_attr(target_os = "macos", path = "place_macos.rs")]
#[cfg_attr(target_os = "windows", path = "place_windows.rs")]
#[cfg_attr(
    not(any(target_os = "macos", target_os = "windows")),
    path = "place_none.rs"
)]
mod system;

use super::Failure;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub use system::Installed;
#[cfg(target_os = "windows")]
pub use system::{after_update, AFTER_UPDATE};

/// Beside the program while it is replaced. Always the same, so that the next
/// update clears away what an interrupted one has left.
#[cfg(any(target_os = "macos", target_os = "windows"))]
const STAGE: &str = ".bookweave-update";

/// The place of the program, or an invented one in tests.
pub trait Place: Send + Sync {
    /// Whether it can be replaced there, before anything is downloaded.
    fn prepare(&self) -> Result<(), Failure>;
    /// Puts the new program beside the old one and tries whether it starts.
    fn unpack(&self, package: &[u8], version: &str) -> Result<(), Failure>;
    /// Lets the two change places. The new one starts as soon as this program
    /// has ended. After a failure the old one is where it was.
    fn exchange(&self) -> Result<(), Failure>;
    /// Takes away what `prepare` and `unpack` have made.
    fn clear(&self);
}

/// A file or folder that takes the place of another one.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
struct Exchange {
    new: PathBuf,
    place: PathBuf,
    /// Where the old one goes, if there is one.
    old: PathBuf,
}

/// All of them, or none.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
fn exchange(all: &[Exchange]) -> io::Result<()> {
    for (done, one) in all.iter().enumerate() {
        let moved = match rename(&one.place, &one.old) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            moved => moved.and(Ok(())),
        };
        if let Err(e) = moved.and_then(|()| rename(&one.new, &one.place)) {
            // Of this one at most the old file has been moved.
            if one.old.exists() && !one.place.exists() {
                rename(&one.old, &one.place)?;
            }
            take_back(&all[..done])?;
            return Err(e);
        }
    }
    Ok(())
}

/// Undoes [`exchange`].
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
fn take_back(all: &[Exchange]) -> io::Result<()> {
    for one in all.iter().rev() {
        rename(&one.place, &one.new)?;
        if one.old.exists() {
            rename(&one.old, &one.place)?;
        }
    }
    Ok(())
}

/// On Windows another program, such as a virus scanner, may have a new file
/// open for a moment.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        match fs::rename(from, to) {
            Err(e)
                if cfg!(windows) && e.kind() != io::ErrorKind::NotFound && Instant::now() < end =>
            {
                std::thread::sleep(Duration::from_millis(200));
            }
            done => return done,
        }
    }
}

/// Runs a program to its end and gives what it has printed. None: it failed,
/// or it took longer than a minute.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn output(command: &mut Command) -> Option<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let out = child.stdout.take()?;
    // Read beside the waiting: a full pipe would stop the program.
    let reading = std::thread::spawn(move || {
        let mut text = vec![];
        let _ = io::Read::read_to_end(&mut io::Read::take(out, 1 << 20), &mut text);
        String::from_utf8_lossy(&text).into_owned()
    });
    let end = Instant::now() + Duration::from_secs(60);
    while Instant::now() < end {
        match child.try_wait() {
            Ok(Some(status)) => {
                return reading.join().ok().filter(|_| status.success());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

/// Whether this program starts here and is the promised one.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn starts(command: &mut Command, version: &str) -> Result<(), Failure> {
    let said = output(command.arg("--version")).unwrap_or_default();
    match said.trim() == format!("BookWeave {version}") {
        true => Ok(()),
        false => Err(Failure::Unusable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("bookweave-update-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(folder.join("new")).unwrap();
            fs::create_dir(folder.join("old")).unwrap();
            Self(folder)
        }
        fn one(&self, name: &str) -> Exchange {
            Exchange {
                new: self.0.join("new").join(name),
                place: self.0.join(name),
                old: self.0.join("old").join(name),
            }
        }
        fn text(&self, name: &str) -> Option<String> {
            fs::read_to_string(self.0.join(name)).ok()
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn new_files_take_the_place_of_old_ones_and_back() {
        let folder = Folder::new("whole");
        let all = [folder.one("a"), folder.one("b")];
        for one in &all {
            fs::write(&one.new, "new").unwrap();
        }
        // "b" is new in this version.
        fs::write(&all[0].place, "old").unwrap();
        exchange(&all).unwrap();
        assert_eq!(folder.text("a").unwrap(), "new");
        assert_eq!(folder.text("b").unwrap(), "new");
        assert_eq!(folder.text("old/a").unwrap(), "old");
        take_back(&all).unwrap();
        assert_eq!(folder.text("a").unwrap(), "old");
        assert_eq!(folder.text("b"), None);
    }

    #[test]
    fn after_a_failure_everything_is_as_before() {
        let folder = Folder::new("broken");
        let all = [folder.one("a"), folder.one("b")];
        for one in &all {
            fs::write(&one.place, "old").unwrap();
        }
        // The new "b" is missing.
        fs::write(&all[0].new, "new").unwrap();
        assert!(exchange(&all).is_err());
        for name in ["a", "b"] {
            assert_eq!(folder.text(name).unwrap(), "old", "{name}");
        }
    }

    #[test]
    fn a_folder_is_exchanged_as_a_whole() {
        let folder = Folder::new("folder");
        let one = folder.one("app");
        for (path, text) in [(&one.new, "new"), (&one.place, "old")] {
            fs::create_dir(path).unwrap();
            fs::write(path.join("x"), text).unwrap();
        }
        exchange(&[one]).unwrap();
        assert_eq!(folder.text("app/x").unwrap(), "new");
        assert_eq!(folder.text("old/app/x").unwrap(), "old");
    }
}
