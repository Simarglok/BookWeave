//! One verified EPUB from a work.
//!
//! [`build`] is the way in; [`check`] reads a finished file again, for
//! example after it was written to the disk. No network, no files, no clock.

mod check;
mod clean;
mod cover;
pub(crate) mod entities;
mod media;
mod package;
mod pages;
pub(crate) mod soup;
mod xml;
mod zip;

#[cfg(test)]
mod tests;

pub use check::{check, Contents};
pub use cover::{fits as fits_cover, offered, Offered};
pub use media::{addresses, Illustration};
pub(crate) use package::timestamp;

use crate::work::{Chapter, Work};
use std::collections::HashSet;
use std::time::SystemTime;

/// The size of a cover. No picture for one needs more.
pub const COVER: (u32, u32) = (cover::WIDTH as u32, cover::HEIGHT as u32);

/// The language of the words BookWeave adds: "Summary", "Characters".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

/// What a book needs besides the work.
#[derive(Clone, Copy, Debug)]
pub struct Options<'a> {
    pub lang: Lang,
    /// The time of the build, for the metadata.
    pub modified: SystemTime,
    /// A JPEG, PNG or GIF file. Only its first bytes are looked at. Without
    /// one BookWeave draws the cover (`cover::draw`).
    pub cover: Option<&'a [u8]>,
    /// The pictures of the text that have been loaded. In place of the others
    /// stand the description and a link.
    pub illustrations: &'a [Illustration],
}

/// Why there is no book.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The work lacks something or holds a wrong value.
    Work(String),
    /// The cover is not a picture that books can have.
    Cover,
    /// The same of a picture in the text.
    Picture,
    /// More than fits into an EPUB.
    TooLarge,
    /// The finished file did not pass the check.
    Damaged(String),
}
impl Error {
    /// For the user. The detail after the colon is in English.
    pub fn message(&self, lang: Lang) -> String {
        match (self, lang) {
            (Error::Work(s), Lang::Ru) => format!("Из этой работы нельзя собрать книгу: {s}"),
            (Error::Work(s), Lang::En) => format!("This work cannot become a book: {s}"),
            (Error::Cover, Lang::Ru) => "Обложка должна быть в формате JPEG, PNG или GIF.".into(),
            (Error::Cover, Lang::En) => "The cover has to be a JPEG, PNG or GIF file.".into(),
            (Error::Picture, Lang::Ru) => "Картинка из текста повреждена.".into(),
            (Error::Picture, Lang::En) => "A picture of the text is damaged.".into(),
            (Error::TooLarge, Lang::Ru) => "Работа слишком велика для одного EPUB.".into(),
            (Error::TooLarge, Lang::En) => "The work is too large for one EPUB.".into(),
            (Error::Damaged(s), Lang::Ru) => format!("Готовый EPUB не прошёл проверку: {s}"),
            (Error::Damaged(s), Lang::En) => format!("The EPUB did not pass the check: {s}"),
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message(Lang::En))
    }
}
impl std::error::Error for Error {}

/// The EPUB of a work, read again and checked.
pub fn build(work: &Work, options: &Options) -> Result<Vec<u8>, Error> {
    let work = &checked(work)?;
    let files = package::files(work, options)?;
    let book = zip::write(&files)?;
    let found = check(&book)?;
    let end_notes = format!("OEBPS/{}.xhtml", pages::END_NOTES);
    let end_notes = files.iter().filter(|(name, _)| *name == end_notes).count();
    if zip::read(&book)? != files
        || found.identifier != identifier(work)
        || found.title != work.title
        || found.toc.len() != 1 + work.chapters.len() + end_notes
    {
        return Err(Error::Damaged("it did not read back the same".into()));
    }
    Ok(book)
}

/// The file of a cover as [`build`] puts it into the book: with a picture that
/// `crate::pictures` has written anew, or drawn. Of the work it needs the site,
/// the ID, the title and the authors. None when the picture cannot be read.
pub fn cover(work: &Work, picture: Option<&[u8]>) -> Option<Vec<u8>> {
    match picture {
        Some(picture) => cover::with_picture(work, picture),
        None => {
            let mut work = work.clone();
            tidy_line(&mut work.title);
            tidy_lines(&mut work.authors);
            Some(cover::draw(&work))
        }
    }
}

/// A book as it was before the covers.
#[cfg(test)]
pub(crate) fn without_cover(book: &[u8]) -> Vec<u8> {
    let mut files = zip::read(book).unwrap();
    files.retain(|(name, _)| !name.starts_with("OEBPS/cover."));
    for (name, bytes) in &mut files {
        if name == "OEBPS/content.opf" {
            let opf = String::from_utf8(std::mem::take(bytes)).unwrap();
            let lines = opf.split_inclusive('\n');
            *bytes = lines
                .filter(|l| !l.contains("cover-image"))
                .collect::<String>()
                .into();
        }
    }
    zip::write(&files).unwrap()
}

