//! Notifications of Windows ("toasts").
//!
//! Windows takes them only from a program it knows by a name (AppUserModelID).
//! One without an installer gets it with a key of the user in the registry, which
//! needs no administrator. It is written with the first notification and goes
//! away when notifications are switched off.
//!
//! Why not the older way, a message of the icon, which needs no key: Windows shows it
//! for a few seconds and forgets it. These stay in the notification centre
//! until the reader comes back. Tried on GitHub's machines on 1 January 2027,
//! see `docs/notifications.md`.
//!
//! Only the program that has sent one hears of a press on it. So nothing stays
//! there when the program ends, and what an interrupted one has left goes away
//! at the next start.

use super::super::Event;
use bookweave::server::Allowed;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::time::Duration;
use tao::event_loop::EventLoopProxy;
use windows::core::{Result, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::{
    NotificationSetting, ToastNotification, ToastNotificationManager,
};
use windows_sys::core::{w, PCWSTR};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

const ID: &str = "Simarglok.BookWeave";
const KEY: PCWSTR = w!(r"Software\Classes\AppUserModelId\Simarglok.BookWeave");
/// There is only ever one: a new one takes its place.
const TAG: &str = "new-chapters";
/// So long Windows needs to take a banner away.
const CLOSING: Duration = Duration::from_secs(1);
/// In the data folder, for the notification centre: it takes no icon out of a
/// program.
const PICTURE: &str = "notification.png";
const ICONS: &[u8] = include_bytes!("../../icons/BookWeave.ico");

pub struct Poster {
    proxy: EventLoopProxy<Event>,
    picture: PathBuf,
    /// They hear of the press as long as they live: the last one with a banner,
    /// and the last quiet one, which takes its place under the same banner.
    banner: Option<ToastNotification>,
    quiet: Option<ToastNotification>,
}

impl Poster {
    pub fn new(proxy: EventLoopProxy<Event>, folder: &Path) -> Self {
        let mut poster = Self {
            proxy,
            picture: folder.join(PICTURE),
            banner: None,
            quiet: None,
        };
        poster.withdraw();
        poster
    }

    /// Takes the place of the one before. When Windows refuses, there is still
    /// the dot on the icon.
    pub fn post(&mut self, title: &str, text: &str, loud: bool) {
        if let Ok(toast) = self.show(title, text, loud) {
            match loud {
                true => self.banner = Some(toast),
                false => self.quiet = Some(toast),
            }
        }
    }

    fn show(&self, title: &str, text: &str, loud: bool) -> Result<ToastNotification> {
        register(&self.picture)?;
        let content = XmlDocument::new()?;
        content.LoadXml(&HSTRING::from(xml(title, text)))?;
        let toast = ToastNotification::CreateToastNotification(&content)?;
        toast.SetTag(&HSTRING::from(TAG))?;
        toast.SetSuppressPopup(!loud)?;
        let proxy = self.proxy.clone();
        toast.Activated(&TypedEventHandler::new(move |_, _| {
            let _ = proxy.send_event(Event::Pressed);
            Ok(())
        }))?;
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(ID))?;
        notifier.Show(&toast)?;
        Ok(toast)
    }

    /// The reader has seen the list.
    pub fn withdraw(&mut self) {
        // The history knows only what is in the notification centre, and not the
        // banner that is still on the screen.
        for toast in [self.quiet.take(), self.banner.take()]
            .into_iter()
            .flatten()
        {
            let _ = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(ID))
                .and_then(|notifier| notifier.Hide(&toast));
        }
        if is_registered() {
            let _ = ToastNotificationManager::History()
                .and_then(|history| history.ClearWithId(&HSTRING::from(ID)));
        }
    }

    /// Switched off: Windows forgets the name. What the reader has chosen for it
    /// in the settings of Windows belongs to Windows, and stays.
    pub fn off(&mut self) {
        let there = self.banner.is_some() || self.quiet.is_some();
        self.withdraw();
        // Without the name Windows would leave a banner standing. It is rare that there
        // is one: the settings are in the window, and its list has just been seen.
        if there {
            std::thread::sleep(CLOSING);
        }
        // SAFETY: the text ends with a zero.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, KEY) };
        let _ = fs::remove_file(&self.picture);
    }

    /// At the end of the program.
    pub fn end(&mut self) {
        self.withdraw();
    }
}

fn is_registered() -> bool {
    // SAFETY: only asks whether the value is there; the texts end with a zero.
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            w!("DisplayName"),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    found == ERROR_SUCCESS
}

/// Name and picture, as Windows shows them above the text.
fn register(picture: &Path) -> io::Result<()> {
    // The last picture of the icon is the biggest one, a PNG.
    let start = ICONS.windows(4).rposition(|four| four == b"\x89PNG");
    let png = &ICONS[start.unwrap_or_default()..];
    if fs::read(picture).ok().as_deref() != Some(png) {
        fs::write(picture, png)?;
    }
    let text: Vec<u16> = picture.as_os_str().encode_wide().chain([0]).collect();
    let name: Vec<u16> = "BookWeave".encode_utf16().chain([0]).collect();
    for (value, data) in [(w!("DisplayName"), &name), (w!("IconUri"), &text)] {
        // SAFETY: the size is that of `data` in bytes, and all texts end with a zero.
        let code = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                KEY,
                value,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        if code != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
    }
    Ok(())
}

/// Without a sound: nothing here is urgent.
fn xml(title: &str, text: &str) -> String {
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual><audio silent=\"true\"/></toast>",
        plain(title),
        plain(text)
    )
}

/// A title may have any character, XML may not.
fn plain(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\n' => out.push(c),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Windows asks nobody: it allows them until the user switches them off.
pub fn allowed() -> Allowed {
    let setting = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(ID))
        .and_then(|notifier| notifier.Setting());
    match setting {
        Ok(NotificationSetting::Enabled) => Allowed::Yes,
        Ok(_) => Allowed::No,
        // Before the first notification Windows does not know the name.
        Err(_) => Allowed::Yes,
    }
}

pub fn ask() {}

pub fn open_settings() {
    crate::tray::system::open("ms-settings:notifications");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shows nothing and writes nothing.
    #[test]
    fn any_title_makes_sound_xml() {
        let odd = "Lamp & <b>\u{1}\u{ffff} «Соль» \"'😀";
        let content = XmlDocument::new().unwrap();
        content.LoadXml(&HSTRING::from(xml(odd, "1\n2"))).unwrap();
        let texts = content
            .GetElementsByTagName(&HSTRING::from("text"))
            .unwrap();
        let text = texts.Item(0).unwrap().InnerText().unwrap().to_string();
        assert_eq!(text, "Lamp & <b>   «Соль» \"'😀");
    }

    #[test]
    fn the_icon_has_a_picture() {
        let start = ICONS.windows(4).rposition(|four| four == b"\x89PNG");
        assert!(ICONS[start.unwrap()..].ends_with(b"IEND\xaeB`\x82"));
    }
}
