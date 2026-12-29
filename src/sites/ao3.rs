//! Archive of Our Own: how it may be asked.
//!
//! Terms and `robots.txt` were read on 27 December 2026. Programs may read for private,
//! non-commercial use; `/downloads/` and the filtered lists of works are closed. Details and reasons
//! for the numbers: `docs/sites/ao3.md`.

pub mod address;
pub mod answer;
pub mod download;
mod email;
pub mod page;
pub(crate) mod tree;

use super::{Answer, Pace, Site};
use std::time::Duration;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;

pub const SITE: Site = Site {
    key: "ao3",
    hosts: &["archiveofourown.org"],
    closed: &[
        "/works?",
        "/autocomplete/",
        "/downloads/",
        "/external_works/",
        "/bookmarks/search?",
        "/people/search?",
        "/tags/search?",
        "/works/search?",
    ],
    open: &[],
    pace: Pace {
        pause: Duration::from_secs(MINUTE),
        extra: Duration::from_secs(30),
        per_day: 100,
        time_limit: Duration::from_secs(3 * MINUTE),
        size_limit: 50 * 1024 * 1024,
        waits: &[
            Duration::from_secs(15 * MINUTE),
            Duration::from_secs(HOUR),
            Duration::from_secs(4 * HOUR),
            Duration::from_secs(12 * HOUR),
            Duration::from_secs(24 * HOUR),
        ],
        give_up_after: Duration::from_secs(7 * 24 * HOUR),
    },
    blocked,
    foreign,
};

/// A block, or Cloudflare's check for people.
fn blocked(answer: &Answer) -> bool {
    answer.status == 403 || answer.header("cf-mitigated").is_some()
}

/// A page that is not AO3's.
///
/// Every page of AO3 has one of the marks below (read in otwarchive, not seen on the site). One is
/// enough, so that a small change of the site is not taken for a refusal.
fn foreign(answer: &Answer) -> bool {
    const MARKS: [&[u8]; 4] = [b"logged-out", b"logged-in", b"id=\"outer\"", b"id=\"main\""];
    let html = answer.header("content-type").is_none_or(|kind| {
        kind.trim_start()
            .to_ascii_lowercase()
            .starts_with("text/html")
    });
    answer.status == 200
        && html
        && !MARKS
            .iter()
            .any(|mark| answer.body.windows(mark.len()).any(|part| part == *mark))
}

#[cfg(test)]
mod tests {
    use super::super::{rules::check, NotAllowed, Url};
    use super::*;

    fn allowed(address: &str) -> Result<(), NotAllowed> {
        check(&SITE, &Url::parse(address).unwrap())
    }

    #[test]
    fn open_addresses() {
        for path in [
            "/works/1",
            "/works/1?view_full_work=true&view_adult=true",
            "/works/1/chapters/2",
            "/works/1/navigate",
            "/series/1?page=2",
            "/tags/Invented%20Tag/works",
            "/tags/1/feed.atom",
        ] {
            let address = format!("https://archiveofourown.org{path}");
            assert_eq!(allowed(&address), Ok(()), "{path}");
        }
    }

    #[test]
    fn closed_addresses() {
        for path in [
            "/downloads/1/a.epub",
            "/%64ownloads/1/a.epub",
            "//downloads/1/a.epub",
            "/works/../downloads/1/a.epub",
            "/works?page=2",
            "/works/?page=2",
            "/works/search?q=a",
            "/autocomplete/tag",
        ] {
            let address = format!("https://archiveofourown.org{path}");
            assert_eq!(allowed(&address), Err(NotAllowed::Closed), "{path}");
        }
    }

    #[test]
    fn other_hosts() {
        let host = Err(NotAllowed::Host);
        assert_eq!(
            allowed("http://archiveofourown.org/works/1"),
            Err(NotAllowed::NotHttps)
        );
        assert_eq!(allowed("https://example.org/works/1"), host);
        assert_eq!(allowed("https://archiveofourown.org.example.org/"), host);
        assert_eq!(allowed("https://archiveofourown.org:8443/works/1"), host);
        assert_eq!(allowed("https://a:b@archiveofourown.org/works/1"), host);
        assert_eq!(allowed("https://archiveofourown.org:443/works/1"), Ok(()));
    }

    #[test]
    fn pages_of_the_protection() {
        let page = |status, headers: &[(&str, &str)], body: &str| {
            let answer = Answer {
                url: Url::parse("https://archiveofourown.org/works/1").unwrap(),
                status,
                headers: headers
                    .iter()
                    .map(|(n, v)| (n.to_string(), v.to_string()))
                    .collect(),
                body: body.into(),
            };
            blocked(&answer) || foreign(&answer)
        };
        let html = ("content-type", "text/html; charset=utf-8");
        assert!(page(200, &[html], "<title>One moment</title>"));
        assert!(page(200, &[], ""));
        assert!(page(403, &[html], "<body class=\"logged-out\">"));
        let mitigated = ("cf-mitigated", "challenge");
        assert!(page(200, &[html, mitigated], "<body class=\"logged-out\">"));

        assert!(!page(200, &[html], "<body class=\"logged-out\">"));
        let feed = ("content-type", "application/atom+xml");
        assert!(!page(200, &[feed], "<feed/>"));
        assert!(!page(404, &[html], "not found"));
        assert!(!page(302, &[html], ""));
    }
}
