//! Links to works on AO3, and the pages BookWeave asks for.

use super::super::{NotAllowed, Request, Url};
use super::SITE;
use crate::book::Lang;

/// Where links to works come from: the names of the site itself. They only
/// serve to read the ID; every request goes to the one host in [`SITE`].
pub(in crate::sites) const HOSTS: [&str; 4] = [
    "archiveofourown.org",
    "archiveofourown.com",
    "archiveofourown.net",
    "ao3.org",
];

/// What a link leads to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub work: String,
    /// The link names this chapter.
    pub chapter: Option<String>,
}

/// Why a link gives no work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoLink {
    /// Not an address on the web.
    Address,
    /// Another site.
    OtherSite,
    /// A series.
    Series,
    /// A chapter without its work: `/chapters/ID`.
    ChapterOnly,
    /// Another page of AO3.
    OtherPage,
}
impl NoLink {
    /// For the user.
    pub fn message(self, lang: Lang) -> &'static str {
        let (ru, en) = match self {
            NoLink::Address => (
                "Это не ссылка. Скопируйте адрес страницы работы на AO3 целиком.",
                "This is not a link. Copy the whole address of the work's page on AO3.",
            ),
            NoLink::OtherSite => (
                "Это ссылка на другой сайт, а нужна ссылка на работу на AO3.",
                "This link leads to another site. A link to a work on AO3 is needed.",
            ),
            NoLink::Series => (
                "Это ссылка на серию. Откройте в ней нужную работу и скопируйте её адрес.",
                "This link leads to a series. Open the work you want in it and copy its address.",
            ),
            NoLink::ChapterOnly => (
                "По этой ссылке видно только главу, но не работу. Откройте её в браузере, нажмите «Entire Work» и скопируйте адрес.",
                "This link names a chapter but not its work. Open it in the browser, press \"Entire Work\" and copy the address.",
            ),
            NoLink::OtherPage => (
                "Это страница AO3, но не работа. Нужен адрес вида archiveofourown.org/works/123.",
                "This is a page of AO3, but not a work. The address should look like archiveofourown.org/works/123.",
            ),
        };
        match lang {
            Lang::Ru => ru,
            Lang::En => en,
        }
    }
}
impl std::fmt::Display for NoLink {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.message(Lang::En))
    }
}
impl std::error::Error for NoLink {}

/// The work a link of the user leads to. `https://` may be missing.
pub fn link(text: &str) -> Result<Link, NoLink> {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    let url = if lower.starts_with("https://") || lower.starts_with("http://") {
        Url::parse(text)
    } else if text.contains("://") {
        return Err(NoLink::Address);
    } else {
        Url::parse(&format!("https://{text}"))
    };
    let url = url.map_err(|_| NoLink::Address)?;
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host);
    if !HOSTS.contains(&host) {
        // One word or number is a typing error rather than a site.
        let site = text.contains('.') && !text.contains(char::is_whitespace);
        return Err(if site {
            NoLink::OtherSite
        } else {
            NoLink::Address
        });
    }
    if let Some(link) = in_path(url.path()) {
        return Ok(link);
    }
    let mut parts = url.path().split('/').filter(|p| !p.is_empty());
    Err(match parts.next() {
        Some("series") => NoLink::Series,
        Some("chapters") => NoLink::ChapterOnly,
        _ => NoLink::OtherPage,
    })
}

/// The IDs in `/works/1`, `/works/1/chapters/2`, `/works/1/navigate`,
/// `/collections/NAME/works/1` and `/downloads/1/NAME.html`.
pub(super) fn in_path(path: &str) -> Option<Link> {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let rest = match parts.as_slice() {
        ["collections", _, "works", rest @ ..] | ["works" | "downloads", rest @ ..] => rest,
        _ => return None,
    };
    let (work, rest) = rest.split_first()?;
    let chapter = match rest {
        ["chapters", chapter, ..] => Some(id(chapter)?),
        _ => None,
    };
    Some(Link {
        work: id(work)?,
        chapter,
    })
}

/// One spelling for each number: it becomes the key of the work.
fn id(text: &str) -> Option<String> {
    let digits = text.trim_start_matches('0');
    let number = (1..=20).contains(&digits.len()) && text.bytes().all(|b| b.is_ascii_digit());
    number.then(|| digits.to_string())
}

/// The whole work with all chapters. For [`super::page::whole`].
///
/// `adult`: the user has chosen to load works for adults. Only then AO3's
/// question is answered in advance; otherwise the answer is
/// [`super::answer::NoWork::Adult`]. The same for [`check`].
pub fn whole(work: &str, adult: bool) -> Result<Request, NotAllowed> {
    request(work, None, "?view_full_work=true", adult)
}

