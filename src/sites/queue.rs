//! The queue of one site: one request at a time, at the site's pace.
//!
//! The rules are in `docs/sites/ao3.md` (Pace). [`Core`] decides and never sleeps; a thread of its
//! own drives it, tests drive it by hand.

use super::rules::{self, NotAllowed};
use super::saved::{Saved, Store};
use super::transport::{Failure, Http, Received, Transport};
use super::{Answer, Request, Site};
use std::collections::hash_map::RandomState;
use std::collections::VecDeque;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(test)]
pub(crate) mod by_hand;
#[cfg(test)]
mod tests;

/// Milliseconds since 1970.
type Millis = u64;
const DAY: Millis = 24 * 60 * 60 * 1000;

/// Whose turn comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// The user asked for it and waits.
    User,
    /// A check in the background.
    Check,
}

/// For the interface. The short pause between two requests counts as free.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Free,
    /// The site refused. Next attempt at this time.
    Busy(SystemTime),
    /// The requests of the day are used up. It goes on at this time.
    DayFull(SystemTime),
    /// The site refused for too long. Checks fail at once; what the user asks for is tried once, not
    /// before this time.
    GivenUp(SystemTime),
    /// The queue broke down. It loads nothing until the program starts again.
    Stopped,
}

pub type Reply = Result<Arc<Answer>, Failure>;

trait Clock: Send + Sync {
    fn now(&self) -> Millis;
    /// At random, from zero to `most`.
    fn random(&self, most: Millis) -> Millis;
}

struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Millis {
        let passed = SystemTime::now().duration_since(UNIX_EPOCH);
        millis(passed.unwrap_or_default())
    }

    fn random(&self, most: Millis) -> Millis {
        RandomState::new().build_hasher().finish() % (most + 1)
    }
}

/// The only way to load a page of a site. Dropping it ends the queue: requests that wait are
/// forgotten, one that runs is finished.
pub struct Queue {
    core: Arc<Core>,
}

impl Queue {
    pub fn open(site: &'static Site, store: Box<dyn Store>) -> io::Result<Self> {
        let http = Http::new(&site.pace);
        Self::start(Core::new(
            site,
            store,
            Box::new(http),
            Box::new(SystemClock),
        )?)
    }

    fn start(core: Core) -> io::Result<Self> {
        let core = Arc::new(core);
        let running = core.clone();
        std::thread::Builder::new()
            .name(format!("queue {}", core.site.key))
            .spawn(move || running.run())?;
        Ok(Self { core })
    }

    /// Puts a request in the queue. The reply can take hours: after a refusal the request stays
    /// in the queue and is sent again when the wait is over; [`Queue::state`] tells until when. The receiver
    /// is disconnected without a reply if the queue ends. Dropping the receiver does not withdraw the
    /// request.
    ///
    /// A request that already waits or runs is not sent twice; asked for by the user, it moves up.
    pub fn load(&self, request: Request, order: Order) -> Result<Receiver<Reply>, NotAllowed> {
        self.core.load(request, order)
    }

    /// Takes back a request that nobody wants any more, for all who wait for it: their receivers are
    /// disconnected. One that is being sent is finished, but not sent again after a refusal.
    pub fn withdraw(&self, request: &Request) {
        self.core.withdraw(request);
    }

    pub fn state(&self) -> State {
        self.core.state()
    }

    /// Sends nothing until it is told to go on. What waits stays in the queue,
    /// and a request that is being sent is finished.
    pub fn rest(&self, on: bool) {
        self.core.rest(on);
    }

    /// Whether no request is being sent.
    pub fn is_quiet(&self) -> bool {
        self.core.is_quiet()
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.core.stop();
    }
}

struct Job {
    request: Request,
    order: Order,
    waiting: Vec<Sender<Reply>>,
}

impl Job {
    /// Takes over those who wait for the same page.
    fn join(&mut self, other: Job) {
        self.waiting.extend(other.waiting);
        if other.order == Order::User {
            self.order = Order::User;
        }
    }

