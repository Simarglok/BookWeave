//! What an answer of AO3 is, when it is not the page that was asked for.
//!
//! From the code of otwarchive, as `docs/sites/ao3.md` describes it under
//! "Login and age". Only the warning for adults was seen on a saved page.

use super::super::Answer;
use super::{address, tree};
use crate::book::soup::{self, El, Node};
use crate::book::Lang;

/// Why an answer holds no work. None of these says anything about the
/// chapters: the saved book stays as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoWork {
    /// AO3 asks whether the visitor wants to see a work for adults, and the
    /// user's setting did not answer that.
    Adult,
    /// Only for registered users.
    Restricted,
    /// Not shown at the moment: hidden by AO3, or the chapter asked for is
    /// not published. For the list of chapters it can also mean
    /// [`NoWork::Restricted`] or [`NoWork::Unrevealed`]: AO3 does not say
    /// which.
    Hidden,
    /// Part of a challenge and not yet revealed.
    Unrevealed,
    /// Deleted, or it never existed.
    NotFound,
    /// The work is there, but not this chapter. Ask with another one.
    ChapterGone,
    /// The work has more than one chapter now. Check again with this one,
    /// see [`address::check`].
    Chapter(String),
    /// Refused by the site's protection.
    Busy,
    /// An error of the site, with its status.
    Failed(u16),
    /// The end of the page is missing.
    CutOff,
    /// The page says that there are more chapters than it holds.
    FewChapters { stated: usize, found: usize },
    /// A page that BookWeave does not know, or a work built otherwise than
    /// expected. The detail is in English and holds no text of the work.
    Unknown(String),
}
impl NoWork {
    /// For the user. The detail after the colon is in English.
    pub fn message(&self, lang: Lang) -> String {
        let (ru, en) = match self {
            NoWork::Adult => (
                "Эта работа для взрослых. Чтобы её загрузить, разрешите такие работы в настройках.",
                "This work is for adults. To load it, allow such works in the settings.",
            ),
            NoWork::Restricted => (
                "Эту работу AO3 показывает только зарегистрированным пользователям. Скачайте её в браузере и добавьте файл.",
                "AO3 shows this work only to registered users. Download it in the browser and add the file.",
            ),
            NoWork::Hidden => (
                "AO3 сейчас не показывает эту работу.",
                "AO3 does not show this work at the moment.",
            ),
            NoWork::Unrevealed => (
                "Работа участвует в мероприятии на AO3 и пока не раскрыта.",
                "The work is part of a challenge on AO3 and has not been revealed yet.",
            ),
            NoWork::NotFound => (
                "На AO3 нет такой работы. Возможно, автор её удалил.",
                "There is no such work on AO3. The author may have deleted it.",
            ),
            NoWork::ChapterGone => (
                "Этой главы больше нет на AO3.",
                "This chapter is no longer on AO3.",
            ),
            NoWork::Chapter(_) => (
                "В работе теперь несколько глав.",
                "The work has several chapters now.",
            ),
            NoWork::Busy => (
                "AO3 перегружен. BookWeave попробует позже.",
                "AO3 is busy. BookWeave will try again later.",
            ),
            NoWork::Failed(status) => {
                return match lang {
                    Lang::Ru => format!("Ошибка на стороне AO3 ({status}). Попробуйте позже."),
                    Lang::En => format!("AO3 answered with an error ({status}). Try again later."),
                }
            }
            NoWork::CutOff => (
                "Страница загрузилась не до конца.",
                "The page was not loaded to its end.",
            ),
            NoWork::FewChapters { stated, found } => {
                return match lang {
                    Lang::Ru => format!("На странице не все главы: должно быть {stated}, найдено {found}."),
                    Lang::En => format!("The page lacks chapters: it should have {stated}, but {found} were found."),
                }
            }
            NoWork::Unknown(s) => {
                return match lang {
                    Lang::Ru => format!("Страница AO3 устроена иначе, чем ожидалось: {s}"),
                    Lang::En => format!("The page of AO3 is not built as expected: {s}"),
                }
            }
        };
        match lang {
            Lang::Ru => ru.into(),
            Lang::En => en.into(),
        }
    }
}
impl std::fmt::Display for NoWork {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.message(Lang::En))
    }
}
impl std::error::Error for NoWork {}

pub(super) fn unknown(what: impl Into<String>) -> NoWork {
    NoWork::Unknown(what.into())
}

