//! A work from the HTML file that AO3 offers for download.
//!
//! The user loads the file in the browser; BookWeave does not, because
//! `robots.txt` closes `/downloads/` to programs. How AO3 builds the file:
//! `app/views/downloads/` and `app/views/layouts/barebones.html.erb` in
//! otwarchive at the commit named in `docs/sites/ao3.md`. What is read and
//! what is left out: the same page, "Downloaded files".
//!
//! After `archive` in BookSplice `src/webpage.rs`, commit 6f810c7.
//! `language_code` is from there.

#[cfg(test)]
mod tests;

use super::{email, tree, SITE};
use crate::book::soup::{self, El, Node};
use crate::book::Lang;
use crate::work::{Chapter, Series, Status, Work};

/// More than any honest file has.
pub const SIZE_LIMIT: usize = 50 * 1024 * 1024;

/// What a file holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    /// Its chapters have neither `site_id` nor `own_id`: the file does not
    /// name them. [`crate::chapters::identify`] gives them their IDs.
    pub work: Work,
    /// An e-mail address is lost in the title, summary, notes or details.
    pub damaged_details: bool,
    /// Places in `work.chapters` where an e-mail address is lost. The text
    /// says "[email protected]" there. A saved text may be better.
    pub damaged_chapters: Vec<usize>,
}

/// Why there is no work.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Something else than AO3's download.
    NotADownload,
    /// A page of the site, saved in the browser.
    SitePage,
    /// An EPUB, PDF, MOBI or AZW3 file.
    OtherFormat,
    TooLarge,
    /// The end of the file is missing.
    CutOff,
    /// The file says that it has more chapters than there are.
    FewChapters {
        stated: usize,
        found: usize,
    },
    /// A part is missing or stands where it does not belong.
    Part(String),
}
impl Error {
    /// For the user. The detail after the colon is in English.
    pub fn message(&self, lang: Lang) -> String {
        let (ru, en) = match self {
            Error::NotADownload => (
                "Это не файл работы с AO3. На странице работы нажмите «Download» и выберите HTML.",
                "This is not a work from AO3. On the page of the work press \"Download\" and choose HTML.",
            ),
            Error::SitePage => (
                "Это сохранённая страница сайта, а нужен файл для скачивания. На странице работы нажмите «Download» и выберите HTML.",
                "This is a saved page of the site, not its download. On the page of the work press \"Download\" and choose HTML.",
            ),
            Error::OtherFormat => (
                "Этот формат не читается. На странице работы нажмите «Download» и выберите HTML.",
                "This format cannot be read. On the page of the work press \"Download\" and choose HTML.",
            ),
            Error::TooLarge => (
                "Файл слишком большой для работы с AO3.",
                "The file is too large for a work from AO3.",
            ),
            Error::CutOff => (
                "Файл обрывается: конца работы в нём нет. Скачайте его ещё раз.",
                "The file is cut off: the end of the work is missing. Download it again.",
            ),
            Error::FewChapters { stated, found } => {
                return match lang {
                    Lang::Ru => format!("В файле не все главы: должно быть {stated}, найдено {found}. Скачайте его ещё раз."),
                    Lang::En => format!("The file lacks chapters: it should have {stated}, but {found} were found. Download it again."),
                }
            }
            Error::Part(s) => {
                return match lang {
                    Lang::Ru => format!("Файл повреждён или устроен иначе, чем ожидалось: {s}"),
                    Lang::En => format!("The file is damaged or not built as expected: {s}"),
                }
            }
        };
        match lang {
            Lang::Ru => ru.into(),
            Lang::En => en.into(),
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message(Lang::En))
    }
}
impl std::error::Error for Error {}

fn part(what: impl Into<String>) -> Error {
    Error::Part(what.into())
}

