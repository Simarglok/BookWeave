//! The files of an EPUB 3: pages, contents and the package document.
//!
//! After BookSplice `src/pack.rs`, commit 6f810c7. All files stand in one
//! folder, and the contents have one level.

use super::entities::{escape, squash};
use super::pages::{self, word};
use super::{chapter_name, clean, cover, identifier, media, Error, Options};
use crate::work::Work;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

const CONTAINER: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>\n";
pub const XHTML: &str = "application/xhtml+xml";
pub const NCX: &str = "application/x-dtbncx+xml";

/// The kind of a picture, from its first bytes: ending and media type.
pub fn picture(d: &[u8]) -> Option<(&'static str, &'static str)> {
    if d.starts_with(b"\xff\xd8\xff") {
        Some(("jpg", "image/jpeg"))
    } else if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("png", "image/png"))
    } else if d.starts_with(b"GIF87a") || d.starts_with(b"GIF89a") {
        Some(("gif", "image/gif"))
    } else {
        None
    }
}

/// The most that the texts of a book may have in bytes with copies of
/// formatting. The largest file that is read for a work has 50 MB, so only a
/// book made to do harm comes near.
const BOOK: usize = 1 << 27;

struct Texts {
    about: String,
    chapters: Vec<String>,
    end_notes: Option<String>,
}
/// The pages with text. None as soon as they pass the limit together, before
/// they fill the memory.
fn texts(work: &Work, look: pages::Look, limit: usize) -> Result<Option<Texts>, Error> {
    let mut left = limit;
    let mut fits = |page: &str| {
        let rest = left.checked_sub(page.len());
        left = rest.unwrap_or(0);
        rest.is_some()
    };
    let about = pages::about(work, look);
    if !fits(&about) {
        return Ok(None);
    }
    let mut chapters = vec![];
    for (i, c) in work.chapters.iter().enumerate() {
        let name = chapter_name(c).ok_or_else(|| Error::Work("a chapter ID".into()))?;
        let page = pages::chapter(work, c, &name, look)
            .ok_or_else(|| Error::Work(format!("chapter {} has no text", i + 1)))?;
        if !fits(&page) {
            return Ok(None);
        }
        chapters.push(page);
    }
    let end_notes = pages::end_notes(work, look);
    Ok(end_notes.as_deref().is_none_or(fits).then_some(Texts {
        about,
        chapters,
        end_notes,
    }))
}

/// The file of each address, and the files with their names. What is the same
/// picture at several addresses is in the book once.
fn pictures(all: &[media::Illustration]) -> (media::Files, Vec<(String, &[u8])>) {
    let mut names = media::Files::new();
    let mut known: HashMap<&[u8], String> = HashMap::new();
    let mut files = vec![];
    for one in all {
        let name = known.entry(&one.file).or_insert_with(|| {
            files.push((one.name(), one.file.as_slice()));
            one.name()
        });
        let ending = picture(&one.file).map_or("jpg", |p| p.0);
        names.insert(one.address.clone(), format!("{name}.{ending}"));
    }
    (names, files)
}

