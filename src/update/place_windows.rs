//! Replacing the files in the folder `BookWeave`.
//!
//! Windows deletes no program that runs, but it lets it be renamed. So no
//! script is needed that works after the end of BookWeave: the new program
//! itself waits for that, see [`after_update`].

use super::{exchange, output, starts, take_back, Broken, Exchange, Failure, Place, STAGE};
use std::fs;
use std::io::{self, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// An older version starts a newer one with this. It never changes.
pub const AFTER_UPDATE: &str = "--after-update";

const PROGRAM: &str = "bookweave.exe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Installed {
    /// It has to live as long as this program: its input is what it waits at.
    next: Mutex<Option<Child>>,
}

/// The folder of the package. Not that of a program built with cargo, which
/// has no licences beside it.
fn folder() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    let good = program.file_name()?.eq_ignore_ascii_case(PROGRAM);
    // Without the program itself an exchange has failed: then nothing here is
    // cleared away.
    let whole = program.is_file() && folder.join("licences.txt").is_file();
    (good && whole).then(|| folder.to_path_buf())
}

/// Opened inside the ZIP file: Windows deletes that copy sooner or later.
fn passing(folder: &Path) -> bool {
    // One of the two may have the short form of a name, "RUNNER~1".
    let temporary = fs::canonicalize(std::env::temp_dir());
    matches!((fs::canonicalize(folder), temporary), (Ok(a), Ok(b)) if a.starts_with(&b))
}

/// The files of the new version; the program is the last one.
fn all(folder: &Path) -> io::Result<Vec<Exchange>> {
    let stage = folder.join(STAGE);
    let mut names = vec![];
    for one in fs::read_dir(stage.join("BookWeave"))? {
        names.push(one?.file_name());
    }
    names.sort_by_key(|name| name.eq_ignore_ascii_case(PROGRAM));
    let pair = |name| Exchange {
        new: stage.join("BookWeave").join(&name),
        place: folder.join(&name),
        old: stage.join("old").join(&name),
    };
    Ok(names.into_iter().map(pair).collect())
}

fn refused(e: io::Error) -> Failure {
    Failure::Refused(e.to_string())
}

impl Installed {
    pub fn new() -> Self {
        Self {
            next: Mutex::default(),
        }
    }
}

impl Place for Installed {
    fn prepare(&self) -> Result<(), Failure> {
        let folder = folder().ok_or(Failure::NoPackage)?;
        if passing(&folder) {
            return Err(Failure::NotMoved);
        }
        let stage = folder.join(STAGE);
        let _ = fs::remove_dir_all(&stage);
        fs::create_dir(&stage)
            .and_then(|()| fs::create_dir(stage.join("old")))
            .map_err(|_| Failure::NoRight)
    }

    fn unpack(&self, package: &[u8], version: &str) -> Result<(), Failure> {
        let folder = folder().ok_or(Failure::NoPackage)?;
        let stage = folder.join(STAGE);
        fs::write(stage.join("package.zip"), package).map_err(refused)?;
        // Part of Windows 10 and 11. Without a path in its arguments: not every
        // version of it knows all letters.
        let root = std::env::var_os("SystemRoot").ok_or(Failure::Unusable)?;
        let mut tar = Command::new(Path::new(&root).join("System32").join("tar.exe"));
        tar.args(["-xf", "package.zip"]).current_dir(&stage);
        output(tar.creation_flags(CREATE_NO_WINDOW)).ok_or(Failure::Unusable)?;
        let _ = fs::remove_file(stage.join("package.zip"));
        let mut program = Command::new(stage.join("BookWeave").join(PROGRAM));
        starts(program.creation_flags(CREATE_NO_WINDOW), version)
    }

    fn exchange(&self) -> Result<(), Failure> {
        let folder = folder().ok_or(Failure::NoPackage)?;
        let all = all(&folder).map_err(refused)?;
        exchange(&all)?;
        let next = Command::new(folder.join(PROGRAM))
            .arg(AFTER_UPDATE)
            .current_dir(&folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match next {
            Ok(child) => {
                *self.next.lock().unwrap_or_else(PoisonError::into_inner) = Some(child);
                Ok(())
            }
            Err(error) => {
                let whole = take_back(&all);
                Err(Broken { error, whole }.into())
            }
        }
    }

    fn clear(&self) {
        if let Some(folder) = folder() {
            let _ = fs::remove_dir_all(folder.join(STAGE));
        }
    }
}

/// The new program waits here until the old one has ended, however that
/// happens, and then deletes it.
pub fn after_update() {
    let _ = io::stdin().read_to_end(&mut vec![]);
    std::thread::spawn(|| {
        let Some(stage) = folder().map(|folder| folder.join(STAGE)) else {
            return;
        };
        for _ in 0..60 {
            if fs::remove_dir_all(&stage).is_ok() || !stage.exists() {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}
