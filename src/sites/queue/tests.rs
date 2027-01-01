//! An invented site, transport and clock: no network and no waiting.

use super::*;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use Order::{Check, User};

const MIN: Millis = 60_000;
const HOUR: Millis = 60 * MIN;
/// Noon of some day.
const START: Millis = 20_000 * DAY + 12 * HOUR;

const WAITS: [Duration; 3] = [
    Duration::from_secs(15 * 60),
    Duration::from_secs(3600),
    Duration::from_secs(24 * 3600),
];

static SITE: Site = site(60, 30, 10);

const fn site(pause: u64, extra: u64, per_day: u32) -> Site {
    Site {
        key: "test",
        hosts: &["site.example"],
        closed: &["/closed/", "/*?*"],
        open: &["/list?*"],
        pace: super::super::Pace {
            pause: Duration::from_secs(pause),
            extra: Duration::from_secs(extra),
            per_day,
            time_limit: Duration::from_secs(180),
            size_limit: 1000,
            waits: &WAITS,
            give_up_after: Duration::from_secs(7 * 24 * 3600),
        },
        blocked: |answer| answer.status == 403,
        foreign: |answer| answer.body == b"are you a robot?",
    }
}

/// The world outside of a queue; it survives a restart.
#[derive(Default)]
struct World {
    now: AtomicU64,
    /// How long the site takes to answer.
    slow: AtomicU64,
    answers: Mutex<VecDeque<Result<Received, Failure>>>,
    /// Time and path of each request.
    seen: Mutex<Vec<(Millis, String)>>,
    disk: Mutex<Option<Saved>>,
    disk_full: AtomicBool,
}

struct Shared(Arc<World>);

impl Clock for Shared {
    fn now(&self) -> Millis {
        self.0.now.load(SeqCst)
    }
    fn random(&self, most: Millis) -> Millis {
        most / 2
    }
}

impl Store for Shared {
    fn load(&self) -> io::Result<Option<Saved>> {
        Ok(self.0.disk.lock().unwrap().clone())
    }
    fn save(&self, saved: &Saved) -> io::Result<()> {
        if self.0.disk_full.load(SeqCst) {
            return Err(io::Error::other("disk full"));
        }
        *self.0.disk.lock().unwrap() = Some(saved.clone());
        Ok(())
    }
}

impl Transport for Shared {
    fn get(&self, request: &Request) -> Result<Received, Failure> {
        let now = self.0.now.load(SeqCst);
        let path = request.url().path().to_string();
        self.0.seen.lock().unwrap().push((now, path));
        self.0.now.fetch_add(self.0.slow.load(SeqCst), SeqCst);
        let answer = self.0.answers.lock().unwrap().pop_front();
        answer.unwrap_or_else(|| page(200, &[], "text"))
    }
}

fn page(status: u16, headers: &[(&str, &str)], body: &str) -> Result<Received, Failure> {
    Ok(Received {
        status,
        headers: headers
            .iter()
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect(),
        body: body.into(),
        broken: None,
    })
}

struct Test {
    world: Arc<World>,
    core: Core,
}

impl Test {
    fn new() -> Self {
        let world = Arc::new(World::default());
        world.now.store(START, SeqCst);
        let core = Self::core(&world);
        Self { world, core }
    }

    fn core(world: &Arc<World>) -> Core {
        let part = || Box::new(Shared(world.clone()));
        Core::new(&SITE, part(), part(), part()).unwrap()
    }

    fn restart(&mut self) {
        self.core = Self::core(&self.world);
    }

    fn answer(&self, answer: Result<Received, Failure>) {
        self.world.answers.lock().unwrap().push_back(answer);
    }

    fn load(&self, path: &str, order: Order) -> Receiver<Reply> {
        let request = Request::parse(&format!("https://site.example{path}")).unwrap();
        self.core.load(request, order).unwrap()
    }

    /// One step of the thread: sends (`None`) or tells until when it waits.
    fn step(&self) -> Option<Millis> {
        let next = self.core.next(&mut self.core.lock());
        match next {
            Next::Send(request) => {
                self.core.send(request);
                None
            }
            Next::Wait(until) => Some(until),
            Next::Nothing => Some(Millis::MAX),
        }
    }