/// All files of the book, except "mimetype", with their paths.
pub fn files(work: &Work, options: &Options) -> Result<Vec<(String, Vec<u8>)>, Error> {
    files_within(work, options, BOOK)
}
/// The same with another limit. A book that passes it has no copies of
/// formatting at all, but its whole text. Only a single file of more than 256 MB is
/// refused, by `zip`.
pub fn files_within(
    work: &Work,
    options: &Options,
    limit: usize,
) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let lang = options.lang;
    let (names, pictures) = pictures(options.illustrations);
    let look = |copies| pages::Look {
        lang,
        copies,
        files: &names,
    };
    let texts = match texts(work, look(true), limit)? {
        Some(texts) => Some(texts),
        None => texts(work, look(false), usize::MAX)?,
    };
    let texts = texts.ok_or(Error::TooLarge)?;
    // Name, manifest ID, media type, properties, content.
    let mut files: Vec<(String, String, &str, &str, Vec<u8>)> = vec![];
    let mut spine: Vec<String> = vec![];
    let mut toc: Vec<(String, String)> = vec![];

    // The picture has no page of its own. A new page before the others would
    // move the places that readers have kept in books they already have: many
    // programs count the pages. And a Kindle would show the cover twice.
    let cover = match options.cover {
        Some(given) => given.to_vec(),
        None => cover::draw(work),
    };
    let (ending, media) = picture(&cover).ok_or(Error::Cover)?;
    let (name, id) = (format!("cover.{ending}"), "cover-image");
    files.push((name, id.into(), media, id, cover));

    let about = texts.about.into_bytes();
    files.push(("about.xhtml".into(), "about".into(), XHTML, "", about));
    spine.push("about".into());
    toc.push(("about.xhtml".into(), pages::about_title(lang).to_string()));
    for (i, (c, page)) in work.chapters.iter().zip(texts.chapters).enumerate() {
        let name = chapter_name(c).ok_or_else(|| Error::Work("a chapter ID".into()))?;
        let file = format!("{name}.xhtml");
        let title = if !c.title.is_empty() {
            c.title.clone()
        } else if work.chapters.len() == 1 {
            work.title.clone()
        } else {
            format!("{} {}", word(lang, "Глава", "Chapter"), i + 1)
        };
        files.push((file.clone(), name.clone(), XHTML, "", page.into_bytes()));
        toc.push((file, title));
        spine.push(name);
    }
    if let Some(page) = texts.end_notes {
        let (name, title) = (pages::END_NOTES, pages::end_notes_title(lang));
        let file = format!("{name}.xhtml");
        files.push((file.clone(), name.into(), XHTML, "", page.into_bytes()));
        toc.push((file, title.into()));
        spine.push(name.into());
    }
    for (name, file) in pictures {
        let (ending, media) = picture(file).ok_or(Error::Picture)?;
        files.push((format!("{name}.{ending}"), name, media, "", file.to_vec()));
    }
    files.push((
        "style.css".into(),
        "style".into(),
        "text/css",
        "",
        pages::CSS.into(),
    ));
    let nav = nav(work, &toc, word(lang, "Содержание", "Contents"));
    files.push(("nav.xhtml".into(), "nav".into(), XHTML, "nav", nav.into()));
    let ncx = ncx(work, &toc);
    files.push(("toc.ncx".into(), "ncx".into(), NCX, "", ncx.into()));

    let mut manifest = String::new();
    for (name, id, media, properties, _) in &files {
        let properties = if properties.is_empty() {
            String::new()
        } else {
            format!(" properties=\"{properties}\"")
        };
        let _ = writeln!(
            manifest,
            "<item id=\"{id}\" href=\"{name}\" media-type=\"{media}\"{properties}/>"
        );
    }
    let opf = opf(work, options, &manifest, &spine);
    let mut out = vec![
        ("META-INF/container.xml".to_string(), CONTAINER.into()),
        ("OEBPS/content.opf".to_string(), opf.into_bytes()),
    ];
    out.extend(
        files
            .into_iter()
            .map(|(name, _, _, _, bytes)| (format!("OEBPS/{name}"), bytes)),
    );
    Ok(out)
}

fn nav(work: &Work, toc: &[(String, String)], title: &str) -> String {
    let mut body = format!("<nav epub:type=\"toc\" id=\"toc\"><h1>{title}</h1><ol>\n");
    for (href, title) in toc {
        let _ = writeln!(body, "<li><a href=\"{href}\">{}</a></li>", escape(title));
    }
    body.push_str("</ol></nav>");
    pages::page(work, title, &body)
}