/// The identifier in the book's metadata: the site and the work's ID there.
pub fn identifier(work: &Work) -> String {
    format!("urn:bookweave:{}:{}", work.site, work.id)
}

/// The name of a chapter's file and of the anchor of its section, without
/// ".xhtml". None when the chapter has no usable ID.
pub fn chapter_name(chapter: &Chapter) -> Option<String> {
    let (kind, id) = match (&chapter.own_id, &chapter.site_id) {
        (Some(own), _) => ("own", own),
        (None, Some(site)) => ("chapter", site),
        (None, None) => return None,
    };
    Some(format!("{kind}-{}", safe_name(id)?))
}

/// What a reader sees of a chapter. Two texts with the same page differ only
/// in what the book leaves out. Pictures are only named here, whether they are
/// loaded or not: a picture that comes is no correction. None when nothing of the text is left to read.
pub(crate) fn page(work: &Work, chapter: &Chapter) -> Option<String> {
    let look = pages::Look {
        lang: Lang::En,
        copies: true,
        files: &media::Files::new(),
    };
    pages::chapter(work, chapter, "", look)
}

/// The language a finished book was built in. None when it is damaged.
pub(crate) fn language_of(book: &[u8]) -> Option<Lang> {
    let first = check(book).ok()?.toc.into_iter().next()?.1;
    let all = [Lang::Ru, Lang::En];
    all.into_iter().find(|l| pages::about_title(*l) == first)
}

/// An ID as a file name for every system: other characters than small
/// letters, digits and "-" become "_" and their number, so that different
/// IDs never meet, also where "A" and "a" are the same file.
pub(crate) fn safe_name(id: &str) -> Option<String> {
    let mut out = String::new();
    for b in id.trim().bytes() {
        match b {
            b'a'..=b'z' | b'0'..=b'9' | b'-' => out.push(b as char),
            _ => out.push_str(&format!("_{b:02x}")),
        }
    }
    (1..=150).contains(&out.len()).then_some(out)
}

fn tidy_line(s: &mut String) {
    let kept: String = s.chars().filter(|&c| entities::shown(c)).collect();
    *s = entities::squash(&kept);
}
fn tidy_lines(list: &mut Vec<String>) {
    list.iter_mut().for_each(tidy_line);
    list.retain(|s| !s.is_empty());
}

// The work with tidy lines, or what is wrong with it.
pub(crate) fn checked(work: &Work) -> Result<Work, Error> {
    let wrong = |s: &str| Err(Error::Work(s.to_string()));
    let mut w = work.clone();
    for s in [
        &mut w.id,
        &mut w.title,
        &mut w.rating,
        &mut w.language,
        &mut w.published,
        &mut w.updated,
    ] {
        tidy_line(s);
    }
    for list in [
        &mut w.authors,
        &mut w.fandoms,
        &mut w.characters,
        &mut w.relationships,
        &mut w.tags,
        &mut w.warnings,
    ] {
        tidy_lines(list);
    }
    w.series.iter_mut().for_each(|s| tidy_line(&mut s.title));
    w.series.retain(|s| !s.title.is_empty());
    w.chapters.iter_mut().for_each(|c| tidy_line(&mut c.title));

    let site_char = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    if w.site.is_empty() || !w.site.bytes().all(site_char) {
        return wrong("the name of the site");
    }
    if w.id.is_empty() {
        return wrong("no work ID");
    }
    if w.title.is_empty() {
        return wrong("no title");
    }
    match clean::web_address(&w.link, "") {
        Some(link) if link.starts_with("http") => w.link = link,
        _ => return wrong("no link to the original"),
    }
    // An odd language is no reason to have no book.
    if !clean::is_language(&w.language) {
        w.language.clear();
    }
    if [&w.published, &w.updated].iter().any(|d| !is_date(d)) {
        return wrong("a date is not YYYY-MM-DD");
    }
    if w.chapters.is_empty() {
        return wrong("no chapters");
    }
    let mut names = HashSet::new();
    for (i, c) in w.chapters.iter().enumerate() {
        let n = i + 1;
        let Some(name) = chapter_name(c) else {
            return wrong(&format!("chapter {n} has no usable ID"));
        };
        if !names.insert(name) {
            return wrong(&format!("chapter {n} has the ID of an earlier one"));
        }
    }
    Ok(w)
}

// Empty means unknown.
fn is_date(s: &str) -> bool {
    let part = |r: std::ops::Range<usize>| s.get(r).and_then(|p| p.parse::<u32>().ok());
    s.is_empty()
        || s.len() == 10
            && s.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 4 | 7) {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
            && part(5..7).is_some_and(|m| (1..=12).contains(&m))
            && part(8..10).is_some_and(|d| (1..=31).contains(&d))
}