    fn reply(self, reply: Reply) {
        for sender in self.waiting {
            // Whoever asked may have left.
            let _ = sender.send(reply.clone());
        }
    }
}

struct Inner {
    saved: Saved,
    store: Box<dyn Store>,
    /// First what the user asked for, then checks.
    jobs: VecDeque<Job>,
    /// The request that is being sent.
    running: Option<Job>,
    /// `saved` is newer than what the store has.
    unsaved: bool,
    stopped: bool,
    /// Nothing is sent for now, see [`Queue::rest`].
    resting: bool,
}

/// What to do now.
enum Next {
    Send(Request),
    Wait(Millis),
    Nothing,
}

struct Core {
    site: &'static Site,
    transport: Box<dyn Transport>,
    clock: Box<dyn Clock>,
    inner: Mutex<Inner>,
    changed: Condvar,
}

impl Core {
    fn new(
        site: &'static Site,
        store: Box<dyn Store>,
        transport: Box<dyn Transport>,
        clock: Box<dyn Clock>,
    ) -> io::Result<Self> {
        let inner = Inner {
            saved: store.load()?.unwrap_or_default(),
            store,
            jobs: VecDeque::new(),
            running: None,
            unsaved: false,
            stopped: false,
            resting: false,
        };
        Ok(Self {
            site,
            transport,
            clock,
            inner: Mutex::new(inner),
            changed: Condvar::new(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load(&self, request: Request, order: Order) -> Result<Receiver<Reply>, NotAllowed> {
        rules::check(self.site, request.url())?;
        let (sender, receiver) = channel();
        let mut inner = self.lock();
        if !inner.stopped {
            let job = Job {
                request,
                order,
                waiting: vec![sender],
            };
            inner.add(job);
            self.changed.notify_all();
        }
        Ok(receiver)
    }

    fn withdraw(&self, request: &Request) {
        let mut inner = self.lock();
        inner.jobs.retain(|job| job.request != *request);
        let running = inner.running.as_mut();
        if let Some(job) = running.filter(|job| job.request == *request) {
            job.waiting.clear();
        }
    }

    fn state(&self) -> State {
        let mut inner = self.lock();
        if inner.stopped {
            return State::Stopped;
        }
        let now = self.clock.now();
        let saved = &mut inner.saved;
        follow_clock(saved, now);
        let full = self.day_is_full(saved, now);
        let mut next = saved.until.max(now);
        if full {
            next = next.max(next_day(now));
        }
        let at = UNIX_EPOCH + Duration::from_millis(next);
        if saved.given_up {
            State::GivenUp(at)
        } else if saved.refusals > 0 && saved.until > now {
            State::Busy(at)
        } else if full {
            State::DayFull(at)
        } else {
            State::Free
        }
    }

    fn rest(&self, on: bool) {
        self.lock().resting = on;
        self.changed.notify_all();
    }

    fn is_quiet(&self) -> bool {
        self.lock().running.is_none()
    }

    fn day_is_full(&self, saved: &Saved, now: Millis) -> bool {
        saved.day == now / DAY && saved.count >= self.site.pace.per_day.into()
    }

    fn pause(&self) -> Millis {
        let pace = &self.site.pace;
        millis(pace.pause) + self.clock.random(millis(pace.extra))
    }

    fn stop(&self) {
        let mut inner = self.lock();
        inner.stopped = true;
        inner.jobs.clear();
        self.changed.notify_all();
    }

    fn run(&self) {
        /// Also when this thread breaks down: then nobody waits for a reply that cannot come.
        struct End<'a>(&'a Core);
        impl Drop for End<'_> {
            fn drop(&mut self) {
                self.0.stop();
                self.0.lock().running = None;
            }
        }
        let _end = End(self);
        let mut inner = self.lock();
        while !inner.stopped {
            inner = match self.next(&mut inner) {
                Next::Send(request) => {
                    drop(inner);
                    self.send(request);
                    self.lock()
                }
                Next::Wait(until) => {
                    // Looks at the clock every minute: it goes on while the computer sleeps, the
                    // timer of a thread may not.
                    let rest = until.saturating_sub(self.clock.now()).min(60_000);
                    self.changed
                        .wait_timeout(inner, Duration::from_millis(rest))
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
                Next::Nothing => self
                    .changed
                    .wait(inner)
                    .unwrap_or_else(PoisonError::into_inner),
            };
        }
    }

    /// Takes the next request if it may be sent now. It is counted and the pause is saved before it
    /// is sent, so that a program that ends in between does not forget it.
    fn next(&self, inner: &mut Inner) -> Next {
        let now = self.clock.now();
        follow_clock(&mut inner.saved, now);
        if inner.saved.given_up {
            inner.give_up(Order::Check);
        }
        if inner.unsaved {
            // The last wait could not be saved. Tries again each time the thread wakes up.
            let _ = inner.save();
        }
        if inner.jobs.is_empty() || inner.resting {
            return match inner.unsaved {
                true => Next::Wait(now + 60_000),
                false => Next::Nothing,
            };
        }
        if now < inner.saved.until {
            return Next::Wait(inner.saved.until);
        }
        if self.day_is_full(&inner.saved, now) {
            return Next::Wait(next_day(now));
        }
        let saved = &mut inner.saved;
        if saved.day != now / DAY {
            saved.day = now / DAY;
            saved.count = 0;
        }
        saved.count += 1;
        saved.since = now;
        saved.until = now + self.pause();
        let result = inner.save();
        let Some(job) = inner.jobs.pop_front() else {
            return Next::Nothing;
        };
        if let Err(error) = result {
            inner.saved.count -= 1;
            job.reply(Err(Failure::NotSaved(error.to_string())));
            return Next::Wait(inner.saved.until);
        }
        let request = job.request.clone();
        inner.running = Some(job);
        Next::Send(request)
    }

    /// Sends one request and draws the conclusions from the answer.
    fn send(&self, request: Request) {
        let result = self.transport.get(&request);
        let now = self.clock.now();
        let verdict = self.judge(&request, result, now);

        let mut inner = self.lock();
        let job = inner.running.take();
        let saved = &mut inner.saved;
        saved.since = now;
        match verdict {
            Verdict::Refused { wait, by_page } => {
                saved.refusals += 1;
                if saved.refusals == 1 {
                    saved.first_refusal = now;
                }
                let pace = &self.site.pace;
                let step = pace.waits.len().min(saved.refusals as usize);
                let least = pace.waits.first().copied().map_or(DAY, millis);
                let mut rest = match wait {
                    Some(wait) => wait.max(least),
                    None if step == 0 => least,
                    None => millis(pace.waits[step - 1]),
                };
                // A computer that was off for a week has not tried for a week.
                let tried = saved.refusals > pace.waits.len() as u64;
                let long = now.saturating_sub(saved.first_refusal) >= millis(pace.give_up_after);
                saved.given_up |= tried && long;
                let given_up = saved.given_up;
                if given_up {
                    rest = rest.max(pace.waits.last().copied().map_or(DAY, millis));
                }
                saved.until = now + rest;
                let wanted = |job: &Job| !inner.stopped && !job.waiting.is_empty();
                if let Some(job) = job.filter(wanted) {
                    // If only this page is refused, another one has to get a turn.
                    match by_page {
                        true => inner.add(job),
                        false => inner.put_back(job),
                    }
                }
                if given_up {
                    inner.give_up(Order::Check);
                    inner.give_up(Order::User);
                }
            }
            Verdict::Reply(reply) => {
                // A failed connection or an error of the server says nothing about being let in again.
                if matches!(&reply, Ok(answer) if answer.status < 500) {
                    saved.refusals = 0;
                    saved.first_refusal = 0;
                    saved.given_up = false;
                }
                saved.until = now + self.pause();
                if let Some(job) = job {
                    job.reply(reply);
                }
            }
        }
        // If this fails, the wait holds in memory, and `next` tries to save it again.
        let _ = inner.save();
    }

    fn judge(&self, request: &Request, result: Result<Received, Failure>, now: Millis) -> Verdict {
        let received = match result {
            Ok(received) => received,
            Err(failure) => return Verdict::Reply(Err(failure)),
        };
        let answer = Answer {
            url: request.url().clone(),
            status: received.status,
            headers: received.headers,
            body: received.body,
        };
        let wait = answer
            .header("retry-after")
            .and_then(|text| retry_after(text, now));
        let busy = matches!(answer.status, 429 | 503) || (answer.status >= 400 && wait.is_some());
        if busy {
            return Verdict::Refused {
                wait,
                by_page: false,
            };
        }
        let refused = Verdict::Refused {
            wait,
            by_page: true,
        };
        // Before the text: it may have broken off.
        if (self.site.blocked)(&answer) {
            return refused;
        }
        if let Some(failure) = received.broken {
            return Verdict::Reply(Err(failure));
        }
        if (self.site.foreign)(&answer) {
            return refused;
        }
        Verdict::Reply(Ok(Arc::new(answer)))
    }
}

enum Verdict {
    Refused {
        /// The time from `Retry-After`.
        wait: Option<Millis>,
        /// The site's own signs, not a status that means "busy".
        by_page: bool,
    },
    Reply(Reply),
}

impl Inner {
    fn save(&mut self) -> io::Result<()> {
        let result = self.store.save(&self.saved);
        self.unsaved = result.is_err();
        result
    }

    /// Adds a job behind those of its order. If the page is in the queue already, the job joins it.
    fn add(&mut self, mut job: Job) {
        if let Some(running) = self.running.as_mut().filter(|r| r.request == job.request) {
            running.join(job);
            return;
        }
        if let Some(at) = self.jobs.iter().position(|j| j.request == job.request) {
            if job.order == Order::Check || self.jobs[at].order == Order::User {
                self.jobs[at].join(job);
                return;
            }
            if let Some(old) = self.jobs.remove(at) {
                job.join(old);
            }
        }
        let at = match job.order {
            Order::User => self.users(),
            Order::Check => self.jobs.len(),
        };
        self.jobs.insert(at, job);
    }

    /// Returns a refused job to the front of its order.
    fn put_back(&mut self, job: Job) {
        let at = match job.order {
            Order::User => 0,
            Order::Check => self.users(),
        };
        self.jobs.insert(at, job);
    }

    fn users(&self) -> usize {
        self.jobs.iter().filter(|j| j.order == Order::User).count()
    }

    fn give_up(&mut self, order: Order) {
        let all = std::mem::take(&mut self.jobs);
        let (gone, left): (VecDeque<Job>, _) = all.into_iter().partition(|job| job.order == order);
        self.jobs = left;
        for job in gone {
            job.reply(Err(Failure::GaveUp));
        }
    }
}

/// If the clock was moved back, the wait begins again instead of lasting for years.
fn follow_clock(saved: &mut Saved, now: Millis) {
    if now < saved.since {
        saved.until = now + saved.until.saturating_sub(saved.since);
        if saved.refusals > 0 {
            saved.first_refusal =
                now.saturating_sub(saved.since.saturating_sub(saved.first_refusal));
        }
        saved.since = now;
    }
}

fn next_day(now: Millis) -> Millis {
    (now / DAY + 1) * DAY
}

fn millis(time: Duration) -> Millis {
    time.as_millis() as Millis
}

/// Seconds or a date. At most a year, so that a mistake of the site does not break the arithmetic.
fn retry_after(text: &str, now: Millis) -> Option<Millis> {
    let text = text.trim();
    let wait = if let Ok(seconds) = text.parse::<u64>() {
        seconds.saturating_mul(1000)
    } else {
        let date = httpdate::parse_http_date(text).ok()?;
        millis(date.duration_since(UNIX_EPOCH).ok()?).saturating_sub(now)
    };
    Some(wait.min(365 * DAY))
}
