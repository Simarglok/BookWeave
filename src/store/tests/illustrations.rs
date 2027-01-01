//! The pictures of the text, as they are kept and as they come into the book.

use super::*;
use crate::pictures::still;
use crate::store::illustrations::{BYTES, MOST};
use image::{Rgb, RgbImage};

fn image(name: &str) -> String {
    format!("<img src=\"https://p.example/{name}\" alt=\"{name}\">")
}
/// The pictures stand in the second chapter: none is a cover on offer.
fn with(names: &[&str]) -> Work {
    let images: String = names.iter().map(|n| image(n)).collect();
    work(&[("1", "One"), ("2", &format!("Two {images}"))])
}
fn jpeg(red: u8) -> Vec<u8> {
    still::jpeg(&RgbImage::from_pixel(60, 40, Rgb([red, 90, 40]))).unwrap()
}
fn state(library: &Library) -> Illustrated {
    listed(library).pictures
}
fn listed(library: &Library) -> Listed {
    library.listed_work("ao3", "7").unwrap().unwrap()
}
fn next(library: &Library, now: SystemTime) -> Option<Wanted> {
    let next = library.next_picture(now).unwrap();
    next.filter(|w| w.due <= now)
}
/// Loads all that is due. What is called "gone" does not come.
fn load_all(library: &mut Library, now: SystemTime) -> Vec<String> {
    let mut asked = vec![];
    while let Some(wanted) = next(library, now) {
        let name = wanted.address.rsplit('/').next().unwrap().to_string();
        if name.starts_with("gone") {
            let useless = name.ends_with("large");
            library.no_picture(&wanted, None, useless).unwrap();
        } else {
            let file = jpeg(name.as_bytes()[0]);
            library.keep_picture(&wanted, &file, false).unwrap();
        }
        asked.push(name);
    }
    asked
}
/// Builds the book as the loader does.
fn illustrate(library: &mut Library, now: SystemTime) -> bool {
    let Some(draft) = library.next_illustrated(now).unwrap() else {
        return false;
    };
    let epub = draft.build().unwrap();
    library.put_illustrated(&draft, &epub, now).unwrap()
}
fn holds(library: &Library, name: &str) -> bool {
    let book = library.read_book(&listed(library)).unwrap().unwrap().1;
    let file = jpeg(name.as_bytes()[0]);
    book.windows(file.len()).any(|w| w == file)
}

#[test]
fn the_book_is_built_once_when_the_pictures_have_come() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a", "gone", "b"]), day(0)).unwrap();
    library.build_book("ao3", "7", Lang::Ru).unwrap();
    library.downloaded("ao3", "7", day(0)).unwrap();
    let file = Path::new("/a.epub");
    library.keep_saved_file("ao3", "7", file).unwrap();
    assert!(state(&library).loading);
    let a = next(&library, day(0)).unwrap();
    library.keep_picture(&a, &jpeg(b'a'), false).unwrap();
    assert!(!illustrate(&mut library, day(0)));
    assert_eq!(load_all(&mut library, day(0)), ["gone", "b"]);
    let before = listed(&library).saved;
    assert!(state(&library).loading);
    assert!(illustrate(&mut library, day(0)));
    assert!(!illustrate(&mut library, day(0)));
    let now = listed(&library);
    let expected = Illustrated {
        loading: false,
        missing: 1,
        left_out: 0,
        changed: true,
    };
    assert_eq!(now.pictures, expected);
    assert!(holds(&library, "a") && holds(&library, "b"));
    assert!(matches!(
        library.book_state(&now).unwrap(),
        BookState::Ready
    ));
    // Its headings are still in the language of the reader.
    let epub = library.read_book(&now).unwrap().unwrap().1;
    assert_eq!(crate::book::language_of(&epub), Some(Lang::Ru));
    // No news, and yet the file is an older book.
    assert_eq!(now.news, News::default());
    assert!(now.saved > before);
    assert!(!library.downloaded("ao3", "7", before).unwrap());
    assert!(library.saved_file("ao3", "7").unwrap().is_some());
    assert!(library.downloaded("ao3", "7", now.saved).unwrap());
    assert!(!state(&library).changed);
    assert_eq!(library.saved_file("ao3", "7").unwrap(), None);
}

#[test]
fn a_picture_stays_and_a_missing_one_is_tried_with_the_next_update() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a", "gone"]), day(0)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert_eq!(load_all(&mut library, day(0)), ["a", "gone"]);
    illustrate(&mut library, day(0));
    assert_eq!(next(&library, day(300)), None);

    // Pictures alone are no correction, and the chapter stays the same one.
    let changes = library.save(&with(&["a", "gone"]), day(0)).unwrap();
    assert_eq!(changes, Changes::default());
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(holds(&library, "a"));
    // Not at once: an hour after the last attempt.
    assert_eq!(next(&library, day(0)), None);
    assert!(!state(&library).loading);
    assert_eq!(load_all(&mut library, day(1)), ["gone"]);

    // The chapter goes from the site. It is in the book, with its picture.
    library.save(&work(&[("1", "One")]), day(2)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(holds(&library, "a"));
    // Another address is another picture.
    library.save(&with(&["b"]), day(3)).unwrap();
    assert_eq!(load_all(&mut library, day(3)), ["b"]);
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(holds(&library, "b") && !holds(&library, "a"));
    // They came into the book by an update that had no other news.
    assert!(state(&library).changed);
}

