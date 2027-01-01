//! The whole course with invented pages: no network and no waiting.

mod announce;
pub(crate) mod world;

use super::state::Found;
use super::*;
use crate::store::BookState;
use std::sync::atomic::Ordering::SeqCst;
use world::*;

fn two() -> There {
    There::new(&[(11, "Pier", "pier"), (12, "Fog", "fog")])
}

/// The numbers in the book: added, corrected, removed, returned.
fn news(t: &Test, id: &str) -> [Vec<usize>; 4] {
    let n = t.library().listed_work("ao3", id).unwrap().unwrap().news;
    [n.added, n.corrected, n.removed, n.returned]
        .map(|list| list.iter().map(|p| p.number).collect())
}
/// The user downloads the book: nothing is new any more.
fn download(t: &Test, id: &str) {
    let mut library = t.library();
    let work = library.listed_work("ao3", id).unwrap().unwrap();
    assert!(matches!(
        library.book_state(&work).unwrap(),
        BookState::Ready
    ));
    assert!(library.downloaded("ao3", id, work.saved).unwrap());
}
/// IDs of the site, "-" before those that are gone.
fn ids(t: &Test, id: &str) -> Vec<String> {
    let chapters = t.saved(id).chapters.into_iter();
    let id = |c: crate::store::SavedChapter| {
        let gone = if c.removed.is_some() { "-" } else { "" };
        format!("{gone}{}", c.chapter.site_id.unwrap_or("?".into()))
    };
    chapters.map(id).collect()
}

const WHOLE: &str = "/works/1?view_full_work=true";
const LINK: &str = "https://archiveofourown.org/works/1/chapters/12";

#[test]
fn the_whole_course() {
    let mut t = Test::new();
    t.put("1", two());
    // First the work itself, at the wish of the user.
    let key = t.follower().follow_link(LINK, Lang::Ru).unwrap();
    assert_eq!(key, ("ao3".into(), "1".into()));
    let work = t.work("1");
    assert!(work.followed && !work.saved && work.wanted == Some(Wish::Load));
    t.run(HOUR);
    assert_eq!(t.paths(), [WHOLE]);
    let work = t.work("1");
    assert!(work.saved && work.wanted.is_none() && work.compared.is_some());
    assert_eq!(work.found, Found::default());
    assert_eq!(ids(&t, "1"), ["11", "12"]);
    assert_eq!(news(&t, "1"), [vec![1, 2], vec![], vec![], vec![]]);
    download(&t, "1");

    // A new chapter: seen, not loaded.
    t.change("1", |w| w.chapters.push((13, "", text("storm"))));
    t.forget();
    t.run(DAY);
    assert_eq!(t.paths(), ["/works/1/chapters/12"]);
    let found = t.work("1").found;
    assert_eq!((found.new, found.possible_correction), (1, false));
    assert_eq!(ids(&t, "1"), ["11", "12"]);
    t.load("1");
    t.run(HOUR);
    assert_eq!(t.paths()[1..], [WHOLE]);
    assert_eq!(news(&t, "1"), [vec![3], vec![], vec![], vec![]]);
    assert!(!t.work("1").found.anything());
    download(&t, "1");

    // A correction is only possible until it is loaded.
    t.change("1", |w| {
        w.chapters[0].2 = text("pier").replace("pier7 ", "jetty ")
    });
    t.run(DAY);
    let found = t.work("1").found;
    assert!(found.possible_correction && found.new == 0);
    assert_eq!(news(&t, "1"), <[Vec<usize>; 4]>::default());
    t.load("1");
    // The site refuses in the middle, and the program is closed.
    t.first(busy());
    t.run(5 * MIN);
    let State::Busy(until) = t.follower().site() else {
        panic!("not busy");
    };
    let work = t.work("1");
    assert_eq!((work.wanted, work.problem), (Some(Wish::Load), None));
    t.restart();
    assert_eq!(t.follower().site(), State::Busy(until));
    assert_eq!(t.work("1").wanted, Some(Wish::Load));
    assert!(t.work("1").found.possible_correction);
    t.forget();
    t.run(HOUR);
    assert_eq!(t.paths(), [WHOLE]);
    assert!(at(t.times()[0]) >= until);
    assert_eq!(news(&t, "1"), [vec![], vec![1], vec![], vec![]]);
    assert_eq!(t.follower().site(), State::Free);
    download(&t, "1");

    // The author deletes the last chapter: the check needs a second page.
    t.change("1", |w| drop(w.chapters.pop()));
    t.forget();
    t.run(DAY);
    assert_eq!(t.paths(), ["/works/1/chapters/13", "/works/1/chapters/11"]);
    assert_eq!(t.work("1").found.gone, 1);
    t.load("1");
    t.run(HOUR);
    assert_eq!(ids(&t, "1"), ["11", "12", "-13"]);
    assert_eq!(news(&t, "1"), [vec![], vec![], vec![3], vec![]]);
    assert!(!t.work("1").found.anything());
    let chapters = t.saved("1").work().chapters.len();
    assert_eq!(chapters, 3);
    download(&t, "1");

    // And publishes it again.
    t.change("1", |w| w.chapters.push((13, "", text("storm"))));
    t.run(DAY);
    assert_eq!(t.work("1").found.returned, 1);
}

