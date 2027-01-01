//! Tests of the library. All texts are invented; all folders are temporary.

mod covers;
mod illustrations;
mod picture_files;
mod remove;

use super::works::{reading_order, to_ms, write};
use super::*;
use crate::work::{Chapter, Series, Status, Work};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A new folder, removed at the end. Its name is not ASCII on purpose.
struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let n = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("bookweave-библиотека {}-{n}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }
    fn open(&self) -> Library {
        Library::open(&self.0).unwrap()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn day(n: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_798_329_600 + n * 86_400)
}

fn chapter(id: &str, text: &str) -> Chapter {
    Chapter {
        site_id: Some(id.into()),
        title: format!("Chapter {id}"),
        body: format!("<p>{text}</p>"),
        ..Chapter::default()
    }
}

fn work(chapters: &[(&str, &str)]) -> Work {
    Work {
        site: "ao3".into(),
        id: "7".into(),
        link: "https://site.example/works/7".into(),
        title: "The Lamp".into(),
        authors: vec!["ink_otter".into(), "Второй".into()],
        language: "en".into(),
        summary: "<p>A keeper loses the light.</p>".into(),
        notes: "<p>Thanks.</p>".into(),
        end_notes: "<p>Tam did it.</p>".into(),
        fandoms: vec!["Invented Harbour".into()],
        characters: vec!["Mira".into()],
        relationships: vec!["Mira & Tam".into()],
        tags: vec!["Slow Days".into(), "Mira".into()],
        rating: "General".into(),
        warnings: vec!["None".into()],
        series: vec![Series {
            title: "Lights".into(),
            number: Some(2),
            link: "/series/3".into(),
        }],
        status: Status::OnHold,
        published: "2026-01-31".into(),
        updated: "2026-12-26".into(),
        chapters: chapters
            .iter()
            .map(|(id, text)| chapter(id, text))
            .collect(),
    }
}

fn load(library: &Library) -> SavedWork {
    library.load("ao3", "7").unwrap().unwrap()
}

/// The site's IDs, "-" before those that are gone.
fn ids(saved: &SavedWork) -> Vec<String> {
    let id = |c: &SavedChapter| {
        let gone = if c.removed.is_some() { "-" } else { "" };
        format!("{gone}{}", c.chapter.site_id.as_deref().unwrap_or("?"))
    };
    saved.chapters.iter().map(id).collect()
}

fn refused(result: Result<Changes, Error>) -> String {
    match result {
        Err(Error::Work(s)) => s,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_work_comes_back_as_it_was_saved() {
    let folder = Folder::new();
    let mut first = work(&[("1", "One"), ("2", "Two")]);
    first.chapters[0].summary = "s".into();
    first.chapters[0].notes = "n".into();
    first.chapters[0].end_notes = "e".into();
    let mut library = folder.open();
    let changes = library.save(&first, day(0)).unwrap();
    assert!(changes.new_work);
    assert_eq!(changes.added.len(), 2);
    drop(library);

    let library = folder.open();
    let saved = load(&library);
    assert_eq!(saved.work(), first);
    assert_eq!(saved.saved, day(0));
    assert!(library.load("ao3", "8").unwrap().is_none());
    assert!(library.load("other", "7").unwrap().is_none());
}

#[test]
fn a_new_title_makes_no_second_work_and_the_earlier_details_stay() {
    let folder = Folder::new();
    let mut library = folder.open();
    let mut w = work(&[("1", "One")]);
    library.save(&w, day(0)).unwrap();
    w.title = "The Lamp and the Tide".into();
    w.tags.truncate(1);
    w.series.clear();
    let changes = library.save(&w, day(1)).unwrap();
    assert_eq!(changes, Changes::default());
    let list = library.works().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].title, w.title);
    assert_eq!(load(&library).work(), w);
    let earlier: String = library
        .db
        .query_row("SELECT title FROM earlier_works", [], |r| r.get(0))
        .unwrap();
    assert_eq!(earlier, "The Lamp");
}

#[test]
fn a_correction_keeps_the_earlier_text() {
    let folder = Folder::new();
    let mut library = folder.open();
    library
        .save(&work(&[("1", "One"), ("2", "Two")]), day(0))
        .unwrap();
    for (n, text) in [(1, "Two, corrected"), (2, "Two")] {
        let changes = library
            .save(&work(&[("1", "One"), ("2", text)]), day(n))
            .unwrap();
        let key = load(&library).chapters[1].key;
        assert_eq!(changes.corrected, [key]);
        assert!(changes.added.is_empty() && changes.removed.is_empty());
    }
    let saved = load(&library);
    assert_eq!(
        (saved.chapters[0].saved, saved.chapters[1].saved),
        (day(0), day(2))
    );
    let earlier = library.earlier_texts(saved.chapters[1].key).unwrap();
    let bodies: Vec<_> = earlier.iter().map(|e| e.chapter.body.as_str()).collect();
    assert_eq!(bodies, ["<p>Two, corrected</p>", "<p>Two</p>"]);
    assert_eq!((earlier[0].saved, earlier[0].replaced), (day(1), day(2)));

    // The same text in other markup: no correction, but the old markup stays.
    let mut same = work(&[("1", "One"), ("2", "Two")]);
    same.chapters[1].body = "\n<p data-n='5'>\nTwo </p>\n<script>more".into();
    assert_eq!(library.save(&same, day(3)).unwrap(), Changes::default());
    let saved = load(&library);
    assert_eq!(saved.chapters[1].chapter.body, same.chapters[1].body);
    // Nor is what the book leaves out lost.
    library
        .save(&work(&[("1", "One"), ("2", "Two")]), day(4))
        .unwrap();
    let earlier = library.earlier_texts(saved.chapters[1].key).unwrap();
    assert_eq!(earlier.len(), 4);
    assert_eq!(earlier[0].chapter.body, same.chapters[1].body);
}

#[test]
fn an_inserted_chapter_corrects_none_of_the_later_ones() {
    let folder = Folder::new();
    let mut library = folder.open();
    let mut w = work(&[("1", "One"), ("2", "Two"), ("3", "Three")]);
    w.chapters[2].title = "Chapter 3: Storm".into();
    library.save(&w, day(0)).unwrap();
    let old = load(&library);

    w.chapters.insert(1, chapter("9", "Between"));
    let titles = ["Chapter 1", "Chapter 2", "Chapter 3", "Chapter 4: Storm"];
    for (c, title) in w.chapters.iter_mut().zip(titles) {
        c.title = title.into();
    }
    let changes = library.save(&w, day(1)).unwrap();
    let saved = load(&library);
    let expected = Changes {
        added: vec![saved.chapters[1].key],
        ..Changes::default()
    };
    assert_eq!(changes, expected);
    assert_eq!(saved.work(), w);
    for c in &old.chapters {
        assert!(library.earlier_texts(c.key).unwrap().is_empty());
    }
    assert_eq!(saved.chapters[3].saved, day(0));
    let page = crate::book::page(&w, &saved.chapters[3].chapter).unwrap();
    assert!(page.contains("<h1>Chapter 4: Storm</h1>"));
}

#[test]
fn only_the_number_in_front_of_a_title_is_no_correction() {
    for (old, new, corrected) in [
        ("", "Chapter 1", false),
        ("Chapter 1", "", false),
        ("Storm", "Chapter 2: Storm", false),
        ("Chapter 1: 1984", "Chapter 2: 1984", false),
        ("Chapter 3: Storm", "Chapter 4: Calm", true),
        ("Chapter 3: Storm", "Chapter 3", true),
        ("Chapter 3", "Chapter 3: Storm", true),
        ("Chapter 1: 1984", "Chapter 1: 1985", true),
        ("1984", "1985", true),
        ("1984", "", true),
        ("1984", "Chapter 1984", true),
        ("3 Lamps", "4 Lamps", true),
        ("Chapter 3 and a half", "Chapter 4 and a half", true),
    ] {
        let folder = Folder::new();
        let mut library = folder.open();
        let mut w = work(&[("1", "One")]);
        w.chapters[0].title = old.into();
        library.save(&w, day(0)).unwrap();
        w.chapters[0].title = new.into();
        let changes = library.save(&w, day(1)).unwrap();
        let saved = load(&library);
        let key = saved.chapters[0].key;
        assert_eq!(changes.corrected == [key], corrected, "{old} -> {new}");
        assert_eq!(saved.work(), w);
        let earlier = library.earlier_texts(key).unwrap();
        let titles: Vec<_> = earlier.iter().map(|e| e.chapter.title.as_str()).collect();
        let expected: &[&str] = if corrected { &[old] } else { &[] };
        assert_eq!(titles, expected, "{old} -> {new}");
    }
}

#[test]
fn a_text_that_changes_with_the_number_is_kept() {
    let folder = Folder::new();
    let mut library = folder.open();
    let mut w = work(&[("1", "One")]);
    library.save(&w, day(0)).unwrap();
    let key = load(&library).chapters[0].key;
    // Another text, then only other markup; each time with a new number.
    for (n, body, corrected) in [(1, "<p>Two</p>", true), (2, "<p class='x'>Two</p>", false)] {
        let before = w.chapters[0].clone();
        w.chapters[0].title = format!("Chapter {}", n + 1);
        w.chapters[0].body = body.into();
        let changes = library.save(&w, day(n)).unwrap();
        assert_eq!(changes.corrected == [key], corrected);
        let earlier = library.earlier_texts(key).unwrap();
        assert_eq!(earlier.len(), n as usize);
        assert_eq!(earlier[0].chapter, before);
        assert_eq!(load(&library).work(), w);
    }
}

#[test]
fn a_chapter_that_is_gone_stays_in_its_place() {
    let folder = Folder::new();
    let mut library = folder.open();
    let all = [("1", "One"), ("2", "Two"), ("3", "Three")];
    library.save(&work(&all), day(0)).unwrap();
    let changes = library.save(&work(&[all[0], all[2]]), day(1)).unwrap();
    let saved = load(&library);
    assert_eq!(changes.removed, [saved.chapters[1].key]);
    assert_eq!(ids(&saved), ["1", "-2", "3"]);
    assert_eq!(saved.chapters[1].chapter, chapter("2", "Two"));

    // Told once, and the day stays the first one.
    let next = work(&[all[0], all[2], ("4", "Four")]);
    let changes = library.save(&next, day(2)).unwrap();
    assert!(changes.removed.is_empty());
    let saved = load(&library);
    assert_eq!(ids(&saved), ["1", "-2", "3", "4"]);
    assert_eq!(saved.chapters[1].removed, Some(day(1)));
    assert_eq!(saved.work().chapters.len(), 4);

    let back = work(&[all[0], ("2", "Two again"), all[2], ("4", "Four")]);
    let changes = library.save(&back, day(3)).unwrap();
    let key = saved.chapters[1].key;
    assert_eq!(
        (&changes.returned, &changes.corrected),
        (&vec![key], &vec![key])
    );
    assert_eq!(ids(&load(&library)), ["1", "2", "3", "4"]);
}

#[test]
fn the_order_of_the_chapters() {
    assert_eq!(reading_order(&[1, 2, 3, 4], &[3, 1, 5]), [3, 4, 1, 2, 5]);
    assert_eq!(reading_order(&[1, 2, 3], &[3]), [1, 2, 3]);
    assert_eq!(reading_order(&[1, 2, 3], &[1, 9]), [1, 2, 3, 9]);
    assert_eq!(reading_order(&[], &[1, 2]), [1, 2]);
}

#[test]
fn an_own_id_stays_when_the_id_of_the_site_becomes_known() {
    let folder = Folder::new();
    let mut library = folder.open();
    let (own, other) = (library.new_own_id().unwrap(), library.new_own_id().unwrap());
    assert_ne!(own, other);
    let with = |own: Option<&str>, site: Option<&str>| {
        let mut w = work(&[("x", "One")]);
        w.chapters[0].own_id = own.map(Into::into);
        w.chapters[0].site_id = site.map(Into::into);
        w
    };
    library.save(&with(Some(&own), None), day(0)).unwrap();
    let name = crate::book::chapter_name(&load(&library).chapters[0].chapter);

    // The ID of the site comes, then a page that has only this ID, then a
    // file without it.
    for w in [
        with(Some(&own), Some("11")),
        with(None, Some("11")),
        with(Some(&own), None),
    ] {
        assert_eq!(library.save(&w, day(1)).unwrap(), Changes::default());
        let saved = load(&library);
        assert_eq!(saved.chapters.len(), 1);
        let c = &saved.chapters[0].chapter;
        assert_eq!(
            (c.own_id.as_ref(), c.site_id.as_deref()),
            (Some(&own), Some("11"))
        );
        assert_eq!(crate::book::chapter_name(c), name);
    }
    let before = load(&library);
    refused(library.save(&with(Some(&own), Some("12")), day(2)));
    refused(library.save(&with(Some(&other), Some("11")), day(2)));
    refused(library.save(&with(None, None), day(2)));
    let mut second = with(Some(&own), None);
    second.id = "8".into();
    refused(library.save(&second, day(2)));
    let mut twice = with(Some(&own), None);
    twice
        .chapters
        .push(with(None, Some("11")).chapters.remove(0));
    refused(library.save(&twice, day(2)));
    assert_eq!(load(&library), before);
    assert_eq!(library.works().unwrap().len(), 1);
}

#[test]
fn an_unreadable_work_pushes_nothing_out() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&work(&[("1", "One")]), day(0)).unwrap();
    let before = load(&library);
    let changed = |change: fn(&mut Work)| {
        let mut w = work(&[("1", "One"), ("2", "Two")]);
        change(&mut w);
        w
    };
    for w in [
        changed(|w| w.chapters.clear()),
        changed(|w| w.chapters[1].body = "<p> </p><script>x</script>".into()),
        changed(|w| w.chapters[1].site_id = Some("".into())),
        changed(|w| w.chapters[1].site_id = Some("1 ".into())),
        changed(|w| w.chapters[1].site_id = Some("1".into())),
        changed(|w| w.title = " ".into()),
        changed(|w| w.id = "".into()),
        changed(|w| w.link = "".into()),
        changed(|w| w.updated = "today".into()),
        changed(|w| w.site = "AO3".into()),
    ] {
        refused(library.save(&w, day(1)));
        assert_eq!(load(&library), before);
    }
}

