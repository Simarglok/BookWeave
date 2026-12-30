//! Starting with Windows: the user's own `Run` key, which needs no
//! administrator.
//!
//! The switch in the Task Manager and in the settings does not change that
//! key. Windows notes it under `StartupApproved`, which Microsoft does not
//! describe: twelve bytes, and the first one is odd when the program is
//! switched off. So this file reads it and never writes it.

use super::{Problem, State};
use std::cell::RefCell;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;
use tray_icon::TrayIconEvent;
use windows_sys::core::{w, PCWSTR};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_ROUTINE_FLAGS,
    REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
};

pub const NEEDS: Option<&str> = None;
/// With this Windows starts the program, and never the user.
pub const ARGUMENT: &str = "--at-login";

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const APPROVED: PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
const NAME: PCWSTR = w!("BookWeave");
/// The documentation of the `Run` key allows no more characters.
const LONGEST: usize = 260;

/// On only when Windows starts this very file.
pub fn state() -> State {
    let ours = command().ok();
    match entry() {
        Some(entry) if Some(&entry) == ours.as_ref() => {
            match read(APPROVED, RRF_RT_REG_BINARY).as_deref() {
                Some([first, ..]) if first & 1 == 1 => State::Denied,
                _ => State::On,
            }
        }
        _ => State::Off,
    }
}

pub fn turn(on: bool) -> Result<(), Problem> {
    let result = if on {
        if passing() {
            return Err(Problem::NotMoved);
        }
        let command = command().map_err(|e| Problem::Other(e.to_string()))?;
        if command.len() > LONGEST {
            return Err(Problem::LongPath);
        }
        write(&command)
    } else {
        // SAFETY: the texts end with a zero.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) }
    };
    match result {
        ERROR_SUCCESS => Ok(()),
        ERROR_FILE_NOT_FOUND if !on => Ok(()),
        code => Err(Problem::Other(
            io::Error::from_raw_os_error(code as i32).to_string(),
        )),
    }
}

/// The folder was moved, or the user has started a newer one: from now on
/// Windows starts this file. Without an entry nothing happens, and a switch in
/// the settings stays as it is. When it fails, the tick is off.
pub fn put_right() {
    if let (Some(entry), Ok(command)) = (entry(), command()) {
        if entry != command && command.len() <= LONGEST && !passing() {
            write(&command);
        }
    }
}

pub fn by_system() -> bool {
    std::env::args_os().nth(1).is_some_and(|a| a == ARGUMENT)
}

/// Calls `opening` each time the icon is pressed. The menu opens after that,
/// on the same thread, which is the one of the icon.
pub fn watch(opening: impl Fn() + 'static) {
    thread_local!(static OPENING: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) });
    OPENING.set(Some(Box::new(opening)));
    TrayIconEvent::set_event_handler(Some(|event| {
        if matches!(event, TrayIconEvent::Click { .. }) {
            OPENING.with_borrow(|opening| {
                if let Some(opening) = opening {
                    opening();
                }
            });
        }
    }));
}

pub fn open_settings() {
    crate::tray::system::open("ms-settings:startupapps");
}

/// Whether this file lies in the folder for temporary files, as when it was
/// opened inside the ZIP file. Windows deletes it there sooner or later.
fn passing() -> bool {
    // One of the two may have the short form of a name, "RUNNER~1".
    let file = std::env::current_exe().and_then(std::fs::canonicalize);
    let folder = std::fs::canonicalize(std::env::temp_dir());
    matches!((file, folder), (Ok(file), Ok(folder)) if file.starts_with(&folder))
}

/// In quotes, or Windows would stop at the first space of the path.
fn command() -> io::Result<Vec<u16>> {
    let file = std::env::current_exe()?;
    let quote = u16::from(b'"');
    let mut command = vec![quote];
    command.extend(file.as_os_str().encode_wide());
    command.push(quote);
    command.extend(format!(" {ARGUMENT}").encode_utf16());
    Ok(command)
}

/// The command Windows has now, without the zero at its end.
fn entry() -> Option<Vec<u16>> {
    let bytes = read(RUN, RRF_RT_REG_SZ)?;
    let mut text: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    while text.last() == Some(&0) {
        text.pop();
    }
    Some(text)
}

fn read(key: PCWSTR, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let mut value = vec![0u8; 4096];
    let mut size = value.len() as u32;
    // SAFETY: `size` is the length of `value`, and the texts end with a zero.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            NAME,
            kind,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (result == ERROR_SUCCESS).then(|| {
        value.truncate(size as usize);
        value
    })
}

fn write(command: &[u16]) -> u32 {
    let text: Vec<u16> = command.iter().copied().chain([0]).collect();
    // SAFETY: the size is that of `text` in bytes, and all texts end with a zero.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            REG_SZ,
            text.as_ptr().cast(),
            (text.len() * 2) as u32,
        )
    }
}
