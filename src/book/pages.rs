//! The pages of a book: about the work, the cover, the chapters, the end notes.

use super::clean::{web_address, Cleaner};
use super::entities::escape;
use super::Lang;
use crate::work::{Chapter, Status, Work};
use std::fmt::Write as _;

pub const CSS: &str = "body{margin:0 4%}
h1{text-align:center;margin:1.5em 0}
h2,h3,h4,h5,h6{margin:1em 0 .5em}
p{margin:0 0 .6em}
blockquote{margin:1em 5%}
table{border-collapse:collapse}
td,th{padding:.2em .5em;vertical-align:top}
.authors{text-align:center;margin-bottom:1.5em}
.notes{margin:1em 0;padding:0 0 0 .8em;border-left:.2em solid;font-size:.9em}
.label{font-weight:bold;margin:0}
.text{margin:1.5em 0}
.details p{margin:0 0 .4em}
.media{font-style:italic}
.cover{margin:0;padding:0;text-align:center}
.cover img{max-width:100%;max-height:100%}
";

/// A word of BookWeave in the language of the user.
pub fn word(lang: Lang, ru: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Ru => ru,
        Lang::En => en,
    }
}

/// The language tag for the metadata; "und" is the tag for an unknown one.
pub fn language(work: &Work) -> &str {
    if work.language.is_empty() {
        "und"
    } else {
        &work.language
    }
}
pub fn right_to_left(work: &Work) -> bool {
    let primary = work.language.split('-').next().unwrap_or("");
    let rtl = ["ar", "dv", "fa", "he", "ps", "sd", "ug", "ur", "yi"];
    rtl.iter().any(|l| primary.eq_ignore_ascii_case(l))
}

/// A whole page around the content of its body.
pub fn page(work: &Work, title: &str, class: &str, body: &str) -> String {
    let lang = escape(language(work));
    let dir = if right_to_left(work) {
        " dir=\"rtl\""
    } else {
        ""
    };
    let class = if class.is_empty() {
        String::new()
    } else {
        format!(" class=\"{class}\"")
    };
    // In one piece: a text that grows takes twice its size.
    let mut out = String::with_capacity(body.len() + title.len() + 1000);
    let _ = write!(
        out,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\" lang=\"{lang}\" xml:lang=\"{lang}\"{dir}>\n<head><title>{}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"style.css\"/></head>\n<body{class}>\n{body}\n</body>\n</html>\n",
        escape(title)
    );
    out
}

pub fn cover(work: &Work, picture: &str) -> String {
    let body = format!(
        "<div epub:type=\"cover\"><img src=\"{picture}\" alt=\"{}\"/></div>",
        escape(&work.title)
    );
    page(work, &work.title, "cover", &body)
}

/// A chapter. Nothing here depends on the other chapters or on the place
/// among them, so that the page stays the same when they change. None when
/// nothing of its text is left to read.
///
/// The one exception is `copies`: when a book passes the limit in `package`,
/// which only a book made to do harm does, all its chapters are written again
/// without copies of formatting, so there a new chapter can change the others.
pub fn chapter(
    work: &Work,
    chapter: &Chapter,
    name: &str,
    lang: Lang,
    copies: bool,
) -> Option<String> {
    let [summary, notes, text, end_notes] = Cleaner::new(&work.link, lang, copies).page([
        &chapter.summary,
        &chapter.notes,
        &chapter.body,
        &chapter.end_notes,
    ]);
    if text.is_empty() {
        return None;
    }
    let size = summary.len() + notes.len() + text.len() + end_notes.len();
    let mut body = String::with_capacity(size + chapter.title.len() + 1000);
    let _ = writeln!(body, "<section epub:type=\"chapter\" id=\"{name}\">");
    if !chapter.title.is_empty() {
        let _ = writeln!(body, "<h1>{}</h1>", escape(&chapter.title));
    }
    aside(&mut body, word(lang, "Описание", "Summary"), &summary);
    aside(&mut body, word(lang, "Примечания", "Notes"), &notes);
    let _ = writeln!(body, "<div class=\"text\">\n{text}\n</div>");
    drop(text);
    aside(&mut body, word(lang, "Примечания", "Notes"), &end_notes);
    body.push_str("</section>");
    let title = if chapter.title.is_empty() {
        word(lang, "Глава", "Chapter")
    } else {
        &chapter.title
    };
    Some(page(work, title, "", &body))
}

