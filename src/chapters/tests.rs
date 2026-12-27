//! All texts are invented words without a meaning.

use super::Found::{New, Unclear};
use super::*;

/// 100 words that no other seed has.
fn text(seed: &str) -> String {
    let words: Vec<String> = (0..100).map(|i| format!("{seed}{i}")).collect();
    format!("<p>{}</p>", words.join(" "))
}
fn chapter(title: &str, body: &str) -> Chapter {
    Chapter {
        title: title.into(),
        body: body.into(),
        ..Chapter::default()
    }
}
/// Chapters as a file has them, with the number in front of the title.
fn file(list: &[(&str, &str)]) -> Vec<Chapter> {
    let numbered = |(i, (title, body)): (usize, &(&str, &str))| {
        let colon = if title.is_empty() { "" } else { ": " };
        chapter(&format!("Chapter {}{colon}{title}", i + 1), body)
    };
    list.iter().enumerate().map(numbered).collect()
}
fn same(saved: usize) -> Found {
    known(saved, false, false)
}
fn known(saved: usize, renamed: bool, corrected: bool) -> Found {
    Found::Known {
        saved,
        renamed,
        corrected,
    }
}
fn check(saved: &[Chapter], read: &[Chapter], found: &[Found], missing: &[usize]) {
    let c = compare(saved, read);
    assert_eq!((c.read.as_slice(), c.missing.as_slice()), (found, missing));
}

#[test]
fn added_at_the_end_and_inserted() {
    let (a, b, c) = (text("a"), text("b"), text("c"));
    let saved = file(&[("", &a), ("", &b)]);
    check(&saved, &saved, &[same(0), same(1)], &[]);
    let longer = file(&[("", &a), ("", &b), ("", &c)]);
    check(&saved, &longer, &[same(0), same(1), New], &[]);
    // "Chapter 2" is now "Chapter 3", which is no new title.
    let inserted = file(&[("", &a), ("", &c), ("", &b)]);
    check(&saved, &inserted, &[same(0), New, same(1)], &[]);
    let first = file(&[("", &c), ("", &a), ("", &b)]);
    check(&saved, &first, &[New, same(0), same(1)], &[]);
    let swapped = file(&[("", &b), ("", &a)]);
    check(&saved, &swapped, &[same(1), same(0)], &[]);
    check(&[], &saved, &[New, New], &[]);
    check(&saved, &[], &[], &[0, 1]);
}

#[test]
fn the_second_chapter_of_a_work_planned_with_one() {
    // Such a file shows no heading at all.
    let saved = [chapter("", &text("a"))];
    let read = file(&[("", &text("a")), ("", &text("b"))]);
    check(&saved, &read, &[same(0), New], &[]);
}

#[test]
fn renamed_and_corrected() {
    let (a, b) = (text("a"), text("b"));
    let saved = file(&[("One", &a), ("Two", &b)]);
    let read = file(&[("One", &a), ("Deux", &b)]);
    check(&saved, &read, &[same(0), known(1, true, false)], &[]);

    let fixed = b.replace("b50", "better");
    let read = file(&[("One", &a), ("Two", &fixed)]);
    check(&saved, &read, &[same(0), known(1, false, true)], &[]);
    // Both at once, beside a new chapter in front.
    let read = file(&[("Zero", &text("z")), ("One", &a), ("Deux", &fixed)]);
    check(&saved, &read, &[New, same(0), known(1, true, true)], &[]);
    // Much longer than before.
    let grown = format!("{b}{}", text("more"));
    let read = file(&[("One", &a), ("", &grown)]);
    check(&saved, &read, &[same(0), known(1, true, true)], &[]);
    // Largely written anew under the same title and in the same place.
    let anew = format!("{}{}", text("new"), b.split_once("b30").unwrap().0);
    let read = file(&[("One", &a), ("Two", &anew)]);
    check(&saved, &read, &[same(0), known(1, false, true)], &[]);

    let mut notes = saved.clone();
    notes[0].end_notes = "<p>Thanks.</p>".into();
    check(&saved, &notes, &[known(0, false, true), same(1)], &[]);
}

