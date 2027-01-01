//! Following works: checks from time to time, and loading at the user's wish.
//!
//! [`Follower`] is the only thing others need; `docs/following.md` describes
//! it. Its calls never wait for a site: they take the order, and
//! [`Follower::works`] tells what has become of it. All of it is kept in the
//! library, so that the program can be closed at any time.
//!
//! Without a followed work and without an order no request is made.

pub mod announce;
mod course;
pub mod problem;
pub mod settle;
pub mod state;
mod worker;

#[cfg(test)]
pub(crate) mod tests;

use crate::book::Lang;
use crate::sites::ao3::address::{self, NoLink};
use crate::sites::ao3::{answer::NoWork, SITE};
use crate::sites::{self, FileStore, NotAllowed, Order, Queue, Reply, Request, State};
use crate::store::{self, Follow, Library, Outline, Wish};
use announce::Fresh;
use problem::Problem;
use settle::{settle, Decisions, Question, Unsettled};
use state::{period, Followed};
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};
use worker::Worker;

/// Why an order was not taken.
#[derive(Debug)]
pub enum Error {
    Link(NoLink),
    /// BookWeave has no such work, or it is not from a site that is followed.
    NoWork,
    /// No loaded work waits for an answer.
    NoQuestion,
    /// The answer does not settle the question, see [`Unsettled`].
    Answer(Unsettled),
    Store(store::Error),
}
impl Error {
    /// For the user.
    pub fn message(&self, lang: Lang) -> String {
        let (ru, en) = match self {
            Error::Link(e) => return e.message(lang).into(),
            Error::Store(e) | Error::Answer(Unsettled::Store(e)) => return e.message(lang),
            Error::NoWork => (
                "Такой работы в BookWeave нет, или её сайт нельзя проверять.",
                "BookWeave has no such work, or its site cannot be checked.",
            ),
            Error::NoQuestion => (
                "Об этой работе ничего решать не нужно.",
                "There is nothing to decide about this work.",
            ),
            Error::Answer(Unsettled::Open(_)) => (
                "Не ясно, какие это главы. Решите о каждой.",
                "It is not clear which chapters these are. Decide about each of them.",
            ),
            Error::Answer(_) => (
                "Это решение о главах не подходит. Ответьте ещё раз.",
                "This decision about the chapters does not fit. Answer again.",
            ),
        };
        match lang {
            Lang::Ru => ru.into(),
            Lang::En => en.into(),
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message(Lang::En))
    }
}
impl std::error::Error for Error {}
impl From<store::Error> for Error {
    fn from(e: store::Error) -> Self {
        Error::Store(e)
    }
}

/// What the site as a whole does, for the user. None: nothing to tell. The
/// time in [`State`] is for the page to add.
pub fn site_message(state: State, lang: Lang) -> Option<&'static str> {
    let (ru, en) = match state {
        State::Free => return None,
        State::Busy(_) => (
            "AO3 перегружен. BookWeave попробует позже сам.",
            "AO3 is busy. BookWeave will try again later on its own.",
        ),
        State::DayFull(_) => (
            "Дневной запас запросов к AO3 исчерпан. BookWeave продолжит позже сам.",
            "The requests to AO3 for one day are used up. BookWeave goes on later on its own.",
        ),
        State::GivenUp(_) => (
            "AO3 отказывает уже больше недели. BookWeave больше не проверяет работы сам. Нажмите «Проверить» или «Обновить», чтобы попробовать ещё раз.",
            "AO3 has refused for more than a week. BookWeave does not check works on its own any more. Press \"Check now\" or \"Update\" for another attempt.",
        ),
        State::Stopped => (
            "Связь с AO3 остановилась из-за ошибки. Перезапустите BookWeave.",
            "The connection to AO3 has stopped after an error. Start BookWeave again.",
        ),
    };
    Some(match lang {
        Lang::Ru => ru,
        Lang::En => en,
    })
}

/// Where the pages come from: the queue, or an invented one in tests.
trait Pages: Send + Sync {
    fn load(&self, request: Request, order: Order) -> Result<Receiver<Reply>, NotAllowed>;
    fn withdraw(&self, request: &Request);
    fn state(&self) -> State;
    /// Sends nothing until it is told to go on.
    fn rest(&self, on: bool);
    /// Whether no request is being sent.
    fn is_quiet(&self) -> bool;
}

