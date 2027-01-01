//! What is announced to a reader who does not look at the list.

use super::world::*;
use super::*;
use crate::follow::announce::Fresh;

type Heard = Arc<Mutex<Vec<(String, usize)>>>;

/// A followed work "1" with two chapters, and what was announced: title, number.
fn listening() -> (Test, Heard) {
    let t = Test::with(two());
    let heard = Heard::default();
    listen(&t, &heard);
    (t, heard)
}

/// After each start of the program.
fn listen(t: &Test, heard: &Heard) {
    let (heard, library) = (heard.clone(), t.parts().0);
    t.follower().on_news(move |fresh: Fresh| {
        // The library is free: others may ask for something now.
        assert!(library.try_lock().is_ok());
        heard.lock().unwrap().push((fresh.title, fresh.new));
    });
}

fn heard(heard: &Heard) -> Vec<usize> {
    let all = std::mem::take(&mut *heard.lock().unwrap());
    all.into_iter().map(|(_, new)| new).collect()
}

fn add(t: &Test, id: u32) {
    t.change("1", |w| {
        w.chapters.push((id, "", text(&format!("new{id}x"))))
    });
}

#[test]
fn a_chapter_is_announced_once() {
    let (mut t, news) = listening();
    t.run(3 * DAY);
    assert_eq!(heard(&news), [0; 0]);
    add(&t, 13);
    add(&t, 14);
    t.run(DAY);
    assert_eq!(*news.lock().unwrap(), [("Lamp 1".to_string(), 2)]);
    heard(&news);
    // Still not loaded, and seen again and again, also over a restart.
    t.run(2 * DAY);
    t.restart();
    listen(&t, &news);
    t.run(2 * DAY);
    assert_eq!(heard(&news), [0; 0]);
    // Only what has come since.
    add(&t, 15);
    t.run(DAY);
    assert_eq!(heard(&news), [1]);
    assert_eq!(t.work("1").found.new, 3);
    // Loaded: the next ones count from there.
    t.load("1");
    t.run(HOUR);
    add(&t, 16);
    t.run(DAY);
    assert_eq!(heard(&news), [1]);
    let follow = t.library().follow("ao3", "1").unwrap().unwrap();
    assert_eq!(follow.announced, ["16"]);
}

#[test]
fn a_chapter_that_went_and_came_back_is_no_news() {
    let (mut t, news) = listening();
    add(&t, 13);
    t.run(DAY);
    assert_eq!(heard(&news), [1]);
    t.change("1", |w| drop(w.chapters.pop()));
    t.run(DAY);
    add(&t, 13);
    t.run(DAY);
    assert_eq!(t.work("1").found.new, 1);
    // The same for a saved one.
    t.change("1", |w| drop(w.chapters.remove(0)));
    t.run(DAY);
    assert_eq!(t.work("1").found.gone, 1);
    t.change("1", |w| w.chapters.insert(0, (11, "Pier", text("pier"))));
    t.run(DAY);
    assert_eq!(heard(&news), [0; 0]);
}

#[test]
fn a_correction_is_no_news() {
    let (mut t, news) = listening();
    t.change("1", |w| w.chapters[0].2 = text("jetty"));
    t.run(DAY);
    assert!(t.work("1").found.possible_correction);
    assert_eq!(heard(&news), [0; 0]);
}

#[test]
fn what_the_user_asked_for_is_not_announced() {
    let (mut t, news) = listening();
    add(&t, 13);
    t.follower().check_now("ao3", "1").unwrap();
    t.run(HOUR);
    assert_eq!(t.work("1").found.new, 1);
    // Nor later: the list has told it.
    t.run(3 * DAY);
    assert_eq!(heard(&news), [0; 0]);
    add(&t, 14);
    t.run(DAY);
    assert_eq!(heard(&news), [1]);
}

/// Its chapters have no IDs yet, so some unknown ones are the saved ones.
#[test]
fn chapters_from_a_file_are_no_news() {
    let mut t = Test::new();
    t.put("1", two());
    add(&t, 13);
    t.save_file("1", &[("Pier", "pier"), ("Fog", "fog")]);
    let news = Heard::default();
    listen(&t, &news);
    t.follower().follow("ao3", "1").unwrap();
    t.run(HOUR);
    assert_eq!(heard(&news), [1]);
    add(&t, 14);
    t.run(2 * DAY);
    assert_eq!(heard(&news), [1]);
}
