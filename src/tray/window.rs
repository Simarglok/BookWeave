//! The window with the page, in the web view of the system: WKWebView on macOS,
//! WebView2 on Windows.
//!
//! It exists only while it is open. Closing it takes the web view away with its
//! processes: loading goes on for hours, and a hidden page would cost memory
//! for nothing. The page is the same as in a browser and comes from the server
//! with the same token. It gets no way into the program but the API.
//!
//! Why wry: it belongs to tao, and has both web views behind one interface.

use super::place::{Kept, Screen, SMALLEST};
use super::{system, Event};
use std::path::Path;
use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Theme, WindowBuilder};
use url::Url;
use wry::{NewWindowResponse, PageLoadEvent, WebContext, WebView, WebViewBuilder};

/// `--bg` in `web/app.css`: what is seen until the page is there.
const LIGHT: (u8, u8, u8, u8) = (0xf6, 0xf4, 0xf8, 0xff);
const DARK: (u8, u8, u8, u8) = (0x17, 0x13, 0x1f, 0xff);
/// So the page knows that it is not in a browser (`web/app.js`).
const MARK: &str = "Object.defineProperty(window, 'bookweaveWindow', { value: true });";

pub struct Window {
    // In this order: the page goes before the window that holds it.
    page: WebView,
    window: tao::window::Window,
    _context: WebContext,
    /// The reader has seen it. The system calls a minimised window unseen,
    /// and a page that loads must not bring one back.
    shown: bool,
    #[cfg(target_os = "macos")]
    zoom: f64,
}

/// Where an address leads.
#[derive(Debug, PartialEq)]
enum Goal {
    Page,
    /// The reader's own browser.
    Browser(String),
    Nowhere,
}

/// The window never leaves BookWeave's page.
fn goal(host: &str, address: &str) -> Goal {
    let Ok(url) = Url::parse(address) else {
        return Goal::Nowhere;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return Goal::Nowhere;
    }
    let there = (url.scheme(), url.host_str(), url.port_or_known_default());
    let port = host.strip_prefix("127.0.0.1:");
    let port = port.and_then(|p| p.parse().ok());
    if there != ("http", Some("127.0.0.1"), port) || !url.username().is_empty() {
        return Goal::Browser(url.into());
    }
    match url.path() {
        "/" => Goal::Page,
        _ => Goal::Nowhere,
    }
}

impl Window {
    /// Opens it unseen. It shows itself with [`Event::Loaded`], so that the
    /// reader does not look at an empty window.
    pub fn open(
        events: &EventLoopWindowTarget<Event>,
        proxy: &EventLoopProxy<Event>,
        address: &str,
        folder: &Path,
        kept: &Kept,
    ) -> Result<Self, String> {
        system::window_possible()?;
        let primary = events.primary_monitor();
        let screens = primary.into_iter().chain(events.available_monitors());
        let screens: Vec<Screen> = screens
            .map(|m| {
                let (unit, points) = (system::place_unit(m.scale_factor()), m.scale_factor());
                let (at, size) = (m.position(), m.size());
                let (width, height) = (f64::from(size.width), f64::from(size.height));
                Screen {
                    corner: (f64::from(at.x) / unit, f64::from(at.y) / unit),
                    extent: (width / unit, height / unit),
                    points: (width / points, height / points),
                }
            })
            .collect();
        let ((width, height), corner) = kept.fitting(&screens);
        let mut window = WindowBuilder::new()
            .with_title("BookWeave")
            .with_inner_size(LogicalSize::new(width, height))
            .with_min_inner_size(LogicalSize::new(SMALLEST.0, SMALLEST.1))
            .with_maximized(kept.maximized)
            .with_visible(false);
        if let Some((x, y)) = corner {
            window = window.with_position(system::place(x, y));
        }
        let window = system::dress(window)
            .build(events)
            .map_err(|e| e.to_string())?;
        // Again: on macOS the builder takes it for the corner of the page,
        // and the window would climb by its title each time.
        if let (Some((x, y)), false) = (corner, kept.maximized) {
            window.set_outer_position(system::place(x, y));
        }

        let host = address.strip_prefix("http://").unwrap_or_default();
        let host = host.split('/').next().unwrap_or_default().to_string();
        let tell = |proxy: &EventLoopProxy<Event>| {
            let proxy = proxy.clone();
            move |event| {
                // Fails only when the program is ending.
                let _ = proxy.send_event(event);
            }
        };
        let (follow, new, loaded) = (tell(proxy), tell(proxy), tell(proxy));
        let here = host.clone();
        let mut context = WebContext::new(system::web_folder(folder));
        let page = WebViewBuilder::new_with_web_context(&mut context)
            .with_background_color(match window.theme() {
                Theme::Dark => DARK,
                _ => LIGHT,
            })
            .with_initialization_script_for_main_only(MARK, true)
            .with_hotkeys_zoom(true)
            .with_devtools(false)
            .with_navigation_handler(move |to| match goal(&here, &to) {
                Goal::Page => true,
                Goal::Browser(to) => {
                    follow(Event::Link(to));
                    false
                }
                Goal::Nowhere => false,
            })
            .with_new_window_req_handler(move |to, _| {
                if let Goal::Browser(to) = goal(&host, &to) {
                    new(Event::Link(to));
                }
                NewWindowResponse::Deny
            })
            .with_on_page_load_handler(move |event, _| {
                if matches!(event, PageLoadEvent::Finished) {
                    loaded(Event::Loaded);
                }
            })
            .with_url(address);
        let page = system::dress_page(page, proxy)
            .build(&window)
            .map_err(|e| e.to_string())?;
        Ok(Self {
            page,
            window,
            _context: context,
            shown: false,
            #[cfg(target_os = "macos")]
            zoom: 1.0,
        })
    }

