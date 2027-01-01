//! Reads a finished EPUB again and looks for everything that can be wrong
//! with it: damaged data, XML errors, files that are missing or not listed,
//! links that lead nowhere, scripts and remote resources.
//!
//! After BookSplice `src/check.rs`, commit 6f810c7. It checks the books
//! BookWeave writes, not any EPUB: what BookWeave never writes is an error.

use super::{package, xml, zip, Error};
use std::collections::{HashMap, HashSet};

/// What the check has read.
#[derive(Clone, Debug, PartialEq)]
pub struct Contents {
    /// The site and the work's ID, see [`super::identifier`].
    pub identifier: String,
    pub title: String,
    /// File and title of each entry of the contents: first the page about
    /// the work, then the chapters, then the end notes if there are any.
    pub toc: Vec<(String, String)>,
}

/// Elements that run something, load something or ask for something.
const FORBIDDEN: &[&str] = &[
    "applet", "audio", "base", "button", "embed", "form", "frame", "iframe", "input", "math",
    "meta", "object", "script", "select", "source", "style", "svg", "textarea", "video",
];

/// Checks a finished book. An error means: do not use this file.
pub fn check(book: &[u8]) -> Result<Contents, Error> {
    let files = zip::read(book)?;
    inspect(&files).map_err(Error::Damaged)
}

fn string<'a>(files: &HashMap<&str, &'a [u8]>, name: &str) -> Result<&'a str, String> {
    let bytes = files.get(name).ok_or(format!("{name} is missing"))?;
    std::str::from_utf8(bytes).map_err(|_| format!("{name}: not UTF-8"))
}

