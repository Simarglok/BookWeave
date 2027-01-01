//! The page of BookWeave: the files of `web/`, held in the program itself.

use super::Shared;
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

/// What the page may do: use its own files and call this server. No script or
/// style inside the page, nothing from elsewhere, and browsers that know
/// Trusted Types let no text become HTML.
pub const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
    img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; \
    frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types 'none'";

/// Marks the answer that gets [`POLICY`].
#[derive(Clone)]
pub struct Page;

pub fn routes() -> Router<Arc<Shared>> {
    let file = |kind: &'static str, text: &'static str| {
        get(async move || -> Response { ([(header::CONTENT_TYPE, kind)], text).into_response() })
    };
    let script = "text/javascript; charset=utf-8";
    Router::new()
        .route("/", get(page))
        .route(
            "/app.css",
            file("text/css; charset=utf-8", include_str!("../../web/app.css")),
        )
        .route("/app.js", file(script, include_str!("../../web/app.js")))
        .route("/help.js", file(script, include_str!("../../web/help.js")))
        .route(
            "/help-texts.js",
            file(script, include_str!("../../web/help-texts.js")),
        )
        .route("/news.js", file(script, include_str!("../../web/news.js")))
        .route(
            "/questions.js",
            file(script, include_str!("../../web/questions.js")),
        )
        .route(
            "/texts.js",
            file(script, include_str!("../../web/texts.js")),
        )
        .route(
            "/update.js",
            file(script, include_str!("../../web/update.js")),
        )
        .route(
            "/icon.svg",
            file("image/svg+xml", include_str!("../../web/icon.svg")),
        )
}

/// Tells the page whether BookWeave shows an address, for its message when
/// nobody answers any more.
async fn page(State(shared): State<Arc<Shared>>) -> Response {
    let mut text = include_str!("../../web/index.html").to_string();
    if shared.desktop.get().is_none() {
        text = text.replacen("<html ", "<html data-address ", 1);
    }
    let headers = [(header::CONTENT_TYPE, "text/html; charset=utf-8")];
    let mut answer = (headers, text).into_response();
    answer.extensions_mut().insert(Page);
    answer
}
