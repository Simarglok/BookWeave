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
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

pub use system::lang as system_lang;

enum Event {
    /// The server has this address, with the token.
    Ready(String),
    /// Another program has the folder and answers at this address.
    Running(String),
    /// There is no server, or no longer. The text is for the user.
    Failed(String),
    Open,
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
    let mut failure = None;
    // Returns instead of ending the program: the icon is taken away, and the
    // message comes when no event can disturb it.
    events.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        let event = match event {
            Loop::NewEvents(StartCause::Init) => {
                match show(lang, &proxy) {
                    Ok(shown) => icon = Some(shown),
                    Err(e) => failure = Some(not_started(lang, &e.to_string())),
                }
                match serve(lang, &proxy) {
                    _ if failure.is_some() => *flow = ControlFlow::Exit,
                    Ok(()) => {}
                    Err(e) => {
                        failure = Some(not_started(lang, &e.to_string()));
                        *flow = ControlFlow::Exit;
                    }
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
                open(lang, &at);
                address = Some(at);
            }
            // While the server starts there is nothing to open yet. The page
            // comes on its own then.
            Event::Open => {
                if let Some(at) = &address {
                    open(lang, at);
                }
            }
            Event::Running(at) => {
                if !system::open(&at) {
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

fn show(lang: Lang, proxy: &EventLoopProxy<Event>) -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let version = format!(
        "{} {}",
        say(lang, "Версия", "Version"),
        env!("CARGO_PKG_VERSION")
    );
    let open = MenuItem::new(say(lang, "Открыть BookWeave", "Open BookWeave"), true, None);
    let version = MenuItem::new(version, false, None);
    let quit = MenuItem::new(say(lang, "Завершить", "Quit"), true, None);
    let line = PredefinedMenuItem::separator;
    let menu = Menu::with_items(&[&open, &version, &line(), &quit])?;

    let (open, quit) = (open.id().clone(), quit.id().clone());
    let proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let event = match event.id {
            id if id == open => Event::Open,
            id if id == quit => Event::Quit,
            _ => return,
        };
        let _ = proxy.send_event(event);
    })));
    let icon = TrayIconBuilder::new()
        .with_tooltip("BookWeave")
        .with_menu(Box::new(menu));
    Ok(system::draw(icon)?.build()?)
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
