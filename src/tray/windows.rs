//! What the icon needs from Windows.

use super::{drawing, Event};
use crate::say;
use bookweave::book::Lang;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::ptr::null;
use tao::dpi::{PhysicalPosition, Position};
use tao::event_loop::{EventLoop, EventLoopProxy};
use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
use tao::window::WindowBuilder;
use tray_icon::{BadIcon, Icon, TrayIcon, TrayIconBuilder};
use windows_sys::core::w;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, GetSystemMetrics, MessageBoxW, ASFW_ANY, MB_ICONERROR,
    MB_ICONINFORMATION, MB_SETFOREGROUND, MB_TOPMOST, SM_CXSMICON, SW_SHOWNORMAL,
};
use wry::WebViewBuilder;

/// The violet of `web/icon.svg`.
const VIOLET: [u8; 3] = [0x8a, 0x63, 0xd2];
/// For the dot: it has to be seen on a light and on a dark task bar.
const RED: [u8; 3] = [0xe8, 0x3a, 0x46];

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

fn picture(marked: bool) -> Result<Icon, BadIcon> {
    // SAFETY: takes and gives only numbers. 0 is a failure.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) };
    let size = u32::try_from(size).unwrap_or_default().max(16);
    let picture = match marked {
        true => drawing::marked(size, VIOLET, RED),
        false => drawing::book(size, VIOLET),
    };
    Icon::from_rgba(picture, size, size)
}

pub fn draw(icon: TrayIconBuilder) -> Result<TrayIconBuilder, BadIcon> {
    Ok(icon.with_icon(picture(false)?))
}

/// With or without the dot.
pub fn mark(icon: &TrayIcon, marked: bool) {
    if let Ok(picture) = picture(marked) {
        let _ = icon.set_icon(Some(picture));
    }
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

/// Whether WebView2 is there shows when the window is made.
pub fn window_possible() -> Result<(), String> {
    Ok(())
}

/// "File not found": so Windows says that there is no WebView2. Windows 11 has
/// it, and nearly every Windows 10 got it with an update.
const MISSING: &str = "0x80070002";

pub fn no_window(lang: Lang, detail: &str) -> String {
    if detail.contains(MISSING) {
        return say(
            lang,
            "BookWeave открыт в браузере. Чтобы показать его в отдельном окне, Windows нужен компонент WebView2, которого на этом компьютере нет. Пользоваться BookWeave можно и так.\n\nЕсли хотите отдельное окно, установите WebView2 со страницы Microsoft и запустите BookWeave снова:\nhttps://developer.microsoft.com/microsoft-edge/webview2",
            "BookWeave is open in your browser. To show it in a window of its own, Windows needs the component WebView2, which this computer does not have. You can use BookWeave all the same.\n\nIf you want a window of its own, install WebView2 from Microsoft's page and start BookWeave again:\nhttps://developer.microsoft.com/microsoft-edge/webview2",
        )
        .into();
    }
    let text = say(
        lang,
        "BookWeave открыт в браузере: показать своё окно не удалось. Пользоваться им можно и так. Причина",
        "BookWeave is open in your browser: its own window could not be shown. You can use it all the same. The reason",
    );
    format!("{text}: {detail}")
}

/// Screens are arranged in pixels.
pub fn place_unit(_: f64) -> f64 {
    1.0
}

pub fn place(x: f64, y: f64) -> Position {
    PhysicalPosition::new(x as i32, y as i32).into()
}

/// With the icon of the program (`build.rs` gives it the number 1). Files that
/// are dropped belong to the page, not to the window around it.
pub fn dress(window: WindowBuilder) -> WindowBuilder {
    let icon = |size: u32| {
        let size = tao::dpi::PhysicalSize::new(size, size);
        tao::window::Icon::from_resource(1, Some(size)).ok()
    };
    window
        .with_window_icon(icon(32))
        .with_taskbar_icon(icon(256))
        .with_drag_and_drop(false)
}

pub fn dress_page<'a>(page: WebViewBuilder<'a>, _: &EventLoopProxy<Event>) -> WebViewBuilder<'a> {
    page
}

/// Otherwise WebView2 would put its files beside the program.
pub fn web_folder(data: &Path) -> Option<PathBuf> {
    Some(data.join("window"))
}

/// The task bar shows a program by its windows.
pub fn in_dock(_: bool) {}

/// The program the user has just started may come to the front. This passes the
/// right on to the one that was running before.
pub fn let_others_to_front() {
    // SAFETY: takes only a number.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

pub fn downloads() -> Option<PathBuf> {
    let mut text = std::ptr::null_mut();
    // SAFETY: on success `text` is a text that ends with a zero. Whatever it is
    // afterwards has to be given back, also after a failure.
    unsafe {
        let result = SHGetKnownFolderPath(&FOLDERID_Downloads, 0, std::ptr::null_mut(), &mut text);
        let path = (result == 0 && !text.is_null()).then(|| {
            let length = (0..).take_while(|&i| *text.add(i) != 0).count();
            std::ffi::OsString::from_wide(std::slice::from_raw_parts(text, length)).into()
        });
        CoTaskMemFree(text.cast());
        path
    }
}

/// In the File Explorer. A path cannot contain the quotation marks.
pub fn show_file(file: &Path) {
    let _ = std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", file.display()))
        .spawn();
}

#[derive(Clone, Copy)]
pub enum Tone {
    Note,
    Trouble,
}

/// Shows a message and waits until it is closed. On any thread. It stands above
/// all windows: otherwise one of them, such as the browser, may cover it.
pub fn message(text: &str, tone: Tone) {
    let text = wide(text);
    let icon = match tone {
        Tone::Trouble => MB_ICONERROR,
        Tone::Note => MB_ICONINFORMATION,
    };
    // SAFETY: both texts end with a zero and live until the call returns.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            w!("BookWeave"),
            icon | MB_SETFOREGROUND | MB_TOPMOST,
        );
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