impl Pages for Queue {
    fn load(&self, request: Request, order: Order) -> Result<Receiver<Reply>, NotAllowed> {
        Queue::load(self, request, order)
    }
    fn withdraw(&self, request: &Request) {
        Queue::withdraw(self, request);
    }
    fn state(&self) -> State {
        Queue::state(self)
    }
    fn rest(&self, on: bool) {
        Queue::rest(self, on);
    }
    fn is_quiet(&self) -> bool {
        Queue::is_quiet(self)
    }
}

/// The queue could not be opened. The rest of BookWeave works without it.
struct NoPages;
impl Pages for NoPages {
    fn load(&self, _: Request, _: Order) -> Result<Receiver<Reply>, NotAllowed> {
        Ok(std::sync::mpsc::channel().1)
    }
    fn withdraw(&self, _: &Request) {}
    fn state(&self) -> State {
        State::Stopped
    }
    fn rest(&self, _: bool) {}
    fn is_quiet(&self) -> bool {
        true
    }
}

trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}
struct SystemClock;
impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

/// What the calls and the worker share.
struct Core {
    library: Arc<Mutex<Library>>,
    pages: Box<dyn Pages>,
    clock: Box<dyn Clock>,
    signal: Mutex<Signal>,
    changed: Condvar,
    /// Called without the library's lock.
    tell: OnceLock<Box<dyn Fn(Fresh) + Send + Sync>>,
}
#[derive(Default)]
struct Signal {
    /// Something was asked for since the worker last looked.
    asked: bool,
    /// The works it was asked for.
    ordered: Vec<worker::Key>,
    end: bool,
    /// The program is about to end, see [`Follower::rest`].
    resting: bool,
    /// Since then the worker has looked once at a queue without a request on
    /// its way: what the last one brought is saved.
    settled: bool,
}
impl Core {
    fn library(&self) -> MutexGuard<'_, Library> {
        // After a panic the library is sound: its changes are transactions.
        self.library.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn signal(&self, change: impl FnOnce(&mut Signal)) {
        change(&mut self.signal.lock().unwrap_or_else(PoisonError::into_inner));
        self.changed.notify_all();
    }

    /// Whether the next step of the worker finds all answers there will be.
    fn is_quiet(&self) -> bool {
        let resting = |s: &Signal| s.resting;
        let resting = resting(&self.signal.lock().unwrap_or_else(PoisonError::into_inner));
        resting && self.pages.is_quiet()
    }

    /// The works something was asked for since the last call.
    fn take_ordered(&self) -> Vec<worker::Key> {
        let mut signal = self.signal.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut signal.ordered)
    }

    fn run(self: Arc<Self>) {
        let mut worker = Worker::new(self.clone());
        loop {
            let settled = self.is_quiet();
            let until = worker.step();
            self.signal(|s| s.settled = settled && s.resting);
            let signal = self.signal.lock().unwrap_or_else(PoisonError::into_inner);
            let quiet = |s: &mut Signal| !s.asked && !s.end;
            let mut signal = match until {
                None => self
                    .changed
                    .wait_while(signal, quiet)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(until) => {
                    // At most a minute: the clock goes on while the computer
                    // sleeps, the timer of a thread may not.
                    let rest = until.duration_since(self.clock.now()).unwrap_or_default();
                    let rest = rest.min(Duration::from_secs(60));
                    let waited = self.changed.wait_timeout_while(signal, rest, quiet);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
            };
            if signal.end {
                return;
            }
            signal.asked = false;
        }
    }
}

/// Follows works. Dropping it ends the work in the background; what waits goes
/// on after the next start.
pub struct Follower {
    core: Arc<Core>,
    thread: Option<JoinHandle<()>>,
}

