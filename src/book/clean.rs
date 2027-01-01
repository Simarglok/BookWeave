//! HTML from outside as XHTML for a book: only known elements in places
//! where XHTML allows them, only harmless attributes, no scripts, forms or
//! remote resources. Text is never dropped with the tag around it.
//!
//! From BookSplice, commit 6f810c7: `legacy` and `font_size` of
//! `src/html.rs`, `declarations` of `src/webpage.rs`.

use super::entities::{escape, escape_into, squash};
use super::soup::{self, El, Node};
use super::{media, safe_name, Lang};
use std::collections::HashSet;

/// What a page's own styles may change: the look of the text, not the
/// layout, fonts or colours, which belong to the reader.
const PROPS: &[&str] = &[
    "font-size",
    "font-style",
    "font-variant",
    "font-weight",
    "text-align",
    "text-decoration",
    "text-indent",
    "text-transform",
    "vertical-align",
    "white-space",
];

/// Cleans the fragments of one page. Anchors are unique in the page, and
/// links between its fragments work.
pub struct Cleaner<'a> {
    /// The address of the work, for links that leave out the site.
    pub base: &'a str,
    pub lang: Lang,
    /// The most parts of one text, see [`soup::PAGE`].
    pub limit: usize,
    /// The pictures that are in the book.
    pub files: &'a media::Files,
    /// Whether formatting around blocks is copied into them.
    copies: bool,
    ids: HashSet<String>,
    /// What copies of formatting may still cost, see [`split`].
    budget: usize,
}
/// Bytes that copies of formatting may cost for each byte of the page's
/// source. So all copies of a book together are limited by its size, but a
/// page does not depend on the other pages. Three formats around paragraphs
/// of one letter need about 105.
const COPIES: usize = 150;
/// The most for one page, however long: 100,000 such paragraphs.
const PAGE_COPIES: usize = 100_000_000;
/// The name of a link around blocks while the tree is built; it is written
/// as "a". No element of a source has it, because their names are in small
/// letters.
const BLOCK_LINK: &str = "LINK";
/// Longer addresses are no links; longer explanations are cut.
const ADDRESS: usize = 4000;
const TITLE: usize = 1000;
/// The longest address, as it is written, that stands in a book more often
/// than in the source.
const COPIED: usize = 300;

impl<'a> Cleaner<'a> {
    pub fn new(base: &'a str, lang: Lang, copies: bool, files: &'a media::Files) -> Self {
        Cleaner {
            base,
            lang,
            limit: soup::PAGE,
            files,
            copies,
            ids: HashSet::new(),
            budget: 0,
        }
    }

    /// The fragments as XHTML that may stand in a `div`; empty where there
    /// is nothing to read.
    pub fn page<const N: usize>(mut self, sources: [&str; N]) -> [String; N] {
        if self.copies {
            let source: usize = sources.iter().map(|s| s.len()).sum();
            self.budget = source.saturating_mul(COPIES).min(PAGE_COPIES);
        }
        let trees = sources.map(|s| {
            let nodes = self.flow(soup::parse_within(s, self.limit), false);
            if nodes.iter().any(visible) {
                paragraphs(nodes)
            } else {
                vec![]
            }
        });
        // Some anchors went with an element that had no place.
        let mut ids = HashSet::new();
        trees.iter().flatten().for_each(|n| anchors(n, &mut ids));
        trees.map(|t| {
            let mut out = String::new();
            // Each part of the tree goes as soon as it is written.
            t.into_iter().for_each(|n| write(&n, &ids, &mut out));
            out
        })
    }

    // Content for a place where paragraphs and other blocks may stand.
    fn flow(&mut self, nodes: Vec<Node>, in_link: bool) -> Vec<Node> {
        orphans(self.nodes(nodes, in_link))
    }

    // The same, but parts of lists, tables and ruby stay for the parent.
    fn nodes(&mut self, nodes: Vec<Node>, in_link: bool) -> Vec<Node> {
        let mut out = Vec::with_capacity(nodes.len());
        for node in nodes {
            match node {
                Node::Text(_) => out.push(node),
                Node::El(el) => self.element(el, in_link, &mut out),
            }
        }
        out
    }

