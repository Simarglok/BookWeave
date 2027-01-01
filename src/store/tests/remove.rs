//! Removing a work: all of it or nothing, and nothing of the others.

use super::*;

/// The works 7 and 8, each with everything that can be kept of a work.
fn two_works(folder: &Folder) -> Library {
    let mut library = folder.open();
    for id in ["7", "8"] {
        let version = |title: &str, chapters: &[(&str, &str)]| Work {
            id: id.into(),
            title: title.into(),
            ..work(chapters)
        };
        let picture = "<img src=\"https://p.example/1.png\">One";
        let first = version("The Lamp", &[("1", picture), ("2", "Two")]);
        library.save(&first, day(0)).unwrap();
        let picture = library.next_picture(day(1)).unwrap().unwrap();
        library.keep_picture(&picture, &[1], true).unwrap();
        assert!(library
            .choose_cover("ao3", id, picture.cover, day(0))
            .unwrap());
        let text = "<img src=\"https://p.example/2.png\">Three";
        let next = version("The Tide", &[("1", "Corrected"), ("3", text)]);
        library.save(&next, day(1)).unwrap();
        library.build_book("ao3", id, Lang::En).unwrap();
        let follow = Follow {
            followed: true,
            wanted: Some(Wish::Load),
            ..Follow::new("ao3", id)
        };
        let loaded = Loaded {
            work: next,
            at: day(2),
            stamp: None,
            words: None,
            damaged_details: false,
            damaged_chapters: vec![],
        };
        library.keep_waiting(&loaded, &follow).unwrap();
        let file = Path::new("/Downloads/The Tide.epub");
        library.keep_saved_file("ao3", id, file).unwrap();
    }
    library
}

/// How many rows each table has, but for the settings, SQLite's own and
/// that of busy sites, which belongs to no work.
fn rows(library: &Library) -> Vec<(String, i64)> {
    let sql = "SELECT name FROM sqlite_schema WHERE type = 'table'
        AND name NOT IN ('settings', 'sqlite_sequence', 'busy_sites')";
    let mut names = library.db.prepare(sql).unwrap();
    let names = names.query_map([], |r| r.get(0)).unwrap();
    names
        .map(|name| {
            let name: String = name.unwrap();
            let sql = format!("SELECT count(*) FROM {name}");
            let count = library.db.query_row(&sql, [], |r| r.get(0)).unwrap();
            (name, count)
        })
        .collect()
}

fn other(library: &Library) -> (SavedWork, Vec<Earlier>, Option<Follow>, Option<Loaded>) {
    let saved = library.load("ao3", "8").unwrap().unwrap();
    let earlier = library.earlier_texts(saved.chapters[0].key).unwrap();
    assert_eq!(earlier.len(), 1);
    let follow = library.follow("ao3", "8").unwrap();
    (saved, earlier, follow, library.waiting("ao3", "8").unwrap())
}

#[test]
fn a_removed_work_leaves_nothing_and_the_others_stay() {
    let folder = Folder::new();
    let mut library = two_works(&folder);
    let before = rows(&library);
    for (name, count) in &before {
        let full = name == "removed_works" || *count >= 2;
        assert!(full, "nothing to remove from {name}");
    }
    let kept = other(&library);
    let book = fs::read(library.book_path("ao3", "8").unwrap()).unwrap();

    assert!(library.remove("ao3", "7").unwrap());
    for ((name, before), (_, after)) in before.iter().zip(rows(&library)) {
        assert_eq!(after, before / 2, "{name}");
    }
    assert_eq!(files(&folder), ["ao3.8.epub"]);
    assert!(!library.remove("ao3", "7").unwrap());
    drop(library);

    let library = folder.open();
    assert!(library.load("ao3", "7").unwrap().is_none());
    assert!(library.follow("ao3", "7").unwrap().is_none());
    assert_eq!(other(&library), kept);
    assert_eq!(
        fs::read(library.book_path("ao3", "8").unwrap()).unwrap(),
        book
    );
}

#[test]
fn an_error_in_the_middle_removes_nothing() {
    let folder = Folder::new();
    let mut library = two_works(&folder);
    let (before, saved) = (rows(&library), load(&library));
    let places = before.iter().map(|(name, _)| match name.as_str() {
        "removed_works" => "INSERT ON removed_works".to_string(),
        name => format!("DELETE ON {name}"),
    });
    for place in places {
        let trigger = format!(
            "CREATE TEMP TRIGGER stop BEFORE {place} BEGIN SELECT RAISE(ABORT, 'stopped'); END"
        );
        library.db.execute_batch(&trigger).unwrap();
        let error = library.remove("ao3", "7").unwrap_err();
        assert!(error.to_string().contains("stopped"), "{place}: {error}");
        library.db.execute_batch("DROP TRIGGER stop").unwrap();
        assert_eq!(rows(&library), before, "{place}");
        assert_eq!(load(&library), saved, "{place}");
        assert_eq!(files(&folder), ["ao3.7.epub", "ao3.8.epub"], "{place}");
    }
    assert!(library.remove("ao3", "7").unwrap());
}

