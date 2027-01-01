//! Hands the requests to the queue and draws the conclusions from the answers.
//!
//! [`Worker::step`] never waits: a thread drives it, tests drive it by hand.
//! What has to survive the end of the program is in the database before it
//! counts; here are only the requests on their way.

use super::announce::{announce, Fresh};
use super::course::{Stage, Step};
use super::problem::Problem;
use super::settle::{settle, Decisions, Unsettled};
use super::state::period;
use super::Core;
use crate::sites::ao3::answer::NoWork;
use crate::sites::{Failure, Order, Reply, Request, State};
use crate::store::{self, Follow, Library, Loaded, Outline, Wish};
use crate::work::Status;
use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

const MINUTE: Duration = Duration::from_secs(60);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// Between two checks that BookWeave makes on its own, whatever they are of:
/// after days of absence they come one by one, the longest overdue first. At
/// most 72 a day, which leaves the user a part of the site's daily number.
pub(super) const GAP: Duration = Duration::from_secs(20 * 60);
/// After an attempt that failed for a reason that may pass. An order is
/// dropped after the last one.
const WAITS: [Duration; 5] = [
    Duration::from_secs(15 * 60),
    HOUR,
    Duration::from_secs(4 * 60 * 60),
    Duration::from_secs(12 * 60 * 60),
    Duration::from_secs(24 * 60 * 60),
];

pub(super) type Key = (String, String);

/// A request on its way.
struct Job {
    key: Key,
    /// The order of the user, or None for a check BookWeave makes on its own.
    order: Option<Wish>,
    stage: Stage,
    request: Request,
    reply: Receiver<Reply>,
}

impl Job {
    /// Would the same page be asked for differently now?
    fn outdated(&self, adult: bool) -> bool {
        self.stage.request(&self.key.1, adult).as_ref() != Ok(&self.request)
    }
}

/// Is the result of a job with this order still asked for?
fn wanted(order: Option<Wish>, follow: &Follow) -> bool {
    match order {
        Some(_) => follow.wanted == order,
        None => follow.followed && follow.wanted.is_none(),
    }
}

pub(super) struct Worker {
    core: Arc<Core>,
    jobs: Vec<Job>,
    /// Works whose last result could not be saved. Without this they would be
    /// asked for again and again. A new order or a restart tries again.
    stuck: HashSet<Key>,
}

fn key(follow: &Follow) -> Key {
    (follow.site.clone(), follow.id.clone())
}

impl Worker {
    pub fn new(core: Arc<Core>) -> Self {
        Self {
            core,
            jobs: vec![],
            stuck: HashSet::new(),
        }
    }

    /// Does what can be done now, and says when to look again. None: when
    /// somebody asks for something.
    pub fn step(&mut self) -> Option<SystemTime> {
        self.answers();
        let now = self.core.clock.now();
        let core = self.core.clone();
        let mut library = core.library();
        // If the database fails, nothing is asked: the result would be lost.
        self.hand_out(&mut library, now)
            .unwrap_or(Some(now + MINUTE))
    }

    fn hand_out(
        &mut self,
        library: &mut Library,
        now: SystemTime,
    ) -> Result<Option<SystemTime>, store::Error> {
        let mut follows = library.follows()?;
        let adult = library.loads_adult()?;
        let core = self.core.clone();
        self.jobs.retain(|job| {
            let follow = follows.iter().find(|f| key(f) == job.key);
            // The user may have decided about works for adults meanwhile: then
            // the order starts again with the other address.
            let wanted = follow.is_some_and(|f| wanted(job.order, f)) && !job.outdated(adult);
            if !wanted {
                core.pages.withdraw(&job.request);
            }
            wanted
        });
        for ordered in self.core.take_ordered() {
            self.stuck.remove(&ordered);
        }
        if core.pages.state() == State::Stopped {
            return Ok(None);
        }

        let mut next: Option<SystemTime> = None;
        let mut look_at = |at: SystemTime| next = Some(next.map_or(at, |n| n.min(at)));
        follows.sort_by_key(|f| f.wanted_at);
        for follow in follows.iter().filter(|f| f.wanted.is_some()) {
            if !self.idle(follow) {
                continue;
            }
            // Far ahead: the clock was wrong when this was written.
            let due = follow.retry_at <= now || follow.retry_at > now + 2 * WAITS[4];
            if due {
                self.begin(library, follow.clone(), follow.wanted, now)?;
            } else {
                look_at(follow.retry_at);
            }
        }

        if core.pages.state() == State::Free && !self.jobs.iter().any(|j| j.order.is_none()) {
            let last = follows.iter().filter_map(|f| f.asked_at);
            let last = last.filter(|at| *at <= now).max();
            let gap_ends = last.map_or(now, |at| at + GAP);
            let mut best: Option<(SystemTime, &Follow)> = None;
            for follow in follows.iter().filter(|f| f.followed && f.wanted.is_none()) {
                let Some(at) = self.check_at(library, follow, adult, now)? else {
                    continue;
                };
                if best.is_none_or(|(b, _)| at < b) {
                    best = Some((at, follow));
                }
            }
            if let Some((at, follow)) = best {
                if at.max(gap_ends) <= now {
                    self.begin(library, follow.clone(), None, now)?;
                } else {
                    look_at(at.max(gap_ends));
                }
            }
        }
        if !self.jobs.is_empty() {
            look_at(match core.pages.state() {
                State::Free => now + Duration::from_secs(1),
                _ => now + MINUTE,
            });
        } else if follows.iter().any(|f| f.followed) {
            // The site becomes free again without a word.
            if let State::Busy(at) | State::DayFull(at) = core.pages.state() {
                look_at(at);
            }
        }
        Ok(next)
    }

