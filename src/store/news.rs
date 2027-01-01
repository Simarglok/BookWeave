//! What is new in a work since its book was last downloaded.
//!
//! Several savings between two downloads add up. For works saved before
//! BookWeave kept this, the news begin with the next saving.

use super::works::to_ms;
use super::{covers, illustrations, saved_file, Changes, Error, Library};
use rusqlite::{params, Connection};
use std::time::SystemTime;

/// A chapter in the news.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// In the book, from 1.
    pub number: usize,
    pub title: String,
}

/// A chapter can be in several lists, such as added and then removed. All are
/// in reading order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    pub added: Vec<Place>,
    /// Not those that are also new.
    pub corrected: Vec<Place>,
    pub removed: Vec<Place>,
    pub returned: Vec<Place>,
}

/// Adds what one saving has changed. The kinds are in the database: never
/// change a name.
pub(super) fn note(db: &Connection, changes: &Changes) -> Result<(), Error> {
    let put = |chapter: i64, kind: &str| {
        let sql = "INSERT OR IGNORE INTO news (chapter, kind) VALUES (?1, ?2)";
        db.execute(sql, params![chapter, kind])
    };
    let take = |chapter: i64, kind: &str| {
        let sql = "DELETE FROM news WHERE chapter = ?1 AND kind = ?2";
        db.execute(sql, params![chapter, kind]).map(|n| n > 0)
    };
    for &chapter in &changes.added {
        put(chapter, "added")?;
    }
    for &chapter in &changes.corrected {
        let sql = "INSERT OR IGNORE INTO news (chapter, kind) SELECT ?1, 'corrected'
            WHERE NOT EXISTS (SELECT 1 FROM news WHERE chapter = ?1 AND kind = 'added')";
        db.execute(sql, [chapter])?;
    }
    // Gone and back again, or the reverse, is as it was at the last download.
    for &chapter in &changes.returned {
        if !take(chapter, "removed")? {
            put(chapter, "returned")?;
        }
    }
    for &chapter in &changes.removed {
        if !take(chapter, "returned")? {
            put(chapter, "removed")?;
        }
    }
    Ok(())
}

pub(super) fn of(db: &Connection, work: i64) -> Result<News, Error> {
    let sql = "SELECT n.kind, c.position, c.title FROM news n JOIN chapters c ON c.key = n.chapter
        WHERE c.work = ?1 ORDER BY c.position, c.key";
    let mut rows = db.prepare(sql)?;
    let mut rows = rows.query([work])?;
    let mut news = News::default();
    while let Some(row) = rows.next()? {
        let kind: String = row.get(0)?;
        let list = match kind.as_str() {
            "added" => &mut news.added,
            "corrected" => &mut news.corrected,
            "removed" => &mut news.removed,
            "returned" => &mut news.returned,
            _ => return Err(Error::Damaged(format!("the news {kind}"))),
        };
        list.push(Place {
            number: row.get::<_, u32>(1)? as usize + 1,
            title: row.get(2)?,
        });
    }
    Ok(news)
}

impl Library {
    /// The user has the book with the work as it was saved at `state`
    /// ([`super::Listed::saved`]): nothing in it is new any more. False, and
    /// nothing is changed, when the work was saved again since: rather too
    /// much is called new than too little. If something was new, a file that
    /// was saved before has the earlier book and is forgotten: what has no
    /// news any more is not that file.
    pub fn downloaded(&mut self, site: &str, id: &str, state: SystemTime) -> Result<bool, Error> {
        let change = self.db.transaction()?;
        let sql = "SELECT EXISTS (SELECT 1 FROM works
            WHERE site = ?1 AND id = ?2 AND saved_at = ?3)";
        let current = change.query_row(sql, params![site, id, to_ms(state)], |row| row.get(0))?;
        if current {
            let sql = "DELETE FROM news WHERE chapter IN (SELECT c.key FROM chapters c
                JOIN works w ON w.key = c.work WHERE w.site = ?1 AND w.id = ?2)";
            let chapters = change.execute(sql, [site, id])? > 0;
            let cover = covers::downloaded(&change, site, id)?;
            let pictures = illustrations::downloaded(&change, site, id)?;
            if cover || pictures || chapters {
                saved_file::forget(&change, site, id)?;
            }
        }
        change.commit()?;
        Ok(current)
    }
}
