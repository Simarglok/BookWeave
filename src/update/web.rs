//! Asking GitHub. Each request carries the program's name and version and
//! nothing else, and there are only two kinds: the list of releases, and the
//! files of one release after the user has pressed the button.

use super::release::Release;
use std::io::Read;
use std::time::Duration;
use ureq::Agent;
use url::Url;

#[cfg(not(feature = "update-test"))]
const LIST: &str = "https://api.github.com/repos/Simarglok/BookWeave/releases?per_page=30";
#[cfg(not(feature = "update-test"))]
pub const DOWNLOADS: &str = "https://github.com/Simarglok/BookWeave/releases/download";

// `tools/update_check.py` stands in for GitHub here. Only the program it builds
// for itself has these addresses. No setting leads the published one anywhere
// else, and `tools/package.py` looks that it is so.
#[cfg(feature = "update-test")]
const LIST: &str = "http://127.0.0.1:27499/list";
#[cfg(feature = "update-test")]
pub const DOWNLOADS: &str = "http://127.0.0.1:27499/download";

const LIST_LIMIT: u64 = 8 << 20;
const SUM_LIMIT: u64 = 1 << 10;
/// Today's packages have about a twentieth of it.
const PACKAGE_LIMIT: u64 = 300 << 20;
/// GitHub needs one.
const REDIRECTS: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Trouble {
    /// Nobody was reached: the computer is not connected.
    Unreachable,
    /// An answer that is of no use, or that broke off.
    Answer(String),
    Cancelled,
}

/// Called with the bytes that have arrived. False: stop.
pub type Seen<'a> = &'a mut dyn FnMut(u64) -> bool;

/// GitHub, or an invented one in tests.
pub trait Web: Send + Sync {
    fn list(&self) -> Result<Vec<u8>, Trouble>;
    fn sums(&self, release: &Release) -> Result<Vec<u8>, Trouble>;
    fn package(&self, release: &Release, seen: Seen) -> Result<Vec<u8>, Trouble>;
}

pub struct GitHub {
    short: Agent,
    long: Agent,
}

impl GitHub {
    /// As for the sites, a proxy the user has set for the computer is used.
    pub fn new() -> Self {
        let agent = |limit| -> Agent {
            Agent::config_builder()
                .user_agent(format!("BookWeave/{}", env!("CARGO_PKG_VERSION")))
                .https_only(cfg!(not(feature = "update-test")))
                // Followed here by hand, to look at each address first.
                .max_redirects(0)
                .max_redirects_will_error(false)
                .http_status_as_error(false)
                .timeout_connect(Some(Duration::from_secs(30)))
                .timeout_per_read(Some(Duration::from_secs(60)))
                .timeout_global(Some(limit))
                .build()
                .into()
        };
        Self {
            short: agent(Duration::from_secs(60)),
            long: agent(Duration::from_secs(60 * 60)),
        }
    }

    fn file(
        &self,
        agent: &Agent,
        address: &str,
        limit: u64,
        seen: Seen,
    ) -> Result<Vec<u8>, Trouble> {
        let wrong = |why: &str| Trouble::Answer(why.into());
        let mut url = Url::parse(address).map_err(|_| wrong("address"))?;
        for _ in 0..=REDIRECTS {
            if !allowed(&url) {
                return Err(wrong("a foreign address"));
            }
            let answer = agent.get(url.as_str()).call().map_err(trouble)?;
            if !answer.status().is_redirection() {
                return body(answer, limit, seen);
            }
            let to = answer
                .headers()
                .get("location")
                .and_then(|to| to.to_str().ok());
            let to = to.and_then(|to| url.join(to).ok());
            url = to.ok_or_else(|| wrong("a redirect without an address"))?;
        }
        Err(wrong("too many redirects"))
    }
}

#[cfg(not(feature = "update-test"))]
use super::release::of_github as allowed;
#[cfg(feature = "update-test")]
fn allowed(url: &Url) -> bool {
    url.as_str().starts_with("http://127.0.0.1:27499/") || super::release::of_github(url)
}

impl Web for GitHub {
    fn list(&self) -> Result<Vec<u8>, Trouble> {
        // GitHub answers this one itself. A redirect is no list.
        let answer = self.short.get(LIST).call().map_err(trouble)?;
        body(answer, LIST_LIMIT, &mut |_| true)
    }
    fn sums(&self, release: &Release) -> Result<Vec<u8>, Trouble> {
        self.file(&self.short, &release.sums(), SUM_LIMIT, &mut |_| true)
    }
    fn package(&self, release: &Release, seen: Seen) -> Result<Vec<u8>, Trouble> {
        self.file(&self.long, &release.package(), PACKAGE_LIMIT, seen)
    }
}

fn body(
    answer: ureq::http::Response<ureq::Body>,
    limit: u64,
    seen: Seen,
) -> Result<Vec<u8>, Trouble> {
    if answer.status().as_u16() != 200 {
        return Err(Trouble::Answer(format!(
            "HTTP {}",
            answer.status().as_u16()
        )));
    }
    read(answer.into_body().into_reader(), limit, seen)
}

fn read(mut from: impl Read, limit: u64, seen: Seen) -> Result<Vec<u8>, Trouble> {
    let mut data = vec![];
    let mut part = vec![0; 1 << 16];
    loop {
        let size = match from.read(&mut part) {
            Ok(0) => return Ok(data),
            Ok(size) => size,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(Trouble::Answer(e.to_string())),
        };
        data.extend_from_slice(&part[..size]);
        if data.len() as u64 > limit {
            return Err(Trouble::Answer("too large".into()));
        }
        if !seen(data.len() as u64) {
            return Err(Trouble::Cancelled);
        }
    }
}

fn trouble(error: ureq::Error) -> Trouble {
    use ureq::{Error, Timeout};
    match error {
        Error::HostNotFound
        | Error::ConnectionFailed
        | Error::Io(_)
        | Error::Timeout(Timeout::Connect | Timeout::Resolve) => Trouble::Unreachable,
        other => Trouble::Answer(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_client_says_only_who_it_is() {
        let github = GitHub::new();
        for agent in [&github.short, &github.long] {
            let config = agent.config();
            assert!(config.https_only());
            assert_eq!(config.max_redirects(), 0);
            let name = format!("BookWeave/{}", env!("CARGO_PKG_VERSION"));
            assert_eq!(
                format!("{:?}", config.user_agent()),
                format!("Provided({name:?})")
            );
        }
        assert!(LIST.starts_with("https://api.github.com/repos/Simarglok/BookWeave/releases"));
        assert!(allowed(
            &Url::parse(&format!("{DOWNLOADS}/v1/a.zip")).unwrap()
        ));
    }

    #[test]
    fn a_download_has_a_limit_and_can_be_stopped() {
        let data = vec![7; 200_000];
        assert_eq!(read(&data[..], 200_000, &mut |_| true).unwrap(), data);
        let large = read(&data[..], 199_999, &mut |_| true);
        assert_eq!(large, Err(Trouble::Answer("too large".into())));
        let stopped = read(&data[..], 200_000, &mut |seen| seen < 100_000);
        assert_eq!(stopped, Err(Trouble::Cancelled));
    }
}
