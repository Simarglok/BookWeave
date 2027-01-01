//! Saving and loading works.

use super::{
    covers, follow, illustrations, loading, news, remove, waiting, CoverState, Illustrated,
};
use super::{Error, Follow, Library, Loaded, News, Outline, OutlineChapter};
use crate::book;
use crate::chapters::name;
use crate::work::{Chapter, Series, Status, Work};
use rusqlite::{params, Connection, OptionalExtension, Row, ToSql, TransactionBehavior};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A work as it was last saved.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedWork {
    /// The details. `chapters` is empty here: they are below.
    pub details: Work,
    /// In reading order, with those that are gone from the site.
    pub chapters: Vec<SavedChapter>,
    /// When the work was last saved.
    pub saved: SystemTime,
}

impl SavedWork {
    /// The work for [`book::build`], with all saved chapters, also those that
    /// are gone from the site: a rebuilt book loses no text.
    pub fn work(&self) -> Work {
        Work {
            chapters: self.chapters.iter().map(|c| c.chapter.clone()).collect(),
            ..self.details.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedChapter {
    /// Names the chapter in this database, see [`Changes`].
    pub key: i64,
    pub chapter: Chapter,
    /// When this text was saved. A new number in front of the title does not
    /// count.
    pub saved: SystemTime,
    /// Since when the chapter is missing on the site.
    pub removed: Option<SystemTime>,
}

/// A text that a newer one has replaced.
#[derive(Clone, Debug, PartialEq)]
pub struct Earlier {
    /// With the IDs the chapter has now.
    pub chapter: Chapter,
    pub saved: SystemTime,
    pub replaced: SystemTime,
}

/// What [`Library::save`] has changed: keys of chapters, in reading order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    /// The work was not there before. Its chapters are then all in `added`.
    pub new_work: bool,
    pub added: Vec<i64>,
    /// Same ID, and a reader sees another text. The earlier one is kept, as it
    /// is when only the markup has changed. Another number in front of the
    /// title ("Chapter 3" is now "Chapter 4") is no correction, and for it
    /// alone nothing is kept.
    pub corrected: Vec<i64>,
    /// Gone from the site since the last time. They are kept.
    pub removed: Vec<i64>,
    /// Were gone and are there again; perhaps also in `corrected`.
    pub returned: Vec<i64>,
}

/// One line of the list of works.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub site: String,
    pub id: String,
    pub title: String,
    pub authors: Vec<String>,
    pub status: Status,
    /// As the site gives it: `YYYY-MM-DD` or empty.
    pub updated: String,
    /// All saved chapters, as in the book.
    pub chapters: usize,
    /// Those of them that are gone from the site.
    pub removed: usize,
    pub saved: SystemTime,
    /// Since the book was last downloaded.
    pub news: News,
    /// Whether the author offers pictures for it.
    pub cover: CoverState,
    /// How it stands with the pictures of the text.
    pub pictures: Illustrated,
}

impl Library {
    /// Saves a work that was loaded as a whole, completely or not at all.
    ///
    /// The work is found by site and ID. A chapter needs a `site_id`, an
    /// `own_id` or both; who made the work has settled which saved chapter it
    /// is. One without a `site_id` that is new gets its `own_id` from
    /// [`Library::new_own_id`] before. A saved chapter keeps its `own_id`,
    /// and its `site_id` when the new version does not know it. Saved
    /// chapters that `work` lacks are marked as removed: do not save an
    /// incomplete work.
    pub fn save(&mut self, work: &Work, now: SystemTime) -> Result<Changes, Error> {
        checked(work)?;
        // A book that is left of a removed work is not that of a new one.
        let _ = self.clear_removed();
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changes = write(&change, work, to_ms(now))?;
        // A file says nothing about the state of the site.
        follow::forget_comparison(&change, &work.site, &work.id)?;
        change.commit()?;
        // What is left goes the next time.
        let _ = self.tidy_pictures(&work.site, &work.id);
        self.bell.ring();
        Ok(changes)
    }

