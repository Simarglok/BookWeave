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
    while let Some(wanted) = library.next_picture(day(1)).unwrap() {
        let name = wanted.address.rsplit('/').next().unwrap().to_string();
        let picture = jpeg(name.as_bytes()[0], 1280, 720);
        library.keep_picture(&wanted, &picture, true).unwrap();
        // The one in the second chapter is no cover: see illustrations.rs.
        if wanted.cover.is_some() {
            asked.push(name);
        }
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
fn see_all(library: &mut Library) {
    let covers = library.covers("ao3", "7").unwrap().unwrap();
    let keys: Vec<i64> = covers.pictures.iter().map(|p| p.key).collect();
    library.saw_covers("ao3", "7", &keys).unwrap();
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
    see_all(&mut library);
    let a = key(&library, "a");
    library.choose_cover("ao3", "7", Some(a), day(1)).unwrap();
    library.save(&with(&["a", "b"]), day(2)).unwrap();
    assert!(state(&library).loading);
    assert_eq!(state(&library).offer, Offer::There);
    assert_eq!(load_all(&mut library), ["b"]);
    assert_eq!(state(&library).offer, Offer::New);
    see_all(&mut library);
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
    // Its first address goes, and it is still there, without another request.
    let b = key(&library, "b");
    library.save(&with(&["a2", "b2"]), day(5)).unwrap();
    assert_eq!(load_all(&mut library), [""; 0]);
    assert_eq!(key(&library, "b2"), b);
    assert_eq!(state(&library).offer, Offer::There);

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
    let mut library = folder.open();
    assert_eq!(state(&library).offer, Offer::New);
    // Its book has no cover yet, so the drawn one is a change too.
    let bare = |library: &Library| library.covers("ao3", "7").unwrap().unwrap().bare;
    assert!(bare(&library));
    let saved = |library: &Library| library.listed_work("ao3", "7").unwrap().unwrap().saved;
    let before = saved(&library);
    library.choose_cover("ao3", "7", None, day(0)).unwrap();
    assert!(saved(&library) > before);
    library.build_book("ao3", "7", Lang::Ru).unwrap();
    assert!(!bare(&library));
    let before = saved(&library);
    library.choose_cover("ao3", "7", None, day(9)).unwrap();
    assert_eq!(saved(&library), before);
}

#[test]
fn an_unreadable_work_does_not_hold_up_the_others() {
    let folder = Folder::new();
    let library = open_with(&folder, &schema::STEPS[..6]).unwrap();
    for (key, id, body) in [
        (1, "6", "'<img src=\"https://p.example/a\">One'"),
        (2, "5", "CAST(x'ff' AS TEXT)"),
        (3, "7", "'<img src=\"https://p.example/b\">One'"),
    ] {
        let sql = format!(
            "INSERT INTO works VALUES ({key}, 'ao3', '{id}', 'https://site.example/works/{id}',
                'The Lamp', 'en', '', '', '', 'complete', '2026-01-31', '', 1798329600000, '');
            INSERT INTO chapters VALUES ({key}, {key}, '1', NULL, 0, '', '', '', {body}, '', 5, NULL);"
        );
        library.db.execute_batch(&sql).unwrap();
    }
    drop(library);
    let mut library = folder.open();
    let bare = |id| library.covers("ao3", id).unwrap().unwrap().bare;
    assert!(bare("6") && bare("7") && !bare("5"));
    assert_eq!(load_all(&mut library), ["a", "b"]);
    assert_eq!(state(&library).offer, Offer::Ask);
    // Once it can be read, the next start finds its pictures too.
    let sql = "UPDATE chapters SET body = '<img src=\"https://p.example/c\">One' WHERE key = 2";
    library.db.execute(sql, []).unwrap();
    drop(library);
    assert_eq!(load_all(&mut folder.open()), ["c"]);
}

#[test]
fn a_late_picture_reaches_no_other_work() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a"]), day(0)).unwrap();
    let wanted = library.next_picture(day(1)).unwrap().unwrap();
    library.remove("ao3", "7").unwrap();
    library.save(&with(&["b"]), day(1)).unwrap();
    library.picture_came(&wanted, None).unwrap();
    library
        .keep_picture(&wanted, &jpeg(1, 400, 600), true)
        .unwrap();
    library.no_picture(&wanted, None, false).unwrap();
    assert_eq!(offered(&library), []);
    assert_eq!(load_all(&mut library), ["b"]);
}

