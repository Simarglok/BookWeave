//! A downloaded file becomes a saved work and its book.

use super::api::{make_book, work_json};
use super::guard::parameter;
use super::problem::Problem;
use crate::book::{soup, timestamp, Lang};
use crate::chapters::{identify, keep_ids, Found};
use crate::sites::ao3::{download::Download, tree};
use crate::store::{Library, SavedChapter, SavedWork};
use crate::work::{is_date, Chapter, Work};
use axum::http::StatusCode;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime};

/// What the caller has decided about the file.
#[derive(Debug, Default, PartialEq)]
pub struct Wishes {
    /// By the number of the chapter in the file: the key of the saved chapter
    /// it is, or None for a new one.
    chapters: HashMap<usize, Option<i64>>,
    /// Take the file although a newer state of the work is saved.
    older: bool,
}

fn wrong_decision(ru: impl Into<String>, en: impl Into<String>) -> Problem {
    Problem::new(StatusCode::BAD_REQUEST, "wrong_decision", ru, en)
}

impl Wishes {
    /// From `chapter=3:17&chapter=4:new&older=yes`.
    pub fn read(query: Option<&str>) -> Result<Self, Problem> {
        let mut chapters = HashMap::new();
        for (name, value) in url::form_urlencoded::parse(query.unwrap_or_default().as_bytes()) {
            if name != "chapter" {
                continue;
            }
            let decision = value.split_once(':').and_then(|(number, saved)| {
                let saved = match saved {
                    "new" => None,
                    key => Some(key.parse().ok()?),
                };
                Some((number.parse().ok()?, saved))
            });
            let twice = |(n, s)| chapters.insert(n, s).is_some();
            if decision.is_none_or(twice) {
                return Err(wrong_decision(
                    format!("Непонятное решение о главе: {value}"),
                    format!("This decision about a chapter makes no sense: {value}"),
                ));
            }
        }
        Ok(Self {
            chapters,
            older: parameter(query, "older").as_deref() == Some("yes"),
        })
    }
}

pub fn add(
    library: &mut Library,
    file: Download,
    wishes: &Wishes,
    lang: Lang,
    now: SystemTime,
) -> Result<Value, Problem> {
    let mut work = file.work;
    let saved = library.load(&work.site, &work.id)?;
    let old = saved.as_ref().map_or(&[][..], |s| &s.chapters);
    if let Some(saved) = saved.as_ref().filter(|_| !wishes.older) {
        let (there, here) = (saved_state(saved), changed(&work));
        if !here.is_empty() && here < there {
            return Err(Problem::new(
                StatusCode::CONFLICT,
                "older_file",
                format!("Файл старше сохранённой работы: в нём состояние на {here}, а сохранено на {there}. Ничего не изменено."),
                format!("The file is older than the saved work: it is of {here}, and the saved state of {there}. Nothing was changed."),
            )
            .with(json!({ "title": saved.details.title, "file": here, "saved": there })));
        }
    }
    settle(library, old, &mut work, wishes)?;

    let changes = library.save(&work, now)?;
    let built = make_book(library, &work.site, &work.id, lang);

    let gone = Problem::internal;
    let saved = library.load(&work.site, &work.id)?.ok_or_else(gone)?;
    let listed = library
        .listed_work(&work.site, &work.id)?
        .ok_or_else(gone)?;
    let mut line = work_json(library, &listed, lang)?;
    if let Err(e) = built {
        line["book"]["message"] = e.message(lang).into();
    }
    let places = |wanted: &dyn Fn(&SavedChapter) -> bool| -> Vec<Value> {
        let all = saved.chapters.iter().enumerate();
        all.filter(|(_, c)| wanted(c))
            .map(|(i, c)| json!({ "number": i + 1, "title": c.chapter.title }))
            .collect()
    };
    let of = |keys: &[i64]| places(&|c| keys.contains(&c.key));
    let damaged = |c: &SavedChapter| {
        let same = |a: &Option<String>, b: &Option<String>| a.is_some() && a == b;
        file.damaged_chapters.iter().any(|&i| {
            let read = &work.chapters[i];
            same(&read.own_id, &c.chapter.own_id) || same(&read.site_id, &c.chapter.site_id)
        })
    };
    let mut answer = json!({
        "work": line,
        "new_work": changes.new_work,
        "added": of(&changes.added),
        "corrected": of(&changes.corrected),
        "removed": of(&changes.removed),
        "returned": of(&changes.returned),
    });
    if file.damaged_details || !file.damaged_chapters.is_empty() {
        let message = match lang {
            Lang::Ru => "В файле AO3 потеряны адреса электронной почты: вместо них стоит «[email protected]». Если такой текст уже был сохранён, прежний вариант остался в BookWeave.",
            Lang::En => "AO3's file has lost e-mail addresses: it says \"[email protected]\" instead. If such a text was saved before, BookWeave has kept the earlier one.",
        };
        answer["damaged"] = json!({
            "message": message,
            "details": file.damaged_details,
            "chapters": places(&damaged),
        });
    }
    Ok(answer)
}

