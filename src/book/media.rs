//! What stands in a book for the pictures and recordings of a page.
//!
//! A book has no remote resources, and BookWeave does not load pictures yet.
//! So the reader sees the description and a link to the picture. To put
//! pictures into the book later, change [`replace`].

use super::clean::web_address;
use super::soup::{El, Node};
use super::Lang;

/// What stands in place of a media element, or None when it is another one.
/// Inside a link (`in_link`) no second link is possible.
pub fn replace(el: &El, base: &str, lang: Lang, in_link: bool) -> Option<Vec<Node>> {
    let source = match el.name.as_str() {
        "img" | "embed" | "audio" | "video" | "source" => el.attr("src"),
        "object" => el.attr("data"),
        _ => return None,
    };
    let picture = el.name == "img";
    let source = source.and_then(|s| web_address(s, base));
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