impl Follower {
    /// Keeps the state of the site's queue in `folder`. If the queue cannot
    /// be opened, all calls work, and [`Follower::site`] is `Stopped`.
    pub fn start(library: Arc<Mutex<Library>>, folder: &Path) -> std::io::Result<Self> {
        let queue = FileStore::open(&folder.join("sites"), SITE.key)
            .and_then(|store| Queue::open(&SITE, Box::new(store)));
        let pages: Box<dyn Pages> = match queue {
            Ok(queue) => Box::new(queue),
            Err(_) => Box::new(NoPages),
        };
        Self::run(library, pages, Box::new(SystemClock))
    }

    fn run(
        library: Arc<Mutex<Library>>,
        pages: Box<dyn Pages>,
        clock: Box<dyn Clock>,
    ) -> std::io::Result<Self> {
        let mut follower = Self::idle(library, pages, clock);
        let core = follower.core.clone();
        let thread = std::thread::Builder::new().name("follower".into());
        follower.thread = Some(thread.spawn(move || core.run())?);
        Ok(follower)
    }

    /// Without its thread.
    fn idle(library: Arc<Mutex<Library>>, pages: Box<dyn Pages>, clock: Box<dyn Clock>) -> Self {
        Self {
            core: Arc::new(Core {
                library,
                pages,
                clock,
                signal: Mutex::default(),
                changed: Condvar::new(),
                tell: OnceLock::new(),
            }),
            thread: None,
        }
    }

    /// From now on `tell` hears of the new chapters that a check BookWeave
    /// makes on its own finds: each chapter once, see `announce.rs`. It must
    /// not wait. Only the first call counts.
    pub fn on_news(&self, tell: impl Fn(Fresh) + Send + Sync + 'static) {
        let _ = self.core.tell.set(Box::new(tell));
    }

    /// Follows the work of a link and returns its site and ID. A work that is
    /// not saved yet is loaded; a saved one is only checked.
    pub fn follow_link(&self, link: &str, lang: Lang) -> Result<(String, String), Error> {
        let id = address::link(link).map_err(Error::Link)?.work;
        let site = SITE.key.to_string();
        self.change(&site, &id, true, |follow, saved, now| {
            begin(follow, saved, now);
            if saved.is_none() && follow.wanted.is_none() {
                order(follow, Wish::Load, now);
                follow.lang = lang;
            }
        })?;
        Ok((site, id))
    }

    /// Follows a saved work. The first check comes soon, without its text.
    pub fn follow(&self, site: &str, id: &str) -> Result<(), Error> {
        self.change(site, id, false, begin)
    }

    /// No more requests for this work: an order that waits is dropped too.
    /// Everything saved stays, also a question that waits.
    pub fn stop_following(&self, site: &str, id: &str) -> Result<(), Error> {
        self.change(site, id, false, |follow, _, _| {
            follow.followed = false;
            follow.wanted = None;
            follow.tries = 0;
            // Nobody waits for the site any more. What it said of the work stays.
            let of_the_site = |p: &_| Problem::kept(p).of_the_site();
            if follow.problem.as_ref().is_some_and(of_the_site) {
                follow.problem = None;
            }
        })
    }

    /// Deletes the work with its chapters, its book and its place in the
    /// queue. Ask the user first. What is still on its way from the site is
    /// not taken any more: the worker looks for the work under the same lock.
    pub fn remove(&self, site: &str, id: &str) -> Result<(), Error> {
        if !self.core.library().remove(site, id)? {
            return Err(Error::NoWork);
        }
        self.core.signal(|s| {
            s.asked = true;
            s.ordered.push((site.into(), id.into()));
        });
        Ok(())
    }

    /// Checks a saved work before those that are only due.
    pub fn check_now(&self, site: &str, id: &str) -> Result<(), Error> {
        self.change(site, id, false, |follow, saved, now| {
            // Loading shows more than a check, and an unsaved work has
            // nothing to compare.
            if follow.wanted != Some(Wish::Load) && saved.is_some() {
                order(follow, Wish::Check, now);
            }
        })
    }

    /// Loads the whole work, saves what has changed and builds the book with
    /// headings in `lang`.
    pub fn load(&self, site: &str, id: &str, lang: Lang) -> Result<(), Error> {
        self.change(site, id, false, |follow, _, now| {
            order(follow, Wish::Load, now);
            follow.lang = lang;
        })
    }

