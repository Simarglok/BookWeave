//! Looking around in the tree of a page, and writing a part of it as HTML.

use crate::book::entities::{escape, squash};
use crate::book::soup::{El, Node, INLINE};

/// The child elements.
pub fn elements(nodes: &[Node]) -> impl Iterator<Item = &El> {
    nodes.iter().filter_map(|n| match n {
        Node::El(e) => Some(e),
        Node::Text(_) => None,
    })
}

/// The first element inside, at any depth, that fits.
pub fn find<'a>(nodes: &'a [Node], fits: &dyn Fn(&El) -> bool) -> Option<&'a El> {
    elements(nodes).find_map(|e| {
        if fits(e) {
            Some(e)
        } else {
            find(&e.kids, fits)
        }
    })
}

pub fn has_class(e: &El, class: &str) -> bool {
    e.attr("class")
        .is_some_and(|c| c.split_whitespace().any(|c| c == class))
}

pub fn links(nodes: &[Node]) -> Vec<&El> {
    let mut out = vec![];
    for e in elements(nodes) {
        if e.name == "a" {
            out.push(e);
        } else {
            out.extend(links(&e.kids));
        }
    }
    out
}

/// The text without its look, as one line.
pub fn text(nodes: &[Node]) -> String {
    fn add(nodes: &[Node], out: &mut String) {
        for n in nodes {
            match n {
                Node::Text(t) => out.push_str(t),
                Node::El(e) => {
                    let apart = !INLINE.contains(&e.name.as_str());
                    out.push_str(if apart { " " } else { "" });
                    add(&e.kids, out);
                    out.push_str(if apart { " " } else { "" });
                }
            }
        }
    }
    let mut out = String::new();
    add(nodes, &mut out);
    squash(&out)
}

/// Is there anything for the reader: words, a picture, a film?
pub fn has_content(nodes: &[Node]) -> bool {
    const MEDIA: [&str; 5] = ["audio", "embed", "img", "object", "video"];
    let media = |e: &El| MEDIA.contains(&e.name.as_str());
    !text(nodes).is_empty() || find(nodes, &media).is_some()
}

/// The nodes as HTML that reads back the same.
pub fn html(nodes: &[Node]) -> String {
    fn plain(name: &str) -> bool {
        let ok = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b':');
        !name.is_empty() && name.bytes().all(ok)
    }
    fn add(nodes: &[Node], out: &mut String) {
        const VOID: [&str; 7] = ["br", "col", "embed", "hr", "img", "source", "wbr"];
        for n in nodes {
            match n {
                Node::Text(t) => out.push_str(&escape(t)),
                Node::El(e) if !plain(&e.name) => add(&e.kids, out),
                Node::El(e) => {
                    out.push('<');
                    out.push_str(&e.name);
                    for (name, value) in e.attrs.iter().filter(|(n, _)| plain(n)) {
                        out.push_str(&format!(" {name}=\"{}\"", escape(value)));
                    }
                    if VOID.contains(&e.name.as_str()) {
                        out.push_str("/>");
                        continue;
                    }
                    out.push('>');
                    add(&e.kids, out);
                    out.push_str(&format!("</{}>", e.name));
                }
            }
        }
    }
    let mut out = String::new();
    add(nodes, &mut out);
    out.trim().to_string()
}