    fn element(&mut self, mut el: El, in_link: bool, out: &mut Vec<Node>) {
        if let Some(shown) = media::replace(&el, self.base, self.lang, in_link, self.files) {
            out.extend(shown);
            // What a player shows when it cannot play.
            append(out, self.flow(el.kids, in_link));
            return;
        }
        let css = legacy(&mut el);
        let name = match el.name.as_str() {
            "center" | "address" | "article" | "aside" | "details" | "fieldset" | "figcaption"
            | "figure" | "footer" | "form" | "header" | "legend" | "main" | "nav" | "section"
            | "summary" => "div",
            "font" | "basefont" | "nobr" | "blink" | "marquee" | "big" | "dfn" | "time" => "span",
            "strike" => "s",
            "acronym" => "abbr",
            "listing" | "xmp" | "plaintext" => "pre",
            "dir" | "menu" => "ul",
            // The title of the chapter is the only first heading.
            "h1" => "h2",
            "bdo" if !matches!(el.attr("dir"), Some("ltr" | "rtl")) => "span",
            "a" if in_link => "span",
            n => n,
        }
        .to_string();
        let mut name = name;
        let known = matches!(
            name.as_str(),
            "blockquote" | "br" | "div" | "dl" | "hr" | "ol" | "p" | "pre" | "table" | "ul" | "wbr"
        ) || soup::INLINE.contains(&name.as_str())
            || is_heading(&name)
            || TABLE_PARTS.contains(&name.as_str())
            || matches!(name.as_str(), "li" | "dt" | "dd");
        if !known {
            append(out, self.flow(el.kids, in_link));
            return;
        }
        let attrs = self.attrs(&name, &el, &css);
        if matches!(name.as_str(), "br" | "wbr" | "hr") {
            out.push(Node::El(El {
                name,
                attrs,
                kids: vec![],
            }));
            return;
        }
        let was_empty = el.kids.is_empty();
        let link = name == "a" && attrs.iter().any(|(n, _)| n == "href");
        if name == "a" && !link {
            name = "span".into();
        }
        let in_link = in_link || link;
        let kids = match name.as_str() {
            "ul" | "ol" | "dl" | "ruby" | "table" | "tbody" | "thead" | "tfoot" | "tr" => {
                self.nodes(el.kids, in_link)
            }
            _ => self.flow(el.kids, in_link),
        };
        let mut el = El { name, attrs, kids };
        match el.name.as_str() {
            "pre" => el.kids = phrasing(el.kids, true),
            "caption" | "rt" | "rp" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                el.kids = phrasing(el.kids, false)
            }
            "p" => {
                if !was_empty {
                    return split(el, out, false, &mut self.budget);
                }
            }
            "ul" | "ol" => {
                el.kids = group(
                    blank_out(el.kids),
                    |n| !is(n, &["li"]),
                    |loose| vec![element("li", orphans(loose))],
                );
                if el.name == "ul" {
                    el.kids = unnumbered(el.kids);
                }
            }
            "dl" => {
                el.kids = blank_out(el.kids);
                if !definitions(&el.kids) {
                    el.name = "div".into();
                    el.kids = orphans(el.kids);
                } else {
                    for k in &mut el.kids {
                        if let Node::El(dt) = k {
                            if dt.name == "dt" {
                                dt.kids = phrasing(std::mem::take(&mut dt.kids), false);
                            }
                        }
                    }
                }
            }
            "table" => return out.extend(table_of(el)),
            "ruby" => ruby(&mut el),
            "a" => return block_link(el, out, &mut self.budget),
            n if soup::INLINE.contains(&n) => return split(el, out, true, &mut self.budget),
            _ => {}
        }
        out.push(Node::El(el));
    }

    fn attrs(&mut self, name: &str, el: &El, css: &str) -> Vec<(String, String)> {
        let mut out = vec![];
        let mut push = |n: &str, v: String| out.push((n.to_string(), v));
        for (n, v) in &el.attrs {
            let v = v.trim();
            match n.as_str() {
                "id" => {
                    if let Some(id) = anchor(v).filter(|id| self.ids.insert(id.clone())) {
                        push("id", id);
                    }
                }
                "name" if name == "a" && el.attr("id").is_none() => {
                    if let Some(id) = anchor(v).filter(|id| self.ids.insert(id.clone())) {
                        push("id", id);
                    }
                }
                "href" if name == "a" => {
                    if let Some(id) = v.strip_prefix('#') {
                        if let Some(id) = anchor(&percent_decode(id)) {
                            push("href", format!("#{id}"));
                        }
                    } else if let Some(v) = web_address(v, self.base) {
                        push("href", v);
                    }
                }
                "title" if !v.is_empty() => push("title", v.chars().take(TITLE).collect()),
                "dir" if matches!(v, "ltr" | "rtl" | "auto") => push("dir", v.into()),
                "lang" if is_language(v) => {
                    push("lang", v.into());
                    push("xml:lang", v.into());
                }
                "colspan" | "rowspan" if matches!(name, "td" | "th") => {
                    if v.parse().is_ok_and(|v: u32| (2..=1000).contains(&v)) {
                        push(n, v.into());
                    }
                }
                "start" | "value" if name == if n == "start" { "ol" } else { "li" } => {
                    if let Ok(v) = v.parse::<i32>() {
                        push(n, v.to_string());
                    }
                }
                "type" if name == "ol" && matches!(v, "1" | "a" | "A" | "i" | "I") => {
                    push("type", v.into())
                }
                "reversed" if name == "ol" => push("reversed", "reversed".into()),
                _ => {}
            }
        }
        let style = declarations(&format!("{};{css}", el.attr("style").unwrap_or("")));
        if !style.is_empty() {
            push("style", style);
        }
        out.shrink_to_fit();
        out
    }
}