#[test]
fn an_error_in_the_middle_saves_nothing() {
    let folder = Folder::new();
    let mut library = folder.open();
    library
        .save(&work(&[("1", "One"), ("2", "Two")]), day(0))
        .unwrap();
    let before = load(&library);
    let mut next = work(&[("1", "One, corrected"), ("3", "Three"), ("4", "Four")]);
    next.title = "Another".into();
    for place in [
        "INSERT ON earlier_works",
        "INSERT ON work_lists",
        "INSERT ON earlier_texts",
        "INSERT ON chapters WHEN NEW.site_id = '4'",
        "UPDATE OF removed_at ON chapters WHEN NEW.removed_at IS NOT NULL",
        "UPDATE OF position ON chapters WHEN NEW.site_id = '4'",
    ] {
        let trigger = format!(
            "CREATE TEMP TRIGGER stop BEFORE {place} BEGIN SELECT RAISE(ABORT, 'stopped'); END"
        );
        library.db.execute_batch(&trigger).unwrap();
        let error = library.save(&next, day(1)).unwrap_err();
        assert!(error.to_string().contains("stopped"), "{place}: {error}");
        library.db.execute_batch("DROP TRIGGER stop").unwrap();
        assert_eq!(load(&library), before, "{place}");
    }
    library.save(&next, day(1)).unwrap();
    assert_eq!(ids(&load(&library)), ["1", "-2", "3", "4"]);
}