/// The work in the bytes of a downloaded HTML file.
pub fn read(data: &[u8]) -> Result<Download, Error> {
    if data.len() > SIZE_LIMIT {
        return Err(Error::TooLarge);
    }
    let ebook = |d: &[u8]| {
        d.starts_with(b"PK\x03\x04")
            || d.starts_with(b"%PDF")
            || d.get(60..68) == Some(b"BOOKMOBI".as_slice())
    };
    if ebook(data) {
        return Err(Error::OtherFormat);
    }
    let src = match std::str::from_utf8(data) {
        Ok(s) => s,
        // In the middle of a letter, where the file ends.
        Err(e) if e.error_len().is_none() => {
            std::str::from_utf8(&data[..e.valid_up_to()]).unwrap_or_default()
        }
        Err(_) => return Err(Error::NotADownload),
    };
    let mut nodes = soup::parse(src);
    email::restore(&mut nodes);

    let body = tree::find(&nodes, &|e| e.name == "body").map_or(&nodes, |b| &b.kids);
    let at = |id: &str| {
        let wanted = |n: &Node| matches!(n, Node::El(e) if e.attr("id") == Some(id));
        body.iter().position(wanted)
    };
    let (preface, chapters, afterword) = (at("preface"), at("chapters"), at("afterword"));
    if preface.is_none() && chapters.is_none() {
        let site = |e: &El| matches!(e.attr("id"), Some("workskin" | "outer" | "main"));
        return Err(match tree::find(&nodes, &site) {
            Some(_) => Error::SitePage,
            None => Error::NotADownload,
        });
    }
    // In a text AO3 writes "<" as an entity, so this is the file's own end.
    if !src.to_ascii_lowercase().contains("</html") {
        return Err(Error::CutOff);
    }
    let preface = preface.ok_or_else(|| part("no preface"))?;
    let chapters = chapters.ok_or_else(|| part("no chapters"))?;
    let afterword = afterword.ok_or_else(|| part("no afterword"))?;
    // Text outside the three parts would be lost without a word.
    if preface > chapters
        || chapters > afterword
        || tree::has_content(&body[..preface])
        || tree::has_content(&body[preface + 1..chapters])
        || tree::has_content(&body[chapters + 1..afterword])
        || tree::has_content(&body[afterword + 1..])
    {
        return Err(part("text outside the chapters"));
    }

    let (mut work, stated) = details(kids(&body[preface]))?;
    sections(kids(&body[afterword]))?;
    let after = tree::find(kids(&body[afterword]), &|e| tree::has_class(e, "meta"));
    let after = after.map_or(&[][..], |e| &e.kids);
    sections(after)?;
    let after =
        tree::find(after, &|e| e.attr("id") == Some("endnotes")).map_or(&[][..], |e| &e.kids);
    if let Some((_, notes)) = sections(after)?.first() {
        // `Work` has one place for notes; the line keeps the two apart.
        let line = if work.notes.is_empty() { "" } else { "<hr/>" };
        work.notes = format!("{}{line}{notes}", work.notes);
    }
    let mut damaged_chapters = vec![];
    work.chapters = read_chapters(kids(&body[chapters]), &mut damaged_chapters)?;
    let found = work.chapters.len();
    let stated = match (stated, work.chapters.as_slice()) {
        (Some(n), _) => n,
        // Until April 2023 a file did not give the number for a work planned
        // with one chapter. Such a work is complete.
        (None, [only]) if only.title.is_empty() => {
            work.status = Status::Complete;
            1
        }
        (None, _) => return Err(part("no number of chapters")),
    };
    if found < stated {
        return Err(Error::FewChapters { stated, found });
    }
    if found == 0 {
        return Err(part("no chapters"));
    }
    Ok(Download {
        damaged_details: email::damaged(kids(&body[preface])) || email::damaged(after),
        damaged_chapters,
        work,
    })
}

fn kids(node: &Node) -> &[Node] {
    match node {
        Node::El(e) => &e.kids,
        Node::Text(_) => &[],
    }
}