const TABLE_PARTS: &[&str] = &["caption", "tbody", "td", "tfoot", "th", "thead", "tr"];

fn is_heading(n: &str) -> bool {
    matches!(n, "h2" | "h3" | "h4" | "h5" | "h6")
}
fn element(name: &str, kids: Vec<Node>) -> Node {
    Node::El(El {
        name: name.into(),
        attrs: vec![],
        kids,
    })
}
/// Adds a list to another. An empty one is replaced, not filled: formatting
/// inside formatting hands on the same list, which may be long, many times.
fn append(out: &mut Vec<Node>, nodes: Vec<Node>) {
    if out.is_empty() {
        *out = nodes;
    } else {
        out.extend(nodes);
    }
}
fn is(n: &Node, names: &[&str]) -> bool {
    matches!(n, Node::El(e) if names.contains(&e.name.as_str()))
}
fn is_phrasing(n: &Node) -> bool {
    match n {
        Node::Text(_) => true,
        Node::El(e) => {
            matches!(e.name.as_str(), "br" | "img" | "wbr")
                || soup::INLINE.contains(&e.name.as_str())
        }
    }
}
// White space of the source, not a no-break space, which is content.
fn is_blank(n: &Node) -> bool {
    matches!(n, Node::Text(t) if t.bytes().all(|b| b.is_ascii_whitespace()))
}
fn visible(n: &Node) -> bool {
    match n {
        Node::Text(_) => !is_blank(n),
        Node::El(e) => matches!(e.name.as_str(), "hr" | "img") || e.kids.iter().any(visible),
    }
}
fn blank_out(nodes: Vec<Node>) -> Vec<Node> {
    nodes.into_iter().filter(|n| !is_blank(n)).collect()
}
/// Parts that stand outside their list, table or ruby get one, or become
/// plain elements.
fn orphans(mut nodes: Vec<Node>) -> Vec<Node> {
    for n in &mut nodes {
        rename(n, &["dt", "dd"], "div");
        rename(n, &["rt", "rp"], "span");
    }
    let nodes = group(
        nodes,
        |n| is(n, &["li"]),
        |li| vec![element("ul", unnumbered(li))],
    );
    group(nodes, |n| is(n, TABLE_PARTS), table)
}
/// Items of a list without numbers may not have one.
fn unnumbered(mut items: Vec<Node>) -> Vec<Node> {
    for item in &mut items {
        if let Node::El(li) = item {
            li.attrs.retain(|(n, _)| n != "value");
        }
    }
    items
}
fn rename(n: &mut Node, from: &[&str], to: &str) {
    if let Node::El(e) = n {
        if from.contains(&e.name.as_str()) {
            e.name = to.into();
        }
    }
}