/// Another attempt would load as much for nothing.
#[test]
fn a_useless_file_is_not_loaded_again() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["gone-large"]), day(0)).unwrap();
    assert_eq!(load_all(&mut library, day(0)), ["gone-large"]);
    library.save(&with(&["gone-large"]), day(1)).unwrap();
    assert_eq!(next(&library, day(30)), None);
    assert_eq!(state(&library).missing, 1);
    // Nor one that has ended the program each time.
    library.save(&with(&["a"]), day(2)).unwrap();
    let a = next(&library, day(2)).unwrap();
    library.picture_came(&a, None).unwrap();
    library.save(&with(&["a"]), day(3)).unwrap();
    assert_eq!(next(&library, day(30)), None);
}

/// Room for more pictures does not bring the useless ones back.
#[test]
fn a_useless_file_is_not_one_too_many() {
    let folder = Folder::new();
    let mut library = folder.open();
    library
        .save(&with(&["gone-large", "a", "b", "c"]), day(0))
        .unwrap();
    let useless = next(&library, day(0)).unwrap();
    library.no_picture(&useless, None, true).unwrap();
    let big = vec![0; BYTES as usize / 2 + 1];
    let a = next(&library, day(0)).unwrap();
    library.keep_picture(&a, &big, false).unwrap();
    // The last attempt for this one, and it is good.
    let b = next(&library, day(0)).unwrap();
    library.picture_came(&b, None).unwrap();
    library.keep_picture(&b, &big, false).unwrap();
    assert_eq!(next(&library, day(30)), None);
    let now = state(&library);
    assert_eq!((now.missing, now.left_out), (1, 2));
    library
        .save(&with(&["gone-large", "b", "c"]), day(1))
        .unwrap();
    assert_eq!(load_all(&mut library, day(30)), ["b", "c"]);
}

#[test]
fn several_works_load_the_same_picture_once() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a"]), day(0)).unwrap();
    assert_eq!(next(&library, day(0)).unwrap().kept, None);
    load_all(&mut library, day(0));
    let mut other = with(&["a"]);
    other.id = "8".into();
    library.save(&other, day(1)).unwrap();
    assert_eq!(next(&library, day(1)).unwrap().kept, Some(jpeg(b'a')));
    load_all(&mut library, day(1));
    // Each work has its own, and keeps it without the other.
    library.remove("ao3", "7").unwrap();
    library.build_book("ao3", "8", Lang::En).unwrap();
    let work = library.listed_work("ao3", "8").unwrap().unwrap();
    assert_eq!(work.pictures.missing, 0);
    let book = library.read_book(&work).unwrap().unwrap().1;
    let file = jpeg(b'a');
    assert!(book.windows(file.len()).any(|w| w == file));
}