/// A copy of the files in the middle of saving is what a killed program
/// leaves. No real one here: a process that a test starts holds the open files
/// of all tests beside it for a moment, and with them the locks of their
/// folders. `tests/program.rs` kills the program itself, but not while it saves.
#[test]
fn a_killed_program_leaves_the_saved_work() {
    let folder = Folder::new();
    let mut library = folder.open();
    library
        .save(&work(&[("1", "One"), ("2", "Two")]), day(0))
        .unwrap();
    let before = load(&library);
    let database = |folder: &Folder| folder.0.join("bookweave.db");
    let small = fs::metadata(database(&folder)).unwrap().len();
    // Without memory for pages the unfinished change is already in the file.
    let sql = "PRAGMA cache_size = 1; PRAGMA cache_spill = 1; BEGIN IMMEDIATE";
    library.db.execute_batch(sql).unwrap();
    let long = "Changed. ".repeat(50_000);
    let next = work(&[("1", &long), ("3", &long)]);
    write(&library.db, &next, to_ms(day(1))).unwrap();

    let killed = Folder::new();
    fs::create_dir_all(&killed.0).unwrap();
    for name in ["bookweave.db", "bookweave.db-journal"] {
        let bytes = fs::read(folder.0.join(name)).unwrap();
        fs::write(killed.0.join(name), bytes).unwrap();
    }
    let size = fs::metadata(database(&killed)).unwrap().len();
    assert!(size > small, "nothing was written before the stop");
    assert_eq!(load(&killed.open()), before);
}

