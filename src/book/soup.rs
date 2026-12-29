//! Messy HTML as a tree of elements and text.
//!
//! From BookSplice `src/html.rs`, commit 6f810c7: `start_tag`, the rules for
//! end tags that are left out, and the loop of `xhtml`. BookSplice writes
//! text at once; here a tree is built, so that `clean` can also put
//! elements right that stand where XHTML does not allow them.

use super::entities::decode;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Text(String),
    El(El),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct El {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Node>,
}
impl El {
    pub fn attr(&self, name: &str) -> Option<&str> {
        let found = self.attrs.iter().find(|(n, _)| n == name);
        found.map(|(_, v)| v.as_str())
    }
}

/// Elements deeper than this lose their tag, not their text. It keeps the
/// recursion over the tree short.
const DEPTH: usize = 60;
/// The same for formatting inside formatting, which `clean` may have to
/// repeat in every paragraph it spans.
const INLINE_DEPTH: usize = 12;
/// More attributes than any honest element has.
const ATTRS: usize = 40;
/// The most elements, texts and attributes, counted together, of the tree of
/// a whole file and of one text of a page, such as the chapter or its notes.
/// Each takes about 100 bytes of memory but as little as 2 bytes of the
/// source. In honest texts they stand for 20 bytes or more on average, so a
/// file of 50 MB stays below the first limit, and a text below the second up
/// to 20 MB. After it, the rest is one text: tags are dropped, also those of
/// pictures, and blocks leave a line end.
const FILE: usize = 5_000_000;
pub const PAGE: usize = 1_000_000;

const VOID: &[&str] = &[
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input",
    "link", "meta", "param", "source", "track", "wbr",
];
/// Phrasing elements: a block start closes an open paragraph through them.
pub const INLINE: &[&str] = &[
    "a", "abbr", "acronym", "b", "bdi", "bdo", "big", "blink", "cite", "code", "del", "dfn", "em",
    "font", "i", "ins", "kbd", "mark", "nobr", "q", "rp", "rt", "ruby", "s", "samp", "small",
    "span", "strike", "strong", "sub", "sup", "time", "tt", "u", "var",
];
const BLOCK: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "center",
    "details",
    "dir",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "listing",
    "main",
    "menu",
    "nav",
    "ol",
    "p",
    "plaintext",
    "pre",
    "section",
    "summary",
    "table",
    "ul",
    "xmp",
];
const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];
/// Tables and ruby with their parts, which may also stand alone.
const PARTS: &[&str] = &[
    "caption", "rp", "rt", "ruby", "table", "tbody", "td", "tfoot", "th", "thead", "tr",
];
/// Dropped with their content, which is not text of the work.
const SKIP: &[&str] = &[
    "head", "iframe", "script", "select", "style", "template", "textarea", "title",
];

/// Position of a case-insensitive needle (ASCII) at or after `from`.
fn find_ci(hay: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    hay.get(from..)?
        .windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle))
        .map(|i| from + i)
}

struct Tag {
    name: String,
    attrs: Vec<(String, String)>,
    closed: bool,
}
// The start tag at s[0] == '<', or None when it is not one; and its end.
fn start_tag(s: &str) -> Option<(Tag, usize)> {
    let b = s.as_bytes();
    if b.len() < 2 || !b[1].is_ascii_alphabetic() {
        return None;
    }
    let mut i = 1;
    while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' && b[i] != b'/' {
        i += 1;
    }
    let mut tag = Tag {
        name: s[1..i].to_ascii_lowercase(),
        attrs: vec![],
        closed: false,
    };
    loop {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        match b.get(i) {
            None => return Some((tag, b.len())),
            Some(b'>') => return Some((tag, i + 1)),
            Some(b'/') => {
                tag.closed = b.get(i + 1) == Some(&b'>');
                i += 1;
                continue;
            }
            _ => {}
        }
        tag.closed = false;
        let a = i;
        // A name may begin with '=', so that every round moves on.
        i += 1;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = s[a..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if b.get(i) == Some(&b'=') {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            let v0;
            let v1;
            if let Some(&q @ (b'"' | b'\'')) = b.get(i) {
                v0 = i + 1;
                v1 = b[v0..]
                    .iter()
                    .position(|&c| c == q)
                    .map_or(b.len(), |p| v0 + p);
                i = (v1 + 1).min(b.len());
            } else {
                v0 = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                    i += 1;
                }
                v1 = i;
            }
            value = decode(&s[v0..v1]);
        }
        if tag.attrs.len() < ATTRS && !tag.attrs.iter().any(|(n, _)| *n == name) {
            tag.attrs.push((name, value));
        }
    }
}

