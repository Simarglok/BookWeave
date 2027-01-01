//! The calls of the API. In words: `docs/api.md`.

use super::add::{self, Wishes};
use super::body::whole;
use super::covers;
use super::guard::{guard, language, parameter};
use super::problem::Problem;
use super::{desktop, following, names, page, update, Shared};
use crate::book::{timestamp, Lang};
use crate::sites::ao3::download;
use crate::store::{from_ms, status_name, to_ms, BookState, Library, Listed, News, Place};
use axum::body::Body;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{middleware, Router};
use serde_json::{json, Value};
use std::sync::{Arc, PoisonError};
use std::time::SystemTime;

/// Which saved state of the work a downloaded book holds.
const STATE: &str = "bookweave-state";

pub type Answer = Result<Response, Problem>;
pub type Of = Result<Path<(String, String)>, PathRejection>;

pub fn routes(shared: Arc<Shared>) -> Router {
    Router::new()
        .merge(page::routes())
        .merge(following::routes())
        .merge(covers::routes())
        .merge(desktop::routes())
        .merge(update::routes())
        .route("/api/status", get(status))
        .route("/api/works", get(works))
        .route(
            "/api/works/{site}/{id}/book",
            get(download_book).post(build),
        )
        .route("/api/works/{site}/{id}/downloaded", post(downloaded))
        .route("/api/files", post(add_file))
        .fallback(async || Problem::not_found())
        .method_not_allowed_fallback(async || {
            Problem::new(
                StatusCode::METHOD_NOT_ALLOWED,
                "wrong_method",
                "Этот адрес вызывают другим методом.",
                "This address is called with another method.",
            )
        })
        // Behind the guard: only calls that are let in count.
        .layer(middleware::from_fn_with_state(
            shared.clone(),
            update::count,
        ))
        // After the routes: it stands before all of them and the fallbacks.
        .layer(middleware::from_fn_with_state(shared.clone(), guard))
        .with_state(shared)
}

async fn status() -> Response {
    json_answer(json!({ "name": "BookWeave", "version": env!("CARGO_PKG_VERSION") }))
}

async fn works(State(shared): State<Arc<Shared>>, query: RawQuery, headers: HeaderMap) -> Answer {
    let lang = language(query.0.as_deref(), &headers);
    // Before the works: one that is saved in between is then not left out.
    let mut sites = following::Sites::read(&shared, lang).await?;
    let list = with_library(shared, move |library| {
        // A book of a removed work that was open in another program.
        let _ = library.clear_removed();
        let mut list = vec![];
        for work in library.works()? {
            let mut line = work_json(library, &work, lang)?;
            line["follow"] = sites.take(&work.site, &work.id);
            list.push(line);
        }
        Ok((list, sites))
    });
    let (list, sites) = list.await?;
    let mut answer = sites.rest();
    answer["works"] = list.into();
    Ok(json_answer(answer))
}

async fn download_book(State(shared): State<Arc<Shared>>, of: Of) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    with_library(shared, move |library| {
        let work = known(library, &site, &id)?;
        let Some((state, epub)) = library.read_book(&work)? else {
            return Err(Problem::no_book());
        };
        let kind = HeaderValue::from_static("application/epub+zip");
        let headers = [
            (header::CONTENT_TYPE, kind),
            (header::CONTENT_DISPOSITION, names::attachment(&work)),
        ];
        let mut answer = (headers, epub).into_response();
        // An outdated book lacks what is new: its download settles nothing.
        if matches!(state, BookState::Ready | BookState::Waiting(_)) {
            answer.headers_mut().insert(STATE, to_ms(work.saved).into());
        }
        Ok(answer)
    })
    .await
}

/// The caller has the whole book. The server cannot know this itself: an
/// answer that was sent may still get lost.
async fn downloaded(
    State(shared): State<Arc<Shared>>,
    of: Of,
    query: RawQuery,
    headers: HeaderMap,
) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    let lang = language(query.0.as_deref(), &headers);
    let state = parameter(query.0.as_deref(), "state").and_then(|s| s.parse().ok());
    let state = state.ok_or_else(|| {
        Problem::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "Не указано, какая книга скачана.",
            "It is not said which book was downloaded.",
        )
    })?;
    let key = (site.clone(), id.clone());
    let change = with_library(shared.clone(), move |library| {
        known(library, &site, &id)?;
        Ok(library.downloaded(&site, &id, from_ms(state))?)
    });
    change.await?;
    work_answer(shared, key, lang).await
}