fn open_with(folder: &Folder, steps: &[&str]) -> Result<Library, Error> {
    Library::open_with(&folder.0, steps)
}

fn backups(folder: &Folder) -> Vec<PathBuf> {
    let files = fs::read_dir(folder.0.join("backups"));
    files.map_or(vec![], |f| f.map(|e| e.unwrap().path()).collect())
}

#[test]
fn an_older_database_is_copied_and_brought_up_to_date() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&work(&[("1", "One")]), day(0)).unwrap();
    let before = load(&library);
    drop(library);
    assert!(backups(&folder).is_empty());

    // A step that fails after a part of it leaves everything as it was.
    let known = schema::STEPS.len() as i64;
    let with = |step| [schema::STEPS, &[step]].concat();
    let bad = "ALTER TABLE works ADD COLUMN followed INTEGER; DROP TABLE missing;";
    assert!(open_with(&folder, &with(bad)).is_err());
    assert!(backups(&folder).is_empty());
    assert_eq!(load(&folder.open()), before);

    // Rows that lose their work are noticed before anything is saved.
    let orphans = "DELETE FROM works;";
    assert!(matches!(
        open_with(&folder, &with(orphans)),
        Err(Error::Damaged(_))
    ));
    assert_eq!(load(&folder.open()), before);

    // A table that others point to is built anew.
    let good = "ALTER TABLE works ADD COLUMN followed INTEGER NOT NULL DEFAULT 1;
        CREATE TABLE anew AS SELECT * FROM works; DROP TABLE works;
        CREATE TABLE works (key INTEGER PRIMARY KEY, site, id, link, title, language, summary,
            notes, rating, status, published, updated, saved_at, end_notes, followed);
        INSERT INTO works SELECT * FROM anew; DROP TABLE anew;";
    let library = open_with(&folder, &with(good)).unwrap();
    assert_eq!(load(&library), before);
    let sql = "SELECT followed FROM works";
    let followed: i64 = library.db.query_row(sql, [], |r| r.get(0)).unwrap();
    assert_eq!(followed, 1);
    drop(library);
    let copies = backups(&folder);
    assert_eq!(copies.len(), 1);

    // The version before does not touch it, and says why.
    let bytes = fs::read(folder.0.join("bookweave.db")).unwrap();
    let error = Library::open(&folder.0).err().unwrap();
    assert!(matches!(error, Error::Newer { found, known: k } if (found, k) == (known + 1, known)));
    assert!(error.message(Lang::Ru).contains("Обновите BookWeave"));
    assert_eq!(fs::read(folder.0.join("bookweave.db")).unwrap(), bytes);

    // The copy is a whole database of that version.
    let restored = Folder::new();
    fs::create_dir_all(&restored.0).unwrap();
    fs::copy(&copies[0], restored.0.join("bookweave.db")).unwrap();
    assert_eq!(load(&restored.open()), before);
}

