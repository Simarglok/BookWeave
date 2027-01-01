//! The calls about works on their sites: add by link, follow, check, load.
//!
//! None of them waits for a site. [`Follower`] takes the order, the answer is
//! 202, and `GET /api/works` tells what has become of it.

use super::add::Wishes;
use super::api::{blocking, json_answer, Answer, Of};
use super::body::small;
use super::desktop::notifications;
use super::guard::{language, parameter};
use super::problem::{question_json, Problem};
use super::{Shared, Wish as Act};
use crate::book::{timestamp, Lang};
use crate::follow::state::Followed;
use crate::follow::{self, site_message, Follower};
use crate::sites;
use crate::store::Wish;
use axum::body::Body;
use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::Router;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::SystemTime;

/// Longer than any link to a work.
const LINK_LIMIT: usize = 4096;

pub fn routes() -> Router<Arc<Shared>> {
    Router::new()
        .route("/api/links", post(add_link))
        .route("/api/settings", get(settings).post(change_settings))
        .route("/api/works/{site}/{id}", delete(remove))
        .route(
            "/api/works/{site}/{id}/follow",
            post(start_following).delete(stop_following),
        )
        .route("/api/works/{site}/{id}/check", post(check))
        .route("/api/works/{site}/{id}/load", post(load))
        .route(
            "/api/works/{site}/{id}/question",
            get(question).post(answer_question),
        )
}

/// What is known of the works on their sites, for the list.
pub struct Sites {
    lang: Lang,
    all: Vec<Followed>,
    site: Value,
    adult: bool,
}

impl Sites {
    pub async fn read(shared: &Arc<Shared>, lang: Lang) -> Result<Self, Problem> {
        ask(shared.clone(), move |follower| {
            let all = follower.works()?;
            Ok(Self {
                lang,
                site: site_json(follower.site(), &all, lang),
                adult: follower.loads_adult()?,
                all,
            })
        })
        .await
    }

    /// "follow" of a saved work.
    pub fn take(&mut self, site: &str, id: &str) -> Value {
        let mut all = self.all.iter();
        let found = all.position(|w| w.site == site && w.id == id);
        let found = found.map(|i| self.all.swap_remove(i));
        follow_json(found.as_ref(), self.lang)
    }

    /// The list without its works. "links" are works that have not been
    /// loaded yet: nothing but their address is known.
    pub fn rest(mut self) -> Value {
        self.all.retain(|w| !w.saved);
        self.all
            .sort_by(|a, b| (&a.site, &a.id).cmp(&(&b.site, &b.id)));
        let line = |w: &Followed| json!({ "site": w.site, "id": w.id, "follow": follow_json(Some(w), self.lang) });
        json!({
            "links": self.all.iter().map(line).collect::<Vec<_>>(),
            "site": self.site,
            "loads_adult": self.adult,
        })
    }
}

/// "follow" of one work.
pub async fn of(
    shared: Arc<Shared>,
    (site, id): (String, String),
    lang: Lang,
) -> Result<Value, Problem> {
    ask(shared, move |follower| {
        Ok(follow_json(follower.work(&site, &id)?.as_ref(), lang))
    })
    .await
}

/// A question to the follower, on a thread that may wait for the library.
async fn ask<T: Send + 'static>(
    shared: Arc<Shared>,
    work: impl FnOnce(&Follower) -> Result<T, follow::Error> + Send + 'static,
) -> Result<T, Problem> {
    blocking(move || work(&shared.follower).map_err(Problem::from)).await
}

/// The order is taken: 202 with what is known of the work now.
async fn order(
    shared: Arc<Shared>,
    of: Of,
    query: RawQuery,
    headers: HeaderMap,
    work: impl FnOnce(&Follower, &str, &str, Lang) -> Result<(), follow::Error> + Send + 'static,
) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    let lang = language(query.0.as_deref(), &headers);
    let known = ask(shared, move |follower| {
        work(follower, &site, &id, lang)?;
        follower.work(&site, &id)
    });
    let answer = json!({ "follow": follow_json(known.await?.as_ref(), lang) });
    Ok(accepted(answer))
}

fn accepted(answer: Value) -> Response {
    (StatusCode::ACCEPTED, json_answer(answer)).into_response()
}