async fn build(
    State(shared): State<Arc<Shared>>,
    of: Of,
    query: RawQuery,
    headers: HeaderMap,
) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    let lang = language(query.0.as_deref(), &headers);
    let key = (site.clone(), id.clone());
    let change = with_library(shared.clone(), move |library| {
        known(library, &site, &id)?;
        Ok(library.build_book(&site, &id, lang)?)
    });
    change.await?;
    work_answer(shared, key, lang).await
}

async fn add_file(
    State(shared): State<Arc<Shared>>,
    query: RawQuery,
    headers: HeaderMap,
    body: Body,
) -> Answer {
    let lang = language(query.0.as_deref(), &headers);
    // First the body: an answer before its end can break the connection.
    let data = whole(body, download::SIZE_LIMIT).await?;
    let wishes = Wishes::read(query.0.as_deref())?;
    let read = blocking(move || download::read(&data).map_err(Problem::from)).await?;
    let key = (read.work.site.clone(), read.work.id.clone());
    let answer = with_library(shared.clone(), move |library| {
        add::add(library, read, &wishes, lang, SystemTime::now())
    });
    let mut answer = answer.await?;
    answer["work"]["follow"] = following::of(shared, key, lang).await?;
    Ok(json_answer(answer))
}

/// `{"work": WORK}` as it is now.
pub async fn work_answer(shared: Arc<Shared>, key: (String, String), lang: Lang) -> Answer {
    let (site, id) = key.clone();
    let work = with_library(shared.clone(), move |library| {
        let work = known(library, &site, &id)?;
        work_json(library, &work, lang)
    });
    let mut work = work.await?;
    work["follow"] = following::of(shared, key, lang).await?;
    Ok(json_answer(json!({ "work": work })))
}

/// Work that takes a while, away from the thread that answers.
pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Problem> + Send + 'static,
) -> Result<T, Problem> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|_| Err(Problem::internal()))
}

pub async fn with_library<T: Send + 'static>(
    shared: Arc<Shared>,
    work: impl FnOnce(&mut Library) -> Result<T, Problem> + Send + 'static,
) -> Result<T, Problem> {
    blocking(move || {
        // After a panic the library is sound: its changes are transactions.
        let library = shared.library.lock();
        work(&mut library.unwrap_or_else(PoisonError::into_inner))
    })
    .await
}

pub fn known(library: &Library, site: &str, id: &str) -> Result<Listed, Problem> {
    library.listed_work(site, id)?.ok_or_else(|| {
        Problem::new(
            StatusCode::NOT_FOUND,
            "no_work",
            "Такой работы в BookWeave нет.",
            "BookWeave has no such work.",
        )
    })
}

/// A work as the list shows it, without "follow": that locks the library.
pub fn work_json(library: &Library, work: &Listed, lang: Lang) -> Result<Value, Problem> {
    let (state, message) = match library.book_state(work) {
        Ok(BookState::Ready) => ("ready", None),
        Ok(BookState::Outdated) => ("outdated", None),
        Ok(BookState::Missing) => ("missing", None),
        Ok(BookState::Waiting(reason)) => {
            let reason = reason.message(lang);
            let text = match lang {
                Lang::Ru => format!("Новая книга готова, но прежняя, видимо, открыта в другой программе. Закройте её. {reason}"),
                Lang::En => format!("The new book is ready, but the old one seems to be open in another program. Close it there. {reason}"),
            };
            ("waiting", Some(text))
        }
        // One bad book must not hide the other works.
        Err(e) => ("unreadable", Some(e.message(lang))),
    };
    let mut book = json!({ "state": state });
    if let Some(message) = message {
        book["message"] = message.into();
    }
    let file = library.saved_file(&work.site, &work.id)?;
    let file = file.map(|path| if path.is_file() { "there" } else { "gone" });
    Ok(json!({
        "site": work.site,
        "id": work.id,
        "title": work.title,
        "authors": work.authors,
        "status": status_name(work.status),
        "updated": work.updated,
        "chapters": work.chapters,
        "removed_chapters": work.removed,
        "saved": timestamp(work.saved),
        "news": news_json(&work.news),
        "cover": covers::cover_json(&work.cover),
        "pictures": covers::pictures_json(&work.pictures),
        "book": book,
        "file": file,
    }))
}

fn news_json(news: &News) -> Value {
    let places = |list: &[Place]| -> Value {
        let place = |p: &Place| json!({ "number": p.number, "title": p.title });
        list.iter().map(place).collect()
    };
    json!({
        "added": places(&news.added),
        "corrected": places(&news.corrected),
        "removed": places(&news.removed),
        "returned": places(&news.returned),
    })
}

pub fn json_answer(value: Value) -> Response {
    let headers = [(header::CONTENT_TYPE, "application/json")];
    (headers, value.to_string()).into_response()
}