    /// Lets the queue work until this time.
    fn run_until(&self, end: Millis) {
        loop {
            if let Some(until) = self.step() {
                if until > end {
                    self.world.now.fetch_max(end, SeqCst);
                    return;
                }
                self.set(until);
            }
        }
    }

    fn now(&self) -> Millis {
        self.world.now.load(SeqCst)
    }

    fn set(&self, now: Millis) {
        self.world.now.store(now, SeqCst);
    }

    fn times(&self) -> Vec<Millis> {
        let seen = self.world.seen.lock().unwrap();
        seen.iter().map(|(at, _)| at - START).collect()
    }

    fn paths(&self) -> Vec<String> {
        let seen = self.world.seen.lock().unwrap();
        seen.iter().map(|(_, path)| path.clone()).collect()
    }
}

fn at(time: Millis) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(time)
}

#[test]
fn a_pause_after_the_end_of_each_request() {
    let t = Test::new();
    t.world.slow.store(10_000, SeqCst);
    let replies = [
        t.load("/1", Check),
        t.load("/2", Check),
        t.load("/3", Check),
    ];
    t.run_until(START + HOUR);
    // 10 seconds for the answer, then 60 and half of the 30 at random.
    assert_eq!(t.times(), [0, 85_000, 170_000]);
    for reply in replies {
        assert_eq!(reply.try_recv().unwrap().unwrap().body, b"text");
    }
    assert_eq!(t.core.state(), State::Free);
}

#[test]
fn the_user_comes_first() {
    let t = Test::new();
    let first = t.load("/check1", Check);
    t.load("/check2", Check);
    t.load("/user1", User);
    t.load("/user2", User);
    // The same page again: one request, now for the user.
    let again = t.load("/check2", User);
    let twice = t.load("/check1#part", Check);
    t.run_until(START + HOUR);
    assert_eq!(t.paths(), ["/user1", "/user2", "/check2", "/check1"]);
    assert!(again.try_recv().unwrap().is_ok());
    assert!(first.try_recv().unwrap().is_ok());
    assert!(twice.try_recv().unwrap().is_ok());
}

#[test]
fn a_resting_queue_sends_nothing_and_forgets_nothing() {
    let test = Test::new();
    let reply = test.load("/works/1", Order::User);
    test.core.rest(true);
    assert!(test.core.is_quiet());
    test.run_until(START + DAY);
    assert!(test.times().is_empty());
    test.core.rest(false);
    test.run_until(START + 2 * DAY);
    assert_eq!(test.paths(), ["/works/1"]);
    assert!(reply.try_recv().unwrap().is_ok());
}

#[test]
fn the_day_has_a_limit_that_survives_a_restart() {
    let mut t = Test::new();
    for n in 0..9 {
        t.load(&format!("/{n}"), Check);
    }
    t.run_until(START + HOUR);
    assert_eq!(t.times().len(), 9);
    t.restart();
    t.load("/a", User);
    t.load("/b", User);
    t.run_until(START + 2 * HOUR);
    assert_eq!(t.times().len(), 10);
    let midnight = START + 12 * HOUR;
    assert_eq!(t.core.state(), State::DayFull(at(midnight)));
    t.run_until(midnight + HOUR);
    assert_eq!(t.times()[10], 12 * HOUR);
    assert_eq!(t.core.state(), State::Free);
}

#[test]
fn waits_grow_and_a_success_ends_them() {
    let t = Test::new();
    let broken = Received {
        broken: Some(Failure::Timeout),
        ..page(503, &[], "").unwrap()
    };
    t.answer(page(429, &[], "busy"));
    t.answer(Ok(broken));
    t.answer(page(200, &[], "are you a robot?"));
    t.answer(page(429, &[], "busy"));
    let reply = t.load("/1", Check);
    t.step();
    assert_eq!(t.core.state(), State::Busy(at(START + 15 * MIN)));
    assert!(reply.try_recv().is_err());

    // The button does not skip the wait, but puts the work first.
    t.load("/2", User);
    assert_eq!(t.step(), Some(START + 15 * MIN));
    t.run_until(START + 60 * HOUR);
    let first = 15 * MIN;
    let second = first + HOUR;
    let third = second + 24 * HOUR;
    let fourth = third + 24 * HOUR;
    assert_eq!(
        t.times(),
        [0, first, second, third, fourth, fourth + 75_000]
    );
    assert_eq!(t.paths(), ["/1", "/2", "/2", "/2", "/2", "/1"]);
    assert!(reply.try_recv().unwrap().is_ok());

    // From the beginning after a success.
    t.answer(page(429, &[], "busy"));
    t.load("/3", Check);
    t.step();
    assert_eq!(t.core.state(), State::Busy(at(t.now() + 15 * MIN)));
}

