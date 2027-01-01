//! The name of a downloaded book.

use crate::book::entities::shown;
use crate::store::Listed;
use axum::http::HeaderValue;

/// In bytes, without the ending. Every usual file system takes 255.
const LONGEST: usize = 180;

/// "Title - Author, Author.epub", for every system.
pub fn file_name(work: &Listed) -> String {
    let mut name = tidy(&work.title);
    if name.len() > LONGEST {
        let cut = (0..=LONGEST).rev().find(|&i| name.is_char_boundary(i));
        name.truncate(cut.unwrap_or(0));
        name = tidy(&name);
    }
    let authors = tidy(&work.authors.join(", "));
    if !name.is_empty() && !authors.is_empty() && name.len() + authors.len() + 3 <= LONGEST {
        name = format!("{name} - {authors}");
    }
    // Windows keeps some names for devices, also with an ending.
    let device = name.split('.').next().unwrap_or_default().trim();
    let device = device.to_ascii_lowercase();
    let numbered = |d: &str| {
        let rest = d.strip_prefix("com").or_else(|| d.strip_prefix("lpt"));
        rest.is_some_and(|n| n.chars().count() == 1)
    };
    if matches!(device.as_str(), "" | "con" | "prn" | "aux" | "nul") || numbered(&device) {
        name = format!("{} {} {name}", work.site, work.id)
            .trim()
            .to_string();
    }
    format!("{name}.epub")
}

/// Without what a file system refuses, or what makes a name look like another.
fn tidy(text: &str) -> String {
    let kept = text.chars().filter_map(|c| match c {
        '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => Some(' '),
        '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' => None,
        c if c.is_whitespace() => Some(' '),
        c if c.is_control() || !shown(c) => None,
        c => Some(c),
    });
    let text: String = kept.collect();
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    line.trim_matches(['.', ' ']).to_string()
}

/// `Content-Disposition` with the name, and a plain one for old programs.
pub fn attachment(work: &Listed) -> HeaderValue {
    let name = file_name(work);
    let mut coded = String::new();
    for b in name.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => coded.push(b as char),
            _ => coded.push_str(&format!("%{b:02X}")),
        }
    }
    let plain: String = format!("{}-{}", work.site, work.id)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let value = format!("attachment; filename=\"{plain}.epub\"; filename*=UTF-8''{coded}");
    HeaderValue::from_str(&value).unwrap_or(HeaderValue::from_static("attachment"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::work::Status;

    fn listed(title: &str, authors: &[&str]) -> Listed {
        Listed {
            site: "ao3".into(),
            id: "7".into(),
            title: title.into(),
            authors: authors.iter().map(|a| a.to_string()).collect(),
            status: Status::Unknown,
            updated: String::new(),
            chapters: 1,
            removed: 0,
            saved: std::time::UNIX_EPOCH,
            news: Default::default(),
            cover: crate::store::CoverState {
                offer: crate::store::Offer::Nothing,
                loading: false,
                changed: false,
            },
            pictures: Default::default(),
        }
    }

    #[test]
    fn names_for_every_system() {
        let name = |title: &str, authors: &[&str]| file_name(&listed(title, authors));
        assert_eq!(
            name("Лампа: и \"Прилив\"?", &["ink_otter", "Второй"]),
            "Лампа и Прилив - ink_otter, Второй.epub"
        );
        assert_eq!(name("../a\\b\r\n\u{202e}c...", &[]), "a b c.epub");
        assert_eq!(name("Con", &[]), "ao3 7 Con.epub");
        assert_eq!(name("com1.x", &["a"]), "ao3 7 com1.x - a.epub");
        assert_eq!(name("???", &["a"]), "ao3 7.epub");
        let long = name(&"Ы".repeat(300), &["a"]);
        assert_eq!(long, format!("{}.epub", "Ы".repeat(90)));
    }

    #[test]
    fn the_header() {
        let header = attachment(&listed("Прилив", &[]));
        assert_eq!(
            header.to_str().unwrap(),
            "attachment; filename=\"ao3-7.epub\"; filename*=UTF-8''%D0%9F%D1%80%D0%B8%D0%BB%D0%B8%D0%B2.epub"
        );
    }
}
