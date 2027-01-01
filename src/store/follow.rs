//! What BookWeave knows of the works on their sites: which ones the user
//! follows, what waits, when, and what the last check has seen.
//!
//! The rules are in `src/follow/`; here they are only kept.

use super::works::{from_ms, to_ms};
use super::{Error, Library, Loaded};
use crate::book::Lang;
use crate::work::Status;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::time::{SystemTime, UNIX_EPOCH};

/// An order of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wish {
    /// Look whether something has changed.
    Check,
    /// Load the whole work and save it.
    Load,
}

/// What a check has read on the site.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    pub stamp: Option<u64>,
    pub words: Option<u64>,
    /// The IDs in their order. None: the page named none.
    pub chapters: Option<Vec<String>>,
}

/// One work and its site.
#[derive(Clone, Debug, PartialEq)]
pub struct Follow {
    pub site: String,
    pub id: String,
    /// Checked from time to time.
    pub followed: bool,
    pub wanted: Option<Wish>,
    pub wanted_at: SystemTime,
    /// For the headings of the book that is built after loading.
    pub lang: Lang,
    /// The order is not tried before.
    pub retry_at: SystemTime,
    /// Attempts in a row that failed for a reason that may pass.
    pub tries: u32,
    pub next_check: SystemTime,
    /// When the last request was handed to the queue.
    pub asked_at: Option<SystemTime>,
    /// When `seen` was read. None: never.
    pub checked_at: Option<SystemTime>,
    pub seen: Seen,
    /// When the saved texts were last those of the site. None: never loaded
    /// from there, or a file came later.
    pub compared_at: Option<SystemTime>,
    /// The site's state that belongs to the saved texts.
    pub stamp: Option<u64>,
    pub words: Option<u64>,
    /// E-mail addresses were lost in the title, summary or notes.
    pub damaged_details: bool,
    /// And in these chapters, by key.
    pub damaged_chapters: Vec<i64>,
    /// A code and its detail, see `src/follow/problem.rs`.
    pub problem: Option<(String, String)>,
    /// IDs of the chapters that were announced, see `src/follow/announce.rs`.
    pub announced: Vec<String>,
}

impl Follow {
    /// Nothing is known and nothing wanted.
    pub fn new(site: &str, id: &str) -> Self {
        Self {
            site: site.into(),
            id: id.into(),
            followed: false,
            wanted: None,
            wanted_at: UNIX_EPOCH,
            lang: Lang::En,
            retry_at: UNIX_EPOCH,
            tries: 0,
            next_check: UNIX_EPOCH,
            asked_at: None,
            checked_at: None,
            seen: Seen::default(),
            compared_at: None,
            stamp: None,
            words: None,
            damaged_details: false,
            damaged_chapters: vec![],
            problem: None,
            announced: vec![],
        }
    }

    /// The same when the saved texts are those of `loaded`.
    pub(super) fn compared(
        &self,
        loaded: &Loaded,
        damaged_chapters: Vec<i64>,
        now: SystemTime,
    ) -> Self {
        let mut new = Self {
            compared_at: Some(loaded.at),
            stamp: loaded.stamp,
            words: loaded.words,
            damaged_details: loaded.damaged_details,
            damaged_chapters,
            ..self.clone()
        };
        // While a loaded work waited for an answer, a check may have seen more.
        // One in the future is from a wrong clock.
        let newer = |at: SystemTime| at > loaded.at && at <= now;
        if !self.checked_at.is_some_and(newer) {
            let ids = loaded.work.chapters.iter().map(|c| c.site_id.clone());
            new.checked_at = Some(loaded.at);
            new.seen = Seen {
                stamp: loaded.stamp,
                words: loaded.words,
                chapters: ids.collect(),
            };
        }
        new
    }
}

/// A saved work without its texts.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub status: Status,
    /// In reading order.
    pub chapters: Vec<OutlineChapter>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OutlineChapter {
    pub key: i64,
    pub site_id: Option<String>,
    /// Gone from the site.
    pub removed: bool,
}

const COLUMNS: &str = "site, id, followed, wanted, wanted_at, lang, retry_at, tries, next_check,
    asked_at, checked_at, seen_stamp, seen_words, seen_chapters, compared_at, stamp, words,
    damaged_details, damaged_chapters, problem, problem_detail, announced";

fn read(row: &Row) -> rusqlite::Result<Follow> {
    let time = |i| Ok::<_, rusqlite::Error>(from_ms(row.get(i)?));
    let maybe = |i| Ok::<_, rusqlite::Error>(row.get::<_, Option<i64>>(i)?.map(from_ms));
    let number =
        |i| Ok::<_, rusqlite::Error>(row.get::<_, Option<i64>>(i)?.map(|n| n.unsigned_abs()));
    let ids: Option<String> = row.get(13)?;
    let damaged: String = row.get(18)?;
    let problem: Option<String> = row.get(19)?;
    let detail = row.get(20)?;
    let announced: String = row.get(21)?;
    Ok(Follow {
        site: row.get(0)?,
        id: row.get(1)?,
        followed: row.get(2)?,
        wanted: match row.get::<_, Option<String>>(3)?.as_deref() {
            Some("check") => Some(Wish::Check),
            Some(_) => Some(Wish::Load),
            None => None,
        },
        wanted_at: time(4)?,
        lang: match row.get::<_, String>(5)?.as_str() {
            "ru" => Lang::Ru,
            _ => Lang::En,
        },
        retry_at: time(6)?,
        tries: row.get(7)?,
        next_check: time(8)?,
        asked_at: maybe(9)?,
        checked_at: maybe(10)?,
        seen: Seen {
            stamp: number(11)?,
            words: number(12)?,
            chapters: ids.map(|s| s.split_whitespace().map(str::to_string).collect()),
        },
        compared_at: maybe(14)?,
        stamp: number(15)?,
        words: number(16)?,
        damaged_details: row.get(17)?,
        damaged_chapters: damaged
            .split_whitespace()
            .filter_map(|k| k.parse().ok())
            .collect(),
        problem: problem.map(|code| (code, detail)),
        announced: announced.split_whitespace().map(str::to_string).collect(),
    })
}