#[test]
fn what_came_too_late_to_be_seen_is_new() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a", "b"]), day(0)).unwrap();
    let a = library.next_picture(day(1)).unwrap().unwrap();
    library.keep_picture(&a, &jpeg(1, 400, 600), true).unwrap();
    library.saw_covers("ao3", "7", &[a.cover.unwrap()]).unwrap();
    load_all(&mut library);
    library.choose_cover("ao3", "7", a.cover, day(1)).unwrap();
    assert_eq!(state(&library).offer, Offer::New);
    let expected = [("a".to_string(), false), ("b".to_string(), true)];
    assert_eq!(offered(&library), expected);
}

#[test]
fn a_busy_site_is_left_alone_and_an_attempt_counts_before_its_end() {
    let folder = Folder::new();
    let mut library = folder.open();
    let mut work = with(&["a", "b"]);
    work.chapters.truncate(1);
    let more = "<img src=\"https://q.example/c\">";
    work.chapters[0].body.insert_str(0, more);
    library.save(&work, day(0)).unwrap();
    let c = library.next_picture(day(1)).unwrap().unwrap();
    assert_eq!(c.address, "https://q.example/c");
    // The program ends while it looks at the picture.
    library.picture_came(&c, Some(day(5))).unwrap();
    assert!(state(&library).loading);
    drop(library);
    let mut library = folder.open();
    let a = library.next_picture(day(1)).unwrap().unwrap();
    assert!(a.address.ends_with("/a"));
    library.no_picture(&a, Some(day(3)), false).unwrap();
    library.leave_alone(&a, day(3), day(1)).unwrap();
    assert!(!state(&library).loading);
    // Also for a work that is saved during the pause.
    let mut other = Work {
        id: "8".into(),
        ..with(&["d"])
    };
    other.chapters.truncate(1);
    library.save(&other, day(1)).unwrap();
    let listed = library.listed_work("ao3", "8").unwrap().unwrap();
    assert!(!listed.cover.loading);
    let next = library.next_picture(day(1)).unwrap().unwrap();
    assert_eq!((next.due, next.tries, next.refusals), (day(3), 1, 1));
    library.no_picture(&next, None, false).unwrap();
    let b = library.next_picture(day(1)).unwrap().unwrap();
    assert_eq!((b.due, b.tries), (day(3), 0));
    library.picture_came(&b, None).unwrap();
    library.no_picture(&b, None, false).unwrap();
    // It has answered: no pause any more.
    let d = library.next_picture(day(1)).unwrap().unwrap();
    assert_eq!((d.refusals, d.due < day(3)), (0, true));
    library.no_picture(&d, None, false).unwrap();
    let c = library.next_picture(day(1)).unwrap().unwrap();
    assert_eq!((c.due, c.tries), (day(5), 1));
}

#[test]
fn a_pause_is_forgotten() {
    let folder = Folder::new();
    let mut library = folder.open();
    library.save(&with(&["a"]), day(0)).unwrap();
    let pause = |library: &mut Library, until| {
        let a = library.next_picture(day(1)).unwrap().unwrap();
        library.leave_alone(&a, until, day(1)).unwrap();
    };
    let next = |library: &Library, now| {
        let next = library.next_picture(now).unwrap().unwrap();
        (next.due, next.refusals)
    };
    let free = next(&library, day(1));
    pause(&mut library, day(3));
    assert_eq!(next(&library, day(2)), (day(3), 1));
    // Over, but still counted, and over for good. The reader waits again.
    assert_eq!(next(&library, day(4)).1, 1);
    let other = Work {
        id: "8".into(),
        ..with(&["b"])
    };
    library.save(&other, day(4)).unwrap();
    let listed = library.listed_work("ao3", "8").unwrap().unwrap();
    assert!(listed.cover.loading);
    assert_eq!(next(&library, day(40)), free);
    // By an answer, and when only a wrong clock can have set it.
    let a = library.next_picture(day(1)).unwrap().unwrap();
    library.site_answers(&a).unwrap();
    assert_eq!(next(&library, day(1)), free);
    pause(&mut library, day(5000));
    assert_eq!(next(&library, day(1)), free);
}
