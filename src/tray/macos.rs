//! What the icon needs from macOS.

use super::{drawing, Event};
use crate::say;
use bookweave::book::Lang;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWorkspace};
use objc2_core_foundation::{
    kCFUserNotificationNoteAlertLevel, kCFUserNotificationStopAlertLevel, CFString,
    CFUserNotification,
};
use objc2_foundation::{
    NSActivityOptions, NSArray, NSLocale, NSOperatingSystemVersion, NSProcessInfo,
    NSSearchPathDirectory, NSSearchPathDomainMask, NSSearchPathForDirectoriesInDomains, NSString,
    NSURL,
};
use std::path::{Path, PathBuf};
use tao::dpi::{LogicalPosition, Position};
use tao::event_loop::{EventLoop, EventLoopProxy};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tao::window::WindowBuilder;
use tray_icon::{BadIcon, Icon, TrayIcon, TrayIconBuilder};
use wry::{WebViewBuilder, WebViewBuilderExtDarwin};

/// The first of the languages chosen in the settings of the system.
pub fn lang() -> Lang {
    let first = NSLocale::preferredLanguages().firstObject();
    match first {
        Some(name) if name.to_string().starts_with("ru") => Lang::Ru,
        _ => Lang::En,
    }
}

/// At first no icon in the Dock, and the window the user works in stays in front.
/// After
/// a restart macOS opens again what was running: whether BookWeave starts then
/// is for "Start with the computer" alone.
pub fn prepare(events: &mut EventLoop<Event>) {
    events.set_activation_policy(ActivationPolicy::Accessory);
    events.set_activate_ignoring_other_apps(false);
    if let Some(main) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main).disableRelaunchOnLogin();
    }
}

/// macOS may slow down programs without a visible window (App Nap): their
/// timers come late, and with them checks and the pauses of loading. This keeps
/// it from doing so while the program runs; the Mac itself may still sleep.
pub fn stay_awake() -> impl Sized {
    NSProcessInfo::processInfo().beginActivityWithOptions_reason(
        NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
        &NSString::from_str("BookWeave checks and loads works"),
    )
}

/// Only the shape: the system gives it the colour of the menu bar.
fn picture(marked: bool) -> Result<Icon, BadIcon> {
    const POINTS: u32 = 18;
    const SCALE: u32 = 2;
    let size = POINTS * SCALE;
    let picture = match marked {
        true => drawing::marked(size, [0; 3], [0; 3]),
        false => drawing::book(size, [0; 3]),
    };
    Icon::from_rgba_with_scale(picture, size, size, SCALE.into())
}

pub fn draw(icon: TrayIconBuilder) -> Result<TrayIconBuilder, BadIcon> {
    Ok(icon.with_icon_templated(picture(false)?))
}

/// With or without the dot.
pub fn mark(icon: &TrayIcon, marked: bool) {
    if let Ok(picture) = picture(marked) {
        let _ = icon.set_icon_templated(Some(picture));
    }
}

/// The address holds the token. The command `open` would show it to all users
/// in the list of processes; this way the browser gets it in a message.
pub fn open(address: &str) -> bool {
    NSURL::URLWithString(&NSString::from_str(address))
        .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
}

/// The page uses what came with Safari 15.4, as `<dialog>`.
pub fn window_possible() -> Result<(), String> {
    let oldest = NSOperatingSystemVersion {
        majorVersion: 12,
        minorVersion: 3,
        patchVersion: 0,
    };
    match NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(oldest) {
        true => Ok(()),
        false => Err("macOS 12.3+".into()),
    }
}

pub fn no_window(lang: Lang, detail: &str) -> String {
    let text = say(
        lang,
        "BookWeave открыт в браузере: показать своё окно не удалось. Пользоваться им можно и так. Причина",
        "BookWeave is open in your browser: its own window could not be shown. You can use it all the same. The reason",
    );
    format!("{text}: {detail}")
}

/// Screens are arranged in points.
pub fn place_unit(scale: f64) -> f64 {
    scale
}

pub fn place(x: f64, y: f64) -> Position {
    LogicalPosition::new(x, y).into()
}

pub fn dress(window: WindowBuilder) -> WindowBuilder {
    window
}

/// A page whose process was ended, perhaps for lack of memory, stays white
/// until it is loaded again.
pub fn dress_page<'a>(
    page: WebViewBuilder<'a>,
    proxy: &EventLoopProxy<Event>,
) -> WebViewBuilder<'a> {
    let proxy = proxy.clone();
    page.with_on_web_content_process_terminate_handler(move || {
        let _ = proxy.send_event(Event::Lost);
    })
}

/// macOS has a place of its own for what a web view keeps.
pub fn web_folder(_: &Path) -> Option<PathBuf> {
    None
}

/// In the Dock and with menus, as other applications with a window.
pub fn in_dock(there: bool) {
    if let Some(main) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main).setActivationPolicy(match there {
            true => NSApplicationActivationPolicy::Regular,
            false => NSApplicationActivationPolicy::Accessory,
        });
    }
}

/// Only Windows keeps programs from it.
pub fn let_others_to_front() {}

pub fn downloads() -> Option<PathBuf> {
    let all = NSSearchPathForDirectoriesInDomains(
        NSSearchPathDirectory::DownloadsDirectory,
        NSSearchPathDomainMask::UserDomainMask,
        true,
    );
    all.firstObject().map(|path| path.to_string().into())
}

pub fn show_file(file: &Path) {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    NSWorkspace::sharedWorkspace()
        .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
}

#[derive(Clone, Copy)]
pub enum Tone {
    Note,
    Trouble,
}

/// Shows a message and waits until it is closed. On any thread.
pub fn message(text: &str, tone: Tone) {
    let (title, text) = (
        CFString::from_static_str("BookWeave"),
        CFString::from_str(text),
    );
    let mut answer = 0;
    // SAFETY: only the header must be there; `answer` lives until the end.
    unsafe {
        CFUserNotification::display_alert(
            0.0,
            match tone {
                Tone::Trouble => kCFUserNotificationStopAlertLevel,
                Tone::Note => kCFUserNotificationNoteAlertLevel,
            },
            None,
            None,
            None,
            Some(&title),
            Some(&text),
            None,
            None,
            None,
            &mut answer,
        );
    }
}
