//! Strict XML: a document is well-formed, or it is an error.
//!
//! After `parse` in BookSplice `src/check.rs` and `src/epub.rs`, commit
//! 6f810c7, joined into one. DOCTYPE is only `<!DOCTYPE html>`, and there
//! are no CDATA sections and comments: the books here have none.

use super::entities::shown;

pub struct El<'a> {
    pub name: &'a str,
    pub attrs: Vec<(&'a str, String)>,
    /// Where the content stands in the document.
    pub inner: (usize, usize),
}
impl El<'_> {
    pub fn attr(&self, name: &str) -> Option<&str> {
        let found = self.attrs.iter().find(|(n, _)| *n == name);
        found.map(|(_, v)| v.as_str())
    }
}

fn name_len(s: &str) -> usize {
    let start = |c: char| c.is_ascii_alphabetic() || c == '_';
    if !s.starts_with(start) {
        return 0;
    }
    s.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')))
        .unwrap_or(s.len())
}

/// Text with its entities resolved; an error names the bad one.
pub fn unescape(s: &str) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        let (name, after) = rest.split_once(';').ok_or("a bare &")?;
        out.push(match name {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            _ => return Err("an unknown entity".into()),
        });
        rest = after;
    }
    out.push_str(rest);
    Ok(out)
}

/// The text of an element without the tags in it, as one line.
pub fn text(doc: &str, el: &El) -> String {
    let mut out = String::new();
    for part in doc[el.inner.0..el.inner.1].split('<') {
        // What follows a tag; the first part follows none.
        out.push_str(part.split_once('>').map_or(part, |(_, t)| t));
    }
    super::entities::squash(&unescape(&out).unwrap_or_default())
}

/// All elements in the order of their start tags.
pub fn parse(doc: &str) -> Result<Vec<El<'_>>, String> {
    if !doc.chars().all(shown) {
        return Err("a character that XML forbids".into());
    }
    let mut els: Vec<El> = vec![];
    let mut open: Vec<usize> = vec![];
    let mut i = 0;
    let body = doc.strip_prefix("<?xml version=\"1.0\" encoding=\"utf-8\"?>");
    let body = body.ok_or("no XML declaration")?;
    i += doc.len() - body.len();
    if let Some(rest) = body.trim_start().strip_prefix("<!DOCTYPE html>") {
        i = doc.len() - rest.len();
    }
    while i < doc.len() {
        let next = doc[i..].find('<').map_or(doc.len(), |k| i + k);
        let between = &doc[i..next];
        if open.is_empty() && !between.trim().is_empty() {
            return Err("text outside the document".into());
        }
        unescape(between)?;
        if between.contains("]]>") {
            return Err("a stray ]]>".into());
        }
        i = next;
        if i == doc.len() {
            break;
        }
        if let Some(rest) = doc[i..].strip_prefix("</") {
            let name = &rest[..name_len(rest)];
            if !rest[name.len()..].starts_with('>') {
                return Err("a bad end tag".into());
            }
            match open.pop() {
                Some(k) if els[k].name == name => els[k].inner.1 = i,
                Some(k) => return Err(format!("<{}> is closed by </{name}>", els[k].name)),
                None => return Err(format!("</{name}> closes nothing")),
            }
            i += 2 + name.len() + 1;
            continue;
        }
        if open.is_empty() && !els.is_empty() {
            return Err("more than one root element".into());
        }
        let name = &doc[i + 1..i + 1 + name_len(&doc[i + 1..])];
        if name.is_empty() {
            return Err("a bad tag".into());
        }
        let bad = || format!("a bad attribute in <{name}>");
        let mut attrs: Vec<(&str, String)> = vec![];
        i += 1 + name.len();
        let closed = loop {
            let rest = doc[i..].trim_start();
            let spaced = rest.len() < doc.len() - i;
            i = doc.len() - rest.len();
            if rest.starts_with("/>") {
                i += 2;
                break true;
            }
            if rest.starts_with('>') {
                i += 1;
                break false;
            }
            let attr = &rest[..name_len(rest)];
            let value = rest[attr.len()..].strip_prefix("=\"").ok_or_else(bad)?;
            let value = &value[..value.find('"').ok_or_else(bad)?];
            if attr.is_empty() || !spaced || value.contains('<') {
                return Err(bad());
            }
            if attrs.iter().any(|(n, _)| *n == attr) {
                return Err(bad());
            }
            attrs.push((attr, unescape(value)?));
            i += attr.len() + 2 + value.len() + 1;
        };
        if !closed {
            open.push(els.len());
        }
        els.push(El {
            name,
            attrs,
            inner: (i, i),
        });
    }
    match open.pop() {
        Some(k) => Err(format!("<{}> is not closed", els[k].name)),
        None if els.is_empty() => Err("no content".into()),
        None => Ok(els),
    }
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn strict() {
        let doc = |s: &str| format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{s}");
        let good = doc("<!DOCTYPE html>\n<a b=\"1 &amp; 2\"><c/>x &lt; y<d>é</d></a>\n");
        let els = parse(&good).unwrap();
        assert_eq!(els.len(), 3);
        assert_eq!(els[0].attr("b"), Some("1 & 2"));
        assert_eq!(super::text(&good, &els[0]), "x < yé");
        for bad in [
            "",
            "<a>",
            "</a>",
            "<a></b>",
            "<a><b></a></b>",
            "<a/><b/>",
            "x<a/>",
            "<a>&nbsp;</a>",
            "<a>&</a>",
            "<a b=c/>",
            "<a b='1'/>",
            "<a b/>",
            "<a b=\"1\" b=\"2\"/>",
            "<a b=\"1\"c=\"2\"/>",
            "<a b=\"<\"/>",
            "<a b=\"1",
            "<a>\u{1}</a>",
            "<a><!-- c --></a>",
            "< a/>",
        ] {
            assert!(parse(&doc(bad)).is_err(), "{bad}");
        }
        assert!(parse("<a/>").is_err());
    }
}