    /// Changes what is kept of a work, and wakes the worker.
    fn change(
        &self,
        site: &str,
        id: &str,
        unknown: bool,
        change: impl FnOnce(&mut Follow, Option<&Outline>, SystemTime),
    ) -> Result<(), Error> {
        if site != SITE.key {
            return Err(Error::NoWork);
        }
        let mut library = self.core.library();
        let saved = library.outline(site, id)?;
        let mut follow = match library.follow(site, id)? {
            Some(follow) => follow,
            None if saved.is_some() || unknown => Follow::new(site, id),
            None => return Err(Error::NoWork),
        };
        change(&mut follow, saved.as_ref(), self.core.clock.now());
        library.put_follow(&follow)?;
        drop(library);
        self.core.signal(|s| {
            s.asked = true;
            s.ordered.push((follow.site, follow.id));
        });
        Ok(())
    }

    /// Begins nothing new, before an end of the program. What was ordered stays
    /// ordered: it goes on with `false` or after the next start.
    pub fn rest(&self, on: bool) {
        // In this order: once `resting` is set, no request begins any more.
        self.core.pages.rest(on);
        self.core.signal(|s| {
            (s.asked, s.resting, s.settled) = (true, on, false);
        });
    }

    /// Whether a request that was on its way when the rest began is answered
    /// and its result saved. For one that is being sent this takes up to the
    /// time limit of the site, three minutes.
    pub fn is_settled(&self) -> bool {
        let mut settled = false;
        self.core.signal(|s| {
            settled = s.settled;
            s.asked = true;
        });
        settled
    }

    /// Whether AO3's question about works for adults is answered with yes.
    /// At first it is not.
    pub fn loads_adult(&self) -> Result<bool, Error> {
        Ok(self.core.library().loads_adult()?)
    }

    /// The user's choice for all works. After a yes those that were refused
    /// for this reason are tried again.
    pub fn load_adult(&self, yes: bool) -> Result<(), Error> {
        self.choose_adult(yes, None)
    }

    /// Yes, and loads the work the user was asked about. In one step: between
    /// two calls a check of this work could be sent as well.
    pub fn allow_adult_for(&self, site: &str, id: &str, lang: Lang) -> Result<(), Error> {
        self.choose_adult(true, Some((site, id, lang)))
    }

    /// Whether the user wants notifications about new chapters. At first yes.
    pub fn notifies(&self) -> Result<bool, Error> {
        Ok(self.core.library().notifies()?)
    }

    pub fn notify(&self, yes: bool) -> Result<(), Error> {
        Ok(self.core.library().notify(yes)?)
    }

    /// Whether pictures are loaded from the sites they are on. At first yes.
    pub fn loads_pictures(&self) -> Result<bool, Error> {
        Ok(self.core.library().loads_pictures()?)
    }

    pub fn load_pictures(&self, yes: bool) -> Result<(), Error> {
        Ok(self.core.library().load_pictures(yes)?)
    }

    /// The language of the page, which notifications have too. None: no page
    /// has said it yet.
    pub fn language(&self) -> Result<Option<Lang>, Error> {
        Ok(self.core.library().language()?)
    }

    pub fn speak(&self, lang: Lang) -> Result<(), Error> {
        Ok(self.core.library().speak(lang)?)
    }

    fn choose_adult(&self, yes: bool, load: Option<(&str, &str, Lang)>) -> Result<(), Error> {
        let mut library = self.core.library();
        let now = self.core.clock.now();
        let asked = match load {
            Some((site, id, _)) => Some(library.follow(site, id)?.ok_or(Error::NoWork)?),
            None => None,
        };
        library.load_adult(yes)?;
        if let (Some(mut follow), Some((_, _, lang))) = (asked, load) {
            order(&mut follow, Wish::Load, now);
            follow.lang = lang;
            library.put_follow(&follow)?;
        }
        let adult = Problem::Page(NoWork::Adult).keep();
        for mut follow in library.follows()? {
            if yes && follow.followed && follow.problem.as_ref() == Some(&adult) {
                follow.problem = None;
                follow.next_check = now;
                if library.outline(&follow.site, &follow.id)?.is_none() {
                    order(&mut follow, Wish::Load, now);
                }
                library.put_follow(&follow)?;
            }
        }
        drop(library);
        self.core.signal(|s| {
            s.asked = true;
            s.ordered
                .extend(load.map(|(site, id, _)| (site.into(), id.into())));
        });
        Ok(())
    }