#[test]
fn notes_saved_together_stay_until_the_work_is_loaded_again() {
    let folder = Folder::new();
    // As the first version of the tables had it.
    let library = open_with(&folder, &schema::STEPS[..1]).unwrap();
    let sql = "INSERT INTO works VALUES (1, 'ao3', '7', 'https://site.example/works/7',
            'The Lamp', 'en', '', '<p>Thanks.</p><hr/><p>Tam did it.</p>', '', 'complete',
            '2026-01-31', '', 1798329600000);
        INSERT INTO earlier_works VALUES (1, 1, 'Lamp', '', '<p>Old.</p>', 1798329600000);
        INSERT INTO chapters VALUES (1, 1, '1', NULL, 0, 'Chapter 1', '', '', '<p>One</p>', '',
            1798329600000, NULL);";
    library.db.execute_batch(sql).unwrap();
    drop(library);

    let mut library = folder.open();
    assert_eq!(backups(&folder).len(), 1);
    let saved = load(&library);
    assert_eq!(saved.details.notes, "<p>Thanks.</p><hr/><p>Tam did it.</p>");
    assert_eq!(saved.details.end_notes, "");
    assert_eq!(saved.chapters[0].chapter, chapter("1", "One"));

    // The same text, now apart: no chapter is reported.
    let next = work(&[("1", "One")]);
    assert_eq!(library.save(&next, day(1)).unwrap(), Changes::default());
    assert_eq!(load(&library).work(), next);
    // Other end notes alone: the earlier ones are kept.
    let mut last = next.clone();
    last.end_notes = "<p>Mira did it.</p>".into();
    assert_eq!(library.save(&last, day(2)).unwrap(), Changes::default());
    let sql = "SELECT notes || '|' || end_notes FROM earlier_works ORDER BY key";
    let mut rows = library.db.prepare(sql).unwrap();
    let earlier = rows.query_map([], |r| r.get(0)).unwrap();
    let earlier: Vec<String> = earlier.collect::<Result<_, _>>().unwrap();
    assert_eq!(
        earlier,
        [
            "<p>Old.</p>|",
            "<p>Thanks.</p><hr/><p>Tam did it.</p>|",
            "<p>Thanks.</p>|<p>Tam did it.</p>"
        ]
    );
}

/// The numbers in the book: added, corrected, removed, returned.
fn news(library: &Library) -> [Vec<usize>; 4] {
    let n = library.listed_work("ao3", "7").unwrap().unwrap().news;
    [n.added, n.corrected, n.removed, n.returned]
        .map(|list| list.iter().map(|p| p.number).collect())
}

#[test]
fn what_is_new_adds_up_until_the_book_is_downloaded() {
    let folder = Folder::new();
    let mut library = folder.open();
    let state = day;
    library
        .save(&work(&[("1", "One"), ("2", "Two")]), day(0))
        .unwrap();
    assert_eq!(news(&library), [vec![1, 2], vec![], vec![], vec![]]);
    // A correction of what is new is no news of its own.
    let next = work(&[("1", "One more"), ("2", "Two"), ("3", "Three")]);
    library.save(&next, day(1)).unwrap();
    assert_eq!(news(&library), [vec![1, 2, 3], vec![], vec![], vec![]]);

    // An earlier state than the saved one, and a work that is not there.
    assert!(!library.downloaded("ao3", "7", state(0)).unwrap());
    assert!(!library.downloaded("ao3", "8", state(1)).unwrap());
    assert_eq!(news(&library)[0].len(), 3);
    assert!(library.downloaded("ao3", "7", state(1)).unwrap());
    assert_eq!(news(&library), <[Vec<usize>; 4]>::default());

    // Three savings, also over a new start.
    let first = [("1", "One again"), ("2", "Two"), ("3", "Three")];
    library.save(&work(&first), day(2)).unwrap();
    drop(library);
    let mut library = folder.open();
    let second = [("1", "One again"), ("3", "Three"), ("4", "Four")];
    library.save(&work(&second), day(3)).unwrap();
    library.save(&work(&second), day(4)).unwrap();
    assert_eq!(news(&library), [vec![4], vec![1], vec![2], vec![]]);
    // Back again: as it was at the last download.
    let third = [("1", "One again"), ("2", "Two"), ("3", "Three")];
    library.save(&work(&third), day(5)).unwrap();
    assert_eq!(news(&library), [vec![4], vec![1], vec![4], vec![]]);

    library.downloaded("ao3", "7", state(5)).unwrap();
    library.save(&work(&second), day(6)).unwrap();
    assert_eq!(news(&library), [vec![], vec![], vec![2], vec![4]]);
    library.save(&work(&third), day(7)).unwrap();
    assert_eq!(news(&library), <[Vec<usize>; 4]>::default());
}

#[test]
fn works_from_before_the_news_have_none() {
    let folder = Folder::new();
    // As the version with separate end notes had it.
    let library = open_with(&folder, &schema::STEPS[..2]).unwrap();
    let sql = "INSERT INTO works VALUES (1, 'ao3', '7', 'https://site.example/works/7',
            'The Lamp', 'en', '', '', '', 'complete', '2026-01-31', '', 1798329600000, '');
        INSERT INTO chapters VALUES (1, 1, '1', NULL, 0, 'Chapter 1', '', '', '<p>One</p>', '',
            1798329600000, NULL);";
    library.db.execute_batch(sql).unwrap();
    drop(library);

    let mut library = folder.open();
    assert_eq!(news(&library), <[Vec<usize>; 4]>::default());
    assert_eq!(load(&library).chapters[0].chapter.body, "<p>One</p>");
    let next = work(&[("1", "Another"), ("2", "Two")]);
    library.save(&next, day(1)).unwrap();
    assert_eq!(news(&library), [vec![2], vec![1], vec![], vec![]]);
}