#[test]
fn nothing_is_asked_without_a_followed_work_or_an_order() {
    let mut t = Test::new();
    t.put("1", two());
    t.save_file("1", &[("Pier", "pier"), ("Fog", "fog")]);
    for _ in 0..3 {
        t.run(20 * DAY);
        t.restart();
    }
    assert_eq!(t.paths(), [""; 0]);
    assert_eq!(t.follower().works().unwrap(), []);
    let unknown = t.follower().load("ao3", "2", Lang::Ru);
    assert!(matches!(unknown, Err(Error::NoWork)));
    let unknown = t.follower().follow("ficbook", "1");
    assert!(matches!(unknown, Err(Error::NoWork)));
}

#[test]
fn an_ordinary_month() {
    let mut t = Test::with(two());
    t.run(7 * DAY);
    assert_eq!(t.paths(), ["/works/1/chapters/12"; 7]);
    t.change("1", |w| w.complete = true);
    t.load("1");
    t.run(HOUR);
    t.forget();
    t.run(31 * DAY);
    assert_eq!(t.paths().len(), 1);
}

#[test]
fn after_days_of_absence_the_checks_come_one_by_one() {
    let mut t = Test::new();
    let ids: Vec<String> = (1..=10).map(|n| n.to_string()).collect();
    for id in &ids {
        t.save_file(id, &[("Pier", "pier"), ("Fog", "fog")]);
        t.put(id, two());
        t.follower().follow("ao3", id).unwrap();
    }
    t.run(DAY);
    t.close();
    t.world.now.fetch_add(10 * DAY, SeqCst);
    t.open();
    t.forget();
    // The order of the user does not wait for them.
    t.run(MIN);
    t.load("7");
    t.run(5 * MIN);
    assert_eq!(t.paths()[1..], ["/works/7?view_full_work=true"]);
    t.run(5 * HOUR);
    let times = t.times();
    assert_eq!(times.len(), 10, "nine checks and the order");
    for pair in times[2..].windows(2) {
        assert!(pair[1] - pair[0] >= 20 * MIN, "{times:?}");
    }
    // Starting again and again does not bring more.
    t.forget();
    t.run(20 * HOUR);
    t.forget();
    for _ in 0..20 {
        t.restart();
        t.run(MIN);
    }
    assert!(t.paths().len() <= 2, "{:?}", t.paths());
}

#[test]
fn chapters_of_a_file_get_the_ids_of_the_site() {
    let mut t = Test::new();
    t.put("1", two());
    t.save_file("1", &[("Pier", "pier"), ("Fog", "fog")]);
    download(&t, "1");
    let before = t.saved("1");
    t.follower().follow("ao3", "1").unwrap();
    t.run(HOUR);
    // No ID is known: AO3 sends to the first chapter. No text is loaded.
    assert_eq!(t.paths(), ["/works/1", "/works/1/chapters/11"]);
    let work = t.work("1");
    assert_eq!((work.compared, work.found), (None, Found::default()));

    // A chapter more than in the file is surely new.
    t.change("1", |w| w.chapters.push((13, "Storm", text("storm"))));
    t.run(DAY);
    assert_eq!(t.work("1").found.new, 1);
    t.load("1");
    t.run(HOUR);
    assert_eq!(ids(&t, "1"), ["11", "12", "13"]);
    assert_eq!(news(&t, "1"), [vec![3], vec![], vec![], vec![]]);
    let name = crate::book::chapter_name;
    let after = t.saved("1");
    for (old, new) in before.chapters.iter().zip(&after.chapters) {
        assert_eq!(old.key, new.key);
        assert_eq!(name(&old.chapter), name(&new.chapter));
    }

    // The other way round: a file for a work with IDs.
    download(&t, "1");
    let files = [("Pier", "pier"), ("Fog", "fog"), ("Storm", "storm")];
    t.save_file("1", &files);
    assert_eq!(ids(&t, "1"), ["11", "12", "13"]);
    assert_eq!(news(&t, "1"), <[Vec<usize>; 4]>::default());
    // It says nothing about the site: only loading compares again.
    assert_eq!(t.work("1").compared, None);

    // An unclear one is a question here too.
    let before = t.saved("1");
    let mut read = before.work();
    for chapter in &mut read.chapters {
        (chapter.site_id, chapter.own_id) = (None, None);
    }
    read.chapters[1].body = text("calm");
    let open = settle(&t.library(), &before.chapters, &mut read, &Decisions::new());
    assert!(matches!(open, Err(Unsettled::Open(q)) if q.chapters[0].number == 2));
}