/// A page of the work that was asked for.
pub(super) struct Page<'a> {
    /// The ID in the address that was asked.
    pub work: String,
    /// As it came. The tree has no menus.
    pub source: &'a str,
    /// Inside `#main`.
    pub main: Vec<Node>,
}

/// The page, unless the answer is something else.
pub(super) fn page(answer: &Answer) -> Result<Page<'_>, NoWork> {
    if matches!(answer.status, 429 | 503) || super::blocked(answer) {
        return Err(NoWork::Busy);
    }
    let asked = address::in_path(answer.url.path()).ok_or_else(|| unknown("another address"))?;
    if (300..400).contains(&answer.status) {
        return Err(redirect(answer, &asked));
    }
    match answer.status {
        200 => {}
        404 | 410 => return Err(NoWork::NotFound),
        // 445 is AO3's own number for a search that is out of order.
        s @ (445 | 500..) => return Err(NoWork::Failed(s)),
        s => return Err(unknown(format!("status {s}"))),
    }
    if super::foreign(answer) {
        return Err(NoWork::Busy);
    }
    let source = match std::str::from_utf8(&answer.body) {
        Ok(s) => s,
        // In the middle of a letter, where the page ends.
        Err(e) if e.error_len().is_none() => return Err(NoWork::CutOff),
        Err(_) => return Err(unknown("not UTF-8")),
    };
    // In a text AO3 writes "<" as an entity, so this is the page's own end.
    if !source.to_ascii_lowercase().contains("</html") {
        return Err(NoWork::CutOff);
    }
    let mut nodes = soup::parse(source);
    super::email::restore(&mut nodes);
    let main = tree::find(&nodes, &|e| e.attr("id") == Some("main"));
    let main = main.ok_or_else(|| unknown("no main part"))?.kids.clone();
    notice(&main)?;
    Ok(Page {
        work: asked.work,
        source,
        main,
    })
}

/// The pages with status 200 that stand in the place of the work.
fn notice(main: &[Node]) -> Result<(), NoWork> {
    // Beside these an author's text could say anything.
    if work(main).is_some() {
        return Ok(());
    }
    if child(main, "caution").is_some() {
        let asks = |e: &El| {
            e.name == "a"
                && e.attr("href")
                    .is_some_and(|h| h.contains("view_adult=true"))
        };
        if tree::find(main, &asks).is_none() {
            return Err(unknown("a warning"));
        }
        // The entry of an unrevealed work below the question. In the entry
        // of another work the author's summary stands deeper.
        let entry = child(main, "index").and_then(|list| child(&list.kids, "blurb"));
        let head = entry.and_then(|e| child(&e.kids, "header"));
        return Err(if head.is_some_and(|e| tree::has_class(e, "mystery")) {
            NoWork::Unrevealed
        } else {
            NoWork::Adult
        });
    }
    if let Some(notice) = child(main, "notice") {
        return Err(if tree::text(&notice.kids).contains("will be revealed") {
            NoWork::Unrevealed
        } else {
            unknown("a notice")
        });
    }
    Ok(())
}

fn redirect(answer: &Answer, asked: &address::Link) -> NoWork {
    let Some(to) = answer.redirect() else {
        return unknown("a redirect to nowhere");
    };
    if to.host_str() != answer.url.host_str() {
        return unknown("a redirect to another site");
    }
    let to_work = address::in_path(to.path()).filter(|l| l.work == asked.work);
    let list = answer
        .url
        .path()
        .trim_end_matches('/')
        .ends_with("/navigate");
    match (to.path(), to_work) {
        ("/users/login", _) => {
            let restricted = to
                .query_pairs()
                .any(|(n, v)| n == "restricted" && v == "true");
            if restricted {
                NoWork::Restricted
            } else {
                NoWork::Hidden
            }
        }
        ("/", _) if list => NoWork::Hidden,
        ("/timeout_error", _) => NoWork::Failed(504),
        (_, Some(link)) => match (&asked.chapter, link.chapter) {
            (Some(_), None) => NoWork::ChapterGone,
            (None, Some(chapter)) if !list => NoWork::Chapter(chapter),
            _ => unknown("a redirect to the same work"),
        },
        _ => unknown("a redirect to another page"),
    }
}

/// The work itself. The warning for adults has a list with the same class.
pub(super) fn work(main: &[Node]) -> Option<&El> {
    tree::elements(main).find(|e| e.name == "div" && tree::has_class(e, "work"))
}

/// The first child with this class.
pub(super) fn child<'a>(nodes: &'a [Node], class: &str) -> Option<&'a El> {
    tree::elements(nodes).find(|e| tree::has_class(e, class))
}
