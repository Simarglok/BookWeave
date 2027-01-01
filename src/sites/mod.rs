//! Loading pages from sites.
//!
//! Everything goes through the [`Queue`] of the site: it keeps the pace, waits after a refusal and
//! opens only addresses the site's description allows. The HTTP client is private to this module, so
//! that no other code can load a page past the queue. The queue knows no site; each site gives a
//! [`Site`], see [`ao3::SITE`].

pub mod ao3;
mod queue;
mod rules;
mod saved;
mod transport;

use std::fmt;
use std::time::Duration;

#[cfg(test)]
pub(crate) use queue::by_hand;
pub use queue::{Order, Queue, Reply, State};
pub use rules::NotAllowed;
pub use saved::{FileStore, Saved, Store};
pub use transport::{user_agent, Failure};
pub use url::Url;

/// What the queue has to know about a site. Not a setting of the user.
pub struct Site {
    /// Short name, also the site's part of a work's key.
    pub key: &'static str,
    /// The only hosts that are asked, written exactly.
    pub hosts: &'static [&'static str],
    /// `Disallow` lines of the site's `robots.txt`, with its `*` and `$`.
    pub closed: &'static [&'static str],
    /// `Allow` lines. As in `robots.txt`, the longer line wins.
    pub open: &'static [&'static str],
    pub pace: Pace,
    /// Do status and headers show that the site's protection refused? The text may be incomplete. The
    /// queue handles 429 and 503 on its own.
    pub blocked: fn(&Answer) -> bool,
    /// Is this complete answer a page of the protection instead of the site's?
    pub foreign: fn(&Answer) -> bool,
}

/// Whether the host belongs to a site that BookWeave asks, or will ask, only
/// through its queue.
pub fn is_site(host: &str) -> bool {
    const SITES: [&str; 5] = [
        "archiveofourown.org",
        "archiveofourown.com",
        "archiveofourown.net",
        "ao3.org",
        "ficbook.net",
    ];
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    SITES.iter().any(|site| {
        let rest = host.strip_suffix(site);
        rest.is_some_and(|r| r.is_empty() || r.ends_with('.'))
    })
}

/// How carefully a site is asked.
pub struct Pace {
    /// From the end of one request to the next.
    pub pause: Duration,
    /// Up to this much is added to the pause at random.
    pub extra: Duration,
    /// Requests in one day (UTC).
    pub per_day: u32,
    /// For the whole answer.
    pub time_limit: Duration,
    /// In bytes, after decompression.
    pub size_limit: u64,
    /// Waiting time after the first, second, ... refusal in a row; the last one repeats. The first is
    /// also the least after a `Retry-After`.
    pub waits: &'static [Duration],
    /// Give up when refusals have gone on for this long.
    pub give_up_after: Duration,
}

/// A page to load. A type of its own, so that a request can carry more later.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    url: Url,
}

impl Request {
    pub fn new(mut url: Url) -> Self {
        url.set_fragment(None);
        Self { url }
    }

    pub fn parse(address: &str) -> Result<Self, NotAllowed> {
        Url::parse(address)
            .map(Self::new)
            .map_err(|_| NotAllowed::Address)
    }

    pub fn url(&self) -> &Url {
        &self.url
    }
}

/// An answer of the site that is not a refusal. It can still be a 404 or a 500.
pub struct Answer {
    /// The address that was asked.
    pub url: Url,
    pub status: u16,
    /// Names in lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Where the site sends the caller. The queue does not go there: whoever wants to makes a new
    /// request, which is checked and paced like any other.
    pub fn redirect(&self) -> Option<Url> {
        if !matches!(self.status, 301 | 302 | 303 | 307 | 308) {
            return None;
        }
        self.url.join(self.header("location")?).ok()
    }
}

/// Without headers, text and redirect target: they can hold private data and do not belong in a log.
impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Answer({}, {} bytes)", self.status, self.body.len())
    }
}
