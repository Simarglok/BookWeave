//! A real queue with an invented site behind it, for the tests of those who
//! use it: no network, no thread, no waiting.

use super::*;
use crate::sites::ao3;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};

/// Status, headers and text, or why there is no answer.
pub(crate) type Page = Result<(u16, Vec<(String, String)>, String), Failure>;

/// What is outside of the program; it survives a restart.
pub(crate) struct World {
    pub now: AtomicU64,
    /// Answers a path with its query.
    pub site: Box<dyn Fn(&str) -> Page + Send + Sync>,
    /// Time, and path with query, of each request.
    pub seen: Mutex<Vec<(Millis, String)>>,
    disk: Mutex<Option<Saved>>,
}

impl World {
    pub fn new(now: Millis, site: impl Fn(&str) -> Page + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            now: now.into(),
            site: Box::new(site),
            seen: Mutex::default(),
            disk: Mutex::default(),
        })
    }
}

struct Outside(Arc<World>);
impl Clock for Outside {
    fn now(&self) -> Millis {
        self.0.now.load(SeqCst)
    }
    fn random(&self, most: Millis) -> Millis {
        most / 2
    }
}
impl Store for Outside {
    fn load(&self) -> io::Result<Option<Saved>> {
        Ok(self.0.disk.lock().unwrap().clone())
    }
    fn save(&self, saved: &Saved) -> io::Result<()> {
        *self.0.disk.lock().unwrap() = Some(saved.clone());
        Ok(())
    }
}
impl Transport for Outside {
    fn get(&self, request: &Request) -> Result<Received, Failure> {
        let url = request.url();
        let path = match url.query() {
            Some(query) => format!("{}?{query}", url.path()),
            None => url.path().to_string(),
        };
        let now = self.0.now.load(SeqCst);
        self.0.seen.lock().unwrap().push((now, path.clone()));
        let (status, headers, body) = (self.0.site)(&path)?;
        Ok(Received {
            status,
            headers,
            body: body.into(),
            broken: None,
        })
    }
}

/// AO3's queue with AO3's pace.
#[derive(Clone)]
pub(crate) struct ByHand(Arc<Core>);

impl ByHand {
    pub fn open(world: &Arc<World>) -> Self {
        let part = || Box::new(Outside(world.clone()));
        Self(Arc::new(
            Core::new(&ao3::SITE, part(), part(), part()).unwrap(),
        ))
    }
    /// Sends one request (`None`) or tells until when it waits.
    pub fn step(&self) -> Option<Millis> {
        let next = self.0.next(&mut self.0.lock());
        match next {
            Next::Send(request) => {
                self.0.send(request);
                None
            }
            Next::Wait(until) => Some(until),
            Next::Nothing => Some(Millis::MAX),
        }
    }
    pub fn load(&self, request: Request, order: Order) -> Result<Receiver<Reply>, NotAllowed> {
        self.0.load(request, order)
    }
    pub fn withdraw(&self, request: &Request) {
        self.0.withdraw(request);
    }
    pub fn state(&self) -> State {
        self.0.state()
    }
    pub fn rest(&self, on: bool) {
        self.0.rest(on);
    }
    pub fn is_quiet(&self) -> bool {
        self.0.is_quiet()
    }
}