    /// The followed works, and those with something to tell: an order, a
    /// check, a problem or a question.
    pub fn works(&self) -> Result<Vec<Followed>, Error> {
        let library = self.core.library();
        let all = library.follows()?.into_iter();
        let shown = all.map(|follow| shown(&library, follow));
        let mut works = shown.collect::<Result<Vec<_>, _>>()?;
        // A link that was given up before anything was loaded.
        works.retain(|w| w.followed || w.saved || w.wanted.is_some() || w.question);
        Ok(works)
    }

    /// One work. None: nothing is known of it but what the library has.
    pub fn work(&self, site: &str, id: &str) -> Result<Option<Followed>, Error> {
        let library = self.core.library();
        let follow = library.follow(site, id)?;
        Ok(follow.map(|f| shown(&library, f)).transpose()?)
    }

    /// Whether the site can be asked now, and if not, when again. Holds for
    /// all works. For the text see [`site_message`].
    pub fn site(&self) -> sites::State {
        self.core.pages.state()
    }

    /// The question about the chapters of a loaded work that is not saved
    /// yet. See `docs/chapters.md`.
    pub fn question(&self, site: &str, id: &str) -> Result<Option<Question>, Error> {
        let library = self.core.library();
        let Some(mut loaded) = library.waiting(site, id)? else {
            return Ok(None);
        };
        let saved = library.load(site, id)?;
        let old = saved.as_ref().map_or(&[][..], |s| &s.chapters);
        match settle(&library, old, &mut loaded.work, &Decisions::new()) {
            Err(Unsettled::Open(question)) => Ok(Some(question)),
            Err(e) => Err(Error::Answer(e)),
            // Nothing is unclear any more. An empty answer saves the work.
            Ok(()) => Ok(Some(Question {
                title: loaded.work.title,
                chapters: vec![],
            })),
        }
    }

    /// Answers it for every chapter in the question, saves the work and builds
    /// the book with headings in `lang`. After an error nothing is changed.
    pub fn answer(
        &self,
        site: &str,
        id: &str,
        decisions: &Decisions,
        lang: Lang,
    ) -> Result<(), Error> {
        let now = self.core.clock.now();
        let mut library = self.core.library();
        let loaded = library.waiting(site, id)?.ok_or(Error::NoQuestion)?;
        let follow = library.follow(site, id)?;
        let state = Follow {
            lang,
            // The loaded text may be old by now.
            next_check: now.max(loaded.at + period(loaded.work.status)),
            ..follow.unwrap_or_else(|| Follow::new(site, id))
        };
        let done = worker::save(&mut library, &state, loaded, decisions, now);
        done.map_err(Error::Answer)?;
        drop(library);
        self.core.signal(|s| s.asked = true);
        Ok(())
    }
}

impl Drop for Follower {
    fn drop(&mut self) {
        self.core.signal(|s| s.end = true);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn shown(library: &Library, follow: Follow) -> Result<Followed, store::Error> {
    let saved = library.outline(&follow.site, &follow.id)?;
    let question = library.is_waiting(&follow.site, &follow.id)?;
    let adult = library.loads_adult()?;
    Ok(state::followed(follow, saved.as_ref(), question, adult))
}

fn begin(follow: &mut Follow, saved: Option<&Outline>, now: SystemTime) {
    if follow.followed {
        return;
    }
    follow.followed = true;
    // Following anew is no reason to check again at once.
    let checked = follow.checked_at.filter(|at| *at <= now);
    follow.next_check = match (checked, saved) {
        (Some(at), Some(saved)) => now.max(at + period(saved.status)),
        _ => now,
    };
}

fn order(follow: &mut Follow, wish: Wish, now: SystemTime) {
    follow.wanted_at = now;
    follow.wanted = Some(wish);
    follow.problem = None;
    // Our own wait after an error may be skipped, that of the site not: the
    // queue sees to it.
    follow.retry_at = now;
    follow.tries = 0;
}
