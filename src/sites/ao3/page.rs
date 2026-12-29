//! A work from the pages of AO3.
//!
//! Only reading: [`super::address`] makes the requests, the caller sends them
//! through the queue and gives the answers here. How AO3 builds its pages:
//! `app/views/works/` and `app/views/chapters/` in otwarchive at the commit
//! named in `docs/sites/ao3.md`; what saved pages confirm: the same page,
//! "Pages of a work".
//!
//! Everything AO3 does not write in a place is an error, so that no text is
//! lost without a word. A [`NoWork::Unknown`] names the place, not the text.

#[cfg(test)]
mod tests;

use super::super::{Answer, Url};
use super::answer::{child, page, unknown, work as work_part, NoWork, Page};
use super::download::{authors, language_code, progress, series};
use super::{address, email, tree, SITE};
use crate::book::soup::{self, El, Node};
use crate::work::{is_date, Chapter, Work};
use std::collections::HashSet;

/// The whole work, from the answer to [`address::whole`].
#[derive(Clone, Debug, PartialEq)]
pub struct Whole {
    /// Its chapters have their `site_id`, except in a work planned with one
    /// chapter: see [`Whole::name_chapter`].
    pub work: Work,
    /// See [`Check::stamp`].
    pub stamp: Option<u64>,
    /// See [`Check::words`].
    pub words: Option<u64>,
    /// As in [`super::download::Download`].
    pub damaged_details: bool,
    pub damaged_chapters: Vec<usize>,
}
impl Whole {
    /// Is an ID missing? Then ask once for [`address::list`] and give the
    /// result of [`list`] to [`Whole::name_chapter`].
    pub fn needs_list(&self) -> bool {
        self.work.chapters.iter().any(|c| c.site_id.is_none())
    }

    /// Gives the only chapter its ID. False when the list has more chapters:
    /// the work has grown meanwhile and has to be loaded again.
    pub fn name_chapter(&mut self, list: &[String]) -> bool {
        match (self.work.chapters.as_mut_slice(), list) {
            ([chapter], [id]) => {
                chapter.site_id = Some(id.clone());
                true
            }
            _ => false,
        }
    }
}

/// What one page tells about changes: "Changes" in `docs/sites/ao3.md`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// When the work was last changed, in seconds since 1970. A correction
    /// moves it too. AO3 may leave it out.
    pub stamp: Option<u64>,
    /// The IDs of all chapters in their order. `None`: the page does not name
    /// the only chapter of a work planned with one. Then nothing is known
    /// about the ID; it does not mean that the chapter is another one.
    pub chapters: Option<Vec<String>>,
    /// A hint where there is no `stamp`.
    pub words: Option<u64>,
}

/// Reads the answer to [`address::whole`].
pub fn whole(answer: &Answer) -> Result<Whole, NoWork> {
    let page = page(answer)?;
    let parts = parts(&page)?;
    let (mut work, stated) = details(&page.work, parts.meta)?;

    let mut damaged_details = email::damaged(parts.meta);
    let mut chapters = None;
    for e in content(parts.skin, "the work")? {
        if e.attr("id") == Some("chapters") && chapters.is_none() {
            chapters = Some(&e.kids);
            continue;
        }
        let before = tree::has_class(e, "preface") && !tree::has_class(e, "afterword");
        if before == chapters.is_some() || !tree::has_class(e, "preface") {
            return Err(unknown("text outside the chapters"));
        }
        damaged_details |= email::damaged(&e.kids);
        if before {
            preface(&e.kids, &mut work)?;
        } else {
            work.end_notes = afterword(&e.kids)?;
        }
    }
    if work.title.is_empty() {
        return Err(unknown("no title"));
    }
    let chapters = chapters.ok_or_else(|| unknown("no chapters"))?;
    let mut damaged_chapters = vec![];
    work.chapters = read_chapters(chapters, &page.work, &mut damaged_chapters)?;
    let found = work.chapters.len();
    if found < stated {
        return Err(NoWork::FewChapters { stated, found });
    }
    if found == 0 {
        return Err(unknown("no chapters"));
    }
    Ok(Whole {
        stamp: stamp(&page, &parts)?,
        words: words(parts.meta),
        work,
        damaged_details,
        damaged_chapters,
    })
}

