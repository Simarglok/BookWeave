//! BookWeave as the user starts it: a window with the page, and an icon in the
//! menu bar of macOS or beside the clock on Windows that stays when the window
//! is closed.
//!
//! Both systems want windows and icon on the main thread, so the server has a
//! thread of its own and sends [`Event`]s. `system` is what differs between them.
//!
//! Why tao, tray-icon and wry: they belong together and are maintained by the
//! project behind Tauri. tao tells when the application is opened again in the
//! Finder; winit 0.30 does not. On Linux they need GTK, so there is neither.

mod drawing;
#[cfg(target_os = "macos")]
mod menus;
mod notice;
mod place;
mod startup;
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(target_os = "windows", path = "windows.rs")]
mod system;
mod window;

use crate::say;
use bookweave::book::Lang;
use bookweave::follow::announce::Fresh;
use bookweave::update::release;
use bookweave::{server, store};
use notice::{Poster, Unread};
use place::Kept;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use system::Tone;
use tao::event::{Event as Loop, StartCause, WindowEvent};
use tao::event_loop::{
    ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget,
};
use tao::platform::run_return::EventLoopExtRunReturn;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};
use window::Window;

#[cfg(target_os = "windows")]
pub use startup::ARGUMENT as AT_LOGIN;
pub use system::lang as system_lang;

/// So long an empty window is kept from the reader.
const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Clone)]
enum Event {
    /// The server has this address, with the token.
    Ready(String, server::Choices),
    /// Another program has the folder and answers at this address.
    Running(String),
    /// There is no server, or no longer. The text is for the user.
    Failed(String),
    Open,
    /// The page in the window is there, or it takes too long.
    Loaded,
    /// The process that shows the page has died.
    #[cfg(target_os = "macos")]
    Lost,
    /// A link on the page leads to a site.
    Link(String),
    /// Show this file in its folder.
    Show(PathBuf),
    #[cfg(target_os = "macos")]
    Zoom(i8),
    #[cfg(target_os = "macos")]
    Help,
    /// There is a newer version, with this label.
    Newer(String),
    /// The new version starts as soon as this program has ended.
    Replaced,
    /// "Start with the computer" was pressed.
    Startup,
    /// The user has read that only the settings of the system can help.
    Settings,
    News(News),
    /// The notification was pressed.
    Pressed,
    /// Notifications were turned on or off in the settings of BookWeave.
    Notify(bool),
    NotificationSettings,
    /// What is unread is to be in the notification centre again, in this language.
    PutBack(Lang),
    /// The user knows what the permission for notifications is for.
    Asked,
    Quit,
}

/// A check has found new chapters.
#[derive(Clone)]
struct News {
    fresh: Fresh,
    /// Whether the user wants notifications, and in which language.
    on: bool,
    lang: Lang,
}

/// Started by the version before, which has just been replaced.
#[cfg(target_os = "windows")]
pub fn run_after_update() -> ExitCode {
    bookweave::update::after_update();
    run()
}

pub fn run() -> ExitCode {
    let mut events: EventLoop<Event> = EventLoopBuilder::with_user_event().build();
    system::prepare(&mut events);
    let _awake = system::stay_awake();
    let folder = store::default_folder();
    let kept = folder.as_deref().map(Kept::read).unwrap_or_default();
    let unread = folder.as_deref().map(Unread::read).unwrap_or_default();
    let folder = folder.unwrap_or_default();
    let mut program = Program {
        lang: system::lang(),
        proxy: events.create_proxy(),
        poster: Poster::new(events.create_proxy(), &folder),
        kept,
        asking: Arc::default(),
        unread,
        seen: vec![],
        pressed: false,
        choices: None,
        folder,
        shown: None,
        address: None,
        window: None,
        wanted: true,
        by_system: false,
        excused: false,
        failure: None,
    };
    // Returns instead of ending the program: the icon is taken away, and the
    // message comes when no event can disturb it.
    events.run_return(|event, target, flow| {
        *flow = ControlFlow::Wait;
        let goes_on = match event {
            Loop::NewEvents(StartCause::Init) => program.start(),
            // The application was opened again in the Finder or the Dock.
            #[cfg(target_os = "macos")]
            Loop::Reopen { .. } => program.take(Event::Open, target),
            Loop::UserEvent(event) => program.take(event, target),
            Loop::WindowEvent { event, .. } => {
                match event {
                    WindowEvent::CloseRequested => program.close(),
                    // Also when the computer is turned off, nothing of it is lost.
                    WindowEvent::Focused(false) => program.keep(),
                    WindowEvent::Focused(true) => program.read(),
                    _ => {}
                }
                true
            }
            Loop::LoopDestroyed => {
                program.keep();
                program.poster.end();
                bookweave::update::before_the_end();
                true
            }
            _ => true,
        };
        if !goes_on {
            *flow = ControlFlow::Exit;
        }
    });
    let failure = program.failure.take();
    drop(program);
    match failure {
        None => ExitCode::SUCCESS,
        Some(text) => {
            eprintln!("{text}");
            system::message(&text, Tone::Trouble);
            ExitCode::FAILURE
        }
    }
}