/// The quotes of a part, each with the line above it: "Summary", "Notes".
///
/// Everything else has to be something AO3 writes there, and once. A quote
/// that ends too early, through a stray end tag or nesting deeper than the
/// parser follows, would otherwise lose the rest of its text silently.
fn sections(nodes: &[Node]) -> Result<Vec<(String, String)>, Error> {
    const LABELS: [&str; 6] = [
        "Summary",
        "Notes",
        "End Notes",
        "Chapter Summary",
        "Chapter Notes",
        "Chapter End Notes",
    ];
    let related = |e: &El| {
        let starts = ["Inspired by ", "Translation into ", "A translation of "];
        let known = |li: &El| {
            let text = tree::text(&li.kids);
            starts.iter().any(|s| text.starts_with(s))
        };
        tree::elements(&e.kids).all(known)
    };
    let mut label = None;
    let mut seen: Vec<String> = vec![];
    let mut out = vec![];
    for n in nodes {
        if !tree::has_content(std::slice::from_ref(n)) {
            continue;
        }
        let stray = |what: &str| part(format!("text outside its place{what}"));
        let Node::El(e) = n else {
            return Err(stray(""));
        };
        let class = |c| tree::has_class(e, c);
        let text = || tree::text(&e.kids);
        let kind = match e.name.as_str() {
            "h1" => "title",
            "h2" if class("heading") || class("toc-heading") => "heading",
            "p" | "div" if class("byline") => "byline",
            "p" if class("message") => "message",
            "p" => {
                let text = text();
                if !LABELS.contains(&text.as_str()) {
                    return Err(stray(""));
                }
                label = Some(text.clone());
                &format!("label {text}")
            }
            "blockquote" => {
                let label = label.take().ok_or_else(|| stray(""))?;
                out.push((label, tree::html(&e.kids)));
                continue;
            }
            "dl" if class("tags") || text().starts_with("Works inspired by this one") => "list",
            "ul" if related(e) => "related",
            "div" if class("meta") => "details",
            "div" if e.attr("id") == Some("endnotes") => "end notes",
            "div" if class("endnote-link") && text().starts_with("See the end of the ") => "link",
            _ => return Err(stray("")),
        };
        if seen.iter().any(|s| s == kind) {
            return Err(stray(&format!(": a second {kind}")));
        }
        seen.push(kind.to_string());
    }
    Ok(out)
}
fn section(sections: &[(String, String)], label: &str) -> String {
    let found = sections.iter().find(|(l, _)| l == label);
    found.map(|(_, html)| html.clone()).unwrap_or_default()
}