#[test]
fn retry_after_is_obeyed() {
    let wait = |status, value: &str| {
        let t = Test::new();
        t.answer(page(status, &[("retry-after", value)], ""));
        t.load("/1", User);
        t.step();
        match t.core.state() {
            State::Busy(until) => millis(until.duration_since(at(START)).unwrap()),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(wait(429, "7200"), 2 * HOUR);
    assert_eq!(wait(429, "5"), 15 * MIN);
    assert_eq!(wait(500, "7200"), 2 * HOUR);
    assert_eq!(wait(503, "soon"), 15 * MIN);
    assert_eq!(wait(429, "18446744073709551615"), 365 * DAY);
    let date = httpdate::fmt_http_date(at(START + 3 * HOUR));
    assert_eq!(wait(429, &date), 3 * HOUR);
    assert_eq!(wait(429, "Sun, 06 Nov 1994 08:49:37 GMT"), 15 * MIN);
}

#[test]
fn the_wait_survives_a_restart() {
    let mut t = Test::new();
    t.answer(page(429, &[], ""));
    t.answer(page(429, &[], ""));
    t.load("/1", Check);
    t.step();
    t.restart();
    assert_eq!(t.core.state(), State::Busy(at(START + 15 * MIN)));
    t.load("/2", User);
    assert_eq!(t.step(), Some(START + 15 * MIN));
    t.set(START + 15 * MIN);
    assert_eq!(t.step(), None);
    // The number of refusals too: now an hour.
    assert_eq!(t.core.state(), State::Busy(at(START + 75 * MIN)));
}

#[test]
fn a_program_that_ends_during_a_request_remembers_it() {
    let mut t = Test::new();
    t.load("/1", Check);
    let next = t.core.next(&mut t.core.lock());
    assert!(matches!(next, Next::Send(_)));
    t.restart();
    t.load("/1", Check);
    assert_eq!(t.step(), Some(START + 75_000));
    assert_eq!(t.core.lock().saved.count, 1);
}

#[test]
fn gives_up_after_a_week() {
    let mut t = Test::new();
    for _ in 0..12 {
        t.answer(page(429, &[], ""));
    }
    let check = t.load("/1", Check);
    let user = t.load("/2", User);
    t.run_until(START + 20 * DAY);
    // 15 minutes, an hour, then once a day until the week is over.
    let last = 75 * MIN + 7 * DAY;
    assert_eq!(t.times().last(), Some(&last));
    let sent = t.times().len();
    assert_eq!(sent, 10);
    assert_eq!(check.try_recv().unwrap().unwrap_err(), Failure::GaveUp);
    assert_eq!(user.try_recv().unwrap().unwrap_err(), Failure::GaveUp);

    // Checks fail without a request, also after a restart.
    t.restart();
    assert_eq!(t.core.state(), State::GivenUp(at(t.now())));
    let check = t.load("/1", Check);
    t.run_until(t.now() + DAY);
    assert_eq!(check.try_recv().unwrap().unwrap_err(), Failure::GaveUp);
    assert_eq!(t.times().len(), sent);

    // The user can ask for one attempt; the next one has to wait a day again, whatever the site says.
    t.world.answers.lock().unwrap().clear();
    t.answer(page(429, &[("retry-after", "5")], ""));
    let user = t.load("/2", User);
    t.step();
    assert_eq!(user.try_recv().unwrap().unwrap_err(), Failure::GaveUp);
    assert_eq!(t.core.state(), State::GivenUp(at(t.now() + DAY)));
    t.world.answers.lock().unwrap().clear();
    let user = t.load("/2", User);
    assert_eq!(t.step(), Some(t.now() + DAY));
    t.run_until(t.now() + DAY);
    assert!(user.try_recv().unwrap().is_ok());
    assert_eq!(t.core.state(), State::Free);
}

#[test]
fn a_computer_that_was_off_does_not_give_up() {
    let t = Test::new();
    t.answer(page(429, &[], ""));
    t.answer(page(429, &[], ""));
    t.load("/1", Check);
    t.step();
    t.set(START + 30 * DAY);
    t.step();
    assert_eq!(t.core.state(), State::Busy(at(t.now() + HOUR)));
}

#[test]
fn closed_and_foreign_addresses_are_not_sent() {
    let t = Test::new();
    let load = |address: &str| {
        let request = Request::parse(address)?;
        t.core.load(request, User).map(|_| ())
    };
    assert_eq!(load("nonsense"), Err(NotAllowed::Address));
    assert_eq!(load("http://site.example/1"), Err(NotAllowed::NotHttps));
    assert_eq!(load("https://other.example/1"), Err(NotAllowed::Host));
    assert_eq!(
        load("https://site.example/closed/1"),
        Err(NotAllowed::Closed)
    );
    assert_eq!(load("https://site.example/1?a=b"), Err(NotAllowed::Closed));
    t.run_until(START + HOUR);
    assert!(t.times().is_empty());
    assert_eq!(load("https://site.example/list?a=b"), Ok(()));
}

#[test]
fn a_redirect_is_left_to_the_caller() {
    let t = Test::new();
    let targets = ["/2?a=b", "http://site.example/3", "//other.example/4"];
    for target in targets {
        t.answer(page(302, &[("location", target)], ""));
        let reply = t.load("/1", User);
        t.run_until(t.now() + 2 * MIN);
        let answer = reply.try_recv().unwrap().unwrap();
        let next = answer.redirect().unwrap();
        assert!(t.core.load(Request::new(next), User).is_err());
        assert!(!format!("{answer:?}").contains("example"));
    }
    assert_eq!(t.paths(), ["/1", "/1", "/1"]);
}

#[test]
fn failures_are_reported_and_paced() {
    let t = Test::new();
    let large = Received {
        broken: Some(Failure::TooLarge),
        ..page(200, &[], "are you a robot?").unwrap()
    };
    t.answer(Err(Failure::Timeout));
    t.answer(Ok(large));
    t.answer(page(500, &[], ""));
    let replies = [t.load("/1", User), t.load("/2", User), t.load("/3", User)];
    t.run_until(START + HOUR);
    let [one, two, three] = replies.map(|r| r.try_recv().unwrap());
    assert_eq!(one.unwrap_err(), Failure::Timeout);
    assert_eq!(two.unwrap_err(), Failure::TooLarge);
    assert_eq!(three.unwrap().status, 500);
    assert_eq!(t.times(), [0, 75_000, 150_000]);
}

#[test]
fn nothing_is_sent_when_it_cannot_be_remembered() {
    let t = Test::new();
    t.world.disk_full.store(true, SeqCst);
    let reply = t.load("/1", User);
    t.step();
    let failure = reply.try_recv().unwrap().unwrap_err();
    assert_eq!(failure, Failure::NotSaved("disk full".into()));
    assert!(t.times().is_empty());
    assert_eq!(t.core.lock().saved.count, 0);
}

#[test]
fn a_clock_moved_back_does_not_stop_the_queue() {
    let t = Test::new();
    t.answer(page(429, &[], ""));
    t.load("/1", Check);
    t.step();
    let earlier = START - 400 * DAY;
    t.set(earlier);
    assert_eq!(t.core.state(), State::Busy(at(earlier + 15 * MIN)));
    assert_eq!(t.step(), Some(earlier + 15 * MIN));
}

/// The real thread, without pauses.
#[test]
fn the_thread_sends_one_at_a_time_and_ends() {
    static FAST: Site = site(0, 0, 1000);
    #[derive(Default)]
    struct Counting {
        running: AtomicUsize,
        most: Arc<AtomicUsize>,
    }
    impl Transport for Counting {
        fn get(&self, request: &Request) -> Result<Received, Failure> {
            let running = self.running.fetch_add(1, SeqCst) + 1;
            self.most.fetch_max(running, SeqCst);
            std::thread::yield_now();
            self.running.fetch_sub(1, SeqCst);
            assert_ne!(request.url().path(), "/panic", "expected by this test");
            page(200, &[], "text")
        }
    }
    let world = Arc::new(World::default());
    let most = Arc::new(AtomicUsize::new(0));
    let transport = Counting {
        most: most.clone(),
        ..Default::default()
    };
    let part = || Box::new(Shared(world.clone()));
    let core = Core::new(&FAST, part(), Box::new(transport), part()).unwrap();
    let queue = Queue::start(core).unwrap();
    let load = &|path: String| {
        let request = Request::parse(&format!("https://site.example{path}")).unwrap();
        queue.load(request, User).unwrap()
    };
    std::thread::scope(|scope| {
        for a in 0..4 {
            scope.spawn(move || {
                for b in 0..20 {
                    load(format!("/{a}/{b}")).recv().unwrap().unwrap();
                }
            });
        }
    });
    assert_eq!(most.load(SeqCst), 1);
    // Nobody waits forever for a queue that broke down.
    assert!(load("/panic".into()).recv().is_err());
    assert!(load("/1".into()).recv().is_err());
    assert_eq!(queue.state(), State::Stopped);
}

#[test]
fn a_page_that_is_being_loaded_is_not_loaded_again() {
    let t = Test::new();
    let check = t.load("/1", Check);
    let Next::Send(request) = t.core.next(&mut t.core.lock()) else {
        panic!("nothing to send");
    };
    let user = t.load("/1", User);
    t.load("/2", User);
    t.answer(page(429, &[], ""));
    t.core.send(request);
    // Refused: it goes back as something the user asked for.
    t.run_until(START + HOUR);
    assert_eq!(t.paths(), ["/1", "/1", "/2"]);
    assert!(check.try_recv().unwrap().is_ok());
    assert!(user.try_recv().unwrap().is_ok());
}

#[test]
fn a_block_counts_even_if_its_text_breaks_off() {
    let t = Test::new();
    let blocked = Received {
        broken: Some(Failure::Timeout),
        ..page(403, &[], "").unwrap()
    };
    t.answer(Ok(blocked));
    t.load("/1", Check);
    t.load("/2", Check);
    t.step();
    assert_eq!(t.core.state(), State::Busy(at(START + 15 * MIN)));
    // Perhaps only this page is refused: the other one is next.
    t.run_until(START + HOUR);
    assert_eq!(t.paths(), ["/1", "/2", "/1"]);
}

#[test]
fn a_wait_that_could_not_be_saved_is_saved_later() {
    let mut t = Test::new();
    t.answer(page(429, &[], ""));
    t.load("/1", Check);
    let Next::Send(request) = t.core.next(&mut t.core.lock()) else {
        panic!("nothing to send");
    };
    t.world.disk_full.store(true, SeqCst);
    t.core.send(request);
    t.world.disk_full.store(false, SeqCst);
    assert_eq!(t.step(), Some(START + 15 * MIN));
    t.restart();
    assert_eq!(t.core.state(), State::Busy(at(START + 15 * MIN)));
}

#[test]
fn what_is_taken_back_is_not_sent() {
    let t = Test::new();
    let request = |path| Request::parse(&format!("https://site.example{path}")).unwrap();
    let gone = t.load("/1", Check);
    let stays = t.load("/2", Check);
    t.core.withdraw(&request("/1"));
    assert!(gone.recv().is_err());
    t.run_until(START + HOUR);
    assert_eq!(t.paths(), ["/2"]);
    assert!(stays.try_recv().unwrap().is_ok());

    // While it is being sent, and then it is refused: no second attempt.
    let gone = t.load("/3", User);
    let Next::Send(sent) = t.core.next(&mut t.core.lock()) else {
        panic!("not sent");
    };
    t.core.withdraw(&sent);
    t.answer(page(429, &[], ""));
    t.core.send(sent);
    assert!(gone.recv().is_err());
    t.run_until(START + DAY);
    assert_eq!(t.paths(), ["/2", "/3"]);
}
