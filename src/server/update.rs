//! The calls about a newer BookWeave, and the short moment in which it may end:
//! no call changes anything, and no page of a site is on its way. What waits for
//! a site is no reason to wait here; it goes on after the start.

use super::api::{blocking, json_answer, Answer};
use super::desktop::desktop;
use super::guard::language;
use super::problem::Problem;
use super::{Shared, Wish};
use crate::book::Lang;
use crate::update::{release, Failure, Host, Phase, Updater};
use axum::extract::{RawQuery, Request, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

pub fn routes() -> Router<Arc<Shared>> {
    Router::new().route("/api/update", get(state).post(start).delete(cancel))
}

async fn state(State(shared): State<Arc<Shared>>, query: RawQuery, headers: HeaderMap) -> Answer {
    let lang = language(query.0.as_deref(), &headers);
    Ok(json_answer(shared.updater.get().map_or_else(
        || json!({ "state": "none" }),
        |updater| state_json(updater, lang),
    )))
}

fn state_json(updater: &Updater, lang: Lang) -> Value {
    let state = updater.state();
    let Some(release) = state.release else {
        let state = if state.asked { "none" } else { "asking" };
        return json!({ "state": state });
    };
    let mut answer = json!({
        "version": release.version,
        "label": release::label(&release.version),
        "page": release::page(&release.version),
    });
    let name = match state.phase {
        Phase::Idle => "available",
        Phase::Loading(percent) => {
            answer["percent"] = percent.into();
            "loading"
        }
        Phase::Preparing => "preparing",
        Phase::Waiting => "waiting",
        Phase::Restarting => "restarting",
        Phase::Failed(failure) => {
            answer["message"] = failure.message(lang).into();
            answer["by_hand"] = failure.by_hand().into();
            answer["lost"] = matches!(failure, Failure::Lost(_)).into();
            "failed"
        }
    };
    answer["state"] = name.into();
    answer
}

fn updater(shared: &Shared) -> Result<&Updater, Problem> {
    desktop(shared)?;
    shared.updater.get().ok_or_else(Problem::not_found)
}

async fn start(
    State(shared): State<Arc<Shared>>,
    query: RawQuery,
    headers: HeaderMap,
) -> Result<(StatusCode, Response), Problem> {
    updater(&shared)?
        .update()
        .map_err(|_| Problem::internal())?;
    let now = state(State(shared), query, headers).await?;
    Ok((StatusCode::ACCEPTED, now))
}

async fn cancel(State(shared): State<Arc<Shared>>, query: RawQuery, headers: HeaderMap) -> Answer {
    let waiting = shared.clone();
    // So that the caller sees the end of it, and not the last moments before.
    blocking(move || {
        let updater = updater(&waiting)?;
        updater.cancel();
        for _ in 0..50 {
            if matches!(
                updater.state().phase,
                Phase::Idle | Phase::Failed(_) | Phase::Restarting
            ) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    })
    .await?;
    state(State(shared), query, headers).await
}

/// How many calls that change something are being answered.
#[derive(Default)]
pub struct Changes(Mutex<Now>);
#[derive(Default)]
struct Now {
    going: usize,
    /// No new one may begin.
    closed: bool,
}
impl Changes {
    fn lock(&self) -> MutexGuard<'_, Now> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Counts a call for as long as it is answered. Work that goes on after its
/// caller has left takes a copy along.
pub struct Going(Arc<Shared>);
impl Going {
    fn begin(shared: &Arc<Shared>) -> Option<Self> {
        let mut now = shared.changes.lock();
        if now.closed {
            return None;
        }
        now.going += 1;
        Some(Self(shared.clone()))
    }
}
impl Drop for Going {
    fn drop(&mut self) {
        self.0.changes.lock().going -= 1;
    }
}

pub async fn count(
    State(shared): State<Arc<Shared>>,
    mut request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    if path == "/api/update" || path == "/api/window" || reads {
        return next.run(request).await;
    }
    let Some(going) = Going::begin(&shared) else {
        return Problem::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "updating",
            "BookWeave обновляется и сейчас откроется снова. Повторите после этого.",
            "BookWeave is being updated and opens again in a moment. Try once more then.",
        )
        .into_response();
    };
    let going = Arc::new(going);
    request.extensions_mut().insert(going.clone());
    next.run(request).await
}

/// The server as the updater sees it. Weak: the server holds the updater.
pub struct Around(Weak<Shared>);

impl Around {
    pub fn new(shared: &Arc<Shared>) -> Self {
        Self(Arc::downgrade(shared))
    }
    fn wish(&self, wish: Wish) {
        if let Some(shared) = self.0.upgrade() {
            if let Some(desktop) = shared.desktop.get() {
                (desktop.act)(wish);
            }
        }
    }
}

/// Ends the quiet also after a panic.
struct Quiet<'a>(&'a Shared);
impl<'a> Quiet<'a> {
    fn begin(shared: &'a Shared) -> Self {
        shared.follower.rest(true);
        Self(shared)
    }
}
impl Drop for Quiet<'_> {
    fn drop(&mut self) {
        self.0.changes.lock().closed = false;
        self.0.follower.rest(false);
    }
}