#[test]
fn works_from_before_following_are_not_followed() {
    let folder = Folder::new();
    // As the version with the news had it.
    let library = open_with(&folder, &schema::STEPS[..3]).unwrap();
    let sql = "INSERT INTO works VALUES (1, 'ao3', '7', 'https://site.example/works/7',
            'The Lamp', 'en', '', '', '', 'complete', '2026-01-31', '', 1798329600000, '');
        INSERT INTO chapters VALUES (1, 1, NULL, 'abc', 0, 'Chapter 1', '', '', '<p>One</p>', '',
            1798329600000, NULL);
        INSERT INTO news VALUES (1, 'added');";
    library.db.execute_batch(sql).unwrap();
    drop(library);

    let mut library = folder.open();
    assert_eq!(library.follows().unwrap(), []);
    assert!(!library.loads_adult().unwrap());
    assert_eq!(news(&library), [vec![1], vec![], vec![], vec![]]);
    let outline = library.outline("ao3", "7").unwrap().unwrap();
    assert_eq!(outline.status, Status::Complete);
    assert_eq!(outline.chapters[0].site_id, None);
    let mut next = work(&[("1", "One")]);
    next.chapters[0].own_id = Some("abc".into());
    library.save(&next, day(1)).unwrap();
    assert_eq!(ids(&load(&library)), ["1"]);
    assert_eq!(library.follows().unwrap(), []);
}

#[test]
fn the_place_of_a_saved_file_outlasts_a_restart() {
    let folder = Folder::new();
    // As 0.1.0-beta.1 had it.
    let library = open_with(&folder, &schema::STEPS[..5]).unwrap();
    let sql = "INSERT INTO works VALUES (1, 'ao3', '7', 'https://site.example/works/7',
            'The Lamp', 'en', '', '', '', 'complete', '2026-01-31', '', 1798329600000, '');
        INSERT INTO chapters VALUES (1, 1, '1', NULL, 0, 'Chapter 1', '', '', '<p>One</p>', '',
            1798329600000, NULL);
        INSERT INTO news VALUES (1, 'added');";
    library.db.execute_batch(sql).unwrap();
    drop(library);

    let mut library = folder.open();
    let place = |library: &Library| library.saved_file("ao3", "7").unwrap();
    assert_eq!(place(&library), None);
    assert_eq!(news(&library), [vec![1], vec![], vec![], vec![]]);
    let (first, second) = (Path::new("/Загрузки/a.epub"), Path::new("/Загрузки/b.epub"));
    library.keep_saved_file("ao3", "7", first).unwrap();
    library.downloaded("ao3", "7", day(0)).unwrap();
    // It was not that file which emptied the news.
    assert_eq!(place(&library), None);
    library.keep_saved_file("ao3", "7", first).unwrap();
    library.keep_saved_file("ao3", "7", second).unwrap();
    library.keep_saved_file("ao3", "8", first).unwrap();
    drop(library);

    let mut library = folder.open();
    assert_eq!(place(&library).as_deref(), Some(second));
    assert_eq!(library.saved_file("ao3", "8").unwrap(), None);
    // Saving the work again changes nothing about it, nor does the same book.
    library.save(&work(&[("1", "One")]), day(1)).unwrap();
    library.downloaded("ao3", "7", day(1)).unwrap();
    assert_eq!(place(&library).as_deref(), Some(second));
    // Gone with the work, also for the same one added anew.
    library.remove("ao3", "7").unwrap();
    library.save(&work(&[("1", "One")]), day(2)).unwrap();
    assert_eq!(place(&library), None);
}

/// Books from before the covers get one when they are built again. To the
/// reader that is no news, and the saved file does not count as old.
#[test]
fn a_new_cover_alone_is_no_news() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&work(&[("1", "One")]), day(1)).unwrap();
    let before = load(&library);
    // A book without a cover is whole too: one may wait for its place.
    let files = crate::book::without_cover(&epub(&before.work()));
    library.put_book(&before.work(), day(1), &files).unwrap();
    library.downloaded("ao3", "7", day(1)).unwrap();
    let file = Path::new("/Загрузки/a.epub");
    library.keep_saved_file("ao3", "7", file).unwrap();

    library.build_book("ao3", "7", Lang::Ru).unwrap();
    let listed = library.listed_work("ao3", "7").unwrap().unwrap();
    let (state, epub) = library.read_book(&listed).unwrap().unwrap();
    assert!(matches!(state, BookState::Ready));
    let has = |epub: &[u8]| epub.windows(9).any(|name| name == b"cover.png");
    assert!(has(&epub) && !has(&files));
    assert_eq!(listed.saved, before.saved);
    assert!(news(&library).iter().all(Vec::is_empty));
    let kept = library.saved_file("ao3", "7").unwrap();
    assert_eq!(kept.as_deref(), Some(file));
}

