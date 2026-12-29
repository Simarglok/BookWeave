//! Works that were loaded but cannot be saved before the user has said which
//! chapter is which. They are kept whole: a second loading could take hours.

use super::works::{from_ms, status_name, status_named, to_ms};
use super::{follow, Error, Follow, Library};
use crate::work::{Chapter, Series, Work};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::time::SystemTime;

/// A work as its site has shown it.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub work: Work,
    /// When it was loaded.
    pub at: SystemTime,
    pub stamp: Option<u64>,
    pub words: Option<u64>,
    /// E-mail addresses are lost in the title, summary or notes.
    pub damaged_details: bool,
    /// And in these chapters, by their place in `work`.
    pub damaged_chapters: Vec<usize>,
}

pub(super) fn remove(db: &Connection, site: &str, id: &str) -> Result<(), Error> {
    let sql = "DELETE FROM waiting_works WHERE site = ?1 AND id = ?2";
    db.execute(sql, [site, id])?;
    Ok(())
}

impl Library {
    /// Keeps a loaded work until the question about its chapters is answered,
    /// in the place of an earlier one. What is saved stays as it is.
    pub fn keep_waiting(&mut self, loaded: &Loaded, state: &Follow) -> Result<(), Error> {
        let change = self.db.transaction()?;
        let sql = "INSERT OR REPLACE INTO waiting_works (site, id, loaded) VALUES (?1, ?2, ?3)";
        let (site, id) = (&loaded.work.site, &loaded.work.id);
        change.execute(sql, [site, id, &write(loaded).to_string()])?;
        follow::put(&change, state)?;
        Ok(change.commit()?)
    }

    pub fn waiting(&self, site: &str, id: &str) -> Result<Option<Loaded>, Error> {
        let sql = "SELECT loaded FROM waiting_works WHERE site = ?1 AND id = ?2";
        let found = self.db.query_row(sql, [site, id], |row| row.get(0));
        let Some(text): Option<String> = found.optional()? else {
            return Ok(None);
        };
        let value = serde_json::from_str(&text).ok();
        let loaded = value.and_then(|v| read(&v));
        let wrong = || Error::Damaged("a loaded work that waits for an answer".into());
        loaded.map(Some).ok_or_else(wrong)
    }

    pub fn is_waiting(&self, site: &str, id: &str) -> Result<bool, Error> {
        let sql = "SELECT EXISTS (SELECT 1 FROM waiting_works WHERE site = ?1 AND id = ?2)";
        Ok(self.db.query_row(sql, [site, id], |row| row.get(0))?)
    }
}

// Every field is named on both ways, so that a new one is not forgotten here.
// It has to be read from older rows too, which do not have it.

fn write(loaded: &Loaded) -> Value {
    let Loaded {
        work,
        at,
        stamp,
        words,
        damaged_details,
        damaged_chapters,
    } = loaded;
    let Work {
        site,
        id,
        link,
        title,
        authors,
        language,
        summary,
        notes,
        end_notes,
        fandoms,
        characters,
        relationships,
        tags,
        rating,
        warnings,
        series,
        status,
        published,
        updated,
        chapters,
    } = work;
    let series = series.iter().map(|s| {
        let Series {
            title,
            number,
            link,
        } = s;
        json!({ "title": title, "number": number, "link": link })
    });
    let chapters = chapters.iter().map(|c| {
        let Chapter {
            site_id,
            own_id,
            title,
            summary,
            notes,
            body,
            end_notes,
        } = c;
        json!({
            "site_id": site_id, "own_id": own_id, "title": title, "summary": summary,
            "notes": notes, "body": body, "end_notes": end_notes,
        })
    });
    json!({
        "at": to_ms(*at),
        "stamp": stamp,
        "words": words,
        "damaged_details": damaged_details,
        "damaged_chapters": damaged_chapters,
        "work": {
            "site": site, "id": id, "link": link, "title": title, "authors": authors,
            "language": language, "summary": summary, "notes": notes, "end_notes": end_notes,
            "fandoms": fandoms, "characters": characters, "relationships": relationships,
            "tags": tags, "rating": rating, "warnings": warnings,
            "series": series.collect::<Vec<_>>(),
            "status": status_name(*status), "published": published, "updated": updated,
            "chapters": chapters.collect::<Vec<_>>(),
        },
    })
}

fn read(v: &Value) -> Option<Loaded> {
    fn text(v: &Value, name: &str) -> Option<String> {
        Some(v.get(name)?.as_str()?.to_string())
    }
    /// None: there is no such field. Some(None): it is null.
    fn maybe(v: &Value, name: &str) -> Option<Option<String>> {
        match v.get(name)? {
            Value::Null => Some(None),
            other => Some(Some(other.as_str()?.to_string())),
        }
    }
    fn texts(v: &Value, name: &str) -> Option<Vec<String>> {
        let list = v.get(name)?.as_array()?.iter();
        list.map(|t| Some(t.as_str()?.to_string())).collect()
    }
    let w = v.get("work")?;
    let series = w.get("series")?.as_array()?.iter().map(|s| {
        Some(Series {
            title: text(s, "title")?,
            number: s.get("number")?.as_u64().and_then(|n| n.try_into().ok()),
            link: text(s, "link")?,
        })
    });
    let chapters = w.get("chapters")?.as_array()?.iter().map(|c| {
        Some(Chapter {
            site_id: maybe(c, "site_id")?,
            own_id: maybe(c, "own_id")?,
            title: text(c, "title")?,
            summary: text(c, "summary")?,
            notes: text(c, "notes")?,
            body: text(c, "body")?,
            end_notes: text(c, "end_notes")?,
        })
    });
    let damaged = v.get("damaged_chapters")?.as_array()?.iter();
    Some(Loaded {
        at: from_ms(v.get("at")?.as_i64()?),
        stamp: v.get("stamp")?.as_u64(),
        words: v.get("words")?.as_u64(),
        damaged_details: v.get("damaged_details")?.as_bool()?,
        damaged_chapters: damaged
            .map(|n| n.as_u64().map(|n| n as usize))
            .collect::<Option<_>>()?,
        work: Work {
            site: text(w, "site")?,
            id: text(w, "id")?,
            link: text(w, "link")?,
            title: text(w, "title")?,
            authors: texts(w, "authors")?,
            language: text(w, "language")?,
            summary: text(w, "summary")?,
            notes: text(w, "notes")?,
            end_notes: text(w, "end_notes")?,
            fandoms: texts(w, "fandoms")?,
            characters: texts(w, "characters")?,
            relationships: texts(w, "relationships")?,
            tags: texts(w, "tags")?,
            rating: text(w, "rating")?,
            warnings: texts(w, "warnings")?,
            series: series.collect::<Option<_>>()?,
            status: status_named(&text(w, "status")?).ok()?,
            published: text(w, "published")?,
            updated: text(w, "updated")?,
            chapters: chapters.collect::<Option<_>>()?,
        },
    })
}