struct Builder {
    /// The open elements; the first one stands for the document.
    stack: Vec<El>,
    /// How many elements, texts and attributes there may still be.
    left: usize,
}
impl Builder {
    fn put(&mut self, node: Node) {
        if let Some(top) = self.stack.last_mut() {
            top.kids.push(node);
        }
    }
    fn text(&mut self, t: String) {
        if t.is_empty() {
            return;
        }
        if let Some(Node::Text(last)) = self.stack.last_mut().and_then(|e| e.kids.last_mut()) {
            last.push_str(&t);
        } else {
            self.left = self.left.saturating_sub(1);
            self.put(Node::Text(t));
        }
    }
    // Whether the tree is full; then a tag leaves only its line end. The
    // rest goes into the element that is open, but not into a table or ruby,
    // where loose text is moved or left out, nor into formatting.
    fn full(&mut self, name: &str) -> bool {
        if self.left > 0 {
            return false;
        }
        let open = |e: &El| PARTS.contains(&e.name.as_str());
        if let Some(k) = self.stack.iter().position(open) {
            self.close_to(k);
        }
        let inline = |e: &&El| INLINE.contains(&e.name.as_str());
        let formats = self.stack.iter().rev().take_while(inline).count();
        self.close_to(self.stack.len() - formats);
        if !INLINE.contains(&name) {
            self.text("\n".into());
        }
        true
    }
    // Leaves k elements open, the document included.
    fn close_to(&mut self, k: usize) {
        while self.stack.len() > k.max(1) {
            if let Some(mut el) = self.stack.pop() {
                // A list grows to four places at once; most need one.
                el.kids.shrink_to_fit();
                self.put(Node::El(el));
            }
        }
    }
    // Closes an open element of the names, as HTML parsers do: a new
    // paragraph ends the previous one, a new list item the previous item.
    // Only elements of `through` may stand in between.
    fn implied(&mut self, names: &[&str], through: &[&[&str]]) {
        for k in (1..self.stack.len()).rev() {
            let n = self.stack[k].name.as_str();
            if names.contains(&n) {
                return self.close_to(k);
            }
            if !through.iter().any(|t| t.contains(&n)) {
                return;
            }
        }
    }
    fn start(&mut self, mut tag: Tag) {
        if self.full(&tag.name) {
            return;
        }
        let n = tag.name.as_str();
        if BLOCK.contains(&n) {
            self.implied(&["p"], &[INLINE]);
        }
        if HEADINGS.contains(&n) {
            self.implied(HEADINGS, &[INLINE]);
        }
        match n {
            "li" => self.implied(&["li"], &[&["p"], INLINE]),
            "dt" | "dd" => self.implied(&["dt", "dd"], &[&["p"], INLINE]),
            "td" | "th" => self.implied(&["td", "th"], &[&["p"], INLINE]),
            "tr" => self.implied(&["tr"], &[&["td", "th", "p", "div"], INLINE]),
            "tbody" | "thead" | "tfoot" => self.implied(
                &["tbody", "thead", "tfoot"],
                &[&["tr", "td", "th", "p", "div"], INLINE],
            ),
            "a" => self.implied(&["a"], &[INLINE]),
            "rt" | "rp" => self.implied(&["rt", "rp"], &[]),
            _ => {}
        }
        let inline = |e: &El| INLINE.contains(&e.name.as_str());
        let too_deep = self.stack.len() > DEPTH
            || INLINE.contains(&n)
                && self.stack.iter().filter(|e| inline(e)).count() > INLINE_DEPTH;
        let empty = VOID.contains(&n) || tag.closed;
        if too_deep && !empty {
            return;
        }
        self.left = self.left.saturating_sub(1 + tag.attrs.len());
        tag.attrs.shrink_to_fit();
        let el = El {
            name: tag.name,
            attrs: tag.attrs,
            kids: vec![],
        };
        if empty {
            self.put(Node::El(el));
        } else {
            self.stack.push(el);
        }
    }
    fn end(&mut self, name: &str) {
        if self.full(name) {
            return;
        }
        if name == "br" {
            self.left = self.left.saturating_sub(1);
            return self.put(Node::El(El {
                name: "br".into(),
                ..El::default()
            }));
        }
        if let Some(k) = self.stack.iter().skip(1).rposition(|e| e.name == name) {
            self.close_to(k + 1);
        }
    }
}