pub(super) fn put(db: &Connection, f: &Follow) -> Result<(), Error> {
    let time = |t: Option<SystemTime>| t.map(to_ms);
    // A number of the site that is too large is as good as none.
    let number = |n: Option<u64>| n.and_then(|n| i64::try_from(n).ok());
    let keys: Vec<String> = f.damaged_chapters.iter().map(i64::to_string).collect();
    let sql = format!(
        "INSERT OR REPLACE INTO follows ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
            ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)"
    );
    let values = params![
        f.site,
        f.id,
        f.followed,
        f.wanted.map(|w| match w {
            Wish::Check => "check",
            Wish::Load => "load",
        }),
        to_ms(f.wanted_at),
        match f.lang {
            Lang::Ru => "ru",
            Lang::En => "en",
        },
        to_ms(f.retry_at),
        f.tries,
        to_ms(f.next_check),
        time(f.asked_at),
        time(f.checked_at),
        number(f.seen.stamp),
        number(f.seen.words),
        f.seen.chapters.as_ref().map(|ids| ids.join(" ")),
        time(f.compared_at),
        number(f.stamp),
        number(f.words),
        f.damaged_details,
        keys.join(" "),
        f.problem.as_ref().map(|p| &p.0),
        f.problem.as_ref().map_or("", |p| &p.1),
        f.announced.join(" "),
    ];
    db.execute(&sql, values)?;
    Ok(())
}

/// The saved texts are no longer known to be those of the site, and a question
/// about the chapters that were saved until now has no meaning any more.
pub(super) fn forget_comparison(db: &Connection, site: &str, id: &str) -> Result<(), Error> {
    let sql = "UPDATE follows SET compared_at = NULL, stamp = NULL, words = NULL,
            damaged_details = 0, damaged_chapters = ''
        WHERE site = ?1 AND id = ?2";
    db.execute(sql, [site, id])?;
    super::waiting::remove(db, site, id)
}

/// The setting that lets BookWeave answer AO3's question about works for adults.
const ADULT: &str = "adult_works";
/// Whether the system shows a notification about new chapters.
const NOTIFY: &str = "notifications";
/// The language of the page: notifications are in it too.
const LANGUAGE: &str = "language";

impl Library {
    /// All works with something to know about, also those that are not
    /// followed any more.
    pub fn follows(&self) -> Result<Vec<Follow>, Error> {
        let sql = format!("SELECT {COLUMNS} FROM follows ORDER BY site, id");
        let mut rows = self.db.prepare(&sql)?;
        let all = rows.query_map([], read)?;
        Ok(all.collect::<Result<_, _>>()?)
    }

    pub fn follow(&self, site: &str, id: &str) -> Result<Option<Follow>, Error> {
        let sql = format!("SELECT {COLUMNS} FROM follows WHERE site = ?1 AND id = ?2");
        Ok(self.db.query_row(&sql, [site, id], read).optional()?)
    }

    pub fn put_follow(&mut self, follow: &Follow) -> Result<(), Error> {
        put(&self.db, follow)
    }

    fn setting(&self, name: &str) -> Result<Option<String>, Error> {
        let sql = "SELECT value FROM settings WHERE name = ?1";
        let value = self.db.query_row(sql, [name], |row| row.get(0));
        Ok(value.optional()?)
    }

    pub(super) fn set(&mut self, name: &str, value: &str) -> Result<(), Error> {
        let sql = "INSERT OR REPLACE INTO settings (name, value) VALUES (?1, ?2)";
        self.db.execute(sql, [name, value])?;
        Ok(())
    }

    /// Whether the user has chosen to load works for adults.
    pub fn loads_adult(&self) -> Result<bool, Error> {
        Ok(self.setting(ADULT)?.as_deref() == Some("yes"))
    }

    pub fn load_adult(&mut self, yes: bool) -> Result<(), Error> {
        self.set(ADULT, if yes { "yes" } else { "no" })
    }

    /// At first they do.
    pub fn notifies(&self) -> Result<bool, Error> {
        Ok(self.setting(NOTIFY)?.as_deref() != Some("no"))
    }

    pub fn notify(&mut self, yes: bool) -> Result<(), Error> {
        self.set(NOTIFY, if yes { "yes" } else { "no" })
    }

    /// None: no page has said it yet.
    pub fn language(&self) -> Result<Option<Lang>, Error> {
        Ok(match self.setting(LANGUAGE)?.as_deref() {
            Some("ru") => Some(Lang::Ru),
            Some("en") => Some(Lang::En),
            _ => None,
        })
    }

    pub fn speak(&mut self, lang: Lang) -> Result<(), Error> {
        let name = match lang {
            Lang::Ru => "ru",
            Lang::En => "en",
        };
        self.set(LANGUAGE, name)
    }
}
