//! Which addresses of a site may be loaded.

use super::Site;
use std::fmt;
use url::Url;

/// Why an address is refused before any request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAllowed {
    /// Not an address.
    Address,
    /// Not HTTPS.
    NotHttps,
    /// Another host or port than the site's, or a name and password in the address.
    Host,
    /// Closed to programs by the site's `robots.txt`.
    Closed,
}

impl fmt::Display for NotAllowed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Address => "this is not an address",
            Self::NotHttps => "only HTTPS addresses are loaded",
            Self::Host => "the address does not belong to the site",
            Self::Closed => "the site's robots.txt closes this address to programs",
        })
    }
}

impl std::error::Error for NotAllowed {}

pub fn check(site: &Site, url: &Url) -> Result<(), NotAllowed> {
    if url.scheme() != "https" {
        return Err(NotAllowed::NotHttps);
    }
    let known = url.host_str().is_some_and(|h| site.hosts.contains(&h));
    if !known || url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return Err(NotAllowed::Host);
    }
    // Servers often read `//a` as `/a` and `/a/?b` as `/a?b`, so both spellings have to be open.
    let mut path = plain(url.path());
    while path.contains("//") {
        path = path.replace("//", "/");
    }
    let query = url
        .query()
        .map(|q| format!("?{}", plain(q)))
        .unwrap_or_default();
    let short = path.strip_suffix('/').unwrap_or(&path);
    if closed(site, &format!("{path}{query}")) || closed(site, &format!("{short}{query}")) {
        return Err(NotAllowed::Closed);
    }
    Ok(())
}

fn closed(site: &Site, target: &str) -> bool {
    let longest = |rules: &[&str]| {
        rules
            .iter()
            .filter(|rule| matches(&plain(rule), target))
            .map(|rule| rule.len())
            .max()
    };
    longest(site.closed) > longest(site.open)
}

/// A line of `robots.txt` covers what begins with it; `*` is any text, `$` at the end is the end.
fn matches(rule: &str, target: &str) -> bool {
    let (rule, whole) = match rule.strip_suffix('$') {
        Some(rule) => (rule, true),
        None => (rule, false),
    };
    let mut parts = rule.split('*');
    let Some(mut rest) = target.strip_prefix(parts.next().unwrap_or_default()) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let last = if whole { parts.pop() } else { None };
    for part in parts {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    match last {
        Some(last) => rest.ends_with(last),
        None => !whole || rest.is_empty(),
    }
}

/// Undoes `%64` for `d` and the like, which mean the same in an address (RFC 9309, 2.2.2).
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let byte = rest
            .get(1..3)
            .filter(|hex| hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match byte {
            Some(b) if b.is_ascii_alphanumeric() || b"-._~".contains(&b) => out.push(b as char),
            Some(b) => out.push_str(&format!("%{b:02X}")),
            None => {
                out.push('%');
                rest = &rest[1..];
                continue;
            }
        }
        rest = &rest[3..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_of_robots_txt() {
        assert!(matches("/a", "/abc"));
        assert!(!matches("/a/", "/a"));
        assert!(matches("/*?*", "/x?y=1"));
        assert!(!matches("/*?*", "/x"));
        assert!(matches("*download*", "/x/download/1"));
        assert!(matches("/*.pdf$", "/a.pdf.pdf"));
        assert!(!matches("/*.pdf$", "/a.pdf?x"));
        assert!(matches("/a$", "/a"));
        assert!(!matches("/a$", "/ab"));
        assert!(!matches("/ab*b$", "/ab"));
    }

    #[test]
    fn spelling_does_not_open_a_path() {
        assert_eq!(plain("/%64own%2f%zz%"), "/down%2F%zz%");
        assert_eq!(plain("/%d1%8f/я%"), "/%D1%8F/я%");
    }
}