/// The body is the link as the user has it. It is only taken apart: BookWeave
/// makes the address it asks for itself, from the ID in the link.
async fn add_link(
    State(shared): State<Arc<Shared>>,
    query: RawQuery,
    headers: HeaderMap,
    body: Body,
) -> Answer {
    let lang = language(query.0.as_deref(), &headers);
    let link = small(body, LINK_LIMIT).await?;
    let link = String::from_utf8_lossy(&link).into_owned();
    let answer = ask(shared, move |follower| {
        let before = follower.works()?;
        let (site, id) = follower.follow_link(&link, lang)?;
        let before = before.iter().find(|w| w.site == site && w.id == id);
        let now = follower.work(&site, &id)?;
        Ok(json!({
            "site": site,
            "id": id,
            // Nothing has changed: it was followed, and is saved or on its way.
            "known": before.is_some_and(|w| w.followed && (w.saved || w.wanted.is_some())),
            "saved": now.as_ref().is_some_and(|w| w.saved),
            "follow": follow_json(now.as_ref(), lang),
        }))
    });
    Ok(accepted(answer.await?))
}

async fn start_following(
    State(shared): State<Arc<Shared>>,
    of: Of,
    query: RawQuery,
    headers: HeaderMap,
) -> Answer {
    order(shared, of, query, headers, |f, site, id, _| {
        f.follow(site, id)
    })
    .await
}

async fn stop_following(
    State(shared): State<Arc<Shared>>,
    of: Of,
    query: RawQuery,
    headers: HeaderMap,
) -> Answer {
    order(shared, of, query, headers, |f, site, id, _| {
        f.stop_following(site, id)
    })
    .await
}

/// Done when it answers: nothing of this waits for a site.
async fn remove(State(shared): State<Arc<Shared>>, of: Of) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    ask(shared, move |follower| follower.remove(&site, &id)).await?;
    Ok(json_answer(json!({ "removed": true })))
}

async fn check(
    State(shared): State<Arc<Shared>>,
    of: Of,
    query: RawQuery,
    headers: HeaderMap,
) -> Answer {
    order(shared, of, query, headers, |f, site, id, _| {
        f.check_now(site, id)
    })
    .await
}

async fn load(
    State(shared): State<Arc<Shared>>,
    of: Of,
    query: RawQuery,
    headers: HeaderMap,
) -> Answer {
    order(shared, of, query, headers, Follower::load).await
}

async fn question(State(shared): State<Arc<Shared>>, of: Of) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    let question = ask(shared, move |follower| {
        let question = follower.question(&site, &id)?;
        question.ok_or(follow::Error::NoQuestion)
    });
    Ok(json_answer(question_json(&question.await?)))
}

async fn answer_question(
    State(shared): State<Arc<Shared>>,
    of: Of,
    query: RawQuery,
    headers: HeaderMap,
) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    let lang = language(query.0.as_deref(), &headers);
    let decisions = Wishes::read(query.0.as_deref())?.chapters();
    let known = ask(shared, move |follower| {
        follower.answer(&site, &id, &decisions, lang)?;
        follower.work(&site, &id)
    });
    let answer = json!({ "follow": follow_json(known.await?.as_ref(), lang) });
    Ok(json_answer(answer))
}

async fn settings(State(shared): State<Arc<Shared>>) -> Answer {
    settings_answer(shared).await
}

async fn settings_answer(shared: Arc<Shared>) -> Answer {
    blocking(move || {
        let adult = shared.follower.loads_adult()?;
        let notifies = shared.follower.notifies()?;
        Ok(json_answer(json!({
            "loads_adult": adult,
            "pictures": shared.follower.loads_pictures()?,
            "notifications": notifications(&shared, notifies),
        })))
    })
    .await
}