struct Program {
    lang: Lang,
    proxy: EventLoopProxy<Event>,
    /// The data of the user. Empty when the system does not say where: then
    /// the server does not start either.
    folder: PathBuf,
    kept: Kept,
    /// While a message explains the permission, closing the window again brings no second one.
    asking: Arc<AtomicBool>,
    poster: Poster,
    /// New chapters the reader does not know of yet.
    unread: Unread,
    /// The works that were the last ones there.
    seen: Vec<(String, String)>,
    /// A notification was pressed: the page is to lead to these works.
    pressed: bool,
    choices: Option<server::Choices>,
    shown: Option<Shown>,
    address: Option<String>,
    window: Option<Window>,
    /// Whether the page opens as soon as there is one. Not when the system has
    /// started the program, unless the user asks for it meanwhile.
    wanted: bool,
    by_system: bool,
    /// The user knows why the page is in the browser.
    excused: bool,
    /// Told after the end.
    failure: Option<String>,
}

/// What happens gives false when the program is to end.
impl Program {
    fn start(&mut self) -> bool {
        self.by_system = startup::by_system();
        self.wanted = !self.by_system;
        // Without the icon nobody could end the program: no server then.
        let started = show(self.lang, &self.proxy).and_then(|shown| {
            shown.mark(self.lang, !self.unread.is_empty());
            self.shown = Some(shown);
            Ok(serve(self.lang, &self.proxy)?)
        });
        if let Err(e) = started {
            self.failure = Some(not_started(self.lang, &e.to_string()));
        }
        self.failure.is_none()
    }

    fn take(&mut self, event: Event, target: &EventLoopWindowTarget<Event>) -> bool {
        match event {
            Event::Ready(at, choices) => {
                self.address = Some(at);
                self.choices = Some(choices);
                if self.wanted {
                    self.open(target);
                }
                if !self.by_system {
                    startup::put_right();
                }
                self.put_back();
            }
            // While the server starts there is nothing to open yet. The page
            // comes on its own then.
            Event::Open if self.address.is_none() => self.wanted = true,
            Event::Open => self.open(target),
            Event::Loaded => {
                if let Some(window) = self.window.as_mut().filter(|w| !w.is_shown()) {
                    window.bring_forward();
                }
            }
            #[cfg(target_os = "macos")]
            Event::Lost => {
                if let (Some(window), Some(address)) = (&self.window, &self.address) {
                    window.load(address);
                }
            }
            Event::Link(to) => browse(self.lang, &to),
            Event::Show(file) => system::show_file(&file),
            #[cfg(target_os = "macos")]
            Event::Zoom(step) => {
                if let Some(window) = &mut self.window {
                    window.zoom(step);
                }
            }
            #[cfg(target_os = "macos")]
            Event::Help => {
                if let Some(window) = &self.window {
                    window.help();
                }
            }
            Event::Startup => {
                if let Some(shown) = &self.shown {
                    press(self.lang, &shown.startup, &self.proxy);
                }
            }
            Event::Settings => startup::open_settings(),
            Event::News(news) => self.tell(news),
            Event::Pressed => {
                self.pressed = true;
                return self.take(Event::Open, target);
            }
            Event::Notify(true) => {
                self.explained();
                std::thread::spawn(notice::ask);
            }
            Event::Notify(false) => self.poster.off(),
            Event::NotificationSettings => notice::open_settings(),
            Event::PutBack(lang) => {
                // The reader may have opened the list meanwhile.
                if !self.unread.is_empty() {
                    let (title, text) = self.unread.text(lang);
                    self.poster.post(&title, &text, false);
                }
            }
            Event::Asked => self.explained(),
            Event::Newer(label) => {
                if let Some(shown) = &mut self.shown {
                    // Without it there is still the button in the window.
                    let _ = shown.tell_newer(newer_name(self.lang, &label));
                }
            }
            Event::Replaced => {
                self.keep();
                system::let_others_to_front();
                return false;
            }
            Event::Running(at) => {
                if self.wanted {
                    // Only the program the user has just started may give this away.
                    system::let_others_to_front();
                    if !server::show(&at) && !system::open(&at) {
                        self.failure = Some(no_browser(self.lang).into());
                    }
                }
                return false;
            }
            Event::Failed(text) => {
                self.failure = Some(text);
                return false;
            }
            // Loading may go on at this moment: the library saves a work
            // completely or not at all, and the order goes on at the next start.
            Event::Quit => {
                self.keep();
                return false;
            }
        }
        true
    }

