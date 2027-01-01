//! A newer BookWeave: hearing of it, and taking its place at the user's wish.
//!
//! [`Updater`] is the only thing others need. It asks GitHub for the list of
//! releases at the start of the program and then once a day (`web.rs`), and
//! keeps silent when there is nothing to tell. After a press of the button it
//! downloads the package, compares its SHA-256 with the published one
//! (`release.rs`), lets it take the place of the old program (`place.rs`) and
//! has BookWeave start again. What is going on in BookWeave meanwhile is the
//! business of the [`Host`].
//!
//! Only the program with the icon does this: in a terminal nobody could start
//! it again. So no test reaches GitHub, as they all start it without the icon.

mod place;
pub mod release;
mod sha256;
#[cfg(test)]
mod tests;
mod web;

use crate::book::Lang;
#[cfg(target_os = "windows")]
pub use place::{after_update, AFTER_UPDATE};
use place::{Installed, Place};
use release::Release;
pub(crate) use sha256::sha256;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};
use web::{GitHub, Trouble, Web};

const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Held while the two programs change places.
static EXCHANGE: Mutex<()> = Mutex::new(());

/// For the last moment of the program, however it ends: waits until an exchange
/// that has begun is over, and lets none begin any more. That takes a moment;
/// on Windows longer when another program, as a virus scanner, holds a file.
pub fn before_the_end() {
    std::mem::forget(EXCHANGE.lock());
}

/// Why there is no update. The old program is in its place and goes on.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    /// Built from the sources, or a system without a package.
    NoPackage,
    /// It runs from the disk image, or from a passing copy of the system.
    NotMoved,
    /// The user may not change the folder it is in.
    NoRight,
    Unreachable,
    /// GitHub gave no file. The detail is in English.
    Download(String),
    /// The file is not the published one.
    WrongSum,
    /// It is the published one, and does not start here.
    Unusable,
    /// The system did not allow the exchange. The detail is its own.
    Refused(String),
    /// The exchange broke off, and the old program could not be put back. It
    /// runs on, but is not in its place any more.
    Lost(String),
}

impl Failure {
    /// Trying again is of no use: the user has to replace the program.
    pub fn by_hand(&self) -> bool {
        !matches!(
            self,
            Self::Unreachable | Self::Download(_) | Self::WrongSum | Self::Unusable
        )
    }

    pub fn message(&self, lang: Lang) -> String {
        let windows = cfg!(windows);
        let (ru, en) = match self {
            Self::NoPackage => (
                "Эта копия BookWeave собрана из исходного кода и сама не обновляется. Готовую новую версию можно скачать на странице загрузки.",
                "This copy of BookWeave was built from its source code and does not update itself. The new version is on the download page.",
            ),
            Self::NotMoved if windows => (
                "BookWeave открыт прямо из ZIP-файла или из временной папки, поэтому обновить себя не может. Скачайте новую версию, извлеките папку BookWeave туда, где она останется, и запускайте его оттуда.",
                "BookWeave was opened inside the ZIP file or in a temporary folder, so it cannot update itself. Download the new version, extract the folder BookWeave to a place where it can stay, and start it there.",
            ),
            Self::NotMoved => (
                "BookWeave открыт не из папки «Программы», поэтому обновить себя не может. Скачайте новую версию, перетащите BookWeave на папку «Программы» и открывайте его оттуда.",
                "BookWeave was not opened from the Applications folder, so it cannot update itself. Download the new version, drag BookWeave onto the Applications folder and open it there.",
            ),
            Self::NoRight if windows => (
                "BookWeave не может изменить папку, в которой лежит: у вас нет на это прав. Скачайте новую версию, завершите BookWeave через меню его значка и замените папку BookWeave новой.",
                "BookWeave cannot change the folder it is in: you do not have the right to do so. Download the new version, quit BookWeave in the menu of its icon and replace the folder BookWeave with the new one.",
            ),
            Self::NoRight => (
                "BookWeave не может заменить себя: у вас нет права менять папку, в которой он лежит. Скачайте новую версию, завершите BookWeave через меню его значка и перетащите новый на папку «Программы».",
                "BookWeave cannot replace itself: you do not have the right to change the folder it is in. Download the new version, quit BookWeave in the menu of its icon and drag the new one onto the Applications folder.",
            ),
            Self::Unreachable => (
                "Нет связи с GitHub, откуда скачивается новая версия. Проверьте, есть ли интернет, и попробуйте ещё раз.",
                "GitHub, where the new version comes from, cannot be reached. Check your internet connection and try again.",
            ),
            Self::Download(_) => (
                "Не удалось скачать новую версию. Попробуйте ещё раз немного позже.",
                "The new version could not be downloaded. Try again a little later.",
            ),
            Self::WrongSum => (
                "Скачанный файл отличается от опубликованного: возможно, он повреждён. BookWeave его не установил. Попробуйте ещё раз немного позже.",
                "The downloaded file is not the published one; it may be damaged. BookWeave did not install it. Try again a little later.",
            ),
            Self::Unusable => (
                "Новая версия скачана, но на этом компьютере не запускается. BookWeave её не установил.",
                "The new version was downloaded, but it does not start on this computer. BookWeave did not install it.",
            ),
            Self::Refused(_) => (
                "Система не дала BookWeave заменить себя. Скачайте новую версию и установите её сами, как в первый раз.",
                "The system did not let BookWeave replace itself. Download the new version and install it yourself, as the first time.",
            ),
            Self::Lost(_) => (
                "Замена BookWeave прервалась, и вернуть прежнюю программу на место не удалось. Ваши книги целы. Скачайте новую версию и установите её сами, как в первый раз.",
                "Replacing BookWeave broke off, and the program you had could not be put back. Your books are safe. Download the new version and install it yourself, as the first time.",
            ),
        };
        let text = match lang {
            Lang::Ru => ru,
            Lang::En => en,
        };
        match self {
            Self::Download(detail) | Self::Refused(detail) | Self::Lost(detail) => {
                format!("{text} ({detail})")
            }
            _ => text.into(),
        }
    }
}