#[test]
fn the_limits_of_one_work() {
    let folder = Folder::new();
    let mut library = folder.open();
    let names: Vec<String> = (0..MOST + 7).map(|n| format!("x{n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    library.save(&with(&names), day(0)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert_eq!(state(&library).left_out, 7);
    let first = next(&library, day(0)).unwrap();
    library.keep_picture(&first, &jpeg(1), false).unwrap();
    // Too much together: this one is not kept, and no other is asked for.
    let second = next(&library, day(0)).unwrap();
    assert!(second.address.ends_with("/x1"));
    let large = vec![0; BYTES as usize - 10];
    library.keep_picture(&second, &large, false).unwrap();
    assert_eq!(next(&library, day(0)), None);
    let (now, rest) = (state(&library), MOST as u32 + 6);
    assert_eq!((now.missing, now.left_out), (0, rest));
    library.save(&with(&names), day(1)).unwrap();
    assert_eq!(next(&library, day(9)), None);
    // The first one goes, so there may be room.
    library.save(&with(&names[1..]), day(2)).unwrap();
    assert!(next(&library, day(2)).is_some());
    assert_eq!(state(&library).left_out, 6);
}

/// The text that is saved knows the addresses: nothing is asked of its site.
#[test]
fn works_saved_before_get_their_pictures() {
    let folder = Folder::new();
    let steps = schema::STEPS.len() - 1;
    let library = open_with(&folder, &schema::STEPS[..steps]).unwrap();
    let sql = "INSERT INTO works VALUES (1, 'ao3', '7', 'https://site.example/works/7',
            'The Lamp', 'en', '', '', '', 'complete', '2026-01-31', '', 1798329600000, '');
        INSERT INTO chapters VALUES
            (1, 1, '1', NULL, 0, '', '', '', 'One<IMG src=\"https://p.example/a\">', '', 5, 6),
            (2, 1, '2', NULL, 1, '', '', '', 'Two<img src=\"/works/b\">', '', 5, NULL);
        INSERT INTO works SELECT 0, site, '6', link, title, language, CAST(x'ff' AS TEXT),
            notes, rating, status, published, updated, saved_at, end_notes FROM works;
        INSERT INTO covers VALUES (1, NULL, 1, 0, 0);
        INSERT INTO saved_files VALUES (1, '/a.epub');";
    library.db.execute_batch(sql).unwrap();
    drop(library);
    let old = crate::book::build(&work(&[("1", "One")]), &{
        crate::book::Options {
            lang: Lang::Ru,
            modified: day(0),
            cover: None,
            illustrations: &[],
        }
    });
    fs::create_dir_all(folder.0.join("books")).unwrap();
    let path = folder.0.join("books/ao3.7.epub");
    fs::write(&path, old.unwrap()).unwrap();
    File::options()
        .write(true)
        .open(&path)
        .and_then(|f| f.set_modified(day(0)))
        .unwrap();
    let mut library = folder.open();
    assert!(!state(&library).changed);
    assert_eq!(load_all(&mut library, day(1)), ["a", "b"]);
    assert!(illustrate(&mut library, day(1)));
    assert!(holds(&library, "a") && state(&library).changed);
    let epub = library.read_book(&listed(&library)).unwrap().unwrap().1;
    assert_eq!(crate::book::language_of(&epub), Some(Lang::Ru));
}

#[test]
fn what_comes_too_late_changes_nothing() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a"]), day(0)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    let wanted = next(&library, day(0)).unwrap();
    library.keep_picture(&wanted, &jpeg(b'a'), false).unwrap();
    let draft = library.next_illustrated(day(0)).unwrap().unwrap();
    let epub = draft.build().unwrap();
    // Saved and built meanwhile.
    library.save(&with(&["a", "b"]), day(1)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(!library.put_illustrated(&draft, &epub, day(1)).unwrap());
    assert!(state(&library).changed);
    // Removed meanwhile.
    let late = next(&library, day(1)).unwrap();
    library.keep_picture(&late, &jpeg(b'b'), false).unwrap();
    let draft = library.next_illustrated(day(1)).unwrap().unwrap();
    library.remove("ao3", "7").unwrap();
    assert!(!library.put_illustrated(&draft, &epub, day(1)).unwrap());
    assert!(files(&folder).is_empty());
    library.save(&with(&["c"]), day(2)).unwrap();
    library.picture_came(&late, None).unwrap();
    library.keep_picture(&late, &jpeg(b'b'), false).unwrap();
    library.no_picture(&late, None, false).unwrap();
    assert_eq!(load_all(&mut library, day(2)), ["c"]);
}

#[test]
fn a_book_that_cannot_be_built_waits_an_hour_and_a_missing_one_for_the_reader() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a"]), day(0)).unwrap();
    load_all(&mut library, day(0));
    // There is no book yet. Who builds it has the picture in it.
    assert!(!illustrate(&mut library, day(0)));
    assert!(!state(&library).loading);
    library.build_book("ao3", "7", Lang::En).unwrap();
    assert!(holds(&library, "a"));

    library.save(&with(&["a", "b"]), day(1)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    load_all(&mut library, day(1));
    assert!(library.next_illustrated(day(1)).unwrap().is_some());
    assert!(library.next_illustrated(day(1)).unwrap().is_none());
    assert!(state(&library).loading);
    assert!(illustrate(&mut library, day(1) + Duration::from_secs(3600)));
    assert!(holds(&library, "b"));
}

#[test]
fn the_reader_can_switch_them_off() {
    let folder = Folder::new();
    let mut library = folder.open();
    let mut both = with(&["a", "b"]);
    both.chapters[0].body.insert_str(0, &image("first"));
    library.save(&both, day(0)).unwrap();
    library.build_book("ao3", "7", Lang::En).unwrap();
    let first = next(&library, day(0)).unwrap();
    assert!(first.cover.is_some() && first.illustration.is_some());
    library.keep_picture(&first, &jpeg(b'f'), true).unwrap();
    library.load_pictures(false).unwrap();
    assert_eq!(next(&library, day(9)), None);
    // What is there comes into the book, and nobody waits for the others.
    assert!(illustrate(&mut library, day(0)));
    let now = state(&library);
    assert_eq!((now.loading, now.missing), (false, 0));
    assert!(holds(&library, "first"));
    library.load_pictures(true).unwrap();
    assert!(state(&library).loading);
    assert_eq!(load_all(&mut library, day(1)), ["a", "b"]);
}

/// Each file is asked for once, also when it serves as a cover later.
#[test]
fn one_address_for_the_cover_and_the_text() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a"]), day(0)).unwrap();
    load_all(&mut library, day(0));
    let mut first = with(&["a"]);
    first.chapters[0].body.insert_str(0, &image("a"));
    library.save(&first, day(1)).unwrap();
    let wanted = next(&library, day(1)).unwrap();
    assert!(wanted.cover.is_some() && wanted.illustration.is_none());
    assert_eq!(wanted.kept, Some(jpeg(b'a')));
    library.keep_picture(&wanted, &jpeg(b'a'), true).unwrap();
    assert_eq!(next(&library, day(1)), None);
}