    /// The same for a work loaded from its site as it was at `loaded.at`.
    /// `follow` is saved with it, and the site's state that belongs to the
    /// saved texts.
    pub fn save_loaded(
        &mut self,
        loaded: &Loaded,
        follow: &Follow,
        now: SystemTime,
    ) -> Result<Changes, Error> {
        let work = &loaded.work;
        checked(work)?;
        let _ = self.clear_removed();
        let change = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changes = write(&change, work, to_ms(now))?;
        let Some((key, _, _)) = details(&change, &work.site, &work.id)? else {
            return Err(Error::Damaged("a work that was just saved".into()));
        };
        let damaged = |c: &SavedChapter| {
            loaded.damaged_chapters.iter().any(|&i| {
                let read = work.chapters.get(i).and_then(|r| r.site_id.as_ref());
                read.is_some() && read == c.chapter.site_id.as_ref()
            })
        };
        let saved = chapters(&change, key)?;
        let damaged = saved.iter().filter(|c| damaged(c)).map(|c| c.key).collect();
        follow::put(&change, &follow.compared(loaded, damaged, now))?;
        waiting::remove(&change, &work.site, &work.id)?;
        change.commit()?;
        // What is left goes the next time.
        let _ = self.tidy_pictures(&work.site, &work.id);
        self.bell.ring();
        Ok(changes)
    }

    /// The chapters without their texts, and the status. None when there is
    /// no such work.
    pub fn outline(&self, site: &str, id: &str) -> Result<Option<Outline>, Error> {
        let sql = "SELECT key, status FROM works WHERE site = ?1 AND id = ?2";
        let found = self.db.query_row(sql, [site, id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        });
        let Some((key, status)) = found.optional()? else {
            return Ok(None);
        };
        let sql = "SELECT key, site_id, removed_at IS NOT NULL FROM chapters
            WHERE work = ?1 ORDER BY position, key";
        let mut rows = self.db.prepare(sql)?;
        let chapters = rows.query_map([key], |row| {
            Ok(OutlineChapter {
                key: row.get(0)?,
                site_id: row.get(1)?,
                removed: row.get(2)?,
            })
        })?;
        Ok(Some(Outline {
            status: status_named(&status)?,
            chapters: chapters.collect::<Result<_, _>>()?,
        }))
    }