#[test]
fn a_loaded_work_waits_as_it_is() {
    let folder = Folder::new();
    let mut library = folder.open();
    let mut read = work(&[("1", "One \"\\ \u{1f4d6}\u{0}"), ("2", "Two")]);
    read.chapters[1].own_id = Some("abc".into());
    let loaded = Loaded {
        work: read,
        at: day(3),
        stamp: Some(1_798_300_000),
        words: None,
        damaged_details: true,
        damaged_chapters: vec![1],
    };
    let mut state = Follow::new("ao3", "7");
    state.followed = true;
    state.wanted = Some(Wish::Check);
    state.asked_at = Some(day(2));
    state.seen.chapters = Some(vec!["1".into(), "2".into()]);
    state.seen.stamp = Some(5);
    state.damaged_chapters = vec![3, 4];
    state.problem = Some(("site_error".into(), "502".into()));
    library.keep_waiting(&loaded, &state).unwrap();
    drop(library);

    let mut library = folder.open();
    assert_eq!(library.waiting("ao3", "7").unwrap(), Some(loaded.clone()));
    assert_eq!(library.follow("ao3", "7").unwrap(), Some(state.clone()));
    // Saved together with its state; the damaged chapter by its key.
    let changes = library.save_loaded(&loaded, &state, day(4)).unwrap();
    assert!(!library.is_waiting("ao3", "7").unwrap());
    let state = library.follow("ao3", "7").unwrap().unwrap();
    assert_eq!(state.damaged_chapters, changes.added[1..]);
    assert_eq!(
        (state.stamp, state.compared_at),
        (loaded.stamp, Some(day(3)))
    );
}

#[test]
fn a_foreign_or_damaged_file_is_left_alone() {
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    let path = folder.0.join("bookweave.db");
    fs::write(&path, "This is not a database. ".repeat(100)).unwrap();
    assert!(matches!(Library::open(&folder.0), Err(Error::Database(_))));
    assert!(fs::read(&path).unwrap().starts_with(b"This is not"));
    fs::remove_file(&path).unwrap();
    let other = Connection::open(&path).unwrap();
    other.execute_batch("CREATE TABLE notes (x)").unwrap();
    drop(other);
    assert!(matches!(Library::open(&folder.0), Err(Error::Damaged(_))));
}

#[test]
fn a_lost_database_is_no_first_start() {
    let folder = Folder::new();
    let library = folder.open();
    let one = work(&[("1", "One")]);
    library.put_book(&one, day(0), &epub(&one)).unwrap();
    drop(library);
    fs::remove_file(folder.0.join("bookweave.db")).unwrap();
    for _ in 0..2 {
        assert!(matches!(Library::open(&folder.0), Err(Error::Damaged(_))));
    }
    assert_eq!(files(&folder), ["ao3.7.epub"]);
}

#[test]
fn a_folder_belongs_to_one_program_at_a_time() {
    let folder = Folder::new();
    let mut library = folder.open();
    let second = Library::open(&folder.0).err().unwrap();
    assert!(matches!(second, Error::InUse));
    library.save(&work(&[("1", "One")]), day(0)).unwrap();
    drop(library);
    assert_eq!(ids(&load(&folder.open())), ["1"]);
}

#[test]
fn the_folder_follows_the_system() {
    let home = std::env::temp_dir();
    let choose = |os: &str, set: &[&str]| {
        folder::choose(os, |name| set.contains(&name).then(|| home.clone().into()))
    };
    let mac = home.join("Library/Application Support/BookWeave");
    assert_eq!(choose("macos", &["HOME"]), Some(mac));
    let windows = Some(home.join("BookWeave"));
    assert_eq!(choose("windows", &["LOCALAPPDATA", "HOME"]), windows);
    assert_eq!(
        choose("linux", &["HOME"]),
        Some(home.join(".local/share/bookweave"))
    );
    assert_eq!(
        choose("linux", &["HOME", "XDG_DATA_HOME"]),
        Some(home.join("bookweave"))
    );
    for os in ["macos", "windows", "linux"] {
        assert_eq!(
            choose(os, &["HOME", "LOCALAPPDATA", FOLDER_VARIABLE]),
            Some(home.clone())
        );
        assert_eq!(choose(os, &[]), None);
        assert_eq!(folder::choose(os, |_| Some("".into())), None);
    }
}

fn epub(work: &Work) -> Vec<u8> {
    let options = crate::book::Options {
        lang: Lang::En,
        modified: day(0),
        cover: None,
        illustrations: &[],
    };
    crate::book::build(work, &options).unwrap()
}

