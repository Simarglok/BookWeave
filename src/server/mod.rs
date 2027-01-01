//! The local server: the page (`web/`), and the API for it, the CLI and the
//! MCP server.
//!
//! [`start`] is the way in. The calls are described in `docs/api.md`. Who may
//! call is settled in `guard.rs`, before anything else looks at a request.
//!
//! Why axum: it is the usual small layer over hyper, both are maintained and
//! under MIT, and it runs on macOS and Windows. tiny_http would need fewer
//! packages, but its last release is from 2022.
//!
//! The library is one, behind a lock, and used on threads that may wait.
//! A call to the API must not wait for the answer of a site, which can take
//! hours, nor hold the lock meanwhile: [`Follower`] takes the order, the call
//! answers 202, and the caller asks for the state.

mod add;
mod api;
mod body;
mod covers;
mod desktop;
mod following;
mod guard;
mod names;
mod page;
mod problem;
mod running;
#[cfg(test)]
mod tests;
mod update;

use crate::book::Lang;
use crate::follow::Follower;
use crate::pictures;
use crate::store::{self, Library};
use crate::update::Updater;
use std::io;
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub use desktop::{Allowed, Desktop, Wish};
pub use running::show;

/// Tried first, so that the address usually stays the same. Below the ports
/// that systems hand out on their own.
pub const PORT: u16 = 27483;

/// Another program may have the folder and not answer yet, because bringing a
/// large database up to date takes a while. Or it does not answer any more, and
/// gives the folder free in a moment.
const PATIENCE: Duration = Duration::from_secs(15);

/// What [`start`] has found.
pub enum Start {
    /// This program has the folder. Call [`Server::run`].
    Ready(Server),
    /// Another one has it and answers at this address.
    Running(String),
}

#[derive(Debug)]
pub enum Error {
    Store(store::Error),
    System(io::Error),
}
impl Error {
    /// For the user. The detail after the colon is in English.
    pub fn message(&self, lang: Lang) -> String {
        match (self, lang) {
            (Error::Store(e), _) => e.message(lang),
            (Error::System(e), Lang::Ru) => format!("Не удалось запустить BookWeave: {e}"),
            (Error::System(e), Lang::En) => format!("BookWeave could not start: {e}"),
        }
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::System(e)
    }
}

/// Bound to its address, not yet answering.
pub struct Server {
    listener: TcpListener,
    shared: Arc<Shared>,
}

/// What all requests use.
struct Shared {
    library: Arc<Mutex<Library>>,
    /// Checks and loads works from their sites, see `docs/following.md`. It
    /// works on its own as soon as a work is followed. Its calls lock the
    /// library: never call it while holding the lock.
    follower: Arc<Follower>,
    /// "127.0.0.1:27483"
    host: String,
    /// Made anew at each start.
    token: String,
    /// What the pages have instead of it. Browsers send cookies to every port
    /// of this computer: a program there must not get the token.
    cookie: String,
    /// Set when the program has an icon and can open a window.
    desktop: OnceLock<Desktop>,
    /// The same, when it also looks for newer versions of itself.
    updater: OnceLock<Updater>,
    /// Changes the calls of the API are making right now.
    changes: update::Changes,
}
impl Shared {
    fn address(&self) -> String {
        running::address(&self.host, &self.token)
    }
}

/// Opens the folder and takes a port of this computer: `port`, or any free one
/// when that is taken.
pub fn start(folder: &Path, port: u16) -> Result<Start, Error> {
    let end = Instant::now() + PATIENCE;
    let library = loop {
        match Library::open(folder) {
            Ok(library) => break library,
            Err(store::Error::InUse) if Instant::now() < end => {
                if let Some(address) = running::find(folder) {
                    return Ok(Start::Running(address));
                }
            }
            Err(e) => return Err(Error::Store(e)),
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let library = Arc::new(Mutex::new(library));
    let follower = Arc::new(Follower::start(library.clone(), folder)?);
    Ok(Start::Ready(open(folder, port, library, follower)?))
}

fn open(
    folder: &Path,
    port: u16,
    library: Arc<Mutex<Library>>,
    follower: Arc<Follower>,
) -> io::Result<Server> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))?;
    let shared = Shared {
        follower,
        library,
        host: listener.local_addr()?.to_string(),
        token: secret()?,
        cookie: secret()?,
        desktop: OnceLock::new(),
        updater: OnceLock::new(),
        changes: update::Changes::default(),
    };
    running::write(folder, &shared.host, &shared.token)?;
    let shared = Arc::new(shared);
    Ok(Server { listener, shared })
}

impl Server {
    /// The address to open in the browser, with the token.
    pub fn address(&self) -> String {
        self.shared.address()
    }

    /// Lets the calls in `desktop.rs` work. Before [`Server::run`].
    pub fn with(self, desktop: Desktop) -> Self {
        let _ = self.shared.desktop.set(desktop);
        let shared = Arc::downgrade(&self.shared);
        self.shared.follower.on_news(move |fresh| {
            if let Some(desktop) = shared.upgrade().as_ref().and_then(|s| s.desktop.get()) {
                (desktop.act)(Wish::News(fresh));
            }
        });
        self
    }

    /// What the program has to know of the user's choices.
    pub fn choices(&self) -> Choices {
        Choices(self.shared.follower.clone())
    }

    /// Looks for newer versions of BookWeave from now on, and can replace it.
    /// Only for the program as the user starts it: this asks GitHub.
    /// If that cannot start, the rest of BookWeave works without it.
    pub fn with_updates(self) -> Self {
        if let Ok(updater) = Updater::start(update::Around::new(&self.shared)) {
            let _ = self.shared.updater.set(updater);
        }
        self
    }

    /// Loads the pictures of the authors, for covers and texts, from now on. Only for
    /// the program as the user starts it: this asks the sites they are on.
    /// If that cannot start, the books keep their drawn covers, and links in
    /// place of the pictures.
    pub fn with_pictures(self) -> Self {
        let web = Box::new(pictures::Internet::new());
        let _ = pictures::loader::start(&self.shared.library, web);
        self
    }

    /// Answers until the program ends. It may be stopped at any moment: the
    /// library saves a work completely or not at all.
    pub fn run(self) -> io::Result<()> {
        self.listener.set_nonblocking(true)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async {
            let listener = tokio::net::TcpListener::from_std(self.listener)?;
            axum::serve(listener, api::routes(self.shared)).await
        })
    }
}

/// The calls may wait for the library.
#[derive(Clone)]
pub struct Choices(Arc<Follower>);

impl Choices {
    /// Whether the user wants notifications about new chapters.
    pub fn notifies(&self) -> bool {
        self.0.notifies().unwrap_or(false)
    }

    /// Whether there is a work whose new chapters can be found at all.
    pub fn follows(&self) -> bool {
        let works = self.0.works().unwrap_or_default();
        works.iter().any(|work| work.followed)
    }

    /// The language of the page, when one was open already.
    pub fn language(&self) -> Option<Lang> {
        self.0.language().ok().flatten()
    }
}

fn secret() -> io::Result<String> {
    let mut random = [0; 32];
    getrandom::fill(&mut random)?;
    Ok(random.iter().map(|b| format!("{b:02x}")).collect())
}