/// What a program leaves that ends after the database has forgotten the work.
#[test]
fn files_left_by_a_stop_go_at_the_next_start() {
    let folder = Folder::new();
    let mut library = two_works(&folder);
    let path = library.book_path("ao3", "7").unwrap();
    let book = fs::read(&path).unwrap();
    library.remove("ao3", "7").unwrap();
    for ending in ["epub", "epub.new", "epub.part"] {
        fs::write(path.with_extension(ending), &book).unwrap();
    }
    let sql = "INSERT INTO removed_works VALUES ('ao3', '7')";
    library.db.execute_batch(sql).unwrap();
    drop(library);

    let library = folder.open();
    assert_eq!(files(&folder), ["ao3.8.epub"]);
    let left = rows(&library);
    assert!(left.contains(&("removed_works".into(), 0)), "{left:?}");
}

/// A folder in the place of the book cannot be deleted as a file, like a book
/// that is open on Windows.
#[test]
fn a_book_that_cannot_be_deleted_goes_later() {
    let folder = Folder::new();
    let mut library = two_works(&folder);
    let path = library.book_path("ao3", "7").unwrap();
    fs::remove_file(&path).unwrap();
    fs::create_dir_all(path.join("x")).unwrap();
    assert!(library.remove("ao3", "7").unwrap());
    assert!(library.load("ao3", "7").unwrap().is_none());
    assert!(library.clear_removed().is_err());
    fs::remove_dir_all(&path).unwrap();
    fs::write(&path, "old").unwrap();

    // Added again: first the old book goes, and the new one stays for good.
    let again = work(&[("1", "One")]);
    assert!(library.save(&again, day(5)).unwrap().new_work);
    assert_eq!(files(&folder), ["ao3.8.epub"]);
    library.build_book("ao3", "7", Lang::En).unwrap();
    drop(library);
    let library = folder.open();
    assert_eq!(files(&folder), ["ao3.7.epub", "ao3.8.epub"]);
    assert_eq!(load(&library).work(), again);
}

/// The same when the old book cannot be deleted even then.
#[test]
fn the_book_of_a_work_added_again_is_not_cleared() {
    let folder = Folder::new();
    let mut library = two_works(&folder);
    let path = library.book_path("ao3", "7").unwrap();
    fs::remove_file(&path).unwrap();
    fs::create_dir_all(path.join("x")).unwrap();
    library.remove("ao3", "7").unwrap();
    library.save(&work(&[("1", "One")]), day(5)).unwrap();
    fs::remove_dir_all(&path).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    library.clear_removed().unwrap();
    drop(library);
    folder.open();
    assert_eq!(files(&folder), ["ao3.7.epub", "ao3.8.epub"]);
}

#[test]
fn data_from_before_removing_are_kept() {
    let folder = Folder::new();
    // As the version with following had it.
    let library = open_with(&folder, &schema::STEPS[..4]).unwrap();
    let sql = "INSERT INTO works VALUES (1, 'ao3', '7', 'https://site.example/works/7',
            'The Lamp', 'en', '', '', '', 'complete', '2026-01-31', '', 1798329600000, '');
        INSERT INTO chapters VALUES (1, 1, '1', NULL, 0, 'Chapter 1', '', '', '<p>One</p>', '',
            1798329600000, NULL);
        INSERT INTO news VALUES (1, 'added');
        INSERT INTO follows VALUES ('ao3', '7', 1, NULL, 0, 'ru', 0, 0, 5, NULL, 1798329600000,
            9, NULL, '1 2', NULL, NULL, NULL, 0, '', 'adult', 'x');";
    library.db.execute_batch(sql).unwrap();
    drop(library);

    let mut library = folder.open();
    assert_eq!(load(&library).chapters[0].chapter.body, "<p>One</p>");
    let follow = library.follow("ao3", "7").unwrap().unwrap();
    assert!(follow.followed && follow.announced.is_empty());
    assert_eq!(follow.seen.chapters, Some(vec!["1".into(), "2".into()]));
    assert_eq!(follow.problem, Some(("adult".into(), "x".into())));
    assert!(library.remove("ao3", "7").unwrap());
    assert_eq!(library.works().unwrap(), []);
}

#[cfg(windows)]
#[test]
fn an_open_book_goes_later_on_windows() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new();
    let mut library = two_works(&folder);
    let path = library.book_path("ao3", "7").unwrap();
    let reader = File::options()
        .read(true)
        .share_mode(1)
        .open(&path)
        .unwrap();
    assert!(library.remove("ao3", "7").unwrap());
    assert!(library.load("ao3", "7").unwrap().is_none());
    assert_eq!(files(&folder), ["ao3.7.epub", "ao3.8.epub"]);
    drop(reader);
    library.clear_removed().unwrap();
    assert_eq!(files(&folder), ["ao3.8.epub"]);
}