impl Host for Around {
    fn when_quiet(&self, goes_on: &dyn Fn() -> bool, act: &mut dyn FnMut() -> bool) {
        let Some(shared) = self.0.upgrade() else {
            return;
        };
        let quiet = Quiet::begin(&shared);
        // First the site: that may take minutes, and meanwhile calls are let in.
        while !shared.follower.is_settled() {
            if !goes_on() {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        shared.changes.lock().closed = true;
        while shared.changes.lock().going > 0 {
            if !goes_on() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        // A call whose caller has left does not count any more but may still
        // be at work. It has the library then.
        let library = shared.library.lock();
        let library = library.unwrap_or_else(PoisonError::into_inner);
        if act() {
            // For good: the program ends now.
            std::mem::forget((library, quiet));
        }
    }

    fn newer(&self, label: &str) {
        self.wish(Wish::Newer(label.into()));
    }

    fn end(&self) {
        self.wish(Wish::End);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{open, Library};
    use super::*;
    use crate::follow::Follower;
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use std::time::Instant;

    #[test]
    fn the_program_ends_only_between_two_changes() {
        let name = format!("bookweave-quiet-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&folder);
        let library = Arc::new(Mutex::new(Library::open(&folder).unwrap()));
        // Nothing is followed, so it asks no site.
        let follower = Arc::new(Follower::start(library.clone(), &folder).unwrap());
        let server = open(&folder, 0, library.clone(), follower).unwrap();
        let shared = server.shared.clone();
        let around = Around::new(&shared);

        // A change that is going on holds it up.
        let going = Going::begin(&shared).unwrap();
        let acted = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| {
                around.when_quiet(&|| true, &mut || {
                    // Now none may begin, and nobody has the library.
                    assert!(Going::begin(&shared).is_none());
                    assert!(library.try_lock().is_err());
                    acted.store(true, SeqCst);
                    false
                });
            });
            let end = Instant::now() + Duration::from_secs(20);
            while Going::begin(&shared).is_some() {
                assert!(Instant::now() < end);
                std::thread::sleep(Duration::from_millis(10));
            }
            std::thread::sleep(Duration::from_millis(100));
            assert!(!acted.load(SeqCst));
            drop(going);
            waiting.join().unwrap();
        });
        assert!(acted.load(SeqCst));
        // It did not end after all: everything goes on.
        let going = Going::begin(&shared).unwrap();
        drop(library.lock().unwrap());
        around.when_quiet(&|| false, &mut || panic!("cancelled"));
        drop(going);
        assert!(Going::begin(&shared).is_some());
        drop((server, shared));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