#[test]
fn a_work_planned_with_one_chapter() {
    let single = There {
        single: true,
        ..There::new(&[(11, "", "pier")])
    };
    let mut t = Test::new();
    t.put("1", single.clone());
    t.save_file("1", &[("", "pier")]);
    download(&t, "1");
    t.load("1");
    t.run(HOUR);
    assert_eq!(t.paths(), [WHOLE, "/works/1/navigate"]);
    assert_eq!(ids(&t, "1"), ["11"]);
    assert_eq!(news(&t, "1"), <[Vec<usize>; 4]>::default());
    // Not followed: never checked on its own.
    t.forget();
    t.run(3 * DAY);
    assert_eq!(t.paths(), [""; 0]);
    t.follower().check_now("ao3", "1").unwrap();
    t.run(MIN);
    assert_eq!(t.work("1").found, Found::default());
    t.change("1", |_| {});
    t.follower().check_now("ao3", "1").unwrap();
    t.run(5 * MIN);
    assert!(t.work("1").found.possible_correction);

    // It grows between the two requests: loaded once more.
    let mut t = Test::new();
    t.put("1", two());
    let short = {
        let other = Test::new();
        other.put("1", single);
        (other.world.site)(WHOLE)
    };
    t.first(short);
    t.follower().follow_link(LINK, Lang::Ru).unwrap();
    t.run(HOUR);
    assert_eq!(t.paths(), [WHOLE, "/works/1/navigate", WHOLE]);
    assert_eq!(ids(&t, "1"), ["11", "12"]);
}

#[test]
fn a_question_waits_for_the_user() {
    let mut t = Test::new();
    t.put("1", two());
    // The same title, another text: rewritten or replaced?
    t.save_file("1", &[("Pier", "pier"), ("Fog", "calm")]);
    let before = t.saved("1");
    t.follower().follow("ao3", "1").unwrap();
    t.load("1");
    t.run(HOUR);
    assert!(t.work("1").question);
    assert_eq!(t.saved("1"), before);
    t.restart();
    let question = t.follower().question("ao3", "1").unwrap().unwrap();
    assert_eq!(question.title, "Lamp 1");
    let [chapter] = &question.chapters[..] else {
        panic!("{question:?}");
    };
    assert_eq!((chapter.number, &*chapter.title), (2, "Chapter 2: Fog"));
    assert!(chapter.begins.starts_with("fog0 "));
    assert!(chapter.candidates[0].begins.starts_with("calm0 "));
    // Nothing more is asked meanwhile, and a wrong answer changes nothing.
    t.forget();
    t.run(3 * DAY);
    assert_eq!(t.paths(), [""; 0]);
    let answer = |t: &Test, n, key| {
        t.follower()
            .answer("ao3", "1", &Decisions::from([(n, key)]), Lang::Ru)
    };
    assert!(answer(&t, 2, Some(999)).is_err());
    assert!(answer(&t, 1, None).is_err());
    assert!(t
        .follower()
        .answer("ao3", "1", &Decisions::new(), Lang::Ru)
        .is_err());
    assert_eq!(t.saved("1"), before);

    let key = chapter.candidates[0].key;
    answer(&t, 2, Some(key)).unwrap();
    assert_eq!(ids(&t, "1"), ["11", "12"]);
    assert_eq!(t.saved("1").chapters[1].key, key);
    assert_eq!(t.library().earlier_texts(key).unwrap().len(), 1);
    assert!(!t.work("1").question);
    assert!(matches!(answer(&t, 2, Some(key)), Err(Error::NoQuestion)));
    // The checks go on, with the state of the loaded work.
    t.run(DAY + HOUR);
    assert!(!t.work("1").found.anything());

    // "New": the old text stays, and the chapter is named by its ID.
    let mut t = Test::new();
    t.put("1", two());
    t.save_file("1", &[("Pier", "pier"), ("Fog", "calm")]);
    t.load("1");
    t.run(HOUR);
    answer(&t, 2, None).unwrap();
    let saved = t.saved("1").chapters;
    assert_eq!(saved.len(), 3);
    let new = saved
        .iter()
        .find(|c| c.chapter.site_id == Some("12".into()));
    assert_eq!(new.unwrap().chapter.own_id, None);
}

