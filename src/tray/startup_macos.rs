//! Starting with the Mac: the login item that is the application itself.
//!
//! Why `SMAppService` (macOS 13) and not a file in `~/Library/LaunchAgents`:
//! the user sees BookWeave by name in the settings, macOS tells whether it is
//! allowed there, and nothing remains of a deleted application. The file would
//! also serve macOS 11 and 12, but it names a fixed path. Every Mac with Apple
//! silicon can have macOS 13.
//!
//! The few calls stand here by hand. The crate for this framework would bring
//! two more packages that lack the text of their licence.

use super::{Problem, State};
use block2::RcBlock;
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_app_kit::NSMenuDidBeginTrackingNotification;
use objc2_foundation::{
    NSAppleEventDescriptor, NSAppleEventManager, NSBundle, NSError, NSNotification,
    NSNotificationCenter,
};
use std::ptr::NonNull;

// Older versions of macOS have the framework without this class.
#[link(name = "ServiceManagement", kind = "framework")]
extern "C" {}

/// Shown when the entry cannot be used.
pub const NEEDS: Option<&str> = Some("macOS 13+");

/// Nothing without an application around the program, as after `cargo run`:
/// then there is nothing macOS could start.
fn class() -> Option<&'static AnyClass> {
    NSBundle::mainBundle().bundleIdentifier()?;
    AnyClass::get(c"SMAppService")
}

fn service() -> Option<Retained<AnyObject>> {
    let class = class()?;
    // SAFETY: a property of the class that is never nil.
    Some(unsafe { msg_send![class, mainAppService] })
}

pub fn state() -> State {
    const ENABLED: isize = 1;
    const REQUIRES_APPROVAL: isize = 2;
    let Some(service) = service() else {
        return State::Impossible;
    };
    // SAFETY: SMAppServiceStatus is an NSInteger.
    let status: isize = unsafe { msg_send![&service, status] };
    match status {
        ENABLED => State::On,
        REQUIRES_APPROVAL => State::Denied,
        // Also "not found": so macOS calls an application it has never registered.
        _ => State::Off,
    }
}

pub fn turn(on: bool) -> Result<(), Problem> {
    let Some(service) = service() else {
        return Ok(());
    };
    let place = NSBundle::mainBundle().bundlePath().to_string();
    if on && place.contains("/AppTranslocation/") {
        return Err(Problem::NotMoved);
    }
    // SAFETY: both give a BOOL and an error. Neither starts or ends the program.
    let done: Result<(), Retained<NSError>> = unsafe {
        if on {
            msg_send![&service, registerAndReturnError: _]
        } else {
            msg_send![&service, unregisterAndReturnError: _]
        }
    };
    match done {
        Err(_) if state() == State::Denied => Ok(()),
        done => done.map_err(|e| Problem::Other(e.localizedDescription().to_string())),
    }
}

/// macOS follows the application by itself.
pub fn put_right() {}

/// Whether macOS has started the program at login. Only while the application
/// finishes its launch: the answer is in the event that opened it.
pub fn by_system() -> bool {
    const OPEN: u32 = u32::from_be_bytes(*b"oapp");
    const DETAILS: u32 = u32::from_be_bytes(*b"prdt");
    const LOGIN: u32 = u32::from_be_bytes(*b"lgit");
    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
        return false;
    };
    // SAFETY: both codes are 32 bits, and a missing part is nil.
    unsafe {
        let kind: u32 = msg_send![&event, eventID];
        let details: Option<Retained<NSAppleEventDescriptor>> =
            msg_send![&event, paramDescriptorForKeyword: DETAILS];
        kind == OPEN && details.is_some_and(|details| details.enumCodeValue() == LOGIN)
    }
}

/// Calls `opening` on the main thread each time the menu opens, also when
/// VoiceOver opens it, which `TrayIconEvent` does not tell.
pub fn watch(opening: impl Fn() + 'static) {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| opening());
    // SAFETY: AppKit posts this on the main thread, and without a queue the
    // block is called right there. The observer stays until the program ends.
    unsafe {
        let observer = NSNotificationCenter::defaultCenter()
            .addObserverForName_object_queue_usingBlock(
                Some(NSMenuDidBeginTrackingNotification),
                None,
                None,
                &block,
            );
        std::mem::forget(observer);
    }
}

pub fn open_settings() {
    if let Some(class) = class() {
        // SAFETY: takes and gives nothing.
        unsafe { msg_send![class, openSystemSettingsLoginItems] }
    }
}