fn aside(out: &mut String, label: &str, html: &str) {
    if !html.is_empty() {
        let _ = writeln!(
            out,
            "<div class=\"notes\"><p class=\"label\">{label}</p>\n{html}\n</div>"
        );
    }
}

/// The name of the end notes' file and anchor. No chapter has it, see
/// [`super::chapter_name`].
pub const END_NOTES: &str = "end-notes";

pub fn end_notes_title(lang: Lang) -> &'static str {
    word(lang, "Примечания в конце", "End notes")
}

/// The page after the last chapter. None when there is nothing to read on it.
pub fn end_notes(work: &Work, lang: Lang, copies: bool) -> Option<String> {
    let [notes] = Cleaner::new(&work.link, lang, copies).page([&work.end_notes]);
    if notes.is_empty() {
        return None;
    }
    let title = end_notes_title(lang);
    let body = format!(
        "<section epub:type=\"afterword\" id=\"{END_NOTES}\">\n<h1>{title}</h1>\n<div class=\"text\">\n{notes}\n</div>\n</section>"
    );
    Some(page(work, title, "", &body))
}

pub fn about_title(lang: Lang) -> &'static str {
    word(lang, "О работе", "About this work")
}

/// The first page: the details of the work and the link to the original. Not
/// a word about end notes, which may give the end away.
pub fn about(work: &Work, lang: Lang, copies: bool) -> String {
    let mut body = format!("<h1>{}</h1>\n", escape(&work.title));
    if !work.authors.is_empty() {
        let _ = writeln!(
            body,
            "<p class=\"authors\">{}</p>",
            escape(&work.authors.join(", "))
        );
    }
    body.push_str("<div class=\"details\">\n");
    let mut row = |ru, en, html: String| {
        if !html.is_empty() {
            let label = word(lang, ru, en);
            let _ = writeln!(body, "<p><b>{label}:</b> {html}</p>");
        }
    };
    let list = |l: &[String]| escape(&l.join(", "));
    row("Фандомы", "Fandoms", list(&work.fandoms));
    row("Рейтинг", "Rating", escape(&work.rating));
    row("Предупреждения", "Warnings", list(&work.warnings));
    row("Отношения", "Relationships", list(&work.relationships));
    row("Персонажи", "Characters", list(&work.characters));
    row("Метки", "Tags", list(&work.tags));
    let series: Vec<String> = work
        .series
        .iter()
        .map(|s| {
            let title = escape(&s.title);
            let title = match web_address(&s.link, &work.link) {
                Some(link) => format!("<a href=\"{}\">{title}</a>", escape(&link)),
                None => title,
            };
            match s.number {
                Some(n) => format!("{title}, {}{n}", word(lang, "№ ", "#")),
                None => title,
            }
        })
        .collect();
    row("Серия", "Series", series.join("; "));
    let status = match work.status {
        Status::Unknown => "",
        Status::InProgress => word(lang, "в процессе", "in progress"),
        Status::Complete => word(lang, "завершена", "complete"),
        Status::OnHold => word(lang, "заморожена", "on hold"),
    };
    row("Статус", "Status", status.into());
    row("Глав", "Chapters", work.chapters.len().to_string());
    row("Опубликована", "Published", work.published.clone());
    row("Обновлена", "Updated", work.updated.clone());
    let link = escape(&work.link);
    row(
        "Оригинал",
        "Original",
        format!("<a href=\"{link}\">{link}</a>"),
    );
    body.push_str("</div>\n");
    let [summary, notes] =
        Cleaner::new(&work.link, lang, copies).page([&work.summary, &work.notes]);
    aside(&mut body, word(lang, "Описание", "Summary"), &summary);
    aside(&mut body, word(lang, "Примечания", "Notes"), &notes);
    page(work, &work.title, "", &body)
}