#[test]
fn look_is_no_correction_but_pictures_are() {
    let plain = format!(
        "{}<p>one two</p><img src=\"https://p.example/1.png\">",
        text("a")
    );
    let look = plain.replace("one two", "one\n <i>two</i>");
    let other = plain.replace("1.png", "2.png");
    let saved = [chapter("", &plain)];
    check(&saved, &[chapter("", &look)], &[same(0)], &[]);
    check(
        &saved,
        &[chapter("", &other)],
        &[known(0, false, true)],
        &[],
    );
    // A chapter may be nothing but a picture.
    let picture = [chapter("", "<img src=\"a.png\">")];
    check(&picture, &picture, &[same(0)], &[]);
}

#[test]
fn missing() {
    let (a, b, c) = (text("a"), text("b"), text("c"));
    let saved = file(&[("", &a), ("", &b), ("", &c)]);
    check(
        &saved,
        &file(&[("", &a), ("", &c)]),
        &[same(0), same(2)],
        &[1],
    );
    // Another title and another text: the old one is gone, this one is new.
    let saved = file(&[("One", &a), ("Two", &b)]);
    let read = file(&[("One", &a), ("Three", &c)]);
    check(&saved, &read, &[same(0), New], &[1]);
}

#[test]
fn unclear() {
    let (a, b, c) = (text("a"), text("b"), text("c"));
    // Rewritten, or deleted and another one posted?
    let saved = file(&[("", &a), ("", &b)]);
    let read = file(&[("", &a), ("", &c)]);
    check(&saved, &read, &[same(0), Unclear(vec![1])], &[]);
    // Cut into two.
    let halves = b.split_once("b50").unwrap();
    let read = file(&[("", &a), ("", halves.0), ("", halves.1)]);
    let either = || Unclear(vec![1]);
    check(&saved, &read, &[same(0), either(), either()], &[]);
    // Two joined.
    let read = file(&[("", &format!("{a}{b}"))]);
    check(&saved, &read, &[Unclear(vec![0, 1])], &[]);
    // The same title, but nothing of the text.
    let saved = file(&[("One", &a), ("Note", &b)]);
    let read = file(&[("One", &a), ("Two", &c), ("Note", &text("d"))]);
    check(&saved, &read, &[same(0), New, Unclear(vec![1])], &[]);
    let saved = file(&[("Interlude", &c), ("One", &a), ("Two", &b)]);
    let read = file(&[("One", &a), ("Interlude", &text("d")), ("Two", &b)]);
    check(&saved, &read, &[same(1), Unclear(vec![0]), same(2)], &[]);
}

#[test]
fn words_in_every_chapter_prove_nothing() {
    // A greeting longer than half of each chapter.
    let hello = text("hello");
    let body = |seed: &str| format!("{hello}<p>{}</p>", &text(seed)[3..250]);
    let all = ["a", "b", "c", "d", "e"].map(body);
    let saved = file(&[("", &all[0]), ("", &all[1]), ("", &all[2]), ("", &all[3])]);
    let read = file(&[("", &all[0]), ("", &all[1]), ("", &all[3]), ("", &all[4])]);
    let c = compare(&saved, &read);
    assert_eq!(c.read, [same(0), same(1), same(3), Unclear(vec![2])]);
    // A correction is still seen under the greeting.
    let fixed = all[2].replace("c10 ", "better ");
    let read = file(&[("", &all[0]), ("", &all[1]), ("", &fixed), ("", &all[3])]);
    let found = [same(0), same(1), known(2, false, true), same(3)];
    check(&saved, &read, &found, &[]);
    // The same title far away, with nothing but the greeting in common.
    let saved = file(&[("One", &all[0]), ("Interlude", &all[1]), ("Two", &all[2])]);
    let read = file(&[("One", &all[0]), ("Two", &all[2]), ("Interlude", &all[3])]);
    check(&saved, &read, &[same(0), same(2), Unclear(vec![1])], &[]);
}