    /// Shows the window, and makes it first when there is none. When it cannot
    /// be made, the page opens in the browser.
    fn open(&mut self, target: &EventLoopWindowTarget<Event>) {
        self.read();
        let place = match std::mem::take(&mut self.pressed) {
            true => notice::place(&self.seen),
            false => String::new(),
        };
        if let Some(window) = &mut self.window {
            let loaded = window.is_shown();
            window.bring_forward();
            match (&self.address, loaded) {
                _ if place.is_empty() => {}
                // macOS tells of the press that has started the program when the
                // window may be there already, but not yet the page.
                (Some(address), false) => window.load(&format!("{address}{place}")),
                _ => window.lead(&place),
            }
            return;
        }
        let Some(address) = &self.address else {
            return;
        };
        let address = &format!("{address}{place}");
        system::in_dock(true);
        match Window::open(target, &self.proxy, address, &self.folder, &self.kept) {
            Ok(window) => {
                self.window = Some(window);
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(PATIENCE);
                    let _ = proxy.send_event(Event::Loaded);
                });
            }
            Err(detail) => {
                system::in_dock(false);
                browse(self.lang, address);
                if !std::mem::replace(&mut self.excused, true) {
                    let text = system::no_window(self.lang, &detail);
                    std::thread::spawn(move || system::message(&text, Tone::Note));
                }
            }
        }
    }

    /// Tells of new chapters, unless the reader looks at the list.
    fn tell(&mut self, news: News) {
        if self.window.as_ref().is_some_and(Window::is_in_front) {
            return;
        }
        self.unread.add(news.fresh);
        self.unread.write(&self.folder);
        if let Some(shown) = &self.shown {
            shown.mark(self.lang, true);
        }
        if news.on {
            let (title, text) = self.unread.text(news.lang);
            let loud = self.unread.loud(Instant::now());
            self.poster.post(&title, &text, loud);
        }
    }

    /// The program was started anew before the reader has seen everything.
    /// macOS keeps its notification, Windows needs it again. Quietly: it was
    /// announced before.
    fn put_back(&mut self) {
        let Some(choices) = self.choices.clone() else {
            return;
        };
        if cfg!(windows) && !self.unread.is_empty() {
            let (lang, proxy) = (self.lang, self.proxy.clone());
            // The library may be busy with a book, and the icon is not to wait for it.
            std::thread::spawn(move || {
                if choices.notifies() {
                    let lang = choices.language().unwrap_or(lang);
                    let _ = proxy.send_event(Event::PutBack(lang));
                }
            });
        }
    }

    /// The reader has the list in front of them.
    fn read(&mut self) {
        if self.unread.is_empty() {
            return;
        }
        self.seen = self.unread.take();
        self.unread.write(&self.folder);
        self.poster.withdraw();
        if let Some(shown) = &self.shown {
            shown.mark(self.lang, false);
        }
    }

    fn explained(&mut self) {
        if !std::mem::replace(&mut self.kept.asked, true) {
            self.kept.write(&self.folder);
        }
    }

    /// The program goes on. The first time the user is told so. Here it also
    /// makes sense to the user why BookWeave may want to send notifications, so
    /// where the system needs a permission, this is the moment to ask.
    fn close(&mut self) {
        self.keep();
        self.window = None;
        system::in_dock(false);
        let first = !std::mem::replace(&mut self.kept.told, true);
        if first {
            self.kept.write(&self.folder);
        }
        let (lang, proxy) = (self.lang, self.proxy.clone());
        let asking = self.asking.clone();
        let choices = self.choices.clone().filter(|_| !self.kept.asked);
        let choices = choices.filter(|_| !asking.load(Relaxed));
        std::thread::spawn(move || {
            let asks = choices.is_some_and(|choices| {
                notice::allowed() == server::Allowed::Unasked
                    && choices.notifies()
                    && choices.follows()
            }) && !asking.swap(true, Relaxed);
            let texts = [(first, goes_on(lang)), (asks, notice::why(lang))];
            let texts = texts.iter().filter(|(there, _)| *there);
            let text = texts.map(|(_, text)| *text).collect::<Vec<_>>();
            if !text.is_empty() {
                system::message(&text.join("\n\n"), Tone::Note);
            }
            if asks {
                let _ = proxy.send_event(Event::Asked);
                notice::ask();
                asking.store(false, Relaxed);
            }
        });
    }

    fn keep(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
        let before = self.kept.clone();
        window.keep(&mut self.kept);
        if self.kept != before {
            self.kept.write(&self.folder);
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
                    let proxy = proxy.clone();
                    let choices = server.choices();
                    let chosen = choices.clone();
                    let act = move |wish| {
                        let _ = proxy.send_event(match wish {
                            server::Wish::Window => Event::Open,
                            server::Wish::Show(file) => Event::Show(file),
                            server::Wish::Newer(label) => Event::Newer(label),
                            server::Wish::End => Event::Replaced,
                            server::Wish::News(fresh) => Event::News(News {
                                fresh,
                                on: chosen.notifies(),
                                lang: chosen.language().unwrap_or(lang),
                            }),
                            server::Wish::Notify(on) => Event::Notify(on),
                            server::Wish::NotificationSettings => Event::NotificationSettings,
                        });
                    };
                    let desktop = server::Desktop::new(system::downloads(), act, notice::allowed);
                    tell(Event::Ready(server.address(), choices));
                    server.with(desktop).with_updates().with_pictures().run()?;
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
    icon: TrayIcon,
    #[cfg(target_os = "macos")]
    _menus: Menu,
    menu: Menu,
    startup: CheckMenuItem,
    /// In the menu once there is a newer version. It opens the window, where
    /// the button is: a page that is busy can say so there.
    newer: MenuItem,
    has_newer: bool,
}

impl Shown {
    /// The dot for new chapters, which needs no permission. In words too: a dot
    /// is small.
    fn mark(&self, lang: Lang, new: bool) {
        system::mark(&self.icon, new);
        let text = if new { notice::hint(lang) } else { "BookWeave" };
        let _ = self.icon.set_tooltip(Some(text));
    }

    fn tell_newer(&mut self, text: String) -> Result<(), tray_icon::menu::Error> {
        self.newer.set_text(text);
        if !std::mem::replace(&mut self.has_newer, true) {
            self.menu.insert(&self.newer, 0)?;
        }
        Ok(())
    }
}

fn newer_name(lang: Lang, label: &str) -> String {
    format!(
        "{} {label}…",
        say(lang, "Есть новая версия", "New version available:")
    )
}

fn show(lang: Lang, proxy: &EventLoopProxy<Event>) -> Result<Shown, Box<dyn std::error::Error>> {
    let version = format!(
        "{} {}",
        say(lang, "Версия", "Version"),
        release::label(env!("CARGO_PKG_VERSION"))
    );
    let newer = MenuItem::new("", true, None);
    let open = MenuItem::new(open_name(lang), true, None);
    let version = MenuItem::new(version, false, None);
    let startup = startup::entry(lang);
    let quit = MenuItem::new(quit_name(lang), true, None);
    let line = PredefinedMenuItem::separator;
    let menu = Menu::with_items(&[&open, &version, &line(), &startup, &line(), &quit])?;

    let opening = startup.clone();
    startup::watch(move || startup::refresh(&opening));

    #[cfg(target_os = "macos")]
    let (_menus, more) = menus::show(lang)?;
    #[cfg(target_os = "windows")]
    let more = vec![];
    let entries: Vec<(MenuId, Event)> = [
        (open.id().clone(), Event::Open),
        (newer.id().clone(), Event::Open),
        (startup.id().clone(), Event::Startup),
        (quit.id().clone(), Event::Quit),
    ]
    .into_iter()
    .chain(more)
    .collect();
    let proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |pressed: MenuEvent| {
        if let Some((_, event)) = entries.iter().find(|(id, _)| *id == pressed.id) {
            let _ = proxy.send_event(event.clone());
        }
    })));
    let icon = TrayIconBuilder::new()
        .with_tooltip("BookWeave")
        .with_menu(Box::new(menu.clone()));
    Ok(Shown {
        icon: system::draw(icon)?.build()?,
        #[cfg(target_os = "macos")]
        _menus,
        menu,
        startup,
        newer,
        has_newer: false,
    })
}