    /// The reader has it before them, or could at least see it.
    pub fn is_in_front(&self) -> bool {
        self.shown && self.window.is_focused() && !self.window.is_minimized()
    }

    /// Leads the page to a part of itself, such as "#new=ao3/1".
    pub fn lead(&self, place: &str) {
        let place = serde_json::Value::from(place);
        let _ = self
            .page
            .evaluate_script(&format!("location.hash = {place}"));
    }

    pub fn is_shown(&self) -> bool {
        self.shown
    }

    pub fn bring_forward(&mut self) {
        self.shown = true;
        if self.window.is_minimized() {
            self.window.set_minimized(false);
        }
        self.window.set_visible(true);
        self.window.set_focus();
        let _ = self.page.focus();
    }

    /// Loads the page anew after its process has died.
    #[cfg(target_os = "macos")]
    pub fn load(&self, address: &str) {
        let _ = self.page.load_url(address);
    }

    #[cfg(target_os = "macos")]
    pub fn help(&self) {
        self.lead("#help");
    }

    /// In steps, as browsers do it; 0 is the usual size. On Windows WebView2 has
    /// the keys for it itself.
    #[cfg(target_os = "macos")]
    pub fn zoom(&mut self, step: i8) {
        self.zoom = match step {
            0 => 1.0,
            step => (self.zoom + 0.1 * f64::from(step)).clamp(0.5, 3.0),
        };
        let _ = self.page.zoom(self.zoom);
    }

    /// Notes size and place, unless they are of no use for the next time.
    pub fn keep(&self, kept: &mut Kept) {
        let window = &self.window;
        if !window.is_visible() || window.is_minimized() || window.fullscreen().is_some() {
            return;
        }
        // On macOS a large window is one like any other.
        kept.maximized = cfg!(windows) && window.is_maximized();
        if kept.maximized {
            return;
        }
        let scale = window.scale_factor();
        let size = window.inner_size().to_logical::<f64>(scale);
        kept.size = Some((size.width, size.height));
        if let Ok(at) = window.outer_position() {
            let unit = system::place_unit(scale);
            kept.corner = Some((f64::from(at.x) / unit, f64::from(at.y) / unit));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_stays_on_its_page() {
        let host = "127.0.0.1:27483";
        for (address, want) in [
            ("http://127.0.0.1:27483/", Goal::Page),
            ("http://127.0.0.1:27483/?token=ab", Goal::Page),
            ("http://127.0.0.1:27483/#help", Goal::Page),
            ("http://127.0.0.1:27483/icon.svg", Goal::Nowhere),
            ("file:///etc/hosts", Goal::Nowhere),
            ("javascript:alert(1)", Goal::Nowhere),
            ("about:blank", Goal::Nowhere),
            ("blob:http://127.0.0.1:27483/1", Goal::Nowhere),
            ("x-apple.systempreferences:", Goal::Nowhere),
            ("http://127.0.0.1:27483.example.org/", Goal::Nowhere),
            ("", Goal::Nowhere),
        ] {
            assert_eq!(goal(host, address), want, "{address}");
        }
        for address in [
            "https://example.org/a?b=c#d",
            "http://127.0.0.1.example.org:27483/",
            "https://127.0.0.1:27483/",
            "http://127.0.0.1:27483@example.org/",
            "http://127.0.0.1:1/",
        ] {
            assert_eq!(
                goal(host, address),
                Goal::Browser(address.into()),
                "{address}"
            );
        }
    }
}