#[test]
fn stock_phrases_prove_nothing() {
    let (a, b, c) = (text("a"), text("b"), text("c"));
    let hello = text("hello");
    let ill = format!("{hello}<p>No chapter this week because I am ill</p>");
    let exams = format!("{hello}<p>No chapter this week because of exams</p>");
    let (a2, b2, c2) = (
        format!("{hello}{a}"),
        format!("{hello}{b}"),
        format!("{hello}{c}"),
    );
    let saved = file(&[("", &a2), ("", &ill), ("", &b2)]);
    let read = file(&[("", &a2), ("", &b2), ("", &c2), ("", &exams)]);
    let found = compare(&saved, &read).read;
    assert_eq!(found[3], Unclear(vec![1]));

    let laptop = "Sorry for the long wait everyone, my laptop broke and had to go away";
    let exams = "Sorry for the long wait everyone, the exams are over now";
    let saved = file(&[("", &a), ("Note", laptop)]);
    let read = file(&[("", &a), ("", &b), ("Note", exams)]);
    let found = compare(&saved, &read).read;
    assert_eq!(found[2], Unclear(vec![1]));
    // Longer ones with the same beginning, and a new chapter between.
    let start = &hello[..hello.find("hello35").unwrap()];
    let (b2, c2) = (format!("{start}{b}"), format!("{start}{c}"));
    let saved = file(&[("", &a), ("Interlude", &b2)]);
    let read = file(&[("", &a), ("", &text("x")), ("Interlude", &c2)]);
    let found = compare(&saved, &read).read;
    assert_eq!(found[2], Unclear(vec![1]));
    // Two titles, and half of the words.
    let (b2, c2) = (format!("{hello}{b}"), format!("{hello}{c}"));
    let saved = file(&[("", &a), ("X", &b2)]);
    let read = file(&[("", &a), ("Y", &c2)]);
    check(&saved, &read, &[same(0), Unclear(vec![1])], &[]);
}

#[test]
fn a_quote_is_not_the_chapter() {
    let (a, b) = (text("a"), text("b"));
    let saved = file(&[("", &a), ("", &b)]);
    let quoting = format!("{}{}{}", text("x"), a.replace("a7 ", ""), text("y"));
    let read = file(&[("", &b), ("", &quoting)]);
    check(&saved, &read, &[same(1), Unclear(vec![0])], &[]);
}

#[test]
fn short_texts() {
    let (a, b) = (text("a"), text("b"));
    let soon = "<p>Coming soon.</p>";
    let saved = file(&[("", &a), ("", soon)]);
    // Still there, whatever follows.
    let read = file(&[("", &a), ("", soon), ("", &b)]);
    check(&saved, &read, &[same(0), same(1), New], &[]);
    // The announced chapter has come, and the next one is announced with the
    // same words: these words do not show which one is the old chapter.
    let read = file(&[("", &a), ("", &b), ("", soon)]);
    let either = || Unclear(vec![1]);
    check(&saved, &read, &[same(0), either(), either()], &[]);
    // A title of its own settles it.
    let saved = file(&[("", &a), ("Verse", soon)]);
    let read = file(&[("", &a), ("Storm", &b), ("Verse", soon)]);
    check(&saved, &read, &[same(0), New, same(1)], &[]);
}

#[test]
fn the_same_text_twice() {
    let (a, b) = (text("a"), text("b"));
    let saved = file(&[("", &a), ("", &a), ("", &b)]);
    check(&saved, &saved, &[same(0), same(1), same(2)], &[]);
    let read = file(&[("", &a), ("", &b)]);
    check(&saved, &read, &[same(0), same(2)], &[1]);
}