#[test]
fn a_file_settles_an_open_question() {
    let mut t = Test::new();
    t.put("1", two());
    t.save_file("1", &[("Pier", "pier"), ("Fog", "calm")]);
    t.load("1");
    t.run(HOUR);
    assert!(t.work("1").question);
    t.save_file("1", &[("Pier", "pier"), ("Fog", "calm"), ("", "storm")]);
    assert!(!t.work("1").question);
    assert_eq!(t.saved("1").chapters.len(), 3);
}

#[test]
fn a_vanished_work_and_a_changed_page_are_different() {
    let mut t = Test::with(two());
    let before = t.saved("1");
    let code = |t: &mut Test, page| {
        t.first(page);
        t.follower().check_now("ao3", "1").unwrap();
        t.run(5 * MIN);
        let problem = t.work("1").problem.unwrap();
        assert!(t.work("1").wanted.is_none());
        (problem.code(), problem.of_the_site())
    };
    assert_eq!(code(&mut t, html(404, "")), ("not_found", false));
    let login = "/users/login?restricted=true";
    assert_eq!(code(&mut t, redirect(login)), ("restricted", false));
    let odd = "<body class=\"logged-out\"><div id=\"main\"><p>x</p></div></html>";
    assert_eq!(code(&mut t, html(200, odd)), ("page_changed", false));
    assert_eq!(t.saved("1"), before);
    // The next good answer clears it.
    t.follower().check_now("ao3", "1").unwrap();
    t.run(5 * MIN);
    assert_eq!(t.work("1").problem, None);

    // A vanished work is looked for once a month.
    t.site.lock().unwrap().works.clear();
    t.run(DAY);
    t.forget();
    t.run(31 * DAY);
    assert_eq!(t.paths().len(), 1);
    // A first loading that fails is not repeated on its own.
    t.follower()
        .follow_link("ao3.org/works/5", Lang::Ru)
        .unwrap();
    t.forget();
    t.run(20 * DAY);
    assert_eq!(t.paths(), ["/works/5?view_full_work=true"]);
    assert_eq!(t.work("5").problem.unwrap().code(), "not_found");
}

#[test]
fn works_for_adults_wait_for_the_choice_of_the_user() {
    let mut t = Test::new();
    t.put("1", two());
    t.first(adult_page());
    t.follower().follow_link(LINK, Lang::Ru).unwrap();
    t.run(3 * DAY);
    assert_eq!(t.paths(), [WHOLE]);
    assert_eq!(t.work("1").problem.unwrap().code(), "adult");
    assert!(!t.follower().loads_adult().unwrap());
    t.follower().load_adult(true).unwrap();
    t.restart();
    t.run(HOUR);
    assert_eq!(t.paths()[1..], [format!("{WHOLE}&view_adult=true")]);
    assert!(t.work("1").saved);
}

#[test]
fn the_choice_for_adults_reaches_an_order_that_waits() {
    let allowed = format!("{WHOLE}&view_adult=true");
    let mut t = Test::new();
    t.put("1", two());
    t.first(busy());
    t.follower().follow_link(LINK, Lang::Ru).unwrap();
    t.run(MIN);
    t.follower().load_adult(true).unwrap();
    t.run(HOUR);
    assert_eq!(t.paths(), [WHOLE, &allowed]);
    assert!(t.work("1").saved);
    // And back.
    t.first(busy());
    t.load("1");
    t.run(5 * MIN);
    t.follower().load_adult(false).unwrap();
    t.forget();
    t.run(HOUR);
    assert_eq!(t.paths(), [WHOLE]);

    // The question had already come when the user allowed it.
    let mut t = Test::new();
    t.put("1", two());
    t.first(adult_page());
    t.follower().follow_link(LINK, Lang::Ru).unwrap();
    t.answer_only();
    t.follower().load_adult(true).unwrap();
    t.run(HOUR);
    assert_eq!(t.paths(), [WHOLE, &allowed]);
    assert!(t.work("1").saved);

    // A saved work that asks is not checked, and says so.
    t.follower().load_adult(false).unwrap();
    t.first(adult_page());
    t.run(DAY);
    assert_eq!(t.work("1").problem.unwrap().code(), "adult");
    assert_eq!(t.work("1").next, None);
}

