//! What the icon needs from Windows.

use super::{drawing, Event};
use bookweave::book::Lang;
use std::ptr::null;
use tao::event_loop::EventLoop;
use tray_icon::{BadIcon, Icon, TrayIconBuilder};
use windows_sys::core::w;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, MessageBoxW, MB_ICONERROR, MB_SETFOREGROUND, SM_CXSMICON, SW_SHOWNORMAL,
};

/// The violet of `web/icon.svg`.
const VIOLET: [u8; 3] = [0x8a, 0x63, 0xd2];

/// The language of the user's Windows.
pub fn lang() -> Lang {
    const RUSSIAN: u16 = 0x19;
    // SAFETY: takes and gives only numbers.
    let language = unsafe { GetUserDefaultUILanguage() };
    // The lower ten bits are the language, the others the country.
    match language & 0x3ff {
        RUSSIAN => Lang::Ru,
        _ => Lang::En,
    }
}

pub fn prepare(_: &mut EventLoop<Event>) {}

/// Windows does not stop programs without a window.
pub fn stay_awake() -> impl Sized {}

pub fn draw(icon: TrayIconBuilder) -> Result<TrayIconBuilder, BadIcon> {
    // SAFETY: takes and gives only numbers. 0 is a failure.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    let size = u32::try_from(size).unwrap_or_default().max(16);
    let picture = Icon::from_rgba(drawing::book(size, VIOLET), size, size)?;
    Ok(icon.with_icon(picture))
}

/// The address holds the token. The browser may get it as an argument; Windows
/// shows the arguments of a program only to its user and to administrators.
pub fn open(address: &str) -> bool {
    let address = wide(address);
    // SAFETY: both texts end with a zero and live until the call returns.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            w!("open"),
            address.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    // So says its documentation.
    result as isize > 32
}

/// Shows a message and waits until it is closed. On any thread.
pub fn message(text: &str) {
    let text = wide(text);
    // SAFETY: both texts end with a zero and live until the call returns.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            w!("BookWeave"),
            MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
