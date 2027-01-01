//! BookWeave with an invented site, to try the page in a browser:
//!
//! ```sh
//! cargo test --locked --lib invented_site -- --ignored --nocapture
//! BOOKWEAVE_SITE=busy cargo test ...   # or: full, offline
//! BOOKWEAVE_NOTIFICATIONS=denied cargo test ...   # or: allowed, unasked, impossible
//! ```
//!
//! It exists only in the tests, so the program cannot be started with it. Its
//! data are always in `target/scratch/invented-site-STATE`, emptied at each start.
//! Links to add: archiveofourown.org/works/20 (loads), /21 (for adults), /22
//! (registered users), any other number (not there). Works 1, 2 and 20 begin with
//! pictures of their authors, see `scenes.rs`; 4 and 20 have some in the text.

use super::scenes::{element, Scenes};
use super::*;
use crate::sites::by_hand::Page;
use std::path::PathBuf;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, UNIX_EPOCH};

fn work(title: &str, author: &'static str, from: u32, titles: &[&'static str]) -> There {
    let words = [
        "pier", "fog", "storm", "calm", "tide", "rope", "lamp", "salt",
    ];
    let chapters = titles.iter().enumerate().map(|(i, title)| {
        let id = from + i as u32;
        (
            id,
            *title,
            text(&format!("{}{id}x", words[i % words.len()])),
        )
    });
    There {
        title: title.into(),
        author,
        chapters: chapters.collect(),
        ..There::new(&[])
    }
}

fn now() -> u64 {
    let passed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    passed.as_millis() as u64
}

fn downloaded(t: &Test, id: &str) {
    let mut library = t.library();
    let saved = library.listed_work("ao3", id).unwrap().unwrap().saved;
    library.downloaded("ao3", id, saved).unwrap();
}

/// Three days with the works, until now.
fn past(folder: PathBuf) -> Test {
    let login: Page = redirect("/users/login?restricted=true");
    let mut t = Test::within(folder, now() - 3 * DAY);
    let add = |id: &str, work: There| t.put(id, work);
    add(
        "1",
        work(
            "Соль на маяке",
            "northlamp",
            100,
            &["Причал", "Масло", "Туман"],
        ),
    );
    add(
        "2",
        work(
            "Кофейня у разлома",
            "tealeaf_atlas",
            200,
            &["Первый заказ", "Трещина"],
        ),
    );
    add(
        "3",
        work(
            "The Cartographer’s Moth",
            "inkwren",
            300,
            &["Lantern Street", "Ink", "Wings"],
        ),
    );
    let winter = work(
        "Двенадцать писем зимы",
        "mirra_v",
        400,
        &["Иней", "Оттепель"],
    );
    add(
        "4",
        There {
            complete: true,
            ..winter
        },
    );
    add(
        "5",
        work(
            "Верёвочный мост",
            "northlamp",
            500,
            &["Берег", "Середина", "Другой берег"],
        ),
    );
    add(
        "6",
        work("Карта без севера", "inkwren", 600, &["Компас", "Привал"]),
    );
    add(
        "7",
        work("Сад на крыше", "mirra_v", 700, &["Рассада", "Дождь"]),
    );
    add(
        "8",
        work(
            "The Last Ferry",
            "tealeaf_atlas",
            800,
            &["Timetable", "Crossing"],
        ),
    );
    add(
        "9",
        work("Часы с кукушкой", "northlamp", 900, &["Гиря", "Маятник"]),
    );
    let markup = "<img src=x onerror=\"document.title='broken'\"> & <b>Лампа</b>";
    add(
        "10",
        work(
            markup,
            "ink_otter",
            1000,
            &["<script>alert(1)</script>".trim(), "Fog"],
        ),
    );
    add(
        "20",
        work("Письмо смотрителя", "northlamp", 2000, &["Прилив", "Отлив"]),
    );
    let adult = work("Полуночный паром", "inkwren", 2100, &["Полночь"]);
    add(
        "21",
        There {
            adult: true,
            ..adult
        },
    );
    t.site.lock().unwrap().instead.insert("22".into(), login);
    for (id, pictures) in [
        ("1", &["1280x720-dusk"][..]),
        ("2", &["800x1200-sea", "1280x720-dusk", "900x1200-amber"]),
        ("20", &["800x1200-amber"]),
    ] {
        let pictures: String = pictures.iter().map(|name| element(name)).collect();
        t.change(id, |w| w.chapters[0].2.insert_str(0, &pictures));
    }

    let inside = |names: &[&str]| -> String { names.iter().map(|n| element(n)).collect() };
    for (id, names) in [
        ("20", &["1280x720-dusk", "640x360-sea"][..]),
        ("4", &["1280x720-sea", "gone"]),
    ] {
        t.change(id, |w| w.chapters[1].2.push_str(&inside(names)));
    }

    t.save_file("6", &[("Компас", "north"), ("Привал", "camp")]);
    t.save_file("7", &[("Рассада", "seed"), ("Дождь", "rain")]);
    let link = |t: &Test, id: &str| {
        let link = format!("https://archiveofourown.org/works/{id}");
        t.follower().follow_link(&link, Lang::Ru).unwrap();
    };
    for id in ["1", "2", "3", "4", "5", "8", "9", "10"] {
        link(&t, id);
    }
    t.run(HOUR);
    for id in ["1", "2", "3", "4", "5", "6", "7", "8", "9"] {
        downloaded(&t, id);
    }
    t.change("1", |w| {
        w.chapters.push((110, "Прилив", text("wave")));
        w.chapters.push((111, "Письмо смотрителя", text("letter")));
    });
    t.change("2", |w| {
        w.chapters.push((210, "Последний заказ", text("order")));
        w.chapters.push((211, "Закрыто", text("closed")));
    });
    t.change("3", |w| w.chapters[1].2 = text("quill"));
    t.change("5", |w| drop(w.chapters.remove(1)));
    t.site.lock().unwrap().works.remove("8");
    let cut = html(200, "<html><body><div id=\"main\"><div class=\"work\">");
    t.site.lock().unwrap().instead.insert("9".into(), cut);
    t.load("2");
    t.load("6");
    link(&t, "21");
    link(&t, "22");
    for id in ["1", "3", "4", "5", "8"] {
        t.follower().check_now("ao3", id).unwrap();
    }
    t.run(HOUR);
    let left = now().saturating_sub(t.now());
    t.run(left);
    t
}