#[test]
fn scripts_without_spaces() {
    // 90 characters, each a word of its own.
    let line = |from: u32| -> String {
        let signs = (from..from + 90).filter_map(char::from_u32);
        signs.collect()
    };
    let saved = [chapter("", &line(0x4e00))];
    let read = [chapter("", &line(0x4e00).replace('\u{4e20}', "\u{5e00}"))];
    check(&saved, &read, &[known(0, false, true)], &[]);
    check(
        &saved,
        &[chapter("X", &line(0x6e00))],
        &[Unclear(vec![0])],
        &[],
    );
}

#[test]
fn ids_of_the_site_come_first() {
    let with_id = |id: &str, c: Chapter| Chapter {
        site_id: Some(id.into()),
        ..c
    };
    let (a, b) = (text("a"), text("b"));
    let saved = [
        with_id("11", chapter("One", &a)),
        with_id("12", chapter("Two", &b)),
    ];
    let read = [
        with_id("13", chapter("One", &a)),
        with_id("12", chapter("Other", &text("c"))),
    ];
    // The same text under a new ID is a new chapter.
    check(&saved, &read, &[New, known(1, true, true)], &[0]);
    // A file for a work that came from the site.
    let read = file(&[("One", &a), ("Two", &b)]);
    check(&saved, &read, &[same(0), same(1)], &[]);
}

#[test]
fn ids_stay() {
    let mut n = 0;
    let mut new_id = || {
        n += 1;
        Ok::<_, ()>(format!("n{n}"))
    };
    let (a, b, c) = (text("a"), text("b"), text("c"));
    let mut saved = file(&[("", &a), ("", &b)]);
    let first = identify(&[], &mut saved, &mut new_id).unwrap();
    assert_eq!(first.read, [New, New]);
    let own = |list: &[Chapter]| -> Vec<Option<String>> {
        list.iter().map(|c| c.own_id.clone()).collect()
    };
    let ids =
        |l: &[&str]| -> Vec<Option<String>> { l.iter().map(|s| Some(s.to_string())).collect() };
    assert_eq!(own(&saved), ids(&["n1", "n2"]));

    // A page of the site: the old chapters keep theirs, the new one has the
    // site's and needs no other.
    let mut page = file(&[("", &a), ("", &c), ("", &b)]);
    for (chapter, id) in page.iter_mut().zip(["7", "9", "8"]) {
        chapter.site_id = Some(id.into());
    }
    identify(&saved, &mut page, &mut new_id).unwrap();
    assert_eq!(own(&page), [Some("n1".into()), None, Some("n2".into())]);
    assert_eq!(page[2].site_id.as_deref(), Some("8"));

    // A newer file after that, with one chapter more.
    let mut newer = file(&[("", &a), ("", &c), ("", &b), ("", &text("d"))]);
    identify(&page, &mut newer, &mut new_id).unwrap();
    assert_eq!(own(&newer)[3].as_deref(), Some("n3"));
    let site: Vec<_> = newer.iter().map(|c| c.site_id.as_deref()).collect();
    assert_eq!(site, [Some("7"), Some("9"), Some("8"), None]);

    // An unclear one gets none before it is decided.
    let mut unclear = file(&[("", &a), ("", &text("e"))]);
    let result = identify(&saved, &mut unclear, &mut new_id).unwrap();
    assert_eq!(result.read[1], Unclear(vec![1]));
    assert_eq!(unclear[1].own_id, None);
    keep_ids(&saved[1], &mut unclear[1]);
    assert_eq!(own(&unclear), ids(&["n1", "n2"]));
}

#[test]
fn names() {
    for (title, expected) in [
        ("Chapter 3", ""),
        ("Chapter 12:  A  Storm", "A Storm"),
        ("Chapter 3: Chapter 4", "Chapter 4"),
        ("Chapter 3 and a half", "Chapter 3 and a half"),
        ("Chapter Three", "Chapter Three"),
        ("Chapter", "Chapter"),
        ("3", "3"),
        ("Глава 3", "Глава 3"),
    ] {
        assert_eq!(name(title), expected, "{title}");
    }
}