#[test]
fn a_lost_connection_is_tried_again_and_not_for_ever() {
    let mut t = Test::with(two());
    t.first(no_connection());
    t.load("1");
    t.run(MIN);
    let work = t.work("1");
    assert!(work.problem.unwrap().of_the_site());
    assert_eq!(work.wanted, Some(Wish::Load));
    let next = work.next.unwrap();
    t.restart();
    assert_eq!(t.work("1").next, Some(next));
    t.run(HOUR);
    assert_eq!(t.work("1").problem, None);

    t.follower().stop_following("ao3", "1").unwrap();
    t.always(Some(html(500, "")));
    t.forget();
    t.load("1");
    t.run(10 * DAY);
    assert_eq!(t.paths().len(), 6);
    let work = t.work("1");
    assert_eq!(work.wanted, None);
    assert_eq!(work.problem.unwrap().code(), "site_error");
}

#[test]
fn a_site_that_refuses_for_a_week() {
    let mut t = Test::with(two());
    t.always(Some(busy()));
    t.run(10 * DAY);
    assert!(matches!(t.follower().site(), State::GivenUp(_)));
    assert_eq!(t.work("1").problem, None);
    // No more checks; an order is tried once.
    t.forget();
    t.run(5 * DAY);
    assert_eq!(t.paths(), [""; 0]);
    t.load("1");
    t.run(5 * DAY);
    assert_eq!(t.paths(), [WHOLE]);
    assert_eq!(t.work("1").problem.unwrap().code(), "gave_up");
    t.always(None);
    t.load("1");
    t.run(2 * DAY);
    assert_eq!(t.follower().site(), State::Free);
    assert!(t.paths().len() >= 3, "the checks go on");
    assert_eq!(t.work("1").problem, None);
}

#[test]
fn what_cannot_be_saved_leaves_the_old_work_and_book() {
    let mut t = Test::with(two());
    let before = t.saved("1");
    let book = |t: &Test| std::fs::read(t.library().book_path("ao3", "1").unwrap()).unwrap();
    let old = book(&t);
    t.change("1", |w| w.chapters[1].2 = text("calm"));
    t.sql(
        "CREATE TRIGGER full BEFORE INSERT ON earlier_texts
        BEGIN SELECT RAISE(ABORT, 'full'); END",
    );
    t.load("1");
    t.run(HOUR);
    assert_eq!(t.work("1").problem.unwrap().code(), "storage");
    assert_eq!(t.saved("1"), before);
    assert_eq!(book(&t), old);

    // Not even the failure can be kept: still no request again and again.
    t.sql(
        "DROP TRIGGER full;
        CREATE TRIGGER full BEFORE INSERT ON follows WHEN NEW.wanted IS NULL
        BEGIN SELECT RAISE(ABORT, 'full'); END",
    );
    t.load("1");
    t.forget();
    t.run(2 * DAY);
    assert_eq!(t.paths(), [WHOLE]);
    assert_eq!(t.saved("1"), before);
    t.sql("DROP TRIGGER full");
    t.load("1");
    t.run(HOUR);
    assert_eq!(t.work("1").problem, None);
    assert_eq!(news(&t, "1")[0], [1, 2]);
    assert_ne!(book(&t), old);
}

#[test]
fn stopping_to_follow_drops_the_order_and_no_text() {
    let mut t = Test::with(two());
    t.first(busy());
    t.load("1");
    t.run(MIN);
    t.follower().stop_following("ao3", "1").unwrap();
    t.forget();
    t.run(3 * DAY);
    assert_eq!(t.paths(), [""; 0]);
    assert_eq!(t.saved("1").chapters.len(), 2);
    let work = t.work("1");
    assert!(!work.followed && work.saved && work.wanted.is_none());
    // Following again checks at once only what is due.
    t.follower().follow("ao3", "1").unwrap();
    t.run(HOUR);
    assert_eq!(t.paths().len(), 1);
    t.follower().stop_following("ao3", "1").unwrap();
    t.follower().follow("ao3", "1").unwrap();
    t.run(HOUR);
    assert_eq!(t.paths().len(), 1);
}