    fn idle(&self, follow: &Follow) -> bool {
        let key = key(follow);
        !self.stuck.contains(&key) && !self.jobs.iter().any(|j| j.key == key)
    }

    /// When BookWeave checks this followed work on its own. None: not at all
    /// for now, because a check could not bring anything.
    fn check_at(
        &self,
        library: &Library,
        follow: &Follow,
        adult: bool,
        now: SystemTime,
    ) -> Result<Option<SystemTime>, store::Error> {
        let kept = follow.problem.as_ref().map(Problem::kept);
        let asks = kept == Some(Problem::Page(NoWork::Adult)) && !adult;
        if asks || !self.idle(follow) || library.is_waiting(&follow.site, &follow.id)? {
            return Ok(None);
        }
        // Without a saved work there is nothing to compare: the user loads it.
        let Some(saved) = library.outline(&follow.site, &follow.id)? else {
            return Ok(None);
        };
        // Farther ahead than any check is set: the clock was wrong then.
        let odd = follow.next_check > now + period(Status::Complete).max(period(saved.status));
        Ok(Some(if odd { now } else { follow.next_check }))
    }

    /// Starts an order of the user or, with None, a check.
    fn begin(
        &mut self,
        library: &mut Library,
        follow: Follow,
        order: Option<Wish>,
        now: SystemTime,
    ) -> Result<(), store::Error> {
        let saved = library.outline(&follow.site, &follow.id)?;
        let stage = Stage::first(order.unwrap_or(Wish::Check), &follow, saved.as_ref());
        self.ask(library, follow, order, stage, now)
    }

    /// Hands a request to the queue. That it was is saved before.
    fn ask(
        &mut self,
        library: &mut Library,
        mut follow: Follow,
        order: Option<Wish>,
        stage: Stage,
        now: SystemTime,
    ) -> Result<(), store::Error> {
        follow.asked_at = Some(now);
        library.put_follow(&follow)?;
        let request = stage.request(&follow.id, library.loads_adult()?);
        let turn = match order {
            Some(_) => Order::User,
            None => Order::Check,
        };
        let asked = request.and_then(|request| {
            let reply = self.core.pages.load(request.clone(), turn)?;
            Ok((request, reply))
        });
        match asked {
            Ok((request, reply)) => self.jobs.push(Job {
                key: key(&follow),
                order,
                stage,
                request,
                reply,
            }),
            Err(_) => {
                let problem = Problem::Page(NoWork::Unknown("the address".into()));
                self.failed(library, follow, problem, now);
            }
        }
        Ok(())
    }

    fn answers(&mut self) {
        let mut waiting = vec![];
        let mut answered = vec![];
        for job in std::mem::take(&mut self.jobs) {
            match job.reply.try_recv() {
                Ok(reply) => answered.push((job, reply)),
                Err(TryRecvError::Empty) => waiting.push(job),
                // The queue has ended. The order waits for the next start.
                Err(TryRecvError::Disconnected) => {}
            }
        }
        self.jobs = waiting;
        for (job, reply) in answered {
            self.answered(job, reply);
        }
    }