/// Replaces each run of nodes that `member` accepts by what `make` makes of
/// it. White space alone is no run, and white space inside a run stays in it.
fn group(
    nodes: Vec<Node>,
    member: impl Fn(&Node) -> bool,
    make: impl Fn(Vec<Node>) -> Vec<Node>,
) -> Vec<Node> {
    if !nodes.iter().any(|n| member(n) && !is_blank(n)) {
        return nodes;
    }
    let mut out = vec![];
    let mut run: Vec<Node> = vec![];
    let flush = |run: &mut Vec<Node>, out: &mut Vec<Node>| {
        let mut nodes = std::mem::take(run);
        nodes.shrink_to_fit();
        if nodes.iter().all(is_blank) {
            out.extend(nodes);
        } else {
            out.extend(make(nodes));
        }
    };
    for n in nodes {
        if member(&n) || is_blank(&n) {
            run.push(n);
        } else {
            flush(&mut run, &mut out);
            out.push(n);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// Loose text and formatting become paragraphs.
fn paragraphs(nodes: Vec<Node>) -> Vec<Node> {
    group(nodes, is_phrasing, |run| vec![element("p", run)])
}

/// An element that may hold only phrasing, around content with blocks: it is
/// repeated around each run of phrasing. With `inside` it is also repeated
/// inside the blocks, as formatting has to be. When the budget for copies is
/// used up, the rest of the page stays without copies: the formats farthest out go
/// first, the text never.
fn split(mut el: El, out: &mut Vec<Node>, inside: bool, budget: &mut usize) {
    let kids = std::mem::take(&mut el.kids);
    if kids.iter().all(is_phrasing) {
        el.kids = kids;
        return out.push(Node::El(el));
    }
    let anchored = el.attr("id").is_some() || el.attr("title").is_some();
    if inside && *budget == 0 && !anchored {
        return append(out, kids);
    }
    let flush = |run: &mut Vec<Node>, el: &mut El, out: &mut Vec<Node>, budget: &mut usize| {
        let mut kids = std::mem::take(run);
        kids.shrink_to_fit();
        if kids.iter().all(is_blank) {
            return out.extend(kids);
        }
        if !spend(el, budget) {
            if inside {
                return out.extend(kids);
            }
            // A paragraph goes without its look, but stays a paragraph.
            el.attrs.retain(|(n, _)| n == "id");
        }
        let (name, attrs) = (el.name.clone(), el.attrs.clone());
        out.push(Node::El(El { name, attrs, kids }));
        // An anchor stands once, and so does a long explanation.
        el.attrs.retain(|(n, _)| n != "id" && n != "title");
    };
    let mut run = vec![];
    for k in kids {
        if is_phrasing(&k) {
            run.push(k);
            continue;
        }
        flush(&mut run, &mut el, out, budget);
        let mut k = k;
        // No text came before: these belong to this block.
        for name in ["id", "title"] {
            let Some(i) = el.attrs.iter().position(|(n, _)| n == name) else {
                continue;
            };
            let attr = el.attrs.remove(i);
            match &mut k {
                Node::El(b) if b.attr(name).is_none() => b.attrs.push(attr),
                _ if name == "id" => out.push(mark(attr)),
                _ => {}
            }
        }
        out.push(if inside { wrap(&el, k, budget) } else { k });
    }
    flush(&mut run, &mut el, out, budget);
}
/// A link around blocks stays one element around all of them, as HTML allows
/// for links alone, because its address may be long. The text before and
/// after the blocks gets a link of its own, so that it stays in the line it
/// stands in; around a long address it goes into the one link too.
fn block_link(mut el: El, out: &mut Vec<Node>, budget: &mut usize) {
    let mut before = std::mem::take(&mut el.kids);
    let Some(first) = before.iter().position(|k| !is_phrasing(k)) else {
        el.kids = before;
        return out.push(Node::El(el));
    };
    let mut blocks = before.split_off(first);
    let last = blocks.iter().rposition(|k| !is_phrasing(k)).unwrap_or(0);
    let mut after = blocks.split_off(last + 1);
    let long = el.attr("href").is_some_and(|a| escape(a).len() > COPIED);
    if long || !spend(&el, budget) || !spend(&el, budget) {
        before.append(&mut blocks);
        before.append(&mut after);
        blocks = std::mem::take(&mut before);
    }
    for (name, kids) in [("a", before), (BLOCK_LINK, blocks), ("a", after)] {
        // Nothing to click on.
        if !kids.iter().any(|k| visible(k) && !is(k, &["hr"])) {
            out.extend(kids);
            continue;
        }
        let kids = if name == "a" { kids } else { paragraphs(kids) };
        let (name, attrs) = (name.to_string(), el.attrs.clone());
        out.push(Node::El(El { name, attrs, kids }));
        // An anchor stands once, and so does a long explanation.
        el.attrs.retain(|(n, _)| n != "id" && n != "title");
    }
    out.extend(el.attrs.into_iter().filter(|(n, _)| n == "id").map(mark));
}
// Whether one more copy of the element is within the budget.
fn spend(el: &El, budget: &mut usize) -> bool {
    let attr = |(n, v): &(String, String)| 60 + n.len() + escape(v).len();
    let cost = 200 + el.attrs.iter().map(attr).sum::<usize>();
    let enough = *budget >= cost;
    *budget = if enough { *budget - cost } else { 0 };
    enough
}
/// An empty place that carries an anchor.
fn mark(id: (String, String)) -> Node {
    Node::El(El {
        name: "span".into(),
        attrs: vec![id],
        kids: vec![],
    })
}

/// Formatting around a block, moved to the text inside the block.
fn wrap(format: &El, block: Node, budget: &mut usize) -> Node {
    let Node::El(mut b) = block else {
        return block;
    };
    if b.name == "hr" || !spend(format, budget) {
        return Node::El(b);
    }
    let kids = std::mem::take(&mut b.kids);
    // Between list items and rows there is no text to format.
    if matches!(
        b.name.as_str(),
        "ul" | "ol" | "dl" | "table" | "tbody" | "tr"
    ) {
        let inside = kids.into_iter().map(|k| wrap(format, k, budget));
        b.kids = inside.collect();
    } else {
        let mut inner = El {
            name: format.name.clone(),
            attrs: format.attrs.clone(),
            kids,
        };
        inner.attrs.retain(|(n, _)| n != "id" && n != "title");
        split(inner, &mut b.kids, true, budget);
        b.kids.shrink_to_fit();
    }
    Node::El(b)
}

/// Content for a heading or for `pre`: blocks become lines. `spaces` keeps
/// white space between elements as it is.
fn phrasing(nodes: Vec<Node>, spaces: bool) -> Vec<Node> {
    let mut out: Vec<Node> = vec![];
    let mut after_block = false;
    for n in nodes {
        if is_blank(&n) && spaces {
            after_block &= !matches!(&n, Node::Text(t) if t.contains('\n'));
            out.push(n);
            continue;
        }
        if is_blank(&n) || is(&n, &["hr"]) {
            if !out.is_empty() && !after_block {
                out.push(Node::Text(" ".into()));
            }
            continue;
        }
        let block = !is_phrasing(&n);
        if (block || after_block) && !out.is_empty() {
            out.push(element("br", vec![]));
        }
        after_block = block;
        match n {
            Node::El(mut e) if e.name == BLOCK_LINK => {
                e.name = "a".into();
                e.kids = phrasing(e.kids, spaces);
                out.push(Node::El(e));
            }
            Node::El(e) if block => {
                out.extend(e.attrs.into_iter().filter(|(n, _)| n == "id").map(mark));
                out.extend(phrasing(e.kids, spaces));
            }
            n => out.push(n),
        }
    }
    out
}

// Terms, each followed by its definitions.
fn definitions(kids: &[Node]) -> bool {
    kids.iter().all(|k| is(k, &["dt", "dd"]))
        && kids.first().is_some_and(|k| is(k, &["dt"]))
        && kids.last().is_some_and(|k| is(k, &["dd"]))
}

fn table_of(mut el: El) -> Vec<Node> {
    let kids = std::mem::take(&mut el.kids);
    let mut out = table(kids);
    // The attributes of the table that was found, if any is left.
    let made = out.iter_mut().rev().find(|n| is(n, &["table"]));
    if let Some(Node::El(t)) = made {
        t.attrs = el.attrs;
    }
    out
}
/// Rows and cells, in whatever order they come, as one table. Text that
/// stands between the cells goes before it, as browsers do.
fn table(parts: Vec<Node>) -> Vec<Node> {
    fn rows(parts: Vec<Node>, loose: &mut Vec<Node>, caption: &mut Vec<Node>, out: &mut Vec<Node>) {
        let mut open = false; // whether the last row was made here
        for part in blank_out(parts) {
            match part {
                Node::El(cell) if matches!(cell.name.as_str(), "td" | "th") => {
                    if !open {
                        out.push(element("tr", vec![]));
                    }
                    open = true;
                    if let Some(Node::El(row)) = out.last_mut() {
                        row.kids.push(Node::El(cell));
                    }
                    continue;
                }
                Node::El(mut row) if row.name == "tr" => {
                    let kids = blank_out(std::mem::take(&mut row.kids));
                    let (cells, other) = kids.into_iter().partition(|k| is(k, &["td", "th"]));
                    row.kids = cells;
                    loose.extend::<Vec<Node>>(other);
                    if !row.kids.is_empty() {
                        out.push(Node::El(row));
                    }
                }
                Node::El(e) if e.name == "caption" && caption.is_empty() => {
                    caption.push(Node::El(e))
                }
                Node::El(e) if matches!(e.name.as_str(), "tbody" | "thead" | "tfoot") => {
                    rows(e.kids, loose, caption, out)
                }
                Node::El(mut e) if e.name == "caption" => {
                    e.name = "div".into();
                    loose.push(Node::El(e));
                }
                n => loose.push(n),
            }
            open = false;
        }
    }
    // Old HTML has the foot of a table before its body.
    let (foot, mut parts): (Vec<Node>, _) = parts.into_iter().partition(|n| is(n, &["tfoot"]));
    parts.extend(foot);
    let (mut loose, mut caption, mut body) = (vec![], vec![], vec![]);
    rows(parts, &mut loose, &mut caption, &mut body);
    if body.is_empty() {
        for c in &mut caption {
            rename(c, &["caption"], "div");
        }
        loose.extend(caption);
        return orphans(loose);
    }
    caption.push(element("tbody", body));
    let mut loose = orphans(loose);
    loose.push(element("table", caption));
    loose
}

/// Readings above the text. What does not fit becomes plain text.
fn ruby(el: &mut El) {
    // The brackets for programs that do not know ruby.
    el.kids.retain(|k| !is(k, &["rp"]));
    let kids = phrasing(std::mem::take(&mut el.kids), false);
    let mut base = false; // something that the next reading belongs to
    let mut good = true;
    for k in &kids {
        if is(k, &["rt"]) {
            good &= base;
            base = false;
        } else if !is_blank(k) {
            base = true;
        }
    }
    if good && !base && !kids.iter().all(is_blank) {
        el.kids = kids;
    } else {
        el.name = "span".into();
        el.kids = orphans(kids);
    }
}

/// The text of an HTML fragment without its look, blocks apart by a space.
pub fn plain(html: &str) -> String {
    fn add(nodes: &[Node], out: &mut String) {
        for n in nodes {
            match n {
                Node::Text(t) => out.push_str(t),
                Node::El(e) => {
                    let apart = !soup::INLINE.contains(&e.name.as_str());
                    out.push_str(if apart { " " } else { "" });
                    add(&e.kids, out);
                    out.push_str(if apart { " " } else { "" });
                }
            }
        }
    }
    let mut out = String::new();
    add(&soup::parse_within(html, soup::PAGE), &mut out);
    squash(&out)
}

/// The name of an anchor of the page. It is kept apart from the names
/// BookWeave uses itself.
fn anchor(id: &str) -> Option<String> {
    let name = safe_name(id)?;
    Some(format!("u-{name}"))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = s
            .get(i + 1..i + 3)
            .filter(|h| b[i] == b'%' && h.bytes().all(|c| c.is_ascii_hexdigit()));
        if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn is_language(s: &str) -> bool {
    s.len() <= 35
        && s.split('-').enumerate().all(|(i, p)| {
            let first = i == 0;
            (if first { 2..=8 } else { 1..=8 }).contains(&p.len())
                && p.bytes()
                    .all(|b| b.is_ascii_alphabetic() || !first && b.is_ascii_digit())
        })
}

/// A link that leads out of the book, or None when it is not one for a book:
/// only the web and mail. `base` completes "/works/1" and "//site/works/1".
pub fn web_address(href: &str, base: &str) -> Option<String> {
    // Browsers ignore line ends and tabs inside an address.
    let href: String = href
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>();
    let lower = href.to_ascii_lowercase();
    let full = if lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("mailto:")
    {
        href
    } else if href.starts_with('/') {
        let (scheme, rest) = base.split_once("://")?;
        if href.starts_with("//") {
            format!("{scheme}:{href}")
        } else {
            let host = rest.split(['/', '?', '#']).next()?;
            format!("{scheme}://{host}{href}")
        }
    } else {
        return None;
    };
    if full.len() > ADDRESS {
        return None;
    }
    let (scheme, rest) = full.split_once(':')?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme == "mailto" {
        if !rest.contains('@') {
            return None;
        }
    } else {
        let host = rest.strip_prefix("//")?.split(['/', '?', '#']).next()?;
        let host = host.split_once('@').map_or(host, |(_, h)| h);
        let (name, port) = host.split_once(':').unwrap_or((host, "80"));
        let good = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_');
        let label = |l: &str| l.starts_with(char::is_alphanumeric) && l.chars().all(good);
        let digits = port.bytes().all(|b| b.is_ascii_digit());
        let name = name.strip_suffix('.').unwrap_or(name);
        if !name.split('.').all(label)
            || !digits
            || !port.is_empty() && port.parse::<u16>().is_err()
        {
            return None;
        }
    }
    let mut out = format!("{scheme}:");
    let b = rest.as_bytes();
    let anchor = rest.find('#').unwrap_or(rest.len());
    for (i, c) in rest.char_indices() {
        let escaped = |k: usize| b.get(i + k).is_some_and(u8::is_ascii_hexdigit);
        match c {
            '#' if i > anchor => out.push_str("%23"),
            '%' if !(escaped(1) && escaped(2)) => out.push_str("%25"),
            '"' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}' | '[' | ']' => {
                out.push_str(&format!("%{:02X}", c as u32))
            }
            c if c.is_whitespace() => {
                let mut buf = [0; 4];
                for b in c.encode_utf8(&mut buf).bytes() {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
            c => out.push(c),
        }
    }
    Some(out)
}

/// The allowed declarations of a style.
fn declarations(s: &str) -> String {
    let mut out: Vec<(String, String)> = vec![];
    for d in s.split(';') {
        let Some((k, v)) = d.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '-' | '%');
        let v = v.strip_suffix("!important").unwrap_or(v).trim();
        if PROPS.contains(&k.as_str()) && !v.is_empty() && v.len() < 40 && v.chars().all(plain) {
            out.retain(|(n, _)| *n != k);
            out.push((k, v.to_string()));
        }
    }
    let all: Vec<String> = out.iter().map(|(k, v)| format!("{k}:{v}")).collect();
    all.join(";")
}

fn font_size(v: &str) -> Option<&'static str> {
    Some(match v.trim() {
        "1" => "x-small",
        "2" => "small",
        "3" => "medium",
        "4" => "large",
        "5" => "x-large",
        "6" | "7" => "xx-large",
        "+1" => "larger",
        "+2" | "+3" | "+4" => "x-large",
        "-1" | "-2" | "-3" => "smaller",
        _ => return None,
    })
}
/// Old attributes and elements for the look, as CSS.
fn legacy(el: &mut El) -> String {
    let mut css = String::new();
    match el.name.as_str() {
        "center" => css.push_str("text-align:center;"),
        "big" => css.push_str("font-size:larger;"),
        "tt" => el.name = "code".into(),
        "font" => {
            if let Some(s) = el.attr("size").and_then(font_size) {
                css.push_str(&format!("font-size:{s};"));
            }
        }
        _ => {}
    }
    let align = el.attr("align").map(str::to_ascii_lowercase);
    if let Some(a @ ("left" | "right" | "center" | "justify")) = align.as_deref() {
        if el.name != "table" {
            css.push_str(&format!("text-align:{a};"));
        }
    }
    css
}

fn anchors(n: &Node, ids: &mut HashSet<String>) {
    if let Node::El(el) = n {
        ids.extend(el.attr("id").map(str::to_string));
        el.kids.iter().for_each(|k| anchors(k, ids));
    }
}
fn write(n: &Node, ids: &HashSet<String>, out: &mut String) {
    let el = match n {
        Node::Text(t) => return escape_into(t, out),
        Node::El(el) => el,
    };
    let name = if el.name == BLOCK_LINK { "a" } else { &el.name };
    out.push('<');
    out.push_str(name);
    for (n, v) in &el.attrs {
        // A link to an anchor that is not in the page would lead nowhere.
        if n == "href" && v.strip_prefix('#').is_some_and(|id| !ids.contains(id)) {
            continue;
        }
        out.push_str(&format!(" {n}=\"{}\"", escape(v)));
    }
    if matches!(el.name.as_str(), "br" | "hr" | "img" | "wbr") {
        return out.push_str("/>");
    }
    out.push('>');
    for k in &el.kids {
        write(k, ids, out);
    }
    out.push_str("</");
    out.push_str(name);
    out.push('>');
}
