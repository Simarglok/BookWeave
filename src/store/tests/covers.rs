//! The author's pictures and the reader's choice, as they are kept.

use super::*;
use crate::pictures::still;
use image::{Rgb, RgbImage};

fn with(names: &[&str]) -> Work {
    let images = names
        .iter()
        .map(|n| format!("<img src=\"https://p.example/{n}\" alt=\"{n}\">"));
    let text = images.collect::<String>() + "Text";
    work(&[
        ("1", &text),
        ("2", "<img src=\"https://p.example/later\">Two"),
    ])
}
fn jpeg(red: u8, width: u32, height: u32) -> Vec<u8> {
    still::jpeg(&RgbImage::from_pixel(width, height, Rgb([red, 90, 40]))).unwrap()
}
fn state(library: &Library) -> CoverState {
    library.listed_work("ao3", "7").unwrap().unwrap().cover
}
/// Loads all that waits: the picture is made from the first letter.
fn load_all(library: &mut Library) -> Vec<String> {
    let mut asked = vec![];
    while let Some(wanted) = library.next_picture().unwrap() {
        let name = wanted.address.rsplit('/').next().unwrap().to_string();
        let result = Ok(jpeg(name.as_bytes()[0], 1280, 720));
        library.keep_picture(wanted.key, result).unwrap();
        asked.push(name);
    }
    asked
}
fn offered(library: &Library) -> Vec<(String, bool)> {
    let covers = library.covers("ao3", "7").unwrap().unwrap();
    covers
        .pictures
        .into_iter()
        .map(|p| (p.about, p.new))
        .collect()
}
fn key(library: &Library, about: &str) -> i64 {
    let covers = library.covers("ao3", "7").unwrap().unwrap();
    covers
        .pictures
        .iter()
        .find(|p| p.about == about)
        .unwrap()
        .key
}

#[test]
fn a_choice_makes_a_new_book_and_stays() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a", "b"]), day(0)).unwrap();
    library.build_book("ao3", "7", Lang::Ru).unwrap();
    assert_eq!(load_all(&mut library), ["a", "b"]);
    assert_eq!(state(&library).offer, Offer::Ask);
    library.downloaded("ao3", "7", day(0)).unwrap();
    let file = Path::new("/Загрузки/a.epub");
    library.keep_saved_file("ao3", "7", file).unwrap();

    let b = key(&library, "b");
    assert!(!library
        .choose_cover("ao3", "7", Some(b + 9), day(1))
        .unwrap());
    assert!(!library.choose_cover("ao3", "8", None, day(1)).unwrap());
    // Also when the clock was put back. Until it is built the book is outdated.
    assert!(library.choose_cover("ao3", "7", Some(b), day(0)).unwrap());
    let listed = library.listed_work("ao3", "7").unwrap().unwrap();
    assert!(listed.saved > day(0));
    assert!(matches!(
        library.book_state(&listed).unwrap(),
        BookState::Outdated
    ));
    library.build_book("ao3", "7", Lang::Ru).unwrap();
    assert!(matches!(
        library.book_state(&listed).unwrap(),
        BookState::Ready
    ));
    // A download of the book before is no download of this one.
    library.downloaded("ao3", "7", day(0)).unwrap();
    assert!(state(&library).changed);
    assert!(library.saved_file("ao3", "7").unwrap().is_some());
    library.downloaded("ao3", "7", listed.saved).unwrap();
    assert!(!state(&library).changed);
    assert_eq!(library.saved_file("ao3", "7").unwrap(), None);

    // The author takes all of them away, and the chosen one stays.
    library.save(&with(&[]), day(2)).unwrap();
    assert_eq!(offered(&library), [("b".to_string(), false)]);
    drop(library);
    let mut library = folder.open();
    assert_eq!(library.covers("ao3", "7").unwrap().unwrap().chosen, Some(b));
    library.choose_cover("ao3", "7", None, day(3)).unwrap();
    assert_eq!(offered(&library), []);
    assert_eq!(state(&library).offer, Offer::Nothing);
}

#[test]
fn an_address_is_asked_once_and_a_later_picture_is_only_marked() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a"]), day(0)).unwrap();
    assert_eq!(load_all(&mut library), ["a"]);
    library.asked_about_covers().unwrap();
    library.saw_covers("ao3", "7").unwrap();
    let a = key(&library, "a");
    library.choose_cover("ao3", "7", Some(a), day(1)).unwrap();
    library.save(&with(&["a", "b"]), day(2)).unwrap();
    assert!(state(&library).loading);
    assert_eq!(state(&library).offer, Offer::There);
    assert_eq!(load_all(&mut library), ["b"]);
    assert_eq!(state(&library).offer, Offer::New);
    library.saw_covers("ao3", "7").unwrap();
    // The same picture at another address is nothing new, and still chosen.
    library.save(&with(&["a2", "b"]), day(3)).unwrap();
    assert_eq!(load_all(&mut library), ["a2"]);
    assert_eq!(state(&library).offer, Offer::There);
    assert_eq!(library.covers("ao3", "7").unwrap().unwrap().chosen, Some(a));
    assert_eq!(
        offered(&library),
        [("a2".into(), false), ("b".into(), false)]
    );
    // Twice in the chapter: shown once.
    library.save(&with(&["a2", "b", "b2"]), day(4)).unwrap();
    assert_eq!(load_all(&mut library), ["b2"]);
    assert_eq!(offered(&library).len(), 2);

    // A work that had none at first is not asked about by itself.
    let other = Work {
        id: "8".into(),
        ..with(&[])
    };
    library.save(&other, day(0)).unwrap();
    let other = Work {
        id: "8".into(),
        ..with(&["c"])
    };
    library.save(&other, day(1)).unwrap();
    load_all(&mut library);
    let listed = library.listed_work("ao3", "8").unwrap().unwrap();
    assert_eq!(listed.cover.offer, Offer::New);
}

/// Works saved by 0.1.0-beta.2 or earlier are looked through once.
#[test]
fn pictures_of_works_saved_before() {
    let folder = Folder::new();
    let library = open_with(&folder, &schema::STEPS[..6]).unwrap();
    let sql = "INSERT INTO works VALUES (1, 'ao3', '7', 'https://site.example/works/7',
            'The Lamp', 'en', '', '', '', 'complete', '2026-01-31', '', 1798329600000, '');
        INSERT INTO chapters VALUES
            (1, 1, '1', NULL, 0, '', '', '', '<img src=\"https://p.example/x\">Gone', '', 5, 6),
            (2, 1, '2', NULL, 1, '', '', '', '<img src=\"https://p.example/a\">One', '', 5, NULL);
        INSERT INTO saved_files VALUES (1, '/a.epub');";
    library.db.execute_batch(sql).unwrap();
    drop(library);
    let mut library = folder.open();
    assert_eq!(load(&library).chapters.len(), 2);
    assert!(library.saved_file("ao3", "7").unwrap().is_some());
    assert_eq!(load_all(&mut library), ["a"]);
    assert_eq!(state(&library).offer, Offer::Ask);
    library.asked_about_covers().unwrap();
    drop(library);
    assert_eq!(state(&folder.open()).offer, Offer::New);
}