fn files(folder: &Folder) -> Vec<String> {
    let files = fs::read_dir(folder.0.join("books")).unwrap();
    let mut names: Vec<_> = files
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_book_is_replaced_only_by_a_checked_one() {
    let folder = Folder::new();
    let library = folder.open();
    let (one, two) = (work(&[("1", "One")]), work(&[("1", "One"), ("2", "Two")]));
    let path = library.book_path("ao3", "7").unwrap();
    let old = epub(&one);
    assert!(matches!(library.put_book(&one, day(0), &old).unwrap(), Placed::Done(p) if p == path));
    assert_eq!(fs::read(&path).unwrap(), old);

    let new = epub(&two);
    let mut damaged = new.clone();
    let middle = damaged.len() / 2;
    damaged[middle] ^= 0xff;
    let mut other = two.clone();
    other.id = "8".into();
    for wrong in [&new[..new.len() - 10], &damaged, b"", &epub(&other)] {
        let error = library.put_book(&two, day(0), wrong).unwrap_err();
        assert!(matches!(error, Error::Book(_)), "{error}");
        assert_eq!(fs::read(&path).unwrap(), old);
        assert_eq!(files(&folder), ["ao3.7.epub"]);
    }
    // The new file cannot even be written.
    let part = path.with_extension("epub.part");
    fs::create_dir(&part).unwrap();
    assert!(matches!(
        library.put_book(&two, day(0), &new),
        Err(Error::File(..))
    ));
    assert_eq!(fs::read(&path).unwrap(), old);
    fs::remove_dir(&part).unwrap();

    library.put_book(&two, day(0), &new).unwrap();
    assert_eq!(fs::read(&path).unwrap(), new);
    assert_eq!(files(&folder), ["ao3.7.epub"]);
}

#[test]
fn a_stop_between_the_steps_loses_no_book() {
    let folder = Folder::new();
    let library = folder.open();
    let (one, two) = (work(&[("1", "One")]), work(&[("1", "One"), ("2", "Two")]));
    let path = library.book_path("ao3", "7").unwrap();
    library.put_book(&one, day(0), &epub(&one)).unwrap();
    drop(library);
    // Stopped while writing: the old book stays.
    fs::write(path.with_extension("epub.part"), &epub(&two)[..100]).unwrap();
    let library = folder.open();
    assert_eq!(fs::read(&path).unwrap(), epub(&one));
    assert_eq!(files(&folder), ["ao3.7.epub"]);
    drop(library);
    // Stopped after the check: the new book is put in place.
    fs::write(path.with_extension("epub.new"), epub(&two)).unwrap();
    let library = folder.open();
    assert_eq!(fs::read(&path).unwrap(), epub(&two));
    // Damaged while it waited: it never takes the place.
    fs::write(path.with_extension("epub.new"), &epub(&one)[..100]).unwrap();
    let waiting = library.place_waiting_books().unwrap();
    assert!(matches!(&waiting[..], [(_, Error::Book(_))]));
    assert_eq!(fs::read(&path).unwrap(), epub(&two));
}

#[test]
fn a_book_that_cannot_be_replaced_waits() {
    let folder = Folder::new();
    let library = folder.open();
    let one = work(&[("1", "One")]);
    let path = library.book_path("ao3", "7").unwrap();
    // A folder with something in it refuses to be replaced on every system,
    // as an open book does on Windows.
    fs::create_dir_all(path.join("in the way")).unwrap();
    let Placed::Waiting { new, .. } = library.put_book(&one, day(0), &epub(&one)).unwrap() else {
        panic!("replaced");
    };
    assert_eq!(fs::read(&new).unwrap(), epub(&one));
    let waiting = library.place_waiting_books().unwrap();
    assert!(matches!(&waiting[..], [(file, Error::File(..))] if *file == new));
    // A book that fails now does not cost the one that waits.
    assert!(library.put_book(&one, day(0), b"no book").is_err());
    assert_eq!(fs::read(&new).unwrap(), epub(&one));
    fs::remove_dir_all(&path).unwrap();
    assert!(library.place_waiting_books().unwrap().is_empty());
    assert_eq!(fs::read(&path).unwrap(), epub(&one));
}

#[test]
fn the_state_of_a_book_is_that_of_the_last_saving() {
    let folder = Folder::new();
    let mut library = folder.open();
    let one = work(&[("1", "One")]);
    let two = work(&[("1", "One"), ("2", "Two")]);
    // One millisecond apart: no gap is too short.
    let later = day(0) + Duration::from_millis(1);
    let state = |library: &Library| {
        let listed = library.listed_work("ao3", "7").unwrap().unwrap();
        library.book_state(&listed).unwrap()
    };
    library.save(&one, day(0)).unwrap();
    assert!(matches!(state(&library), BookState::Missing));
    library.put_book(&one, day(0), &epub(&one)).unwrap();
    assert!(matches!(state(&library), BookState::Ready));
    library.save(&two, later).unwrap();
    assert!(matches!(state(&library), BookState::Outdated));

    // The same for a book that waits.
    let path = library.book_path("ao3", "7").unwrap();
    fs::remove_file(&path).unwrap();
    fs::create_dir_all(path.join("in the way")).unwrap();
    library.put_book(&one, day(0), &epub(&one)).unwrap();
    assert!(matches!(state(&library), BookState::Outdated));
    library.put_book(&two, later, &epub(&two)).unwrap();
    assert!(matches!(state(&library), BookState::Waiting(_)));
    fs::remove_dir_all(&path).unwrap();
    assert!(matches!(state(&library), BookState::Ready));
}

#[cfg(windows)]
#[test]
fn an_open_book_waits_on_windows() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new();
    let library = folder.open();
    let (one, two) = (work(&[("1", "One")]), work(&[("1", "One"), ("2", "Two")]));
    let path = library.book_path("ao3", "7").unwrap();
    library.put_book(&one, day(0), &epub(&one)).unwrap();
    let reader = File::options()
        .read(true)
        .share_mode(1)
        .open(&path)
        .unwrap();
    let placed = library.put_book(&two, day(0), &epub(&two)).unwrap();
    assert!(matches!(placed, Placed::Waiting { .. }));
    assert_eq!(fs::read(&path).unwrap(), epub(&one));
    drop(reader);
    assert!(library.place_waiting_books().unwrap().is_empty());
    assert_eq!(fs::read(&path).unwrap(), epub(&two));
}
