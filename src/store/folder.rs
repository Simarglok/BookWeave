//! Where the data of BookWeave belong.

use super::Error;
use std::ffi::OsString;
use std::path::PathBuf;

/// The environment variable that names another folder.
pub const FOLDER_VARIABLE: &str = "BOOKWEAVE_DATA";

/// The folder of the user's data. macOS: `~/Library/Application Support/BookWeave`.
/// Windows: `%LOCALAPPDATA%\BookWeave`, which is not copied between computers
/// while the database is open. Elsewhere: `$XDG_DATA_HOME/bookweave` or
/// `~/.local/share/bookweave`.
pub fn default_folder() -> Result<PathBuf, Error> {
    choose(std::env::consts::OS, |name| std::env::var_os(name)).ok_or(Error::NoFolder)
}

pub(super) fn choose(os: &str, variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let path = |name: &str| variable(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(folder) = path(FOLDER_VARIABLE) {
        return Some(folder);
    }
    // A relative path would depend on where the program was started.
    let path = |name: &str| path(name).filter(|p| p.is_absolute());
    match os {
        "macos" => Some(path("HOME")?.join("Library/Application Support/BookWeave")),
        "windows" => Some(path("LOCALAPPDATA")?.join("BookWeave")),
        _ => {
            let data = path("XDG_DATA_HOME").or_else(|| Some(path("HOME")?.join(".local/share")));
            Some(data?.join("bookweave"))
        }
    }
}
