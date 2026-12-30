//! What the icon needs from macOS.

use super::{drawing, Event};
use bookweave::book::Lang;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWorkspace};
use objc2_core_foundation::{CFString, CFUserNotification};
use objc2_foundation::{NSActivityOptions, NSLocale, NSProcessInfo, NSString, NSURL};
use tao::event_loop::EventLoop;
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tray_icon::{BadIcon, Icon, TrayIconBuilder};

/// The first of the languages chosen in the settings of the system.
pub fn lang() -> Lang {
    let first = NSLocale::preferredLanguages().firstObject();
    match first {
        Some(name) if name.to_string().starts_with("ru") => Lang::Ru,
        _ => Lang::En,
    }
}

/// No icon in the Dock, and the window the user works in stays in front. After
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
pub fn draw(icon: TrayIconBuilder) -> Result<TrayIconBuilder, BadIcon> {
    const POINTS: u32 = 18;
    const SCALE: u32 = 2;
    let size = POINTS * SCALE;
    let picture = Icon::from_rgba_with_scale(drawing::book(size, [0; 3]), size, size, SCALE.into());
    Ok(icon.with_icon_templated(picture?))
}

/// The address holds the token. The command `open` would show it to all users
/// in the list of processes; this way the browser gets it in a message.
pub fn open(address: &str) -> bool {
    NSURL::URLWithString(&NSString::from_str(address))
        .is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
}

/// Shows a message and waits until it is closed. On any thread.
pub fn message(text: &str) {
    let (title, text) = (
        CFString::from_static_str("BookWeave"),
        CFString::from_str(text),
    );
    let mut answer = 0;
    // SAFETY: only the header must be there; `answer` lives until the end.
    unsafe {
        CFUserNotification::display_alert(
            0.0,
            0,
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