fn inspect(files: &[(String, Vec<u8>)]) -> Result<Contents, String> {
    let all: HashMap<&str, &[u8]> = files
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let named = |name: &str, e: String| format!("{name}: {e}");
    let container = string(&all, "META-INF/container.xml")?;
    let els = xml::parse(container).map_err(|e| named("container.xml", e))?;
    let root = els.iter().find(|e| e.name == "rootfile");
    let opf_name = "OEBPS/content.opf";
    if root.and_then(|e| e.attr("full-path")) != Some(opf_name) {
        return Err("container.xml does not name the package".into());
    }

    // The package: details, the list of files and the reading order.
    let opf = string(&all, opf_name)?;
    let els = xml::parse(opf).map_err(|e| named("content.opf", e))?;
    let one = |name: &str| {
        let found = els.iter().find(|e| e.name == name);
        let text = found.map(|e| xml::text(opf, e)).unwrap_or_default();
        if text.is_empty() {
            Err(format!("content.opf: no {name}"))
        } else {
            Ok(text)
        }
    };
    let (identifier, title) = (one("dc:identifier")?, one("dc:title")?);
    one("dc:language")?;
    let modified = |e: &&xml::El| e.attr("property") == Some("dcterms:modified");
    if els.iter().filter(modified).count() != 1 {
        return Err("content.opf: no date".into());
    }
    let mut items: HashMap<&str, (&str, &str)> = HashMap::new(); // by ID
    let mut listed = HashSet::from(["META-INF/container.xml", opf_name]);
    let (mut nav, mut ncx) = (None, None);
    for e in els.iter().filter(|e| e.name == "item") {
        let get = |a| e.attr(a).ok_or(format!("content.opf: an item without {a}"));
        let (id, href, media) = (get("id")?, get("href")?, get("media-type")?);
        let found = files
            .iter()
            .find(|(n, _)| n.strip_prefix("OEBPS/") == Some(href));
        let (path, bytes) = found.ok_or(format!("{href} is missing"))?;
        if !listed.insert(path) || items.insert(id, (href, media)).is_some() {
            return Err(format!("{href} is listed twice"));
        }
        match media {
            package::XHTML | "text/css" => {}
            package::NCX => ncx = Some(href),
            _ => {
                if package::picture(bytes).map(|p| p.1) != Some(media) {
                    return Err(format!("{href} is not a picture"));
                }
            }
        }
        if e.attr("properties") == Some("nav") {
            nav = Some(href);
        }
    }
    if let Some((name, _)) = files.iter().find(|(n, _)| !listed.contains(n.as_str())) {
        return Err(format!("{name} is not listed"));
    }
    let mut order = vec![];
    for e in els.iter().filter(|e| e.name == "itemref") {
        let item = e.attr("idref").and_then(|id| items.get(id));
        match item {
            Some((href, package::XHTML)) if !order.contains(href) => order.push(*href),
            _ => return Err("content.opf: the reading order".into()),
        }
    }

    // The pages: their anchors first, then what they link to.
    let mut docs = HashMap::new();
    let mut anchors: HashMap<&str, HashSet<String>> = HashMap::new();
    for (href, media) in items.values().copied() {
        let source = match media {
            package::XHTML | package::NCX | "text/css" => string(&all, &format!("OEBPS/{href}"))?,
            _ => continue,
        };
        if media == "text/css" {
            if source.contains("url(") || source.contains('@') {
                return Err(format!("{href} loads something"));
            }
            continue;
        }
        let els = xml::parse(source).map_err(|e| named(href, e))?;
        let ids = anchors.entry(href).or_default();
        for e in &els {
            if media == package::XHTML {
                harmless(e).map_err(|m| named(href, m))?;
            }
            if let Some(id) = e.attr("id") {
                if !ids.insert(id.to_string()) {
                    return Err(format!("{href}: the anchor {id} is there twice"));
                }
            }
        }
        docs.insert(href, (source, els));
    }
    for (href, (_, els)) in &docs {
        for e in els {
            for link in ["href", "src"].iter().filter_map(|a| e.attr(a)) {
                let outside = ["https://", "http://", "mailto:"];
                if e.name == "a" && outside.iter().any(|s| link.starts_with(s)) {
                    continue;
                }
                let (file, anchor) = link.split_once('#').unwrap_or((link, ""));
                let file = if file.is_empty() { href } else { file };
                // A picture has to be one.
                let fits = |m: &str| e.name != "img" || m.starts_with("image/");
                let known = items.values().any(|(h, m)| *h == file && fits(m));
                let there = |ids: &HashSet<String>| ids.contains(anchor);
                if !known || !anchor.is_empty() && !anchors.get(file).is_some_and(there) {
                    return Err(format!("{href}: {link} leads nowhere"));
                }
            }
        }
    }

    // The contents, for new and for old programs, lead to all pages.
    let (source, els) = nav.and_then(|n| docs.get(n)).ok_or("no contents")?;
    let toc: Vec<(String, String)> = els
        .iter()
        .filter(|e| e.name == "a")
        .map(|e| {
            let href = e.attr("href").unwrap_or("").to_string();
            (href, xml::text(source, e))
        })
        .collect();
    let (source, els) = ncx.and_then(|n| docs.get(n)).ok_or("no toc.ncx")?;
    let targets = els.iter().filter_map(|e| e.attr("src"));
    let labels = els.iter().filter(|e| e.name == "text").skip(1);
    let old: Vec<(String, String)> = targets
        .zip(labels)
        .map(|(t, l)| (t.to_string(), xml::text(source, l)))
        .collect();
    let mut read = order.iter().copied();
    let same = toc.iter().all(|(h, _)| read.next() == Some(h)) && read.next().is_none();
    if toc.is_empty() || !same || old != toc || toc.iter().any(|(_, t)| t.is_empty()) {
        return Err("the contents do not fit the pages".into());
    }
    Ok(Contents {
        identifier,
        title,
        toc,
    })
}

// Nothing on a page runs, asks or loads. Links are looked at elsewhere.
fn harmless(e: &xml::El) -> Result<(), String> {
    if FORBIDDEN.contains(&e.name) {
        return Err(format!("<{}> is not allowed", e.name));
    }
    if e.name == "img" && (e.attr("src").is_none() || e.attr("alt").is_none()) {
        return Err("a picture without its file or description".into());
    }
    for (n, v) in &e.attrs {
        let loads = matches!(*n, "srcset" | "poster" | "background" | "data" | "action");
        let style = *n == "style" && v.contains(['(', '\\', '@']);
        if loads || style || n.starts_with("on") {
            return Err(format!("the attribute {n} is not allowed"));
        }
    }
    Ok(())
}