/// What happens after the press of the button.
#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// Nothing.
    Idle,
    /// In percent.
    Loading(u8),
    /// The new program is checked and unpacked.
    Preparing,
    /// What BookWeave is doing comes to its end first.
    Waiting,
    /// The new program is in its place or about to be. There is no way back.
    Restarting,
    Failed(Failure),
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub phase: Phase,
    /// The newer version, once one is known.
    pub release: Option<Release>,
    /// Whether the first question to GitHub is over, with or without an answer.
    pub asked: bool,
}

/// The program around the updater.
pub trait Host: Send + Sync {
    /// Waits until nothing would be cut off by an end of the program, and then
    /// calls `act` while nothing new begins. Gives up as soon as `goes_on` says no.
    /// When `act` gives true, the program ends and nothing may begin any more.
    fn when_quiet(&self, goes_on: &dyn Fn() -> bool, act: &mut dyn FnMut() -> bool);
    /// There is a newer version, with this label.
    fn newer(&self, label: &str);
    /// The new program waits for the end of this one.
    fn end(&self);
}

struct Inner {
    state: State,
    cancelled: bool,
    /// [`Failure::Lost`], once it has happened: then no second try can help.
    lost: Option<Failure>,
}

struct Core {
    installed: &'static str,
    ending: Option<&'static str>,
    web: Box<dyn Web>,
    place: Box<dyn Place>,
    host: Box<dyn Host>,
    inner: Mutex<Inner>,
}

pub struct Updater(Arc<Core>);

impl Updater {
    /// Asks GitHub from now on.
    pub fn start(host: impl Host + 'static) -> std::io::Result<Self> {
        let core = Arc::new(Core::new(
            env!("CARGO_PKG_VERSION"),
            release::ending(),
            Box::new(GitHub::new()),
            Box::new(Installed::new()),
            Box::new(host),
        ));
        let asking = core.clone();
        let thread = std::thread::Builder::new().name("updates".into());
        thread.spawn(move || asking.ask_daily())?;
        Ok(Self(core))
    }

    pub fn state(&self) -> State {
        self.0.lock().state.clone()
    }

    /// The user wants the newer version. Nothing happens when there is none, or
    /// when it is on its way already.
    pub fn update(&self) -> std::io::Result<()> {
        let Some(release) = self.0.begin() else {
            return Ok(());
        };
        let core = self.0.clone();
        let thread = std::thread::Builder::new().name("update".into());
        let started = thread.spawn(move || core.run(&release));
        if started.is_err() {
            self.0.lock().state.phase = Phase::Idle;
        }
        started.map(drop)
    }

    /// The user does not want to wait any longer, or has read why it failed.
    pub fn cancel(&self) {
        let mut inner = self.0.lock();
        match inner.state.phase {
            Phase::Failed(_) => inner.state.phase = Phase::Idle,
            _ => inner.cancelled = true,
        }
    }
}

/// Why [`Core::install`] has ended without an update.
enum Stop {
    Cancelled,
    Failed(Failure),
}
impl From<Failure> for Stop {
    fn from(failure: Failure) -> Self {
        Self::Failed(failure)
    }
}
impl From<Trouble> for Stop {
    fn from(trouble: Trouble) -> Self {
        Self::Failed(match trouble {
            Trouble::Cancelled => return Self::Cancelled,
            Trouble::Unreachable => Failure::Unreachable,
            Trouble::Answer(detail) => Failure::Download(detail),
        })
    }
}

