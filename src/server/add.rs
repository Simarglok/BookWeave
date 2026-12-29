//! A downloaded file becomes a saved work and its book.

use super::api::work_json;
use super::guard::parameter;
use super::problem::Problem;
use crate::book::{timestamp, Lang};
use crate::follow::settle::{settle, Decisions};
use crate::sites::ao3::download::Download;
use crate::store::{Library, SavedChapter, SavedWork};
use crate::work::{is_date, Work};
use axum::http::StatusCode;
use serde_json::{json, Value};
use std::time::{Duration, SystemTime};

/// What the caller has decided about the file.
#[derive(Debug, Default, PartialEq)]
pub struct Wishes {
    chapters: Decisions,
    /// Take the file although a newer state of the work is saved.
    older: bool,
}

impl Wishes {
    /// Only what was decided about chapters.
    pub fn chapters(self) -> Decisions {
        self.chapters
    }

    /// From `chapter=3:17&chapter=4:new&older=yes`.
    pub fn read(query: Option<&str>) -> Result<Self, Problem> {
        let mut chapters = Decisions::new();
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
                return Err(Problem::wrong_decision(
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
    settle(library, old, &mut work, &wishes.chapters)?;

    let changes = library.save(&work, now)?;
    let built = library.build_book(&work.site, &work.id, lang);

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