/// The work without its chapters, and how many the file says it has.
fn details(preface: &[Node]) -> Result<(Work, Option<usize>), Error> {
    sections(preface)?;
    let message = tree::find(preface, &|e| tree::has_class(e, "message"));
    let id = message
        .map(|m| tree::links(&m.kids))
        .unwrap_or_default()
        .into_iter()
        .rev()
        .find_map(|a| work_id(a.attr("href")?))
        .ok_or_else(|| part("no link to the work on AO3"))?;
    let meta = tree::find(preface, &|e| tree::has_class(e, "meta"));
    let meta = &meta.ok_or_else(|| part("no details of the work"))?.kids;
    let title = tree::find(meta, &|e| e.name == "h1");
    let title = title.map(|h| tree::text(&h.kids)).unwrap_or_default();
    if title.is_empty() {
        return Err(part("no title"));
    }
    let byline = tree::find(meta, &|e| tree::has_class(e, "byline"));
    let texts = sections(meta)?;
    let mut work = Work {
        site: SITE.key.into(),
        link: format!("https://{}/works/{id}", SITE.hosts[0]),
        id,
        title,
        authors: byline.map(|b| authors(&b.kids)).unwrap_or_default(),
        summary: section(&texts, "Summary"),
        notes: section(&texts, "Notes"),
        ..Work::default()
    };

    let mut stated = None;
    let mut label = String::new();
    let list = tree::find(meta, &|e| e.name == "dl").map_or(&[][..], |l| &l.kids);
    for e in tree::elements(list) {
        if e.name == "dt" {
            label = tree::text(&e.kids).trim_end_matches(':').to_string();
            continue;
        }
        let names = || -> Vec<String> {
            let links = tree::links(&e.kids).into_iter();
            links.map(|a| tree::text(&a.kids)).collect()
        };
        match label.as_str() {
            "Rating" | "Ratings" => work.rating = names().join(", "),
            "Archive Warning" | "Archive Warnings" => work.warnings = names(),
            "Fandom" | "Fandoms" => work.fandoms = names(),
            "Relationship" | "Relationships" => work.relationships = names(),
            "Character" | "Characters" => work.characters = names(),
            "Additional Tag" | "Additional Tags" => work.tags = names(),
            "Language" => {
                let code = language_code(&tree::text(&e.kids));
                work.language = code.unwrap_or_default().into();
            }
            "Series" => work.series = series(&e.kids),
            "Stats" => {
                let stats = tree::text(&e.kids);
                let after = |label: &str| {
                    let rest = stats.split_once(label)?.1;
                    rest.split_whitespace().next()
                };
                let date = |label| after(label).filter(|d| is_date(d));
                work.published = date("Published:").unwrap_or_default().into();
                let updated = date("Updated:").or_else(|| date("Completed:"));
                work.updated = updated.unwrap_or_default().into();
                if let Some((now, planned)) = after("Chapters:").and_then(|c| c.split_once('/')) {
                    let number = |s: &str| s.replace(',', "").parse::<usize>().ok();
                    stated = number(now);
                    // As AO3 decides it; "?" is no number.
                    work.status = if stated.is_some() && stated == number(planned) {
                        Status::Complete
                    } else {
                        Status::InProgress
                    };
                }
            }
            _ => {}
        }
    }
    Ok((work, stated))
}

