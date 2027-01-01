//! Notifications of macOS.
//!
//! An application signed ad hoc may show them, and asks for the permission like
//! any other. Tried on GitHub's machines on 1 January 2027 with macOS 26: see
//! `docs/notifications.md`. Whoever quits BookWeave while the question is open has
//! refused, as far as macOS is concerned.

use super::super::Event;
use block2::{DynBlock, RcBlock};
use bookweave::server::Allowed;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, AnyThread, DefinedClass};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationInterruptionLevel, UNNotificationPresentationOptions, UNNotificationRequest,
    UNNotificationResponse, UNNotificationSettings, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use std::path::Path;
use std::ptr::NonNull;
use std::sync::mpsc;
use std::time::Duration;
use tao::event_loop::EventLoopProxy;

/// There is only ever one: a new one takes its place.
const NAME: &str = "new-chapters";
/// The system answers at once, or something is wrong with it.
const PATIENCE: Duration = Duration::from_secs(3);

define_class!(
    // SAFETY: NSObject asks nothing of its subclasses, and this one has no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "BookWeaveNotifications"]
    #[ivars = EventLoopProxy<Event>]
    struct Presses;

    unsafe impl NSObjectProtocol for Presses {}

    unsafe impl UNUserNotificationCenterDelegate for Presses {
        /// Also while BookWeave is the active application: whether the reader
        /// looks at the list was settled before.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn present(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotification,
            done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            let how = UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List;
            done.call((how,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn pressed(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            let _ = self.ivars().send_event(Event::Pressed);
            done.call(());
        }
    }
);

/// None for a program outside of an application: macOS would end it.
fn center() -> Option<Retained<UNUserNotificationCenter>> {
    let there = NSBundle::mainBundle().bundleIdentifier().is_some();
    there.then(UNUserNotificationCenter::currentNotificationCenter)
}

pub struct Poster {
    /// The system does not keep it.
    _presses: Option<Retained<Presses>>,
}

impl Poster {
    /// Before the loop begins: a press may be what has started the program, and
    /// macOS tells it then.
    pub fn new(proxy: EventLoopProxy<Event>, _: &Path) -> Self {
        let presses = center().map(|center| {
            let presses = Presses::alloc().set_ivars(proxy);
            // SAFETY: the usual `init` of NSObject.
            let presses: Retained<Presses> = unsafe { msg_send![super(presses), init] };
            center.setDelegate(Some(ProtocolObject::from_ref(&*presses)));
            presses
        });
        Self { _presses: presses }
    }

    /// Takes the place of the one before. Without a permission macOS drops it.
    pub fn post(&mut self, title: &str, text: &str, loud: bool) {
        let Some(center) = center() else {
            return;
        };
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(text));
        // Since macOS 12.
        if !loud && content.respondsToSelector(sel!(setInterruptionLevel:)) {
            content.setInterruptionLevel(UNNotificationInterruptionLevel::Passive);
        }
        let name = NSString::from_str(NAME);
        let request =
            UNNotificationRequest::requestWithIdentifier_content_trigger(&name, &content, None);
        center.addNotificationRequest_withCompletionHandler(&request, None);
    }

    /// The reader has seen the list.
    pub fn withdraw(&mut self) {
        if let Some(center) = center() {
            let names = NSArray::from_retained_slice(&[NSString::from_str(NAME)]);
            center.removeDeliveredNotificationsWithIdentifiers(&names);
        }
    }

    /// Switched off. macOS keeps the permission, and nothing of ours is there.
    pub fn off(&mut self) {
        self.withdraw();
    }

    /// At the end of the program. A press on what is there starts it again.
    pub fn end(&mut self) {}
}

/// On any thread, except that of the system's answer.
pub fn allowed() -> Allowed {
    let Some(center) = center() else {
        return Allowed::Impossible;
    };
    let (tell, answer) = mpsc::channel();
    let block = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        // SAFETY: the system gives it for the time of the call.
        let _ = tell.send(unsafe { settings.as_ref() }.authorizationStatus());
    });
    center.getNotificationSettingsWithCompletionHandler(&block);
    match answer.recv_timeout(PATIENCE) {
        Ok(UNAuthorizationStatus::NotDetermined) => Allowed::Unasked,
        Ok(UNAuthorizationStatus::Denied) => Allowed::No,
        Ok(_) => Allowed::Yes,
        Err(_) => Allowed::Impossible,
    }
}

/// macOS asks the user, once in the life of the application.
pub fn ask() {
    if let Some(center) = center() {
        let nothing = RcBlock::new(|_: Bool, _: *mut NSError| {});
        let what = UNAuthorizationOptions::Alert;
        center.requestAuthorizationWithOptions_completionHandler(what, &nothing);
    }
}

/// At BookWeave's own entry, where macOS knows the address.
pub fn open_settings() {
    let id = NSBundle::mainBundle().bundleIdentifier();
    let id = id.map(|id| format!("?id={id}")).unwrap_or_default();
    crate::tray::system::open(&format!(
        "x-apple.systempreferences:com.apple.Notifications-Settings.extension{id}"
    ));
}
