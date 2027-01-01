//! Loading a file from the internet. Each request says what program asks and
//! that it wants a picture, and nothing else: no cookies, no page it is for.

use super::address::{allowed, of_page, NotOutside, Outside};
use super::{Trouble, Web};
use crate::sites::user_agent;
use std::io::Read;
use std::time::{Duration, Instant};
use ureq::config::Config;
use ureq::http::Response;
use ureq::unversioned::resolver::Resolver;
use ureq::unversioned::transport::DefaultConnector;
use ureq::{Agent, Body};
use url::Url;

/// A photo of a good camera stays below it.
pub const SIZE: u64 = 20 << 20;
/// For one picture, with its redirects.
const TIME: Duration = Duration::from_secs(90);
const REDIRECTS: usize = 5;
/// The longest wait a site can ask for.
const LONGEST: u64 = 7 * 24 * 60 * 60;

pub struct Internet(());

impl Internet {
    pub fn new() -> Self {
        Self(())
    }
}
impl Default for Internet {
    fn default() -> Self {
        Self::new()
    }
}

impl Web for Internet {
    fn load(&self, address: &str) -> Result<Vec<u8>, Trouble> {
        let url =
            of_page(address).ok_or_else(|| Trouble::lasting("an address that is not asked"))?;
        if ureq::Proxy::try_from_env().is_some() {
            // The proxy looks up the names, and nobody could see where they
            // lead. To go past it is not what the user has set.
            return Err(Trouble::passing("a proxy is set"));
        }
        follow(url, allowed, SIZE, TIME, |url, left| {
            ask(url, config(left, true), Outside::default())
        })
    }
}

pub fn config(time: Duration, https: bool) -> Config {
    Agent::config_builder()
        .user_agent(user_agent())
        .accept("image/jpeg, image/png, image/webp, image/gif")
        .https_only(https)
        .proxy(None)
        // Followed by hand, to look at each address first.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(time))
        .build()
}

/// One request, with a client of its own: no connection is kept for the next.
pub fn ask(url: &Url, config: Config, names: impl Resolver) -> Result<Response<Body>, ureq::Error> {
    Agent::with_parts(config, DefaultConnector::default(), names)
        .get(url.as_str())
        .call()
}

pub fn follow(
    mut url: Url,
    allowed: fn(&Url) -> bool,
    size: u64,
    time: Duration,
    ask: impl Fn(&Url, Duration) -> Result<Response<Body>, ureq::Error>,
) -> Result<Vec<u8>, Trouble> {
    let end = Instant::now() + time;
    for _ in 0..=REDIRECTS {
        if !allowed(&url) {
            return Err(Trouble::lasting(
                "a redirect to an address that is not asked",
            ));
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Trouble::passing("it took too long"));
        }
        let answer = ask(&url, left).map_err(trouble)?;
        let header = |name| answer.headers().get(name).and_then(|v| v.to_str().ok());
        let status = answer.status().as_u16();
        match status {
            200 => return body(answer, size),
            301 | 302 | 303 | 307 | 308 => {
                let to = header("location").and_then(|to| url.join(to).ok());
                url = to.ok_or_else(|| Trouble::lasting("a redirect without an address"))?;
            }
            408 | 425 | 429 | 500..=599 => {
                let wait = header("retry-after").and_then(|v| v.trim().parse().ok());
                let wait: u64 = wait.unwrap_or(0);
                return Err(Trouble {
                    why: format!("HTTP {status}"),
                    again: Some(Duration::from_secs(wait.min(LONGEST))),
                    busy: matches!(status, 429 | 503),
                    useless: false,
                });
            }
            _ => return Err(Trouble::lasting(&format!("HTTP {status}"))),
        }
    }
    Err(Trouble::lasting("too many redirects"))
}

/// The limit counts what was unpacked, not what was sent.
fn body(answer: Response<Body>, size: u64) -> Result<Vec<u8>, Trouble> {
    let mut data = vec![];
    let mut from = answer.into_body().into_reader().take(size + 1);
    from.read_to_end(&mut data)
        .map_err(|_| Trouble::passing("the answer broke off"))?;
    if data.len() as u64 > size {
        return Err(Trouble::useless("too large"));
    }
    Ok(data)
}

fn trouble(error: ureq::Error) -> Trouble {
    match error {
        ureq::Error::Other(e) if e.is::<NotOutside>() => Trouble::lasting(&e.to_string()),
        ureq::Error::Timeout(_) => Trouble::passing("it took too long"),
        // Not connected, an unknown name, a certificate that has expired.
        _ => Trouble::passing("no connection"),
    }
}