impl Core {
    fn new(
        installed: &'static str,
        ending: Option<&'static str>,
        web: Box<dyn Web>,
        place: Box<dyn Place>,
        host: Box<dyn Host>,
    ) -> Self {
        let state = State {
            phase: Phase::Idle,
            release: None,
            asked: false,
        };
        Self {
            installed,
            ending,
            web,
            place,
            host,
            inner: Mutex::new(Inner {
                state,
                cancelled: false,
                lost: None,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ask_daily(&self) {
        loop {
            let wait = self.ask();
            let mut since = SystemTime::now();
            // By the clock: it goes on while the computer sleeps, the timer of
            // a thread may not.
            loop {
                std::thread::sleep(Duration::from_secs(5 * 60));
                match since.elapsed() {
                    Ok(passed) if passed >= wait => break,
                    Ok(_) => {}
                    // The clock was moved back.
                    Err(_) => since = SystemTime::now(),
                }
            }
        }
    }

    /// Asks for the list once, and says after what time to ask again: after a
    /// day, or after an hour when there was no connection, as when BookWeave
    /// starts with the computer.
    fn ask(&self) -> Duration {
        let Some(ending) = self.ending else {
            self.lock().state.asked = true;
            return DAY;
        };
        let answer = self.web.list();
        let mut inner = self.lock();
        inner.state.asked = true;
        let list = match answer {
            Ok(list) => serde_json::from_slice(&list).ok(),
            Err(Trouble::Unreachable) => return HOUR,
            Err(_) => None,
        };
        // While one is on its way, it stays that one.
        let busy = !matches!(inner.state.phase, Phase::Idle | Phase::Failed(_));
        if let Some(list) = list.filter(|_| !busy) {
            let found = release::pick(&list, self.installed, ending);
            // Also none: a release may be withdrawn. But a failure stays to be read.
            if found.is_some() || inner.state.phase == Phase::Idle {
                inner.state.release = found.clone();
            }
            drop(inner);
            if let Some(found) = found {
                self.host.newer(&release::label(&found.version));
            }
        }
        DAY
    }

    /// The release to install, if one is known and none on its way.
    fn begin(&self) -> Option<Release> {
        let mut inner = self.lock();
        if !matches!(inner.state.phase, Phase::Idle | Phase::Failed(_)) {
            return None;
        }
        let release = inner.state.release.clone()?;
        if let Some(lost) = inner.lost.clone() {
            inner.state.phase = Phase::Failed(lost);
            return None;
        }
        inner.state.phase = Phase::Loading(0);
        inner.cancelled = false;
        Some(release)
    }

    /// From the download to the end of the program.
    fn run(&self, release: &Release) {
        // Also when this breaks down the page must not wait for ever.
        let work = std::panic::AssertUnwindSafe(|| self.install(release));
        let stop = match std::panic::catch_unwind(work) {
            Ok(Ok(())) => return self.host.end(),
            Ok(Err(stop)) => stop,
            Err(_) => Stop::Failed(Failure::Refused("BookWeave broke down".into())),
        };
        let lost = match &stop {
            Stop::Failed(lost @ Failure::Lost(_)) => Some(lost.clone()),
            _ => None,
        };
        // What could not be put back is not deleted.
        if lost.is_none() {
            self.place.clear();
        }
        let mut inner = self.lock();
        inner.lost = lost;
        inner.state.phase = match stop {
            Stop::Cancelled => Phase::Idle,
            Stop::Failed(failure) => Phase::Failed(failure),
        };
    }

    /// The next phase, unless the user has changed their mind.
    fn go_to(&self, phase: Phase) -> Result<(), Stop> {
        let mut inner = self.lock();
        if inner.cancelled {
            return Err(Stop::Cancelled);
        }
        inner.state.phase = phase;
        Ok(())
    }

    /// Everything before the exchange can be stopped and leaves no trace.
    fn install(&self, release: &Release) -> Result<(), Stop> {
        self.place.prepare()?;
        let sums = self.web.sums(release)?;
        let wanted = std::str::from_utf8(&sums).ok();
        let wanted = wanted.and_then(|text| release::sum(text, &release.name));
        let wanted = wanted.ok_or(Failure::WrongSum)?;
        let package = self.web.package(release, &mut |seen| {
            let percent = (seen * 100 / release.size.max(1)).min(100) as u8;
            self.go_to(Phase::Loading(percent)).is_ok()
        })?;
        self.go_to(Phase::Preparing)?;
        if sha256::sha256(&package) != wanted {
            return Err(Failure::WrongSum.into());
        }
        self.place.unpack(&package, &release.version)?;
        drop(package);
        self.go_to(Phase::Waiting)?;
        let mut done = Err(Stop::Cancelled);
        let goes_on = || !self.lock().cancelled;
        self.host.when_quiet(&goes_on, &mut || {
            done = self.go_to(Phase::Restarting).and_then(|()| {
                let _whole = EXCHANGE.lock().unwrap_or_else(PoisonError::into_inner);
                self.place.exchange().map_err(Stop::from)
            });
            done.is_ok()
        });
        done
    }
}