    fn answered(&mut self, job: Job, reply: Reply) {
        let core = self.core.clone();
        let outdated = job.outdated(core.library().loads_adult().unwrap_or(false));
        let Job {
            key, order, stage, ..
        } = job;
        let now = core.clock.now();
        // None: not wanted any more.
        let state = |library: &Library| -> Result<_, store::Error> {
            let (site, id) = &key;
            let follow = library.follow(site, id)?.filter(|f| wanted(order, f));
            Ok(match follow {
                Some(follow) => Some((follow, library.outline(site, id)?)),
                None => None,
            })
        };
        let first = state(&core.library());
        let step = match (first, &reply) {
            (Ok(None), _) => return,
            // The site is not asked any more, and says so itself. The check
            // stays due.
            (_, Err(Failure::GaveUp)) if order.is_none() => return,
            (_, Err(failure)) => Step::Failed(failure.clone().into()),
            // The library is free while the page is read.
            (Ok(Some((follow, saved))), Ok(answer)) => {
                stage.step(answer, &follow, saved.as_ref(), now)
            }
            (Err(e), _) => Step::Failed(Problem::Storage(e.to_string())),
        };
        let mut library = core.library();
        let (follow, saved) = match state(&library) {
            Ok(Some(found)) => found,
            Ok(None) => return,
            Err(_) => {
                self.stuck.insert(key);
                return;
            }
        };
        match step {
            Step::Next(stage) => {
                if self.ask(&mut library, follow, order, stage, now).is_err() {
                    self.stuck.insert(key);
                }
            }
            Step::Seen(seen) => {
                let before = follow.seen.clone();
                let mut follow = Follow {
                    seen,
                    checked_at: Some(now),
                    ..done(follow, saved.as_ref(), now)
                };
                // The user looks at the list after an order of their own.
                let new = match (&saved, order) {
                    (Some(saved), None) => announce(&before, &mut follow, saved),
                    _ => 0,
                };
                let recorded = self.record(&mut library, &follow);
                if let (1.., true, Some(tell)) = (new, recorded, core.tell.get()) {
                    let work = library.listed_work(&follow.site, &follow.id);
                    drop(library);
                    tell(Fresh {
                        title: work.ok().flatten().map(|w| w.title).unwrap_or_default(),
                        site: follow.site,
                        id: follow.id,
                        new,
                    });
                }
            }
            Step::Loaded(loaded) => self.loaded(&mut library, follow, *loaded, now),
            // Asked before the user has allowed it: it is asked again.
            Step::Failed(Problem::Page(NoWork::Adult)) if outdated => {}
            Step::Failed(problem) => self.failed(&mut library, follow, problem, now),
        }
    }

    fn loaded(&mut self, library: &mut Library, follow: Follow, loaded: Loaded, now: SystemTime) {
        let mut state = done(follow.clone(), None, now);
        state.next_check = now + period(loaded.work.status);
        let all = || match save(library, &state, loaded.clone(), &Decisions::new(), now) {
            Ok(()) => None,
            Err(Unsettled::Store(store::Error::Work(why))) => Some(Problem::Unusable(why)),
            Err(Unsettled::Store(error)) => Some(Problem::Storage(error.to_string())),
            // The question. Without decisions there is nothing else.
            Err(_) => match library.keep_waiting(&loaded, &state) {
                Ok(()) => None,
                Err(error) => Some(Problem::Storage(error.to_string())),
            },
        };
        // A work that brings BookWeave down must not end the following of all,
        // nor be loaded again at each start.
        match catch_unwind(AssertUnwindSafe(all)) {
            Ok(None) => {}
            Ok(Some(problem)) => self.failed(library, follow, problem, now),
            Err(_) => {
                // It may have been saved already, and only the book failed.
                let kept = library.follow(&follow.site, &follow.id).ok().flatten();
                let problem = Problem::Unusable("BookWeave broke down".into());
                self.failed(library, kept.unwrap_or(follow), problem, now);
            }
        }
    }

    fn failed(&mut self, library: &mut Library, follow: Follow, problem: Problem, now: SystemTime) {
        let status = library.outline(&follow.site, &follow.id).ok().flatten();
        let mut new = done(follow.clone(), status.as_ref(), now);
        // The site is busy: that is no trouble of the work.
        new.problem = match problem {
            Problem::Page(NoWork::Busy) => follow.problem,
            _ => Some(problem.keep()),
        };
        if problem.may_pass() {
            let wait = WAITS.get(follow.tries as usize);
            if let Some(wait) = wait {
                new.tries = follow.tries + 1;
                match follow.wanted {
                    Some(_) => {
                        new.wanted = follow.wanted;
                        new.retry_at = now + *wait;
                    }
                    None => new.next_check = now + *wait,
                }
            }
        } else if matches!(
            problem,
            Problem::Page(NoWork::NotFound | NoWork::Restricted)
        ) {
            new.next_check = now + period(Status::Complete);
        }
        self.record(library, &new);
    }

    /// Gives false when it could not be saved.
    fn record(&mut self, library: &mut Library, follow: &Follow) -> bool {
        let saved = library.put_follow(follow).is_ok();
        if !saved {
            self.stuck.insert(key(follow));
        }
        saved
    }
}

/// The order is carried out, or the check is made.
fn done(follow: Follow, saved: Option<&Outline>, now: SystemTime) -> Follow {
    let status = saved.map_or(Status::Unknown, |s| s.status);
    Follow {
        wanted: None,
        tries: 0,
        problem: None,
        next_check: now + period(status),
        ..follow
    }
}

/// Saves a loaded work together with `state` and builds its book. Nothing is
/// changed when somebody has to recognise its chapters first.
pub(super) fn save(
    library: &mut Library,
    state: &Follow,
    mut loaded: Loaded,
    decisions: &Decisions,
    now: SystemTime,
) -> Result<(), Unsettled> {
    let (site, id) = (&state.site, &state.id);
    let saved = library.load(site, id)?;
    let old = saved.as_ref().map_or(&[][..], |s| &s.chapters);
    settle(library, old, &mut loaded.work, decisions)?;
    library.save_loaded(&loaded, state, now)?;
    // If this fails, the old book is still there, and the list of works says
    // that it is outdated.
    let _ = library.build_book(site, id, state.lang);
    Ok(())
}