/// Reads the answer to [`address::check`]. The page of the whole work is fine
/// too.
pub fn check(answer: &Answer) -> Result<Check, NoWork> {
    let page = page(answer)?;
    let parts = parts(&page)?;
    let (_, stated) = details(&page.work, parts.meta)?;
    let mut chapters = menu(page.source)?;
    if chapters.is_empty() {
        let text = tree::elements(parts.skin).find(|e| e.attr("id") == Some("chapters"));
        let text = text.ok_or_else(|| unknown("no chapters"))?;
        for e in tree::elements(&text.kids).filter(|e| tree::has_class(e, "chapter")) {
            chapters.push(heading(e, &page.work)?.1);
        }
        if chapters.is_empty() && stated == 1 && child(&text.kids, "userstuff").is_some() {
            return Ok(Check {
                stamp: stamp(&page, &parts)?,
                chapters: None,
                words: words(parts.meta),
            });
        }
    }
    all_different(&chapters)?;
    if chapters.len() < stated || chapters.is_empty() {
        let found = chapters.len();
        return Err(NoWork::FewChapters { stated, found });
    }
    Ok(Check {
        stamp: stamp(&page, &parts)?,
        chapters: Some(chapters),
        words: words(parts.meta),
    })
}

/// Reads the answer to [`address::list`]: the IDs of all chapters.
pub fn list(answer: &Answer) -> Result<Vec<String>, NoWork> {
    let page = page(answer)?;
    let index = tree::elements(&page.main)
        .find(|e| tree::has_class(e, "chapter") && tree::has_class(e, "index"))
        .ok_or_else(|| unknown("no list of chapters"))?;
    let mut out = vec![];
    for li in tree::elements(&index.kids) {
        out.push(chapter_link(&li.kids, &page.work)?);
    }
    if out.is_empty() {
        return Err(unknown("an empty list of chapters"));
    }
    all_different(&out)?;
    Ok(out)
}

/// Where things are on the page of a work or a chapter.
struct Parts<'a> {
    /// The buttons above the work.
    buttons: &'a [Node],
    /// The list of details.
    meta: &'a [Node],
    /// The work with its title, texts and chapters.
    skin: &'a [Node],
}

/// The parts, and nothing with content beside them. A text that ends too
/// early, through a stray end tag or nesting deeper than the parser follows,
/// would leave its rest there.
fn parts<'a>(page: &'a Page) -> Result<Parts<'a>, NoWork> {
    let main = &page.main;
    let work = work_part(main).ok_or_else(|| unknown("no work on the page"))?;
    let after = main
        .iter()
        .skip_while(|n| !matches!(n, Node::El(e) if e == work))
        .skip(1);
    let mut comments = false;
    for n in after {
        match n {
            // They are not ours, but they are always there. Without them the
            // page's main part has ended too early.
            Node::El(e) if e.attr("id") == Some("feedback") => {
                comments = true;
                break;
            }
            n if tree::has_content(std::slice::from_ref(n)) => {
                return Err(unknown("text after the work"))
            }
            _ => {}
        }
    }
    if !comments {
        return Err(unknown("no comments after the work"));
    }

    let (mut buttons, mut meta, mut skin) = (None, None, None);
    for e in content(&work.kids, "the page")? {
        let class = |c| tree::has_class(e, c);
        if e.attr("id") == Some("work-skin") {
            for e in content(&e.kids, "the work")? {
                if e.attr("id") != Some("workskin") || skin.is_some() {
                    return Err(unknown("text beside the work"));
                }
                skin = Some(&e.kids[..]);
            }
        } else if skin.is_some() {
            return Err(unknown("text after the work"));
        } else if class("navigation") {
            buttons = Some(&e.kids[..]);
        } else if let Some(list) = child(&e.kids, "meta") {
            meta = Some(&list.kids[..]);
        } else if !class("landmark") {
            return Err(unknown("text before the work"));
        }
    }
    Ok(Parts {
        buttons: buttons.unwrap_or_default(),
        meta: meta.ok_or_else(|| unknown("no details of the work"))?,
        skin: skin.ok_or_else(|| unknown("no text of the work"))?,
    })
}

