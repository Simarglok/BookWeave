//! The calls about the cover of a book: what the reader can choose from, how
//! each looks, and the choice. The pictures themselves are loaded in the
//! background (`src/pictures/loader.rs`); no call waits for them.

use super::api::{json_answer, known, with_library, work_answer, Answer, Of};
use super::guard::{language, parameter};
use super::problem::Problem;
use super::Shared;
use crate::book;
use crate::store::{CoverState, Illustrated, Offer};
use crate::work::Work;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::SystemTime;

/// What the drawn cover is called in place of the number of a picture.
const DRAWN: &str = "drawn";

pub fn routes() -> Router<Arc<Shared>> {
    Router::new()
        .route("/api/covers/asked", post(asked))
        .route("/api/works/{site}/{id}/covers", get(list).post(choose))
        .route("/api/works/{site}/{id}/covers/seen", post(seen))
        .route("/api/works/{site}/{id}/covers/{cover}", get(picture))
}

/// "cover" of a work in the list.
pub fn cover_json(cover: &CoverState) -> Value {
    let offer = match cover.offer {
        Offer::Nothing => None,
        Offer::Ask => Some("ask"),
        Offer::New => Some("new"),
        Offer::There => Some("there"),
    };
    json!({ "offer": offer, "loading": cover.loading, "changed": cover.changed })
}

/// "pictures" of a work in the list: those of its text.
pub fn pictures_json(pictures: &Illustrated) -> Value {
    json!({
        "loading": pictures.loading,
        "missing": pictures.missing,
        "left_out": pictures.left_out,
        "changed": pictures.changed,
    })
}

fn no_cover() -> Problem {
    Problem::new(
        StatusCode::NOT_FOUND,
        "no_cover",
        "Такой обложки у этой работы больше нет. Откройте выбор ещё раз.",
        "This work does not have such a cover any more. Open the choice again.",
    )
}

/// The number of a picture, or None for the drawn cover.
fn cover(name: &str) -> Result<Option<i64>, Problem> {
    match name {
        DRAWN => Ok(None),
        key => key.parse().map(Some).map_err(|_| no_cover()),
    }
}

async fn list(State(shared): State<Arc<Shared>>, of: Of) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    with_library(shared, move |library| {
        let work = known(library, &site, &id)?;
        let covers = library.covers(&site, &id)?.ok_or_else(no_cover)?;
        let pictures = covers.pictures.iter();
        let pictures = pictures.map(|p| json!({ "key": p.key, "about": p.about, "new": p.new }));
        Ok(json_answer(json!({
            "title": work.title,
            "chosen": covers.chosen,
            "bare": covers.bare,
            "pictures": pictures.collect::<Vec<_>>(),
        })))
    })
    .await
}

/// The cover as it is, or would be, in the book.
async fn picture(
    State(shared): State<Arc<Shared>>,
    of: Result<Path<(String, String, String)>, PathRejection>,
) -> Answer {
    let Path((site, id, name)) = of.map_err(|_| Problem::not_found())?;
    let key = cover(&name)?;
    let read = with_library(shared, move |library| {
        let listed = known(library, &site, &id)?;
        let picture = match key {
            None => None,
            Some(key) => Some(library.picture(&site, &id, key)?.ok_or_else(no_cover)?),
        };
        Ok((listed, picture))
    });
    let (listed, picture) = read.await?;
    // The library is free while it is drawn.
    super::api::blocking(move || {
        let work = Work {
            site: listed.site,
            id: listed.id,
            title: listed.title,
            authors: listed.authors,
            ..Work::default()
        };
        let file = book::cover(&work, picture.as_deref()).ok_or_else(no_cover)?;
        let kind = match key {
            None => "image/png",
            Some(_) => "image/jpeg",
        };
        Ok(([(header::CONTENT_TYPE, kind)], file).into_response())
    })
    .await
}

/// Keeps the choice and builds the book with it.
async fn choose(
    State(shared): State<Arc<Shared>>,
    of: Of,
    query: RawQuery,
    headers: HeaderMap,
) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    let lang = language(query.0.as_deref(), &headers);
    let name = parameter(query.0.as_deref(), "cover").unwrap_or_default();
    let key = cover(&name)?;
    let of = (site.clone(), id.clone());
    let change = with_library(shared.clone(), move |library| {
        let before = known(library, &site, &id)?.saved;
        if !library.choose_cover(&site, &id, key, SystemTime::now())? {
            return Err(no_cover());
        }
        if known(library, &site, &id)?.saved != before {
            library.build_book(&site, &id, lang)?;
        }
        Ok(())
    });
    change.await?;
    work_answer(shared, of, lang).await
}

/// The pictures are named: one may have come since the list was asked for.
async fn seen(State(shared): State<Arc<Shared>>, of: Of, query: RawQuery) -> Answer {
    let Path((site, id)) = of.map_err(|_| Problem::not_found())?;
    let query = query.0.unwrap_or_default();
    let pairs = url::form_urlencoded::parse(query.as_bytes()).filter(|(name, _)| name == "cover");
    let keys: Vec<i64> = pairs.filter_map(|(_, key)| key.parse().ok()).collect();
    with_library(shared, move |library| {
        Ok(library.saw_covers(&site, &id, &keys)?)
    })
    .await?;
    Ok(json_answer(json!({})))
}

async fn asked(State(shared): State<Arc<Shared>>) -> Answer {
    with_library(shared, |library| Ok(library.asked_about_covers()?)).await?;
    Ok(json_answer(json!({})))
}