/// Changes what is named and nothing else.
async fn change_settings(
    State(shared): State<Arc<Shared>>,
    query: RawQuery,
    headers: HeaderMap,
) -> Answer {
    let lang = language(query.0.as_deref(), &headers);
    let named = |name: &str| parameter(query.0.as_deref(), name);
    let choice = |name: &str| match named(name).as_deref() {
        Some("yes") => Ok(Some(true)),
        Some("no") => Ok(Some(false)),
        None => Ok(None),
        Some(_) => Err(()),
    };
    let spoken = match named("language").as_deref() {
        Some("ru") => Ok(Some(Lang::Ru)),
        Some("en") => Ok(Some(Lang::En)),
        None => Ok(None),
        Some(_) => Err(()),
    };
    let wrong = |()| {
        Problem::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "Не указано, что изменить.",
            "It is not said what to change.",
        )
    };
    let adult = choice("adult").map_err(wrong)?;
    let notify = choice("notifications").map_err(wrong)?;
    let pictures = choice("pictures").map_err(wrong)?;
    let spoken = spoken.map_err(wrong)?;
    if adult.or(notify).or(pictures).is_none() && spoken.is_none() {
        return Err(wrong(()));
    }
    let load = named("load");
    ask(shared.clone(), move |follower| {
        // First what may be refused.
        match (adult, load) {
            (Some(true), Some(work)) => {
                let (site, id) = work.split_once('/').ok_or(follow::Error::NoWork)?;
                follower.allow_adult_for(site, id, lang)?;
            }
            (Some(yes), _) => follower.load_adult(yes)?,
            (None, _) => {}
        }
        if let Some(yes) = pictures {
            follower.load_pictures(yes)?;
        }
        if let Some(spoken) = spoken {
            follower.speak(spoken)?;
        }
        match notify {
            Some(notify) => follower.notify(notify),
            None => Ok(()),
        }
    })
    .await?;
    if let (Some(on), Some(desktop)) = (notify, shared.desktop.get()) {
        (desktop.act)(Act::Notify(on));
    }
    settings_answer(shared).await
}

fn follow_json(work: Option<&Followed>, lang: Lang) -> Value {
    let Some(work) = work else {
        return json!({ "followed": false, "wanted": null, "question": false });
    };
    let time = |at: Option<SystemTime>| at.map(timestamp);
    let found = &work.found;
    let mut out = json!({
        "followed": work.followed,
        "wanted": work.wanted.map(|w| match w {
            Wish::Check => "check",
            Wish::Load => "load",
        }),
        "next": time(work.next),
        "checked": time(work.checked),
        "compared": time(work.compared),
        "question": work.question,
        "found": {
            "new": found.new,
            "gone": found.gone,
            "returned": found.returned,
            "possible_correction": found.possible_correction,
            "corrections_unseen": found.corrections_unseen,
        },
    });
    if let Some(problem) = &work.problem {
        out["problem"] = json!({
            "code": problem.code(),
            "message": problem.message(lang),
            "of_the_site": problem.of_the_site(),
        });
    }
    if work.damaged_details || !work.damaged_chapters.is_empty() {
        out["damaged"] =
            json!({ "details": work.damaged_details, "chapters": work.damaged_chapters });
    }
    out
}

/// One line for the whole site.
fn site_json(state: sites::State, works: &[Followed], lang: Lang) -> Value {
    use sites::State::*;
    let (name, until) = match state {
        Free => ("free", None),
        Busy(at) => ("busy", Some(at)),
        DayFull(at) => ("day_full", Some(at)),
        GivenUp(at) => ("given_up", Some(at)),
        Stopped => ("stopped", None),
    };
    let mut out = json!({ "state": name });
    if let Some(at) = until.filter(|at| *at > SystemTime::now()) {
        out["until"] = timestamp(at).into();
    }
    if let Some(message) = site_message(state, lang) {
        out["message"] = message.into();
    } else if let Some(problem) = trouble(works) {
        out["message"] = problem.message(lang).into();
    }
    out
}

/// The way to the site is broken, as far as the last request shows. The
/// problem of an earlier one says nothing any more.
fn trouble(works: &[Followed]) -> Option<&follow::problem::Problem> {
    let answered = works.iter().filter(|w| w.problem.is_some());
    let last = answered.max_by_key(|w| w.asked)?;
    let since = works.iter().filter_map(|w| w.checked).max();
    // A work that will not be tried again tells it itself.
    let goes_on = last.wanted.is_some() || (last.followed && last.saved);
    let problem = last
        .problem
        .as_ref()
        .filter(|p| goes_on && p.of_the_site())?;
    (last.asked >= since).then_some(problem)
}
