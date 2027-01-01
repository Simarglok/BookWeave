//! BookWeave as the user starts it: an icon in the menu bar of macOS or beside
//! the clock on Windows, and the page in the user's own browser.
//!
//! Both systems want the icon on the main thread, so the server has a thread
//! of its own and sends [`Event`]s. `system` is what differs between them.
//!
//! Why tao and tray-icon: they belong together and are maintained by the
//! project behind Tauri. tao tells when the application is opened again in the
//! Finder; winit 0.30 does not. On Linux they need GTK, so there is no icon.

mod drawing;
mod startup;
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(target_os = "windows", path = "windows.rs")]
mod system;

use crate::say;
use bookweave::book::Lang;
use bookweave::{server, store};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::process::ExitCode;
use std::sync::Arc;
use tao::event::{Event as Loop, StartCause};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy};
use tao::platform::run_return::EventLoopExtRunReturn;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

#[cfg(target_os = "windows")]
pub use startup::ARGUMENT as AT_LOGIN;
pub use system::lang as system_lang;

enum Event {
    /// The server has this address, with the token.
    Ready(String),
    /// Another program has the folder and answers at this address.
    Running(String),
    /// There is no server, or no longer. The text is for the user.
    Failed(String),
    Open,
    /// "Start with the computer" was pressed.
    Startup,
    /// The user has read that only the settings of the system can help.
    Settings,
    Quit,
}

pub fn run() -> ExitCode {
    let lang = system::lang();
    let _awake = system::stay_awake();
    let mut events: EventLoop<Event> = EventLoopBuilder::with_user_event().build();
    system::prepare(&mut events);

    let proxy = events.create_proxy();
    let mut icon = None;
    let mut address = None;
    // Whether the page opens as soon as there is one. Not when the system has
    // started the program, unless the user asks for it meanwhile.
    let mut wanted = true;
    let mut by_system = false;
    let mut failure = None;
    // Returns instead of ending the program: the icon is taken away, and the
    // message comes when no event can disturb it.
    events.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        let event = match event {
            Loop::NewEvents(StartCause::Init) => {
                by_system = startup::by_system();
                wanted = !by_system;
                // Without the icon nobody could end the program: no server then.
                let started = show(lang, &proxy).and_then(|shown| {
                    icon = Some(shown);
                    Ok(serve(lang, &proxy)?)
                });
                if let Err(e) = started {
                    failure = Some(not_started(lang, &e.to_string()));
                    *flow = ControlFlow::Exit;
                }
                return;
            }
            // The application was opened again in the Finder.
            #[cfg(target_os = "macos")]
            Loop::Reopen { .. } => Event::Open,
            Loop::UserEvent(event) => event,
            _ => return,
        };
        match event {
            Event::Ready(at) => {
                if wanted {
                    open(lang, &at);
                }
                address = Some(at);
                if !by_system {
                    startup::put_right();
                }
            }
            // While the server starts there is nothing to open yet. The page
            // comes on its own then.
            Event::Open => match &address {
                Some(at) => open(lang, at),
                None => wanted = true,
            },
            Event::Startup => {
                if let Some(icon) = &icon {
                    press(lang, &icon.startup, &proxy);
                }
            }
            Event::Settings => startup::open_settings(),
            Event::Running(at) => {
                if wanted && !system::open(&at) {
                    failure = Some(no_browser(lang).into());
                }
                *flow = ControlFlow::Exit;
            }
            Event::Failed(text) => {
                failure = Some(text);
                *flow = ControlFlow::Exit;
            }
            // Loading may go on at this moment: the library saves a work
            // completely or not at all, and the order goes on at the next start.
            Event::Quit => *flow = ControlFlow::Exit,
        }
    });
    drop(icon);
    match failure {
        None => ExitCode::SUCCESS,
        Some(text) => {
            eprintln!("{text}");
            system::message(&text);
            ExitCode::FAILURE
        }
    }
}