/// The children with something to read; text of its own is an error.
fn content<'a>(nodes: &'a [Node], place: &str) -> Result<Vec<&'a El>, NoWork> {
    let mut out = vec![];
    for n in nodes {
        match n {
            _ if !tree::has_content(std::slice::from_ref(n)) => {}
            Node::El(e) => out.push(e),
            Node::Text(_) => return Err(unknown(format!("text outside its place in {place}"))),
        }
    }
    Ok(out)
}

/// The time stamp in the links for downloads. They are read, not followed.
fn stamp(page: &Page, parts: &Parts) -> Result<Option<u64>, NoWork> {
    let mut found = None;
    for a in tree::links(parts.buttons) {
        let Some(url) = a.attr("href").and_then(absolute) else {
            continue;
        };
        // The page belongs to the address that was asked, or nothing on it
        // may be saved under that ID.
        if address::in_path(url.path()).is_some_and(|l| l.work != page.work) {
            return Err(unknown("the page of another work"));
        }
        if !url.path().starts_with("/downloads/") {
            continue;
        }
        let mut query = url.query_pairs();
        if let Some((_, value)) = query.find(|(name, _)| name == "updated_at") {
            found = found.or(value.parse().ok());
        }
    }
    Ok(found)
}

fn absolute(href: &str) -> Option<Url> {
    let base = Url::parse(&format!("https://{}/", SITE.hosts[0])).ok()?;
    base.join(href).ok()
}

/// The chapter IDs in the menu of a page with one chapter; empty without a
/// menu. The tree does not have it, so it is taken from the source, before
/// the author's style sheet and texts.
fn menu(source: &str) -> Result<Vec<String>, NoWork> {
    let head = source.split("id=\"work-skin\"").next().unwrap_or_default();
    let Some((_, menu)) = head.split_once("name=\"selected_id\"") else {
        return Ok(vec![]);
    };
    let (_, menu) = menu.split_once('>').unwrap_or_default();
    let (menu, _) = menu
        .split_once("</select")
        .ok_or_else(|| unknown("the menu of chapters has no end"))?;
    fn options(nodes: &[Node], out: &mut Vec<Option<String>>) {
        for e in tree::elements(nodes) {
            if e.name == "option" {
                let id = e.attr("value").filter(|v| is_id(v));
                out.push(id.map(str::to_string));
            }
            options(&e.kids, out);
        }
    }
    let mut out = vec![];
    options(&soup::parse(menu), &mut out);
    let ids: Option<Vec<String>> = out.into_iter().collect();
    ids.filter(|ids| !ids.is_empty())
        .ok_or_else(|| unknown("a menu without chapter IDs"))
}