#[test]
fn an_order_takes_the_place_of_a_check_that_waits() {
    let mut t = Test::with(two());
    t.first(busy());
    t.run(DAY);
    assert_eq!(t.paths().len(), 2, "refused and repeated");
    t.first(busy());
    t.run(DAY - 10 * MIN);
    t.forget();
    // The check waits now. One page does for both.
    t.load("1");
    t.run(HOUR);
    assert_eq!(t.paths(), [WHOLE]);
}

#[test]
fn an_order_of_chapters_alone_may_be_a_change() {
    let mut t = Test::with(two());
    let mut site = t.site.lock().unwrap();
    site.works.get_mut("1").unwrap().chapters.swap(0, 1);
    drop(site);
    t.run(DAY);
    assert!(t.work("1").found.possible_correction);
}

/// The thread, with a site that answers at once.
#[test]
fn it_runs_on_its_own() {
    struct AtOnce(Arc<crate::sites::by_hand::World>);
    impl Pages for AtOnce {
        fn load(&self, request: Request, _: Order) -> Result<Receiver<Reply>, NotAllowed> {
            let (sender, receiver) = std::sync::mpsc::channel();
            let url = request.url().clone();
            let path = format!("{}?{}", url.path(), url.query().unwrap_or_default());
            let (status, headers, body) = (self.0.site)(&path).unwrap();
            let body = body.into();
            let answer = crate::sites::Answer {
                url,
                status,
                headers,
                body,
            };
            let _ = sender.send(Ok(Arc::new(answer)));
            Ok(receiver)
        }
        fn withdraw(&self, _: &Request) {}
        fn rest(&self, _: bool) {}
        fn is_quiet(&self) -> bool {
            true
        }
        fn state(&self) -> State {
            State::Free
        }
    }
    let mut t = Test::new();
    t.put("1", two());
    t.close();
    let library = Arc::new(Mutex::new(Library::open(&t.folder).unwrap()));
    let pages = Box::new(AtOnce(t.world.clone()));
    let follower = Follower::run(library, pages, Box::new(SystemClock)).unwrap();
    follower.follow_link(LINK, Lang::En).unwrap();
    let end = std::time::Instant::now() + Duration::from_secs(20);
    while !follower.work("ao3", "1").unwrap().unwrap().saved {
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(follower);
    t.open();
    assert_eq!(ids(&t, "1"), ["11", "12"]);
}

/// Before an end of the program: what is on its way is saved, and nothing new
/// is asked for.
#[test]
fn a_rest_waits_for_the_page_on_its_way() {
    /// The page comes when the test says so.
    #[derive(Clone, Default)]
    struct Late(Arc<Mutex<Inside>>);
    #[derive(Default)]
    struct Inside {
        resting: bool,
        asked: Vec<(Request, std::sync::mpsc::Sender<Reply>)>,
    }
    impl Pages for Late {
        fn load(&self, request: Request, _: Order) -> Result<Receiver<Reply>, NotAllowed> {
            let (sender, receiver) = std::sync::mpsc::channel();
            let mut inside = self.0.lock().unwrap();
            if !inside.resting {
                inside.asked.push((request, sender));
            }
            Ok(receiver)
        }
        fn withdraw(&self, _: &Request) {}
        fn state(&self) -> State {
            State::Free
        }
        fn rest(&self, on: bool) {
            self.0.lock().unwrap().resting = on;
        }
        fn is_quiet(&self) -> bool {
            self.0.lock().unwrap().asked.is_empty()
        }
    }
    fn until(what: &str, done: impl Fn() -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(20);
        while !done() {
            assert!(std::time::Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let mut t = Test::new();
    t.put("1", two());
    t.close();
    let library = Arc::new(Mutex::new(Library::open(&t.folder).unwrap()));
    let late = Late::default();
    let pages = Box::new(late.clone());
    let follower = Follower::run(library, pages, Box::new(SystemClock)).unwrap();
    follower
        .follow_link("https://archiveofourown.org/works/1", Lang::Ru)
        .unwrap();
    until("the request", || !late.is_quiet());

    follower.rest(true);
    for _ in 0..20 {
        assert!(!follower.is_settled());
        std::thread::sleep(Duration::from_millis(5));
    }
    // As in the queue: first the answer, and only then it is quiet.
    let (request, sender) = late.0.lock().unwrap().asked[0].clone();
    let (status, headers, body) = (t.world.site)("/works/1?view_full_work=true").unwrap();
    let answer = crate::sites::Answer {
        url: request.url().clone(),
        status,
        headers,
        body: body.into(),
    };
    sender.send(Ok(Arc::new(answer))).unwrap();
    late.0.lock().unwrap().asked.clear();
    until("the rest", || follower.is_settled());
    assert!(follower.work("ao3", "1").unwrap().unwrap().saved);

    follower.load("ao3", "1", Lang::Ru).unwrap();
    until("a step", || follower.is_settled());
    assert!(late.is_quiet());
    follower.rest(false);
    assert!(!follower.is_settled());
}

/// Nothing of the work is there, and nothing comes back.
fn gone(t: &Test, id: &str) {
    assert_eq!(t.follower().work("ao3", id).unwrap(), None);
    let library = t.library();
    assert!(library.load("ao3", id).unwrap().is_none());
    assert!(!library.is_waiting("ao3", id).unwrap());
    assert!(!library.book_path("ao3", id).unwrap().exists());
}

#[test]
fn a_removed_work_does_not_come_back_from_the_site() {
    // While its page is on the way, for an order, a check of the user and one
    // that is due; the answer is there, but not read yet.
    for wish in [Some(Wish::Load), Some(Wish::Check), None] {
        let mut t = Test::with(two());
        match wish {
            Some(Wish::Load) => t.load("1"),
            Some(Wish::Check) => t.follower().check_now("ao3", "1").unwrap(),
            None => t.world.now.store(t.now() + DAY, SeqCst),
        }
        t.answer_only();
        assert_eq!(t.paths().len(), 1, "{wish:?}");
        t.follower().remove("ao3", "1").unwrap();
        t.run(3 * DAY);
        gone(&t, "1");
        assert_eq!(t.paths().len(), 1, "{wish:?}");
        t.restart();
        t.run(3 * DAY);
        gone(&t, "1");
        assert!(t.follower().load("ao3", "1", Lang::Ru).is_err());
        assert!(t.follower().remove("ao3", "1").is_err());
    }
}

#[test]
fn a_removed_work_gives_up_its_place_in_the_queue() {
    let mut t = Test::with(two());
    t.put("2", two());
    t.save_file("2", &[("Pier", "pier"), ("Fog", "fog")]);
    // The other one is asked for first, and this one waits behind it.
    t.load("2");
    t.world.now.fetch_add(1, SeqCst);
    t.load("1");
    t.step();
    t.follower().remove("ao3", "1").unwrap();
    t.run(HOUR);
    assert_eq!(t.paths(), ["/works/2?view_full_work=true"]);
    gone(&t, "1");
    assert_eq!(t.saved("2").chapters.len(), 2);

    // Added again by its link it is a new work.
    t.follower().follow_link(LINK, Lang::Ru).unwrap();
    t.run(HOUR);
    assert_eq!(news(&t, "1"), [vec![1, 2], vec![], vec![], vec![]]);
    assert!(t.work("1").followed);
}

#[test]
fn a_question_goes_with_the_removed_work() {
    let mut t = Test::new();
    t.put("1", two());
    t.save_file("1", &[("Pier", "pier"), ("Fog", "calm")]);
    t.load("1");
    t.run(HOUR);
    let question = t.follower().question("ao3", "1").unwrap().unwrap();
    let key = question.chapters[0].candidates[0].key;
    t.follower().remove("ao3", "1").unwrap();
    for choice in [Some(key), None] {
        let answer = Decisions::from([(2, choice)]);
        let answer = t.follower().answer("ao3", "1", &answer, Lang::Ru);
        assert!(matches!(answer, Err(Error::NoQuestion)));
    }
    t.run(3 * DAY);
    gone(&t, "1");

    // Added again by a file, there is nothing left to ask about.
    t.save_file("1", &[("Pier", "pier"), ("Fog", "calm")]);
    assert_eq!(t.saved("1").chapters.len(), 2);
    assert_eq!(t.follower().question("ao3", "1").unwrap(), None);
}