/// Starts the server on a thread of its own.
fn serve(lang: Lang, proxy: &EventLoopProxy<Event>) -> std::io::Result<()> {
    let proxy = proxy.clone();
    let work = move || {
        let tell = |event| {
            // Fails only when the program is ending.
            let _ = proxy.send_event(event);
        };
        let served = catch_unwind(AssertUnwindSafe(|| -> Result<(), server::Error> {
            let folder = store::default_folder().map_err(server::Error::Store)?;
            match server::start(&folder, server::PORT)? {
                server::Start::Running(address) => tell(Event::Running(address)),
                server::Start::Ready(server) => {
                    tell(Event::Ready(server.address()));
                    server.run()?;
                }
            }
            Ok(())
        }));
        match served {
            Ok(Ok(())) => {}
            Ok(Err(e)) => tell(Event::Failed(e.message(lang))),
            Err(_) => tell(Event::Failed(
                say(
                    lang,
                    "BookWeave остановился из-за ошибки. Запустите его снова.",
                    "BookWeave has stopped after an error. Start it again.",
                )
                .into(),
            )),
        }
    };
    let thread = std::thread::Builder::new().name("server".into());
    thread.spawn(work).map(drop)
}

fn open_name(lang: Lang) -> &'static str {
    say(lang, "Открыть BookWeave", "Open BookWeave")
}

fn quit_name(lang: Lang) -> &'static str {
    say(lang, "Завершить", "Quit")
}

/// What is in the menu bar or beside the clock, as long as this lives.
struct Shown {
    _icon: TrayIcon,
    startup: CheckMenuItem,
}

fn show(lang: Lang, proxy: &EventLoopProxy<Event>) -> Result<Shown, Box<dyn std::error::Error>> {
    let version = format!(
        "{} {}",
        say(lang, "Версия", "Version"),
        env!("CARGO_PKG_VERSION")
    );
    let open = MenuItem::new(open_name(lang), true, None);
    let version = MenuItem::new(version, false, None);
    let startup = startup::entry(lang);
    let quit = MenuItem::new(quit_name(lang), true, None);
    let line = PredefinedMenuItem::separator;
    let menu = Menu::with_items(&[&open, &version, &line(), &startup, &line(), &quit])?;

    let opening = startup.clone();
    startup::watch(move || startup::refresh(&opening));

    let (open, quit) = (open.id().clone(), quit.id().clone());
    let pressed = startup.id().clone();
    let proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let event = match event.id {
            id if id == open => Event::Open,
            id if id == pressed => Event::Startup,
            id if id == quit => Event::Quit,
            _ => return,
        };
        let _ = proxy.send_event(event);
    })));
    let icon = TrayIconBuilder::new()
        .with_tooltip("BookWeave")
        .with_menu(Box::new(menu));
    Ok(Shown {
        _icon: system::draw(icon)?.build()?,
        startup,
    })
}

/// "Start with the computer". A message has a thread of its own, as in [`open`].
fn press(lang: Lang, entry: &CheckMenuItem, proxy: &EventLoopProxy<Event>) {
    let Some(answer) = startup::pressed(lang, entry) else {
        return;
    };
    let proxy = proxy.clone();
    std::thread::spawn(move || match answer {
        startup::Answer::Failed(text) => system::message(&text),
        startup::Answer::Allow(text) => {
            system::message(text);
            let _ = proxy.send_event(Event::Settings);
        }
    });
}

/// Opens the page while the program runs. The message has a thread of its own:
/// the menu has to work beside it.
fn open(lang: Lang, address: &str) {
    if !system::open(address) {
        std::thread::spawn(move || system::message(no_browser(lang)));
    }
}

fn no_browser(lang: Lang) -> &'static str {
    say(
        lang,
        "Не удалось открыть браузер. Проверьте, какой браузер выбран в настройках системы.",
        "The browser could not be opened. Check which browser is chosen in the settings of the system.",
    )
}

fn not_started(lang: Lang, detail: &str) -> String {
    let text = say(
        lang,
        "Не удалось запустить BookWeave",
        "BookWeave could not start",
    );
    format!("{text}: {detail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of the page's own buttons come from `web/texts.js`.
    #[test]
    fn the_help_names_the_menu_as_it_is() {
        let help = include_str!("../../web/help-texts.js");
        for name in [open_name, quit_name, startup::name] {
            for quoted in [
                format!("«{}»", name(Lang::Ru)),
                format!("“{}”", name(Lang::En)),
            ] {
                assert!(help.contains(&quoted), "{quoted}");
            }
        }
    }
}