fn is_id(s: &str) -> bool {
    (1..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

fn all_different(ids: &[String]) -> Result<(), NoWork> {
    let mut seen = HashSet::new();
    if ids.iter().all(|id| seen.insert(id)) {
        Ok(())
    } else {
        Err(unknown("a chapter ID stands twice"))
    }
}

fn words(meta: &[Node]) -> Option<u64> {
    let words = tree::find(meta, &|e| e.name == "dd" && tree::has_class(e, "words"))?;
    tree::text(&words.kids).replace(',', "").parse().ok()
}

/// The work without its texts, and how many chapters the page says it has.
fn details(id: &str, meta: &[Node]) -> Result<(Work, usize), NoWork> {
    let mut work = Work {
        site: SITE.key.into(),
        id: id.into(),
        link: format!("https://{}/works/{id}", SITE.hosts[0]),
        ..Work::default()
    };
    let mut stated = None;
    for e in tree::elements(meta).filter(|e| e.name == "dd") {
        let class = |c| tree::has_class(e, c);
        let names = || -> Vec<String> {
            let links = tree::links(&e.kids).into_iter();
            links.map(|a| tree::text(&a.kids)).collect()
        };
        if class("rating") {
            work.rating = names().join(", ");
        } else if class("warning") {
            work.warnings = names();
        } else if class("fandom") {
            work.fandoms = names();
        } else if class("relationship") {
            work.relationships = names();
        } else if class("character") {
            work.characters = names();
        } else if class("freeform") {
            work.tags = names();
        } else if class("language") {
            // By the name first, so that page and file give the same.
            let code = language_code(&tree::text(&e.kids)).or(e.attr("lang"));
            work.language = code.unwrap_or_default().into();
        } else if class("series") {
            // Beside "Part 2 of A" there are links to the works around it.
            for e in tree::elements(&e.kids) {
                let part = child(&e.kids, "position").map_or(&[][..], |p| &p.kids);
                work.series.extend(series(part));
            }
            for s in &mut work.series {
                s.link = absolute(&s.link).map(String::from).unwrap_or_default();
            }
        } else if class("stats") {
            let list = child(&e.kids, "stats").map_or(&[][..], |l| &l.kids);
            let value = |class| {
                let mut all = tree::elements(list);
                let dd = all.find(|e| e.name == "dd" && tree::has_class(e, class));
                dd.map(|e| tree::text(&e.kids)).unwrap_or_default()
            };
            let date = |class| Some(value(class)).filter(|d| is_date(d));
            work.published = date("published").unwrap_or_default();
            // The page always gives it for a work planned with more than one
            // chapter, the file only when it is another day.
            let updated = date("status").filter(|d| *d != work.published);
            work.updated = updated.unwrap_or_default();
            (stated, work.status) = progress(&value("chapters"));
        }
    }
    let stated = stated.ok_or_else(|| unknown("no number of chapters"))?;
    Ok((work, stated))
}

/// Title, authors, summary and notes of the work.
fn preface(nodes: &[Node], work: &mut Work) -> Result<(), NoWork> {
    let mut bylines = 0;
    for e in content(nodes, "the head of the work")? {
        let class = |c| tree::has_class(e, c);
        let taken = if class("title") {
            put(&mut work.title, tree::text(&e.kids))
        } else if class("byline") {
            work.authors = authors(&e.kids);
            bylines += 1;
            bylines == 1
        } else if class("summary") {
            put(&mut work.summary, quote(e)?)
        } else if class("notes") {
            put(&mut work.notes, quote(e)?)
        } else {
            false
        };
        if !taken {
            return Err(unknown("text outside its place in the head of the work"));
        }
    }
    Ok(())
}

/// The author's notes on the work after the last chapter.
fn afterword(nodes: &[Node]) -> Result<String, NoWork> {
    let mut notes = String::new();
    let mut seen = HashSet::new();
    for e in content(nodes, "the end of the work")? {
        let id = e.attr("id").unwrap_or_default();
        match id {
            "work_endnotes" => notes = quote(e)?,
            // Series and works inspired by this one.
            "series" | "children" => {}
            _ => return Err(unknown("text outside its place at the end of the work")),
        }
        if !seen.insert(id) {
            return Err(unknown("text outside its place at the end of the work"));
        }
    }
    Ok(notes)
}

/// False when there is something already: a second one would replace it.
fn put(place: &mut String, text: String) -> bool {
    let free = place.is_empty();
    if free {
        *place = text;
    }
    free
}

/// The author's text in a box of AO3 with a heading: summary or notes. Empty
/// when the box has only links, such as "See the end of the work".
fn quote(module: &El) -> Result<String, NoWork> {
    let to_the_end = |e: &El| {
        let text = tree::text(&e.kids);
        let inside = |a: &&El| a.attr("href").is_some_and(|h| h.contains('#'));
        text.starts_with("(See the end of the ")
            && text.ends_with(".)")
            && tree::links(&e.kids).iter().any(inside)
    };
    let mut out = String::new();
    // Each part once and in this order: behind a quote that ends too early
    // the author's text could look like any of them.
    let mut last = 0;
    for e in content(&module.kids, "the notes")? {
        let place = match e.name.as_str() {
            "h3" if tree::has_class(e, "heading") => 1,
            // For whom, after what, translated by whom.
            "ul" if tree::has_class(e, "associations") => 2,
            "blockquote" => 3,
            "p" if to_the_end(e) => 4,
            _ => 0,
        };
        if place <= last {
            return Err(unknown("text outside its place in the notes"));
        }
        last = place;
        if place == 3 {
            out = tree::html(&e.kids);
        }
    }
    Ok(out)
}

fn read_chapters(
    nodes: &[Node],
    work: &str,
    damaged: &mut Vec<usize>,
) -> Result<Vec<Chapter>, NoWork> {
    let mut out: Vec<Chapter> = vec![];
    let parts = content(nodes, "the chapters")?;
    let one = parts.iter().any(|e| tree::has_class(e, "userstuff"));
    for e in parts {
        let number = out.len() + 1;
        let chapter = if !one && tree::has_class(e, "chapter") {
            read_chapter(e, work, number)?
        } else if one && tree::has_class(e, "landmark") && out.is_empty() {
            // "Work Text:"
            continue;
        } else if one && tree::has_class(e, "userstuff") && out.is_empty() {
            Chapter {
                body: text(&e.kids, number)?,
                ..Chapter::default()
            }
        } else {
            return Err(unknown("text outside the chapters"));
        };
        if email::damaged(&e.kids) {
            damaged.push(out.len());
        }
        out.push(chapter);
    }
    let ids: Vec<String> = out.iter().filter_map(|c| c.site_id.clone()).collect();
    all_different(&ids)?;
    Ok(out)
}

fn read_chapter(chapter: &El, work: &str, number: usize) -> Result<Chapter, NoWork> {
    let stray = || unknown(format!("text outside its place in chapter {number}"));
    let (title, id) = heading(chapter, work)?;
    let mut out = Chapter {
        site_id: Some(id),
        title,
        ..Chapter::default()
    };
    let (mut titles, mut bylines) = (0, 0);
    for e in content(&chapter.kids, "a chapter")? {
        if tree::has_class(e, "userstuff") {
            if !put(&mut out.body, text(&e.kids, number)?) {
                return Err(unknown(format!("two texts in chapter {number}")));
            }
            continue;
        }
        if !tree::has_class(e, "preface") {
            return Err(stray());
        }
        for e in content(&e.kids, "a chapter")? {
            let class = |c| tree::has_class(e, c);
            let before = out.body.is_empty();
            let known = if class("end") {
                !before && put(&mut out.end_notes, quote(e)?)
            } else if class("summary") {
                before && put(&mut out.summary, quote(e)?)
            } else if class("notes") {
                before && put(&mut out.notes, quote(e)?)
            } else if class("title") {
                titles += 1;
                before && titles == 1
            } else {
                // "Chapter by" is left out, as with a file.
                bylines += 1;
                before && class("byline") && bylines == 1
            };
            if !known {
                return Err(stray());
            }
        }
    }
    if out.body.is_empty() {
        return Err(unknown(format!("no text in chapter {number}")));
    }
    Ok(out)
}

/// The text of a chapter without AO3's own hidden heading before it.
fn text(nodes: &[Node], number: usize) -> Result<String, NoWork> {
    let first = nodes.iter().position(|n| match n {
        Node::Text(t) => !t.trim().is_empty(),
        Node::El(_) => true,
    });
    let own = |n: &Node| {
        matches!(n, Node::El(e) if e.name == "h3"
            && e.attr("id") == Some("work") && tree::has_class(e, "landmark"))
    };
    let nodes = match first {
        Some(i) if own(&nodes[i]) => &nodes[i + 1..],
        _ => nodes,
    };
    if !tree::has_content(nodes) {
        return Err(unknown(format!("no text in chapter {number}")));
    }
    Ok(tree::html(nodes))
}

/// The title of a chapter, "Chapter 3" included, and its ID.
fn heading(chapter: &El, work: &str) -> Result<(String, String), NoWork> {
    let head = child(&chapter.kids, "preface").map_or(&[][..], |e| &e.kids);
    let title = child(head, "title").ok_or_else(|| unknown("a chapter without a heading"))?;
    let id = chapter_link(&title.kids, work)?;
    Ok((tree::text(&title.kids), id))
}

/// The ID in the first link, which has to lead to a chapter of this work.
fn chapter_link(nodes: &[Node], work: &str) -> Result<String, NoWork> {
    let links = tree::links(nodes);
    let url = links.first().and_then(|a| absolute(a.attr("href")?));
    let link = url.and_then(|url| address::in_path(url.path()));
    match link {
        Some(link) if link.work != work => Err(unknown("the page of another work")),
        Some(address::Link {
            chapter: Some(id), ..
        }) => Ok(id),
        _ => Err(unknown("a chapter without its ID")),
    }
}