// The contents for programs that know only EPUB 2.
fn ncx(work: &Work, toc: &[(String, String)]) -> String {
    let mut points = String::new();
    for (i, (href, title)) in toc.iter().enumerate() {
        let n = i + 1;
        let title = escape(title);
        let _ = writeln!(points, "<navPoint id=\"n{n}\" playOrder=\"{n}\"><navLabel><text>{title}</text></navLabel><content src=\"{href}\"/></navPoint>");
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ncx xmlns=\"http://www.daisy.org/z3986/2005/ncx/\" version=\"2005-1\"><head><meta name=\"dtb:uid\" content=\"{}\"/></head><docTitle><text>{}</text></docTitle><navMap>\n{points}</navMap></ncx>\n",
        escape(&identifier(work)),
        escape(&work.title)
    )
}

fn opf(work: &Work, options: &Options, manifest: &str, spine: &[String]) -> String {
    let mut meta = String::new();
    let mut put = |tag: &str, value: &str| {
        if !value.is_empty() {
            let name = tag.split(' ').next().unwrap_or(tag);
            let _ = writeln!(meta, "<{tag}>{}</{name}>", escape(value));
        }
    };
    put("dc:identifier id=\"uid\"", &identifier(work));
    put("dc:title", &work.title);
    put("dc:language", pages::language(work));
    put("dc:source", &work.link);
    for (i, a) in work.authors.iter().enumerate() {
        put(&format!("dc:creator id=\"author{i}\""), a);
        let role =
            format!("meta refines=\"#author{i}\" property=\"role\" scheme=\"marc:relators\"");
        put(&role, "aut");
    }
    put("dc:date", &work.published);
    put("dc:description", &clean::plain(&work.summary));
    let rating = [work.rating.clone()];
    let mut seen = std::collections::HashSet::new();
    let subjects = [
        &work.fandoms[..],
        &rating,
        &work.warnings,
        &work.relationships,
        &work.characters,
        &work.tags,
    ];
    for s in subjects.into_iter().flatten() {
        if seen.insert(s) {
            put("dc:subject", s);
        }
    }
    for (i, s) in work.series.iter().enumerate() {
        let property = "meta property=\"belongs-to-collection\"";
        put(&format!("{property} id=\"series{i}\""), &s.title);
        let refines = format!("meta refines=\"#series{i}\" property");
        put(&format!("{refines}=\"collection-type\""), "series");
        if let Some(n) = s.number {
            put(&format!("{refines}=\"group-position\""), &n.to_string());
        }
    }
    put(
        "meta property=\"dcterms:modified\"",
        &timestamp(options.modified),
    );
    // Calibre and older programs read these.
    let mut old = |name: &str, content: &str| {
        let content = escape(&squash(content));
        let _ = writeln!(meta, "<meta name=\"{name}\" content=\"{content}\"/>");
    };
    if let Some(s) = work.series.first() {
        old("calibre:series", &s.title);
        if let Some(n) = s.number {
            old("calibre:series_index", &n.to_string());
        }
    }
    old("cover", "cover-image");
    let spine: String = spine
        .iter()
        .map(|id| format!("<itemref idref=\"{id}\"/>\n"))
        .collect();
    let direction = if pages::right_to_left(work) {
        " page-progression-direction=\"rtl\""
    } else {
        ""
    };
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"uid\">\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n{meta}</metadata>\n<manifest>\n{manifest}</manifest>\n<spine toc=\"ncx\"{direction}>\n{spine}</spine>\n</package>\n")
}

/// `YYYY-MM-DDThh:mm:ssZ`. The days are counted in years that begin in
/// March, so that a leap day is the last one.
pub fn timestamp(t: SystemTime) -> String {
    let s = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = s / 86400 + 719_468;
    let era = days / 146_097;
    let day = days % 146_097;
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let m = (5 * day + 2) / 153;
    let d = day - (153 * m + 2) / 5 + 1;
    let month = if m < 10 { m + 3 } else { m - 9 };
    let year = era * 400 + year + u64::from(month <= 2);
    let (h, min, sec) = (s / 3600 % 24, s / 60 % 60, s % 60);
    format!("{year:04}-{month:02}-{d:02}T{h:02}:{min:02}:{sec:02}Z")
}