/// The tree of an HTML fragment. Comments, scripts, styles and menus are
/// left out; everything else is there under the name the source gives it.
pub fn parse(src: &str) -> Vec<Node> {
    parse_within(src, FILE)
}
/// The same with another limit, see [`FILE`].
pub fn parse_within(src: &str, limit: usize) -> Vec<Node> {
    let mut w = Builder {
        stack: vec![El::default()],
        left: limit,
    };
    let b = src.as_bytes();
    let mut i = 0;
    // Names whose end tag does not come any more.
    let mut unclosed: HashSet<&str> = HashSet::new();
    while i < b.len() {
        let lt = src[i..].find('<').map_or(b.len(), |j| i + j);
        w.text(decode(&src[i..lt]));
        if lt == b.len() {
            break;
        }
        let rest = &src[lt..];
        let after = |end: &str| rest.find(end).map_or(b.len(), |j| lt + j + end.len());
        if rest.starts_with("<!--") {
            i = after("-->");
            continue;
        }
        if let Some(body) = rest.strip_prefix("<![CDATA[") {
            let text = body.find("]]>").map_or(body, |j| &body[..j]);
            // Escaped, because `decode` also removes forbidden characters.
            w.text(decode(&text.replace('&', "&amp;")));
            i = after("]]>");
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            i = after(">");
            continue;
        }
        if let Some(r) = rest.strip_prefix("</") {
            let end = r.find(|c: char| c == '>' || c == '/' || c.is_ascii_whitespace());
            w.end(&r[..end.unwrap_or(r.len())].to_ascii_lowercase());
            i = after(">");
            continue;
        }
        let Some((tag, len)) = start_tag(rest) else {
            w.text("<".into());
            i = lt + 1;
            continue;
        };
        i = lt + len;
        let Some(&skip) = SKIP.iter().find(|s| **s == tag.name) else {
            w.start(tag);
            continue;
        };
        // An embedded page is remembered by its address.
        if skip == "iframe" && !tag.attrs.is_empty() {
            w.start(Tag {
                name: "embed".into(),
                ..tag
            });
        }
        if tag.closed && !matches!(skip, "script" | "style") || unclosed.contains(skip) {
            continue;
        }
        let end = find_ci(b, i, format!("</{skip}").as_bytes());
        i = match end {
            Some(e) => src[e..].find('>').map_or(b.len(), |j| e + j + 1),
            // The rest of a page is not thrown away for a stray menu.
            None if !matches!(skip, "script" | "style") => {
                unclosed.insert(skip);
                i
            }
            None => b.len(),
        };
    }
    w.close_to(1);
    w.stack.pop().map(|e| e.kids).unwrap_or_default()
}