/// "Start with the computer". A message has a thread of its own, as in [`browse`].
fn press(lang: Lang, entry: &CheckMenuItem, proxy: &EventLoopProxy<Event>) {
    let Some(answer) = startup::pressed(lang, entry) else {
        return;
    };
    let proxy = proxy.clone();
    std::thread::spawn(move || match answer {
        startup::Answer::Failed(text) => system::message(&text, Tone::Trouble),
        startup::Answer::Allow(text) => {
            system::message(text, Tone::Trouble);
            let _ = proxy.send_event(Event::Settings);
        }
    });
}

/// Opens the browser. The message has a thread of its own: the menu has to
/// work beside it.
fn browse(lang: Lang, address: &str) {
    if !system::open(address) {
        std::thread::spawn(move || system::message(no_browser(lang), Tone::Trouble));
    }
}

/// After the window was closed for the first time.
fn goes_on(lang: Lang) -> &'static str {
    if cfg!(windows) {
        say(
            lang,
            "Окно закрыто, но BookWeave продолжает работать: следит за новыми главами и загружает книги. Его значок – раскрытая книга – справа внизу, у часов; возможно, он спрятан за стрелкой.\n\nЧтобы вернуться к книгам, нажмите на значок и выберите «Открыть BookWeave» или просто запустите BookWeave ещё раз. Чтобы остановить его совсем, выберите там же «Завершить».",
            "The window is closed, but BookWeave keeps running: it looks for new chapters and loads books. Its icon, an open book, is at the bottom right beside the clock, perhaps hidden behind the arrow.\n\nTo get back to your books, click the icon and choose “Open BookWeave”, or simply start BookWeave again. To stop it completely, choose “Quit” there.",
        )
    } else {
        say(
            lang,
            "Окно закрыто, но BookWeave продолжает работать: следит за новыми главами и загружает книги. Его значок – раскрытая книга – вверху экрана, в строке меню.\n\nЧтобы вернуться к книгам, нажмите на значок и выберите «Открыть BookWeave» или просто откройте BookWeave ещё раз. Чтобы остановить его совсем, выберите там же «Завершить».",
            "The window is closed, but BookWeave keeps running: it looks for new chapters and loads books. Its icon, an open book, is in the menu bar at the top of the screen.\n\nTo get back to your books, click the icon and choose “Open BookWeave”, or simply open BookWeave again. To stop it completely, choose “Quit” there.",
        )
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
        for (lang, open, close) in [(Lang::Ru, '«', '»'), (Lang::En, '“', '”')] {
            let quoted = format!("{open}{}{close}", newer_name(lang, ""));
            assert!(help.contains(&quoted), "{quoted}");
        }
    }
}
