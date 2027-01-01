//! Who may call the server, and the parts that all answers share.
//!
//! The server listens only on this computer, but the browser there also runs
//! the pages of other sites, and other users may have programs there. So
//! every request needs
//!
//! - our address in `Host`. A foreign name that was made to point to this
//!   computer (DNS rebinding) is refused;
//! - no sign of a foreign page in `Origin` and `Sec-Fetch-Site`. Another port
//!   of this computer is foreign too, although cookies do not tell ports apart;
//! - the token: from programs as `Authorization: Bearer`, from our pages a
//!   cookie in its place. The address BookWeave prints holds the token once,
//!   and `/` answers with the cookie, which no script can read and foreign sites cannot send.
//!
//! With the cookie a change also needs our `Origin`, which every browser sends.

use super::body::discard;
use super::problem::Problem;
use super::{page, Shared};
use crate::book::Lang;
use axum::extract::{Request, State};
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

pub async fn guard(State(shared): State<Arc<Shared>>, request: Request, next: Next) -> Response {
    let lang = language(request.uri().query(), request.headers());
    // Somebody opened the page itself, perhaps with an address from before the
    // last start: plain words instead of JSON.
    let person = request.uri().path() == "/" && one(request.headers(), "accept").is_ok_and(html);
    let mut answer = match admit(&shared, &request) {
        Err(problem) => {
            discard(request.into_body()).await;
            problem.into_response()
        }
        Ok(Entry::Open) => next.run(request).await,
        Ok(Entry::Cookie) => {
            let cookie = format!(
                "{}={}; Path=/; HttpOnly; SameSite=Strict",
                cookie_name(&shared.host),
                shared.cookie
            );
            let headers = [(header::LOCATION, "/"), (header::SET_COOKIE, &cookie)];
            (StatusCode::SEE_OTHER, headers).into_response()
        }
    };
    if let Some(problem) = answer.extensions_mut().remove::<Problem>() {
        answer = if person {
            let message = format!("{}\n", problem.message(lang));
            (problem.status, message).into_response()
        } else {
            let headers = [(header::CONTENT_TYPE, "application/json")];
            (problem.status, headers, problem.body(lang).to_string()).into_response()
        };
    }
    let page = answer.extensions_mut().remove::<page::Page>();
    let policy = page.map_or("default-src 'none'; frame-ancestors 'none'", |_| {
        page::POLICY
    });
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "same-origin"),
        // Only the page itself needs more, see `page.rs`.
        (header::CONTENT_SECURITY_POLICY, policy),
    ] {
        let headers = answer.headers_mut();
        headers.insert(name, HeaderValue::from_static(value));
    }
    answer
}

fn html(accept: Option<&str>) -> bool {
    accept.is_some_and(|a| a.contains("text/html"))
}

enum Entry {
    Open,
    /// The address with the token was opened: leave a cookie, and take the
    /// token out of the address.
    Cookie,
}

fn admit(shared: &Shared, request: &Request) -> Result<Entry, Problem> {
    let foreign = || {
        Problem::new(
            StatusCode::FORBIDDEN,
            "foreign",
            "Запрос пришёл с чужой страницы или по чужому адресу.",
            "The request came from a foreign page or to a foreign address.",
        )
    };
    let headers = request.headers();
    if one(headers, "host")? != Some(&shared.host) {
        return Err(foreign());
    }
    let origin = one(headers, "origin")?;
    if origin.is_some_and(|o| o.strip_prefix("http://") != Some(&shared.host)) {
        return Err(foreign());
    }
    // "none": typed in or opened from outside the browser.
    if !matches!(
        one(headers, "sec-fetch-site")?,
        None | Some("same-origin" | "none")
    ) {
        return Err(foreign());
    }

    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    let good = |token: &str| same(token, &shared.token);
    if let Some(value) = one(headers, "authorization")? {
        if value.strip_prefix("Bearer ").is_some_and(good) {
            return Ok(Entry::Open);
        }
    } else if reads
        && request.uri().path() == "/"
        && parameter(request.uri().query(), "token").is_some_and(|t| good(&t))
    {
        return Ok(Entry::Cookie);
    } else if cookies(headers, &cookie_name(&shared.host)).any(|c| same(c, &shared.cookie)) {
        if !reads && origin.is_none() {
            return Err(foreign());
        }
        return Ok(Entry::Open);
    }
    // Only without the icon is there an address to be seen.
    let (ru, en) = match shared.desktop.get() {
        Some(_) => (
            "Нет доступа. Закройте эту страницу и откройте BookWeave ещё раз: как любое приложение или через его значок.",
            "No access. Close this page and open BookWeave again, like any application or with its icon.",
        ),
        None => (
            "Нет доступа. Откройте адрес, который BookWeave показал при последнем запуске.",
            "No access. Open the address BookWeave showed when it was last started.",
        ),
    };
    Err(Problem::new(StatusCode::UNAUTHORIZED, "no_access", ru, en))
}