#[test]
#[ignore = "runs until it is stopped, for trying the page by hand"]
fn invented_site() {
    // The names stand here and nowhere else: the folder is emptied.
    let wish = std::env::var("BOOKWEAVE_SITE").unwrap_or("free".into());
    let state = ["free", "busy", "full", "offline"]
        .into_iter()
        .find(|name| *name == wish)
        .expect("BOOKWEAVE_SITE is free, busy, full or offline");
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/scratch")
        .join(format!("invented-site-{state}"));
    let used = folder.exists() && matches!(Library::open(&folder), Err(store::Error::InUse));
    assert!(!used, "it runs already: {}", folder.display());
    let mut t = past(folder);
    match state {
        "busy" => t.always(Some(busy())),
        "offline" => t.always(Some(no_connection())),
        "full" => {
            while !matches!(t.follower().site(), crate::sites::State::DayFull(_)) {
                t.load("4");
                t.run(2 * MIN);
            }
        }
        _ => {}
    }
    let (library, follower) = t.parts();
    crate::pictures::loader::start(&library, Box::new(Scenes)).unwrap();
    let mut server = open(&t.folder, 0, library, follower).unwrap();
    // As with the icon, which only says here what it is asked to do.
    let allowed = match std::env::var("BOOKWEAVE_NOTIFICATIONS").as_deref() {
        Ok("allowed") => Some(Allowed::Yes),
        Ok("denied") => Some(Allowed::No),
        Ok("unasked") => Some(Allowed::Unasked),
        Ok("impossible") => Some(Allowed::Impossible),
        _ => None,
    };
    if let Some(allowed) = allowed {
        let act = |wish| println!("{wish:?}");
        server = server.with(Desktop::new(None, act, move || allowed));
    }
    println!("\nBookWeave with an invented site:\n{}", server.address());
    std::thread::spawn(move || server.run());
    // The clock goes with the real one, and faster while an order waits for
    // its turn: the pause between two requests then takes a few seconds.
    let mut ahead = t.now().saturating_sub(now());
    loop {
        t.world.now.store(now() + ahead, SeqCst);
        t.step();
        let waits = t.follower().works().unwrap();
        let free = t.follower().site() == crate::sites::State::Free;
        if free && waits.iter().any(|w| w.wanted.is_some() && w.next.is_none()) {
            ahead += 3000;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