    /// None when there is no such work.
    pub fn load(&self, site: &str, id: &str) -> Result<Option<SavedWork>, Error> {
        // One transaction, so that all parts are from the same moment.
        let read = self.db.unchecked_transaction()?;
        let Some((key, mut details, saved)) = details(&read, site, id)? else {
            return Ok(None);
        };
        for (kind, list) in lists(&mut details) {
            let sql =
                "SELECT value FROM work_lists WHERE work = ?1 AND kind = ?2 ORDER BY position";
            let mut rows = read.prepare(sql)?;
            let values = rows.query_map(params![key, kind], |row| row.get(0))?;
            *list = values.collect::<Result<_, _>>()?;
        }
        let sql = "SELECT title, number, link FROM series WHERE work = ?1 ORDER BY position";
        details.series = read
            .prepare(sql)?
            .query_map([key], |row| {
                Ok(Series {
                    title: row.get(0)?,
                    number: row.get(1)?,
                    link: row.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(Some(SavedWork {
            details,
            chapters: chapters(&read, key)?,
            saved,
        }))
    }

    /// All works, by title.
    pub fn works(&self) -> Result<Vec<Listed>, Error> {
        self.listed("", params![])
    }

    /// The line of one work. None when there is no such work.
    pub fn listed_work(&self, site: &str, id: &str) -> Result<Option<Listed>, Error> {
        let found = self.listed("WHERE site = ?1 AND id = ?2", params![site, id])?;
        Ok(found.into_iter().next())
    }

    fn listed(&self, which: &str, values: &[&dyn ToSql]) -> Result<Vec<Listed>, Error> {
        let read = self.db.unchecked_transaction()?;
        let sql = format!(
            "SELECT key, site, id, title, status, updated, saved_at,
                (SELECT count(*) FROM chapters WHERE work = works.key),
                (SELECT count(removed_at) FROM chapters WHERE work = works.key)
            FROM works {which} ORDER BY title, key"
        );
        let sql_authors =
            "SELECT value FROM work_lists WHERE work = ?1 AND kind = 'author' ORDER BY position";
        let mut authors = read.prepare(sql_authors)?;
        let mut rows = read.prepare(&sql)?;
        let mut rows = rows.query(values)?;
        let mut works = vec![];
        while let Some(row) = rows.next()? {
            let names = authors.query_map([row.get::<_, i64>(0)?], |row| row.get(0))?;
            works.push(Listed {
                site: row.get(1)?,
                id: row.get(2)?,
                title: row.get(3)?,
                authors: names.collect::<Result<_, _>>()?,
                status: status_named(&row.get::<_, String>(4)?)?,
                updated: row.get(5)?,
                saved: time(row, 6)?,
                chapters: row.get::<_, u32>(7)? as usize,
                removed: row.get::<_, u32>(8)? as usize,
                news: news::of(&read, row.get(0)?)?,
                cover: covers::state(&read, row.get(0)?)?,
                pictures: illustrations::state(&read, row.get(0)?)?,
            });
        }
        Ok(works)
    }

    /// The earlier texts of a chapter, the latest first.
    pub fn earlier_texts(&self, chapter: i64) -> Result<Vec<Earlier>, Error> {
        let sql = "SELECT c.site_id, c.own_id, e.title, e.summary, e.notes, e.body, e.end_notes,
                e.saved_at, e.replaced_at
            FROM earlier_texts e JOIN chapters c ON c.key = e.chapter
            WHERE c.key = ?1 ORDER BY e.key DESC";
        let mut rows = self.db.prepare(sql)?;
        let texts = rows.query_map([chapter], |row| {
            Ok(Earlier {
                chapter: chapter_at(row, 0)?,
                saved: time(row, 7)?,
                replaced: time(row, 8)?,
            })
        })?;
        Ok(texts.collect::<Result<_, _>>()?)
    }
}

/// A page that was read wrongly must not push out what is saved, and every
/// saved work can become a book.
fn checked(work: &Work) -> Result<(), Error> {
    book::checked(work).map_err(|e| match e {
        book::Error::Work(s) => Error::Work(s),
        other => Error::Book(other),
    })?;
    // The book tidies IDs; as keys they have to be exact.
    let odd = |id: &str| {
        let odd = |c: char| c.is_whitespace() || c.is_control();
        id.chars().any(odd) || book::safe_name(id).is_none()
    };
    if odd(&work.id) {
        return Err(Error::Work("no usable work ID".into()));
    }
    for (i, c) in work.chapters.iter().enumerate() {
        let n = i + 1;
        if [&c.site_id, &c.own_id]
            .into_iter()
            .flatten()
            .any(|id| odd(id))
        {
            return Err(Error::Work(format!("chapter {n} has no usable ID")));
        }
        if book::page(work, c).is_none() {
            return Err(Error::Work(format!("chapter {n} has no text")));
        }
    }
    Ok(())
}

/// The change itself, without the commit.
pub(super) fn write(db: &Connection, work: &Work, now: i64) -> Result<Changes, Error> {
    let (key, new_work) = write_details(db, work, now)?;
    remove::forget(db, &work.site, &work.id)?;
    let old = chapters(db, key)?;
    let mut changes = Changes {
        new_work,
        ..Changes::default()
    };
    let mut present = vec![];
    for (i, chapter) in work.chapters.iter().enumerate() {
        let n = i + 1;
        let saved = find(&old, chapter).map_err(|s| Error::Work(format!("chapter {n} {s}")))?;
        let chapter_key = match saved {
            Some(saved) => {
                if update_chapter(db, work, saved, chapter, now)? {
                    changes.corrected.push(saved.key);
                }
                if saved.removed.is_some() {
                    changes.returned.push(saved.key);
                }
                saved.key
            }
            None => {
                let added = add_chapter(db, key, chapter, now)?;
                changes.added.push(added);
                added
            }
        };
        if present.contains(&chapter_key) {
            return Err(Error::Work(format!("chapter {n} is there twice")));
        }
        present.push(chapter_key);
    }
    let still_there: HashSet<i64> = present.iter().copied().collect();
    for gone in old.iter().filter(|c| !still_there.contains(&c.key)) {
        if gone.removed.is_none() {
            changes.removed.push(gone.key);
            let sql = "UPDATE chapters SET removed_at = ?2 WHERE key = ?1";
            db.execute(sql, [gone.key, now])?;
        }
    }
    let old: Vec<i64> = old.iter().map(|c| c.key).collect();
    for (position, key) in reading_order(&old, &present).iter().enumerate() {
        let sql = "UPDATE chapters SET position = ?2 WHERE key = ?1";
        db.execute(sql, params![key, position as i64])?;
    }
    news::note(db, &changes)?;
    covers::find(db, key, now)?;
    illustrations::find(db, key, now)?;
    loading::nobody_waits(db, now)?;
    Ok(changes)
}

/// The present chapters in their order. One that is gone keeps its place
/// after the chapter that stood before it.
pub(super) fn reading_order(old: &[i64], present: &[i64]) -> Vec<i64> {
    let there: HashSet<i64> = present.iter().copied().collect();
    let mut followers: HashMap<Option<i64>, Vec<i64>> = HashMap::new();
    let mut before = None;
    for &key in old {
        if there.contains(&key) {
            before = Some(key);
        } else {
            followers.entry(before).or_default().push(key);
        }
    }
    let mut order = followers.remove(&None).unwrap_or_default();
    for &key in present {
        order.push(key);
        order.extend(followers.remove(&Some(key)).unwrap_or_default());
    }
    order
}

/// The saved chapter with these IDs. An error when they contradict each other.
fn find<'a>(
    old: &'a [SavedChapter],
    chapter: &Chapter,
) -> Result<Option<&'a SavedChapter>, &'static str> {
    let by = |id: fn(&Chapter) -> &Option<String>| {
        let wanted = id(chapter).as_ref()?;
        old.iter().find(|c| id(&c.chapter).as_ref() == Some(wanted))
    };
    let (own, site) = (by(|c| &c.own_id), by(|c| &c.site_id));
    match (own, site) {
        (Some(own), Some(site)) if own.key != site.key => Err("has the IDs of two saved ones"),
        (Some(own), None) if chapter.site_id.is_some() && own.chapter.site_id.is_some() => {
            Err("has another ID on the site than the saved one")
        }
        // Its file in the book is named by the own ID, and that name stays.
        (None, Some(_)) if chapter.own_id.is_some() => Err("has another own ID than the saved one"),
        (own, site) => Ok(own.or(site)),
    }
}

/// Whether the text is another one for a reader.
fn update_chapter(
    db: &Connection,
    work: &Work,
    saved: &SavedChapter,
    new: &Chapter,
    now: i64,
) -> Result<bool, Error> {
    let old = &saved.chapter;
    let sql =
        "UPDATE chapters SET site_id = coalesce(site_id, ?2), removed_at = NULL WHERE key = ?1";
    db.execute(sql, params![saved.key, new.site_id])?;
    let texts = |c: &Chapter| [&c.summary, &c.notes, &c.body, &c.end_notes].map(String::clone);
    if texts(old) == texts(new) && name(&old.title) == name(&new.title) {
        let sql = "UPDATE chapters SET title = ?2 WHERE key = ?1";
        db.execute(sql, params![saved.key, new.title])?;
        return Ok(false);
    }
    // Kept also when the page looks the same: the page may leave out
    // something that a later version of BookWeave can show.
    let sql = "INSERT INTO earlier_texts
            (chapter, title, summary, notes, body, end_notes, saved_at, replaced_at)
        SELECT key, title, summary, notes, body, end_notes, saved_at, ?2
        FROM chapters WHERE key = ?1";
    db.execute(sql, [saved.key, now])?;
    let sql = "UPDATE chapters
        SET title = ?2, summary = ?3, notes = ?4, body = ?5, end_notes = ?6, saved_at = ?7
        WHERE key = ?1";
    let [summary, notes, body, end_notes] = texts(new);
    db.execute(
        sql,
        params![saved.key, new.title, summary, notes, body, end_notes, now],
    )?;
    // White space beside a tag is no correction: a file and a page of the site
    // break the lines in different places.
    let page = |c: &Chapter| {
        let c = Chapter {
            title: name(&c.title),
            ..c.clone()
        };
        let page = book::page(work, &c).unwrap_or_default();
        page.replace('<', " <").replace('>', "> ")
    };
    let (old, new) = (page(old), page(new));
    Ok(!old.split_whitespace().eq(new.split_whitespace()))
}

fn add_chapter(db: &Connection, work: i64, c: &Chapter, now: i64) -> Result<i64, Error> {
    if let Some(own) = &c.own_id {
        let sql = "SELECT EXISTS (SELECT 1 FROM chapters WHERE own_id = ?1)";
        if db.query_row(sql, [own], |row| row.get(0))? {
            return Err(Error::Work(format!("the own ID {own} is already used")));
        }
    }
    // Its position is set when all chapters are there.
    let sql = "INSERT INTO chapters
            (work, site_id, own_id, position, title, summary, notes, body, end_notes, saved_at)
        VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?7, ?8, ?9)";
    db.execute(
        sql,
        params![
            work,
            c.site_id,
            c.own_id,
            c.title,
            c.summary,
            c.notes,
            c.body,
            c.end_notes,
            now
        ],
    )?;
    Ok(db.last_insert_rowid())
}

fn write_details(db: &Connection, work: &Work, now: i64) -> Result<(i64, bool), Error> {
    let old = details(db, &work.site, &work.id)?;
    let new_work = old.is_none();
    if let Some((key, old, _)) = old {
        let texts = |w: &Work| [&w.title, &w.summary, &w.notes, &w.end_notes].map(String::clone);
        if texts(&old) != texts(work) {
            let sql = "INSERT INTO earlier_works
                    (work, title, summary, notes, end_notes, replaced_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
            let [title, summary, notes, end_notes] = texts(&old);
            db.execute(sql, params![key, title, summary, notes, end_notes, now])?;
        }
    }
    let sql = "INSERT INTO works (site, id, link, title, language, summary, notes, rating,
            status, published, updated, saved_at, end_notes)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
        ON CONFLICT (site, id) DO UPDATE SET link = excluded.link, title = excluded.title,
            language = excluded.language, summary = excluded.summary, notes = excluded.notes,
            rating = excluded.rating, status = excluded.status, published = excluded.published,
            updated = excluded.updated, saved_at = excluded.saved_at,
            end_notes = excluded.end_notes
        RETURNING key";
    let values = params![
        work.site,
        work.id,
        work.link,
        work.title,
        work.language,
        work.summary,
        work.notes,
        work.rating,
        status_name(work.status),
        work.published,
        work.updated,
        now,
        work.end_notes
    ];
    let key: i64 = db.query_row(sql, values, |row| row.get(0))?;
    db.execute("DELETE FROM work_lists WHERE work = ?1", [key])?;
    for (kind, list) in lists(&mut work.clone()) {
        for (i, value) in list.iter().enumerate() {
            let sql =
                "INSERT INTO work_lists (work, kind, position, value) VALUES (?1, ?2, ?3, ?4)";
            db.execute(sql, params![key, kind, i as i64, value])?;
        }
    }
    db.execute("DELETE FROM series WHERE work = ?1", [key])?;
    for (i, s) in work.series.iter().enumerate() {
        let sql = "INSERT INTO series (work, position, title, number, link)
            VALUES (?1, ?2, ?3, ?4, ?5)";
        db.execute(sql, params![key, i as i64, s.title, s.number, s.link])?;
    }
    Ok((key, new_work))
}

/// The work without lists, series and chapters.
pub(super) fn details(
    db: &Connection,
    site: &str,
    id: &str,
) -> Result<Option<(i64, Work, SystemTime)>, Error> {
    let sql = "SELECT key, link, title, language, summary, notes, rating, published, updated,
            saved_at, status, end_notes
        FROM works WHERE site = ?1 AND id = ?2";
    let found = db.query_row(sql, [site, id], |row| {
        let work = Work {
            site: site.into(),
            id: id.into(),
            link: row.get(1)?,
            title: row.get(2)?,
            language: row.get(3)?,
            summary: row.get(4)?,
            notes: row.get(5)?,
            rating: row.get(6)?,
            published: row.get(7)?,
            updated: row.get(8)?,
            end_notes: row.get(11)?,
            ..Work::default()
        };
        Ok((row.get(0)?, work, time(row, 9)?, row.get::<_, String>(10)?))
    });
    let Some((key, mut work, saved, status)) = found.optional()? else {
        return Ok(None);
    };
    work.status = status_named(&status)?;
    Ok(Some((key, work, saved)))
}

pub(super) fn chapters(db: &Connection, work: i64) -> Result<Vec<SavedChapter>, Error> {
    let sql = "SELECT key, site_id, own_id, title, summary, notes, body, end_notes, saved_at,
            removed_at
        FROM chapters WHERE work = ?1 ORDER BY position, key";
    let mut rows = db.prepare(sql)?;
    let chapters = rows.query_map([work], |row| {
        let removed: Option<i64> = row.get(9)?;
        Ok(SavedChapter {
            key: row.get(0)?,
            chapter: chapter_at(row, 1)?,
            saved: time(row, 8)?,
            removed: removed.map(from_ms),
        })
    })?;
    Ok(chapters.collect::<Result<_, _>>()?)
}

/// Seven columns: the IDs, then the texts.
fn chapter_at(row: &Row, first: usize) -> rusqlite::Result<Chapter> {
    Ok(Chapter {
        site_id: row.get(first)?,
        own_id: row.get(first + 1)?,
        title: row.get(first + 2)?,
        summary: row.get(first + 3)?,
        notes: row.get(first + 4)?,
        body: row.get(first + 5)?,
        end_notes: row.get(first + 6)?,
    })
}

/// The names are in the database: never change one.
fn lists(work: &mut Work) -> [(&'static str, &mut Vec<String>); 6] {
    [
        ("author", &mut work.authors),
        ("fandom", &mut work.fandoms),
        ("character", &mut work.characters),
        ("relationship", &mut work.relationships),
        ("tag", &mut work.tags),
        ("warning", &mut work.warnings),
    ]
}

const STATUS: [(Status, &str); 4] = [
    (Status::Unknown, "unknown"),
    (Status::InProgress, "in-progress"),
    (Status::Complete, "complete"),
    (Status::OnHold, "on-hold"),
];

pub(super) fn status_named(name: &str) -> Result<Status, Error> {
    let found = STATUS.iter().find(|(_, n)| *n == name);
    let wrong = || Error::Damaged(format!("the status {name}"));
    Ok(found.ok_or_else(wrong)?.0)
}

/// Also what the API calls it.
pub(crate) fn status_name(status: Status) -> &'static str {
    match status {
        Status::Unknown => STATUS[0].1,
        Status::InProgress => STATUS[1].1,
        Status::Complete => STATUS[2].1,
        Status::OnHold => STATUS[3].1,
    }
}

pub(crate) fn to_ms(time: SystemTime) -> i64 {
    let ms = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    ms.as_millis().try_into().unwrap_or(i64::MAX)
}

pub(crate) fn from_ms(ms: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(ms.max(0) as u64)
}

fn time(row: &Row, column: usize) -> rusqlite::Result<SystemTime> {
    Ok(from_ms(row.get(column)?))
}