/// The day of the last change. AO3 leaves "Updated" out when it is the day of
/// "Published".
fn changed(work: &Work) -> &str {
    if work.updated.is_empty() {
        &work.published
    } else {
        &work.updated
    }
}

/// The same day of the saved work. Earlier versions saved days that do not
/// exist, and a damaged file can name one that had not come when it was saved.
/// Neither may make every later file look older, so they count as unknown. One
/// day more is allowed: it can already be tomorrow where the site counts.
fn saved_state(saved: &SavedWork) -> &str {
    let last = timestamp(saved.saved + Duration::from_secs(24 * 60 * 60));
    let possible = |day: &&str| is_date(day) && *day <= &last[..10];
    let days = [&saved.details.updated, &saved.details.published];
    days.map(String::as_str)
        .into_iter()
        .find(possible)
        .unwrap_or_default()
}

/// Gives every chapter its ID, or says which ones somebody has to decide.
fn settle(
    library: &Library,
    old: &[SavedChapter],
    work: &mut Work,
    wishes: &Wishes,
) -> Result<(), Problem> {
    let texts: Vec<Chapter> = old.iter().map(|c| c.chapter.clone()).collect();
    let found = identify(&texts, &mut work.chapters, || library.new_own_id())?.read;
    let odd = |n: &usize| !(1..=found.len()).contains(n);
    if let Some(n) = wishes.chapters.keys().find(|n| odd(n)) {
        return Err(wrong_decision(
            format!("В файле нет главы {n}."),
            format!("The file has no chapter {n}."),
        ));
    }
    let mut used = HashSet::new();
    let mut open = vec![];
    for (i, found) in found.iter().enumerate() {
        let n = i + 1;
        match (found, wishes.chapters.get(&n)) {
            (Found::Unclear(may_be), Some(Some(key))) => {
                let saved = may_be.iter().find(|&&s| old[s].key == *key);
                let Some(&saved) = saved.filter(|s| used.insert(**s)) else {
                    return Err(wrong_decision(
                        format!("Глава {n} файла не может быть сохранённой главой {key}."),
                        format!("Chapter {n} of the file cannot be the saved chapter {key}."),
                    ));
                };
                keep_ids(&texts[saved], &mut work.chapters[i]);
            }
            (Found::Unclear(may_be), Some(None)) => {
                // Saved as new by the same call before: no second copy.
                let read = &work.chapters[i];
                let same = |s: &&usize| {
                    old[**s].removed.is_none()
                        && !used.contains(*s)
                        && same_texts(&texts[**s], read)
                };
                if let Some(&saved) = may_be.iter().find(same) {
                    used.insert(saved);
                    keep_ids(&texts[saved], &mut work.chapters[i]);
                } else {
                    work.chapters[i].own_id = Some(library.new_own_id()?);
                }
            }
            (Found::Unclear(may_be), None) => open.push((i, may_be)),
            // The file was handed over again after it had been saved.
            (Found::Known { saved, .. }, Some(Some(key))) if old[*saved].key == *key => {}
            (
                Found::Known {
                    renamed: false,
                    corrected: false,
                    ..
                },
                Some(None),
            ) => {}
            (_, Some(_)) => {
                return Err(wrong_decision(
                    format!("О главе {n} нечего решать. Передайте файл без решения о ней."),
                    format!("There is nothing to decide about chapter {n}. Hand over the file without a decision about it."),
                ));
            }
            (_, None) => {}
        }
    }
    if open.is_empty() {
        return Ok(());
    }
    let chapters = open.iter().map(|(i, may_be)| {
        let candidates = may_be.iter().filter(|s| !used.contains(*s)).map(|&s| {
            let mut c = shown(s + 1, &old[s].chapter);
            c["key"] = old[s].key.into();
            c["removed"] = old[s].removed.is_some().into();
            c
        });
        let candidates: Vec<Value> = candidates.collect();
        let mut chapter = shown(i + 1, &work.chapters[*i]);
        chapter["candidates"] = candidates.into();
        chapter
    });
    Err(Problem::new(
        StatusCode::CONFLICT,
        "unclear_chapters",
        "Не ясно, какие это главы: уже сохранённые или новые. Ничего не сохранено. Выберите и передайте файл ещё раз.",
        "It is not clear whether these chapters are saved ones or new. Nothing was saved. Choose, and hand over the file again.",
    )
    .with(json!({ "title": work.title, "chapters": chapters.collect::<Vec<_>>() })))
}

/// The same but for the IDs.
fn same_texts(a: &Chapter, b: &Chapter) -> bool {
    let texts = |c: &Chapter| Chapter {
        site_id: None,
        own_id: None,
        ..c.clone()
    };
    texts(a) == texts(b)
}

/// Enough of a chapter to recognise it.
fn shown(number: usize, chapter: &Chapter) -> Value {
    let text = tree::text(&soup::parse(&chapter.body));
    let mut begins: String = text.chars().take(200).collect();
    if begins.len() < text.len() {
        begins.push('…');
    }
    json!({ "number": number, "title": chapter.title, "begins": begins })
}
