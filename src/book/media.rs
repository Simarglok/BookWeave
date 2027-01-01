//! What stands in a book for the pictures and recordings of a page.
//!
//! A book has no remote resources. A picture that BookWeave has loaded
//! (`crate::pictures`) stands at its place as a file of the book; in place of
//! anything else the reader sees the description and a link to it.

use super::clean::web_address;
use super::soup::{self, El, Node};
use super::{Lang, Work};
use std::collections::{HashMap, HashSet};

/// A picture from the text, as a file of the book.
#[derive(Clone, Debug, PartialEq)]
pub struct Illustration {
    /// Names its file: [`Illustration::name`].
    pub key: i64,
    /// As [`addresses`] gives it.
    pub address: String,
    /// JPEG, written by `crate::pictures::still`.
    pub file: Vec<u8>,
}
impl Illustration {
    pub fn name(&self) -> String {
        format!("picture-{}", self.key)
    }
}

/// The file in the book for each address of a loaded picture.
pub type Files = HashMap<String, String>;

/// The address of a picture in the text, in one form for the same address.
fn source(el: &El, base: &str) -> Option<String> {
    let found = el.attr("src").and_then(|s| web_address(s, base));
    found.filter(|a| !a.starts_with("mailto:"))
}

/// The pictures of all texts of the work that stand in its book, each address
/// once, in the order of the book.
pub fn addresses(work: &Work) -> Vec<String> {
    let mut found = Found::default();
    let chapters = work.chapters.iter();
    let chapters = chapters.flat_map(|c| [&c.summary, &c.notes, &c.body, &c.end_notes]);
    let first = [&work.summary, &work.notes].into_iter();
    for html in first.chain(chapters).chain([&work.end_notes]) {
        found.look(html, &work.link);
    }
    found.list
}

#[derive(Default)]
struct Found {
    list: Vec<String>,
    known: HashSet<String>,
}
impl Found {
    fn look(&mut self, html: &str, base: &str) {
        // Most texts have none, and need not be taken apart.
        let has = |w: &[u8]| w.eq_ignore_ascii_case(b"<img");
        if html.as_bytes().windows(4).any(has) {
            self.add(&soup::parse_within(html, soup::PAGE), base);
        }
    }
    fn add(&mut self, nodes: &[Node], base: &str) {
        for node in nodes {
            let Node::El(el) = node else { continue };
            if el.name == "img" {
                if let Some(address) = source(el, base) {
                    if self.known.insert(address.clone()) {
                        self.list.push(address);
                    }
                }
            }
            self.add(&el.kids, base);
        }
    }
}

/// The size the author wants, for a small picture among the words. It is never
/// wider than the page, whatever stands here: see the style sheet.
fn size(el: &El) -> Option<(String, String)> {
    let number = |v: &str| v.trim().trim_end_matches("px").parse::<u32>().ok();
    let width = el.attr("width").unwrap_or_default().trim();
    if let Some(share) = width.strip_suffix('%').and_then(number) {
        let fits = (1..=100).contains(&share);
        return fits.then(|| ("style".into(), format!("width:{share}%")));
    }
    if let Some(width) = number(width).filter(|w| (1..=4000).contains(w)) {
        return Some(("width".into(), width.to_string()));
    }
    // A high one could be wider than the page then, and would be squeezed.
    let height = el.attr("height").and_then(number);
    let height = height.filter(|h| (1..=200).contains(h))?;
    Some(("style".into(), format!("height:{height}px")))
}

/// What stands in place of a media element, or None when it is another one.
/// Inside a link (`in_link`) no second link is possible.
pub fn replace(el: &El, base: &str, lang: Lang, in_link: bool, files: &Files) -> Option<Vec<Node>> {
    let picture = el.name == "img";
    let source = match el.name.as_str() {
        "img" => source(el, base),
        "embed" | "audio" | "video" | "source" => el.attr("src").and_then(|s| web_address(s, base)),
        "object" => el.attr("data").and_then(|s| web_address(s, base)),
        _ => return None,
    };
    let about = el.attr("alt").or(el.attr("title")).unwrap_or("").trim();
    if !picture && source.is_none() && about.is_empty() {
        return Some(vec![]);
    }
    let kind = match (picture, lang) {
        (true, Lang::Ru) => "Изображение",
        (true, Lang::En) => "Picture",
        (false, Lang::Ru) => "Вложение",
        (false, Lang::En) => "Media",
    };
    let file = source.as_ref().filter(|_| picture);
    if let Some(file) = file.and_then(|s| files.get(s)) {
        let about = if about.is_empty() { kind } else { about };
        let mut attrs = vec![
            ("class".to_string(), "picture".to_string()),
            ("src".into(), file.clone()),
            ("alt".into(), about.into()),
        ];
        attrs.extend(size(el));
        return Some(vec![Node::El(El {
            name: "img".into(),
            attrs,
            kids: vec![],
        })]);
    }
    let text = if about.is_empty() {
        format!("[{kind}]")
    } else {
        format!("[{kind}: {about}]")
    };
    let mut attrs = vec![("class".to_string(), "media".to_string())];
    let mut name = "span";
    if let Some(s) = source.filter(|_| !in_link) {
        name = "a";
        attrs.push(("href".into(), s));
    }
    Some(vec![Node::El(El {
        name: name.into(),
        attrs,
        kids: vec![Node::Text(text)],
    })])
}