/// The only value of a header. Two of them, or one that is not ASCII, come
/// from no honest program.
fn one<'a>(headers: &'a HeaderMap, name: &str) -> Result<Option<&'a str>, Problem> {
    let mut values = headers.get_all(name).iter();
    let odd = || {
        Problem::new(
            StatusCode::BAD_REQUEST,
            "bad_request",
            format!("Непонятный заголовок запроса: {name}"),
            format!("A header of the request makes no sense: {name}"),
        )
    };
    match (values.next(), values.next()) {
        (None, _) => Ok(None),
        (Some(value), None) => value.to_str().map(Some).map_err(|_| odd()),
        _ => Err(odd()),
    }
}

/// Takes the same time wherever the difference is.
fn same(a: &str, b: &str) -> bool {
    let differs = |d, (x, y): (u8, u8)| d | (x ^ y);
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, differs) == 0
}

/// With the port: a second BookWeave with another folder has its own.
fn cookie_name(host: &str) -> String {
    let port = host.rsplit(':').next().unwrap_or_default();
    format!("bookweave-{port}")
}

fn cookies<'a>(headers: &'a HeaderMap, name: &'a str) -> impl Iterator<Item = &'a str> {
    let lines = headers.get_all(header::COOKIE).iter();
    let pairs = lines
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'));
    pairs.filter_map(move |pair| {
        let (n, value) = pair.trim().split_once('=')?;
        (n == name).then_some(value)
    })
}

/// The first value of a name in the query.
pub fn parameter(query: Option<&str>, name: &str) -> Option<String> {
    let mut pairs = url::form_urlencoded::parse(query?.as_bytes());
    pairs.find(|(n, _)| n == name).map(|(_, v)| v.into_owned())
}

/// `lang` in the query, else what the browser prefers, else English.
pub fn language(query: Option<&str>, headers: &HeaderMap) -> Lang {
    let known = |tag: &str| match tag.trim().split('-').next() {
        Some(l) if l.eq_ignore_ascii_case("ru") => Some(Lang::Ru),
        Some(l) if l.eq_ignore_ascii_case("en") => Some(Lang::En),
        _ => None,
    };
    if let Some(lang) = parameter(query, "lang").and_then(|l| known(&l)) {
        return lang;
    }
    let accepted = headers.get(header::ACCEPT_LANGUAGE);
    let accepted = accepted.and_then(|v| v.to_str().ok()).unwrap_or_default();
    let mut best = (0.0, Lang::En);
    for item in accepted.split(',') {
        let mut parts = item.split(';');
        let lang = parts.next().and_then(known);
        let weight = parts.find_map(|p| p.trim().strip_prefix("q=")?.parse::<f32>().ok());
        let weight = weight.unwrap_or(1.0);
        if let Some(lang) = lang.filter(|_| weight > best.0) {
            best = (weight, lang);
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_of_a_request() {
        let of = |query: Option<&str>, accepted: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_static(accepted));
            language(query, &headers)
        };
        assert_eq!(of(None, ""), Lang::En);
        assert_eq!(of(None, "de, ru-RU;q=0.8, en;q=0.7"), Lang::Ru);
        assert_eq!(of(None, "ru;q=0.5, en-GB"), Lang::En);
        assert_eq!(of(Some("a=b&lang=ru"), "en"), Lang::Ru);
        assert_eq!(of(Some("lang=xx"), "ru"), Lang::Ru);
    }

    #[test]
    fn tokens_are_compared_whole() {
        assert!(same("ab", "ab"));
        assert!(!same("ab", "ac"));
        assert!(!same("ab", "a"));
        assert!(!same("", "a"));
    }
}