/// The number in a link to a work on AO3.
fn work_id(href: &str) -> Option<String> {
    let url = super::super::Url::parse(href).ok()?;
    let host = url.host_str()?;
    if host.strip_prefix("www.").unwrap_or(host) != SITE.hosts[0] {
        return None;
    }
    let id = url.path().strip_prefix("/works/")?;
    let number = (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
    number.then(|| id.to_string())
}

/// "by A, B", or "by A [archived by B]" for a work brought over from another
/// archive: then A is the author. Nobody for "by Anonymous".
fn authors(byline: &[Node]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut add = |name: &str| {
        if !name.is_empty() && !out.iter().any(|o| o == name) {
            out.push(name.into());
        }
    };
    let mut before = String::new();
    let mut linked = false;
    for n in byline {
        match n {
            Node::El(e) if e.name == "a" => {
                linked = true;
                let text = tidy(&before);
                match text.strip_suffix("[archived by") {
                    Some(name) => add(name.trim()),
                    None => add(&tree::text(&e.kids)),
                }
                before.clear();
            }
            Node::El(e) => before.push_str(&tree::text(&e.kids)),
            Node::Text(t) => before.push_str(t),
        }
    }
    let rest = tidy(&before);
    if !linked && rest != "Anonymous" {
        add(&rest);
    }
    out
}
/// The text between two links of a byline, without what joins them.
fn tidy(between: &str) -> String {
    let t = between.trim_start().trim_start_matches(']').trim_start();
    let t = t.trim_start_matches(',').trim_start();
    let t = t.strip_prefix("by ").unwrap_or(t);
    tree::text(&[Node::Text(t.into())])
}

/// "Part 2 of A, Part 1 of B".
fn series(nodes: &[Node]) -> Vec<Series> {
    let mut out = vec![];
    let mut before = String::new();
    for n in nodes {
        match n {
            Node::El(e) if e.name == "a" => {
                let mut words = before.split_whitespace().rev();
                let number = words.next().filter(|w| *w == "of").and(words.next());
                out.push(Series {
                    title: tree::text(&e.kids),
                    number: number.and_then(|n| n.replace(',', "").parse().ok()),
                    link: e.attr("href").unwrap_or_default().into(),
                });
                before.clear();
            }
            Node::El(e) => before.push_str(&tree::text(&e.kids)),
            Node::Text(t) => before.push_str(t),
        }
    }
    out
}

fn is_date(s: &str) -> bool {
    let shape = |c: char| if c.is_ascii_digit() { '0' } else { c };
    s.chars().map(shape).eq("0000-00-00".chars())
}

fn read_chapters(nodes: &[Node], damaged: &mut Vec<usize>) -> Result<Vec<Chapter>, Error> {
    let mut out: Vec<Chapter> = vec![];
    // Each chapter is a heading with summary and notes, the text, and the
    // notes after it. A work planned with one chapter has only the text.
    let finished = |out: &[Chapter]| match out.last() {
        Some(c) if c.body.is_empty() => Err(part(format!("no text in chapter {}", out.len()))),
        _ => Ok(()),
    };
    for n in nodes {
        let e = match n {
            Node::El(e) => e,
            Node::Text(t) if t.trim().is_empty() => continue,
            Node::Text(_) => return Err(part("text outside the chapters")),
        };
        let class = |c| tree::has_class(e, c);
        if class("group") && class("meta") {
            finished(&out)?;
            let heading = tree::find(&e.kids, &|e| tree::has_class(e, "heading"));
            let title = heading.map(|h| tree::text(&h.kids)).unwrap_or_default();
            if title.is_empty() {
                return Err(part(format!("no heading of chapter {}", out.len() + 1)));
            }
            let texts = sections(&e.kids)?;
            out.push(Chapter {
                title,
                summary: section(&texts, "Chapter Summary"),
                notes: section(&texts, "Chapter Notes"),
                ..Chapter::default()
            });
        } else if class("userstuff") {
            if out.is_empty() {
                out.push(Chapter::default());
            }
            let number = out.len();
            if let Some(chapter) = out.last_mut() {
                if !chapter.body.is_empty() {
                    return Err(part(format!("two texts in chapter {number}")));
                }
                if !tree::has_content(&e.kids) {
                    return Err(part(format!("no text in chapter {number}")));
                }
                chapter.body = tree::html(&e.kids);
            }
        } else if class("meta") {
            finished(&out)?;
            let notes = sections(&e.kids)?.pop();
            let (Some(chapter), Some((_, html))) = (out.last_mut(), notes) else {
                return Err(part("notes that belong to no chapter"));
            };
            chapter.end_notes = html;
        } else if class("toc-heading") || !tree::has_content(&e.kids) {
            continue;
        } else {
            return Err(part("text outside the chapters"));
        }
        if email::damaged(&e.kids) && damaged.last() != Some(&(out.len() - 1)) {
            damaged.push(out.len() - 1);
        }
    }
    finished(&out)?;
    Ok(out)
}

/// The language code for a name on AO3. The file has only the name.
fn language_code(name: &str) -> Option<&'static str> {
    const NAMES: &[(&str, &str)] = &[
        ("English", "en"),
        ("Русский", "ru"),
        ("Українська", "uk"),
        ("Беларуская", "be"),
        ("Français", "fr"),
        ("Deutsch", "de"),
        ("Español", "es"),
        ("Italiano", "it"),
        ("Polski", "pl"),
        ("Português brasileiro", "pt-BR"),
        ("Português europeu", "pt-PT"),
        ("Nederlands", "nl"),
        ("Svenska", "sv"),
        ("Suomi", "fi"),
        ("Dansk", "da"),
        ("Norsk", "no"),
        ("Čeština", "cs"),
        ("Magyar", "hu"),
        ("Türkçe", "tr"),
        ("Ελληνικά", "el"),
        ("Български", "bg"),
        ("Română", "ro"),
        ("Bahasa Indonesia", "id"),
        ("Tiếng Việt", "vi"),
        ("日本語", "ja"),
        ("한국어", "ko"),
        ("עברית", "he"),
        ("العربية", "ar"),
    ];
    if name.starts_with("中文") {
        return Some("zh");
    }
    NAMES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}