/// One page for [`super::page::check`]. `chapter` is the last one known;
/// without it, AO3 answers only for a work planned with one chapter and
/// sends the caller to the first chapter of any other.
pub fn check(work: &str, chapter: Option<&str>, adult: bool) -> Result<Request, NotAllowed> {
    request(work, chapter, "", adult)
}

/// The list of chapters. For [`super::page::list`]. AO3 does not ask about
/// adults here.
pub fn list(work: &str) -> Result<Request, NotAllowed> {
    request(work, None, "/navigate", false)
}

fn request(
    work: &str,
    chapter: Option<&str>,
    end: &str,
    adult: bool,
) -> Result<Request, NotAllowed> {
    let id = |s: &str| id(s).ok_or(NotAllowed::Address);
    let mut address = format!("https://{}/works/{}", SITE.hosts[0], id(work)?);
    if let Some(chapter) = chapter {
        address.push_str(&format!("/chapters/{}", id(chapter)?));
    }
    address.push_str(end);
    if adult {
        address.push(if end.contains('?') { '&' } else { '?' });
        address.push_str("view_adult=true");
    }
    Request::parse(&address)
}

#[cfg(test)]
mod tests {
    use super::super::super::rules;
    use super::*;

    #[test]
    fn links_to_works() {
        for (text, chapter) in [
            ("https://archiveofourown.org/works/123", None),
            ("  http://www.archiveofourown.org/works/123/ \n", None),
            ("archiveofourown.org/works/123", None),
            ("HTTPS://ArchiveOfOurOwn.org/works/00123", None),
            ("https://ao3.org/works/123#comments", None),
            (
                "https://archiveofourown.org/works/123?view_full_work=true&view_adult=true#work_endnotes",
                None,
            ),
            ("https://archiveofourown.org/works/123/navigate", None),
            ("https://archiveofourown.org/works/123/chapters/45", Some("45")),
            (
                "https://archiveofourown.org/works/123/chapters/45?view_adult=true#workskin",
                Some("45"),
            ),
            (
                "https://archiveofourown.org/collections/Tide_2026/works/123/chapters/45",
                Some("45"),
            ),
            (
                "https://archiveofourown.org/downloads/123/Lamp.html?updated_at=1",
                None,
            ),
        ] {
            let wanted = Link {
                work: "123".into(),
                chapter: chapter.map(str::to_string),
            };
            assert_eq!(link(text), Ok(wanted), "{text}");
        }
    }

    #[test]
    fn other_links() {
        for (text, wanted) in [
            ("", NoLink::Address),
            ("Lamp & Tide", NoLink::Address),
            ("lamp", NoLink::Address),
            ("123", NoLink::Address),
            ("ftp://archiveofourown.org/works/123", NoLink::Address),
            ("https://example.org/works/123", NoLink::OtherSite),
            (
                "https://archiveofourown.org.example.org/works/123",
                NoLink::OtherSite,
            ),
            ("https://archiveofourown.org/series/5", NoLink::Series),
            (
                "https://archiveofourown.org/chapters/45",
                NoLink::ChapterOnly,
            ),
            ("https://archiveofourown.org/", NoLink::OtherPage),
            ("https://archiveofourown.org/works", NoLink::OtherPage),
            ("https://archiveofourown.org/works/0", NoLink::OtherPage),
            ("https://archiveofourown.org/works/12a", NoLink::OtherPage),
            (
                "https://archiveofourown.org/works/search?q=1",
                NoLink::OtherPage,
            ),
            (
                "https://archiveofourown.org/tags/Boats/works",
                NoLink::OtherPage,
            ),
            (
                "https://archiveofourown.org/users/otter/works",
                NoLink::OtherPage,
            ),
        ] {
            assert_eq!(link(text), Err(wanted), "{text}");
            for lang in [Lang::Ru, Lang::En] {
                assert!(!wanted.message(lang).is_empty());
            }
        }
    }

    #[test]
    fn requests() {
        for (request, wanted) in [
            (whole("1", false), "/works/1?view_full_work=true"),
            (
                whole("1", true),
                "/works/1?view_full_work=true&view_adult=true",
            ),
            (check("1", None, false), "/works/1"),
            (check("1", None, true), "/works/1?view_adult=true"),
            (check("1", Some("2"), false), "/works/1/chapters/2"),
            (
                check("1", Some("2"), true),
                "/works/1/chapters/2?view_adult=true",
            ),
            (list("1"), "/works/1/navigate"),
        ] {
            let request = request.unwrap();
            let wanted = format!("https://archiveofourown.org{wanted}");
            assert_eq!(request.url().as_str(), wanted);
            assert_eq!(rules::check(&SITE, request.url()), Ok(()));
        }
        for bad in ["", "0", "1?x", "../downloads/1", "1/2"] {
            assert_eq!(whole(bad, true), Err(NotAllowed::Address), "{bad}");
            assert_eq!(check("1", Some(bad), true), Err(NotAllowed::Address));
        }
    }
}
