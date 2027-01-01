//! The local server as its callers see it: real requests to a free port of
//! this computer. All texts are invented; all folders are temporary. No test
//! here may start a process, see `program.rs`.

mod common;

use bookweave::server::{show, start, Allowed, Desktop, Server, Start, Wish};
use bookweave::store::Library;
use bookweave::work::{Chapter, Work};
use common::{parts, send, Answer, Client, Folder};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::{Duration, UNIX_EPOCH};

impl Answer {
    fn error(&self) -> (u16, String) {
        let code = self.json()["error"]["code"].as_str().unwrap().to_string();
        (self.status, code)
    }
    fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().find_map(|l| {
            let (n, value) = l.split_once(": ")?;
            n.eq_ignore_ascii_case(name).then_some(value)
        })
    }
}

impl Client {
    /// Starts a server in this process. It runs until the tests end.
    fn new(folder: &Path) -> Self {
        Self::with(folder, |server| server)
    }
    fn with(folder: &Path, dress: impl FnOnce(Server) -> Server) -> Self {
        let Start::Ready(server) = start(folder, 0).unwrap() else {
            panic!("already running");
        };
        let server = dress(server);
        let (host, token) = parts(&server.address());
        std::thread::spawn(move || server.run());
        Self { host, token }
    }
    fn works(&self) -> Value {
        self.send("GET /api/works", "").json()["works"].clone()
    }
}

/// Words that no other chapter has.
fn text(word: &str) -> String {
    let words: Vec<String> = (0..60).map(|n| format!("{word}{n}")).collect();
    format!("<p>{}</p>", words.join(" "))
}

/// A download as AO3 builds it.
fn file(updated: &str, chapters: &[(&str, &str)]) -> String {
    let count = chapters.len();
    let chapters: String = chapters
        .iter()
        .map(|(title, text)| {
            format!(
                r#"<div class="meta group"><h2 class="heading">{title}</h2></div>
<div class="userstuff">{text}</div>
"#
            )
        })
        .collect();
    format!(
        r#"<!DOCTYPE html><html><head><title>x</title></head><body>
<div id="preface"><h2 class="toc-heading">Preface</h2>
<p class="message"><b>Лампа: прилив</b><br />Posted originally on the <a href="https://archiveofourown.org/">Archive of Our Own</a> at <a href="https://archiveofourown.org/works/123">https://archiveofourown.org/works/123</a>.</p>
<div class="meta"><dl class="tags"><dt>Language:</dt><dd>Русский</dd><dt>Stats:</dt>
<dd>Published: 2026-01-31 Updated: {updated} Words: 1 Chapters: {count}/?</dd></dl>
<h1>Лампа: прилив</h1><div class="byline">by <a rel="author" href="https://archiveofourown.org/users/a/pseuds/a">ink_otter</a></div></div></div>
<div id="chapters" class="userstuff">{chapters}</div>
<div id="afterword"><h2 class="toc-heading">Afterword</h2></div>
</body></html>"#
    )
}

fn numbers(list: &Value) -> Vec<u64> {
    let list = list.as_array().unwrap();
    list.iter().map(|c| c["number"].as_u64().unwrap()).collect()
}

#[test]
fn the_whole_course() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    assert_eq!(client.works(), json!([]));
    let (one, two) = (text("пирс"), text("туман"));
    let first = file("2026-12-01", &[("Chapter 1", &one), ("Chapter 2", &two)]);
    let answer = client.send("POST /api/files", &first);
    assert_eq!(answer.status, 200, "{}", answer.json());
    let answer = answer.json();
    assert_eq!(answer["new_work"], true);
    assert_eq!(numbers(&answer["added"]), [1, 2]);
    assert!(answer.get("damaged").is_none());

    let list = client.works();
    assert_eq!(list[0], answer["work"]);
    assert_eq!(list[0]["title"], "Лампа: прилив");
    assert_eq!(list[0]["authors"], json!(["ink_otter"]));
    assert_eq!(list[0]["chapters"], 2);
    assert_eq!(list[0]["status"], "in-progress");
    assert_eq!(list[0]["book"], json!({ "state": "ready" }));

    let book = client.send("GET /api/works/ao3/123/book", "");
    assert_eq!(book.header("content-type"), Some("application/epub+zip"));
    let name = book.header("content-disposition").unwrap();
    assert!(name.contains("filename=\"ao3-123.epub\""), "{name}");
    assert!(name.ends_with("%20-%20ink_otter.epub"), "{name}");
    assert_eq!(bookweave::book::check(&book.body).unwrap().toc.len(), 3);

    // A newer file: a correction and a new chapter in the same book.
    let corrected = one.replace("пирс7 ", "причал ");
    let chapters = [
        ("Chapter 1", corrected.as_str()),
        ("Chapter 2", &two),
        ("Chapter 3", &text("якорь")),
    ];
    let second = file("2026-12-05", &chapters);
    let answer = client.send("POST /api/files", &second).json();
    assert_eq!(answer["new_work"], false);
    assert_eq!(numbers(&answer["added"]), [3]);
    assert_eq!(numbers(&answer["corrected"]), [1]);
    assert_eq!(client.works().as_array().unwrap().len(), 1);
    let book = client.send("GET /api/works/ao3/123/book", "");
    assert_eq!(bookweave::book::check(&book.body).unwrap().toc.len(), 4);

    // The first file again would bring back old texts.
    let refused = client.send("POST /api/files", &first);
    assert_eq!(refused.error(), (409, "older_file".into()));
    assert_eq!(client.works()[0]["chapters"], 3);
    let answer = client.send("POST /api/files?older=yes", &first).json();
    assert_eq!(numbers(&answer["removed"]), [3]);
    assert_eq!(answer["work"]["chapters"], 3);
    assert_eq!(answer["work"]["removed_chapters"], 1);
}

/// The queue notes each request in `ao3.queue` before it is sent.
#[test]
fn no_site_is_asked_on_its_own() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    let new = file("2026-12-01", &[("Chapter 1", &text("pier"))]);
    assert_eq!(client.send("POST /api/files", &new).status, 200);
    std::thread::sleep(Duration::from_millis(500));
    assert!(folder.0.join("sites/ao3.lock").exists());
    assert!(!folder.0.join("sites/ao3.queue").exists());
}

#[test]
fn an_impossible_saved_date_is_not_newer() {
    let pier = text("pier");
    // Saved on 27 December 2026 with these dates; then comes a file.
    let answer = |published: &str, updated: &str, new: &str| {
        let folder = Folder::new();
        let work = Work {
            site: "ao3".into(),
            id: "123".into(),
            link: "https://archiveofourown.org/works/123".into(),
            title: "Лампа: прилив".into(),
            published: published.into(),
            updated: updated.into(),
            chapters: vec![Chapter {
                own_id: Some("1".into()),
                title: "Chapter 1".into(),
                body: pier.clone(),
                ..Chapter::default()
            }],
            ..Work::default()
        };
        let saved = UNIX_EPOCH + Duration::from_secs(1_798_329_600);
        let mut library = Library::open(&folder.0).unwrap();
        library.save(&work, saved).unwrap();
        drop(library);
        let new = file(new, &[("Chapter 1", &pier)]);
        Client::new(&folder.0).send("POST /api/files", &new)
    };
    for (published, updated) in [
        ("2026-01-31", "2026-11-31"),
        ("2026-11-31", ""),
        // These had not come when the work was saved.
        ("2026-01-31", "2062-12-05"),
        ("2026-01-31", "2026-12-29"),
    ] {
        let answer = answer(published, updated, "2026-11-30");
        assert_eq!(answer.status, 200, "{updated}: {}", answer.json());
        assert_eq!(answer.json()["work"]["updated"], "2026-11-30");
    }
    // The next day may have begun elsewhere, and a known day still counts.
    for (updated, new) in [("2026-12-28", "2026-12-27"), ("2026-11-31", "2026-01-30")] {
        let refused = answer("2026-01-31", updated, new);
        assert_eq!(refused.error(), (409, "older_file".into()), "{updated}");
    }
}

#[test]
fn unclear_chapters_are_decided() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    let one = ("Chapter 1: Pier", text("pier"));
    let saved = file(
        "2026-12-01",
        &[(one.0, &one.1), ("Chapter 2: Fog", &text("fog"))],
    );
    client.send("POST /api/files", &saved);
    let before = client.works();

    let new = file(
        "2026-12-02",
        &[(one.0, &one.1), ("Chapter 2: Fog", &text("storm"))],
    );
    let answer = client.send("POST /api/files", &new);
    assert_eq!(answer.error(), (409, "unclear_chapters".into()));
    assert_eq!(client.works(), before);
    let answer = answer.json();
    let chapter = &answer["chapters"][0];
    assert_eq!(chapter["number"], 2);
    assert!(chapter["begins"].as_str().unwrap().starts_with("storm0 "));
    let candidate = &chapter["candidates"][0];
    assert_eq!(candidate["title"], "Chapter 2: Fog");
    assert!(candidate["begins"].as_str().unwrap().starts_with("fog0 "));
    let key = candidate["key"].as_i64().unwrap();

    for wrong in [
        "chapter=2:999999".to_string(),
        "chapter=1:999999".into(),
        "chapter=9:new".into(),
        "chapter=2".into(),
        format!("chapter=2:new&chapter=2:{key}"),
    ] {
        let answer = client.send(&format!("POST /api/files?{wrong}"), &new);
        assert_eq!(answer.error(), (400, "wrong_decision".into()), "{wrong}");
    }
    assert_eq!(client.works(), before);

    let decided = format!("POST /api/files?chapter=2:{key}");
    let answer = client.send(&decided, &new).json();
    assert_eq!(numbers(&answer["corrected"]), [2]);
    assert_eq!(answer["work"]["chapters"], 2);
    // The same again, as after a lost answer.
    assert_eq!(client.send(&decided, &new).status, 200);

    let third = file(
        "2026-12-03",
        &[(one.0, &one.1), ("Chapter 2: Fog", &text("calm"))],
    );
    let answer = client.send("POST /api/files?chapter=2:new", &third).json();
    assert_eq!(answer["added"].as_array().unwrap().len(), 1);
    assert_eq!(answer["removed"].as_array().unwrap().len(), 1);
    assert_eq!(answer["work"]["chapters"], 3);
    let again = client.send("POST /api/files?chapter=2:new", &third);
    assert_eq!(again.status, 200);
    assert_eq!(again.json()["work"]["chapters"], 3);
}

#[test]
fn a_repeated_decision_makes_no_copy_of_a_short_chapter() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    let long = text("pier");
    let with = |short: &str, day: &str| file(day, &[("Chapter 1", &long), ("Chapter 2", short)]);
    client.send("POST /api/files", &with("<p>Coming soon</p>", "2026-12-01"));
    let new = with("<p>Next week</p>", "2026-12-02");
    let asked = client.send("POST /api/files", &new);
    assert_eq!(asked.error(), (409, "unclear_chapters".into()));
    for _ in 0..3 {
        let answer = client.send("POST /api/files?chapter=2:new", &new);
        assert_eq!(answer.status, 200);
        assert_eq!(answer.json()["work"]["chapters"], 3);
        assert_eq!(answer.json()["work"]["removed_chapters"], 1);
    }
}

#[test]
fn troubles_reach_the_caller() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    let say = |call: &str, body: &str| {
        let answer = client.send(call, body);
        let message = answer.json()["error"]["message"]
            .as_str()
            .unwrap()
            .to_string();
        (answer.error(), message)
    };
    let (error, message) = say("POST /api/files?lang=ru", "no work");
    assert_eq!(error, (422, "unusable_file".into()));
    assert!(message.starts_with("Это не файл работы"), "{message}");
    let (_, message) = say("POST /api/files", "no work");
    assert!(message.starts_with("This is not a work"), "{message}");
    let large = " ".repeat(50 * 1024 * 1024 + 1);
    assert_eq!(say("POST /api/files", &large).0, (413, "too_large".into()));
    assert_eq!(
        say("GET /api/works/ao3/9/book", "").0,
        (404, "no_work".into())
    );
    assert_eq!(
        say("POST /api/works/ao3/9/book", "").0,
        (404, "no_work".into())
    );
    assert_eq!(
        say("GET /api/works/%ff/9/book", "").0,
        (404, "not_found".into())
    );
    assert_eq!(say("GET /api/nothing", "").0, (404, "not_found".into()));
    assert_eq!(say("DELETE /api/works", "").0, (405, "wrong_method".into()));

    // The address is lost for good.
    let lost = r#"<p>Write to <span class="__cf_email__">[email&#160;protected]</span> now</p>"#;
    let damaged = file(
        "2026-12-01",
        &[("Chapter 1", &text("pier")), ("Chapter 2", lost)],
    );
    let answer = client.send("POST /api/files?lang=ru", &damaged).json();
    assert_eq!(numbers(&answer["damaged"]["chapters"]), [2]);
    assert_eq!(answer["damaged"]["details"], false);
    let message = answer["damaged"]["message"].as_str().unwrap();
    assert!(message.starts_with("В файле AO3"), "{message}");

    // A folder refuses to be replaced everywhere, as an open book on Windows.
    let book = folder.0.join("books").join("ao3.123.epub");
    fs::remove_file(&book).unwrap();
    assert_eq!(client.works()[0]["book"]["state"], "missing");
    assert_eq!(
        say("GET /api/works/ao3/123/book", "").0,
        (404, "no_book".into())
    );
    fs::create_dir_all(book.join("in the way")).unwrap();
    let answer = client
        .send("POST /api/works/ao3/123/book?lang=ru", "")
        .json();
    assert_eq!(answer["work"]["book"]["state"], "waiting");
    let message = answer["work"]["book"]["message"].as_str().unwrap();
    assert!(message.starts_with("Новая книга готова"), "{message}");
    // The new one can be downloaded all the same.
    let waiting = client.send("GET /api/works/ao3/123/book", "");
    assert!(bookweave::book::check(&waiting.body).is_ok());
    fs::remove_dir_all(&book).unwrap();
    assert_eq!(client.works()[0]["book"]["state"], "ready");
    assert!(book.is_file());

    // A book from before the last saving.
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let old = fs::File::options().write(true).open(&book).unwrap();
    old.set_modified(long_ago).unwrap();
    assert_eq!(client.works()[0]["book"]["state"], "outdated");
    client.send("POST /api/works/ao3/123/book", "");
    assert_eq!(client.works()[0]["book"]["state"], "ready");
}

#[test]
fn what_is_new_stays_until_the_book_has_arrived() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    let one = text("пирс");
    client.send(
        "POST /api/files",
        &file("2026-12-01", &[("Chapter 1", &one)]),
    );
    let added = |n: usize| {
        let news = client.works()[0]["news"].clone();
        assert_eq!(news["added"].as_array().unwrap().len(), n, "{news}");
    };
    added(1);
    let book = "GET /api/works/ao3/123/book";
    let seen = client.send("HEAD /api/works/ao3/123/book", "");
    let first = client.send(book, "");
    let state = first.header("bookweave-state").unwrap();
    assert_eq!(seen.header("bookweave-state"), Some(state));
    // The server has sent it; only the caller knows whether it arrived.
    added(1);

    // Saved again meanwhile: the downloaded book does not have this.
    let two = file(
        "2026-12-02",
        &[("Chapter 1", &one), ("Chapter 2: <b>", &text("туман"))],
    );
    client.send("POST /api/files", &two);
    let done = |state: &str| {
        let call = format!("POST /api/works/ao3/123/downloaded?state={state}");
        client.send(&call, "")
    };
    assert_eq!(done(state).status, 200);
    added(2);
    assert_eq!(done("x").error(), (400, "bad_request".into()));
    let lost = client.send("POST /api/works/ao3/9/downloaded?state=1", "");
    assert_eq!(lost.error(), (404, "no_work".into()));

    // An outdated book has no state.
    let path = folder.0.join("books").join("ao3.123.epub");
    let old = fs::File::options().write(true).open(&path).unwrap();
    old.set_modified(std::time::UNIX_EPOCH).unwrap();
    drop(old);
    assert_eq!(client.send(book, "").header("bookweave-state"), None);
    client.send("POST /api/works/ao3/123/book", "");
    let second = client.send(book, "");
    let answer = done(second.header("bookweave-state").unwrap()).json();
    assert_eq!(answer["work"]["news"]["added"], json!([]));
    added(0);
}

#[test]
fn the_page_comes_from_the_program_and_runs_nothing_else() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    let host = client.host.as_str();
    for (path, kind) in [
        ("/", "text/html"),
        ("/app.css", "text/css"),
        ("/app.js", "text/javascript"),
        ("/help.js", "text/javascript"),
        ("/help-texts.js", "text/javascript"),
        ("/questions.js", "text/javascript"),
        ("/texts.js", "text/javascript"),
        ("/icon.svg", "image/svg+xml"),
    ] {
        let answer = client.send(&format!("GET {path}"), "");
        assert_eq!(answer.status, 200, "{path}");
        assert!(answer.header("content-type").unwrap().starts_with(kind));
        let policy = answer.header("content-security-policy").unwrap();
        assert!(policy.starts_with("default-src 'none'"), "{policy}");
        assert!(!policy.contains("unsafe"), "{policy}");
        assert_eq!(policy.contains("script-src 'self'"), path == "/");
        let refused = send(host, &format!("GET {path}"), &[("Host", host)], b"");
        assert_eq!(refused.error(), (401, "no_access".into()));
    }
    // An old address in a browser: words, not JSON.
    let headers = [("Host", host), ("Accept", "text/html,*/*;q=0.8")];
    let opened = send(host, "GET /?token=0&lang=ru", &headers, b"");
    assert_eq!(opened.status, 401);
    assert_eq!(
        opened.header("content-type"),
        Some("text/plain; charset=utf-8")
    );
    let words = String::from_utf8(opened.body).unwrap();
    assert!(words.starts_with("Нет доступа. Откройте адрес"), "{words}");
    // Here an address was printed, and the page may name it.
    let page = String::from_utf8(client.send("GET /", "").body).unwrap();
    assert!(page.contains("<html data-address "));
}

#[test]
fn the_window_has_the_program_save_a_book_and_show_it() {
    let (folder, downloads) = (Folder::new(), Folder::new());
    fs::create_dir(&downloads.0).unwrap();
    let (sender, wishes) = channel();
    let act = move |wish| sender.send(wish).unwrap();
    let desktop = Desktop::new(Some(downloads.0.clone()), act, || Allowed::Unasked);
    let client = Client::with(&folder.0, |server| server.with(desktop));
    let address = format!("http://{}/?token={}", client.host, client.token);
    assert!(show(&address));
    assert_eq!(wishes.try_recv(), Ok(Wish::Window));

    // No address was shown, so none is named.
    let host = client.host.as_str();
    let headers = [("Host", host), ("Accept", "text/html")];
    let old = send(host, "GET /?token=0&lang=ru", &headers, b"");
    let words = String::from_utf8(old.body).unwrap();
    assert!(words.contains("откройте BookWeave ещё раз"), "{words}");
    let page = String::from_utf8(client.send("GET /", "").body).unwrap();
    assert!(!page.contains("data-address"));

    let save = "POST /api/works/ao3/123/save";
    let reveal = "POST /api/works/ao3/123/show";
    assert_eq!(client.send(save, "").error(), (404, "no_work".into()));
    let one = file("2026-12-01", &[("Chapter 1", &text("пирс"))]);
    client.send("POST /api/files", &one);
    assert_eq!(client.send(reveal, "").error(), (404, "no_file".into()));
    assert_eq!(client.works()[0]["file"], json!(null));
    let answer = client.send(save, "");
    assert_eq!(answer.status, 200);
    assert_eq!(client.works()[0]["news"]["added"], json!([]));
    assert_eq!(client.works()[0]["file"], "there");
    assert_eq!(client.send(reveal, "").status, 200);
    let Ok(Wish::Show(path)) = wishes.try_recv() else {
        panic!("nothing is shown");
    };
    assert_eq!(path.parent(), Some(downloads.0.as_path()));
    let book = client.send("GET /api/works/ao3/123/book", "");
    assert_eq!(fs::read(&path).unwrap(), book.body);

    // An outdated book lacks the news, so they stay.
    let two = file(
        "2026-12-02",
        &[("Chapter 1", &text("пирс")), ("Chapter 2", &text("туман"))],
    );
    client.send("POST /api/files", &two);
    let built = folder.0.join("books").join("ao3.123.epub");
    let old = fs::File::options().write(true).open(built).unwrap();
    old.set_modified(UNIX_EPOCH).unwrap();
    drop(old);
    assert_eq!(client.send(save, "").status, 200);
    let news = client.works()[0]["news"].clone();
    assert_eq!(numbers(&news["added"]), [2]);
    assert_eq!(fs::read_dir(&downloads.0).unwrap().count(), 2);

    for entry in fs::read_dir(&downloads.0).unwrap() {
        fs::remove_file(entry.unwrap().path()).unwrap();
    }
    assert_eq!(client.send(reveal, "").error(), (404, "no_file".into()));
    assert_eq!(client.works()[0]["file"], "gone");
    fs::remove_dir(&downloads.0).unwrap();
    assert_eq!(client.send(save, "").error(), (500, "not_saved".into()));
    assert!(wishes.try_recv().is_err());
}

#[test]
fn a_file_saved_before_a_restart_is_shown() {
    let (folder, downloads) = (Folder::new(), Folder::new());
    fs::create_dir(&downloads.0).unwrap();
    let path = downloads.0.join("Лампа.epub");
    fs::write(&path, b"1").unwrap();
    let mut library = Library::open(&folder.0).unwrap();
    let work = Work {
        site: "ao3".into(),
        id: "123".into(),
        link: "https://archiveofourown.org/works/123".into(),
        title: "Лампа".into(),
        chapters: vec![Chapter {
            site_id: Some("1".into()),
            title: "1".into(),
            body: text("пирс"),
            ..Chapter::default()
        }],
        ..Work::default()
    };
    library.save(&work, UNIX_EPOCH).unwrap();
    library.keep_saved_file("ao3", "123", &path).unwrap();
    drop(library);

    let (sender, wishes) = channel();
    let act = move |wish| sender.send(wish).unwrap();
    let desktop = Desktop::new(Some(downloads.0.clone()), act, || Allowed::Impossible);
    let client = Client::with(&folder.0, |server| server.with(desktop));
    assert_eq!(client.works()[0]["file"], "there");
    let reveal = "POST /api/works/ao3/123/show";
    assert_eq!(client.send(reveal, "").status, 200);
    assert_eq!(wishes.try_recv(), Ok(Wish::Show(path.clone())));
    // A folder in its place is not the file.
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    assert_eq!(client.works()[0]["file"], "gone");
    assert_eq!(client.send(reveal, "").error(), (404, "no_file".into()));
    assert!(wishes.try_recv().is_err());
}

#[test]
fn without_a_window_nothing_is_saved_or_shown() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    let one = file("2026-12-01", &[("Chapter 1", &text("пирс"))]);
    client.send("POST /api/files", &one);
    for call in ["window", "works/ao3/123/save", "works/ao3/123/show"] {
        let answer = client.send(&format!("POST /api/{call}"), "");
        assert_eq!(answer.error(), (404, "no_window".into()));
    }
    let address = format!("http://{}/?token={}", client.host, client.token);
    assert!(!show(&address));
    // Nor does it look for a newer version, as nobody could start it again.
    let answer = client.send("GET /api/update", "");
    assert_eq!(answer.json(), json!({ "state": "none" }));
    for method in ["POST", "DELETE"] {
        let answer = client.send(&format!("{method} /api/update"), "");
        assert_eq!(answer.error(), (404, "no_window".into()));
    }
}

/// An older BookWeave ends while the new one starts already.
#[test]
fn a_start_waits_for_the_folder() {
    let folder = Folder::new();
    let library = Library::open(&folder.0).unwrap();
    let before = std::time::Instant::now();
    let ending = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(400));
        drop(library);
    });
    assert!(matches!(start(&folder.0, 0), Ok(Start::Ready(_))));
    assert!(before.elapsed() >= Duration::from_millis(300));
    ending.join().unwrap();
}

#[test]
fn only_the_own_pages_and_programs_with_the_token_may_call() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    let host = client.host.as_str();
    assert!(host.starts_with("127.0.0.1:"));
    let port = host.split_once(':').unwrap().1;

    // The printed address leaves a cookie and takes the token out of sight.
    let opened = send(
        host,
        &format!("GET /?token={}", client.token),
        &[("Host", host), ("Sec-Fetch-Site", "none")],
        b"",
    );
    assert_eq!((opened.status, opened.header("location")), (303, Some("/")));
    let set = opened.header("set-cookie").unwrap();
    assert!(
        set.ends_with("; Path=/; HttpOnly; SameSite=Strict"),
        "{set}"
    );
    let cookie = set.split(';').next().unwrap();
    let with_cookie = [("Host", host), ("Cookie", cookie)];
    assert_eq!(send(host, "GET /", &with_cookie, b"").status, 200);

    let own = format!("http://{host}");
    let bearer = format!("Bearer {}", client.token);
    let other_port = "http://127.0.0.1:1";
    let work = file("2026-12-01", &[("Chapter 1", &text("pier"))]);
    for (call, body) in [
        ("GET /api/works", ""),
        ("POST /api/files", work.as_str()),
        ("POST /api/window", ""),
        ("POST /api/works/ao3/123/save", ""),
    ] {
        let status = |headers: &[(&str, &str)]| send(host, call, headers, body.as_bytes()).status;
        // Without the token, or with a wrong one.
        assert_eq!(status(&[("Host", host)]), 401);
        assert_eq!(
            status(&[("Host", host), ("Authorization", "Bearer 0")]),
            401
        );
        assert_eq!(status(&[("Host", host), ("Cookie", "bookweave=0")]), 401);
        // With the token, but not from here.
        for foreign in [
            ("Origin", "https://site.example"),
            ("Origin", "null"),
            ("Origin", other_port),
            ("Origin", &format!("https://{host}")),
            ("Sec-Fetch-Site", "cross-site"),
            ("Sec-Fetch-Site", "same-site"),
        ] {
            assert_eq!(status(&[with_cookie[0], with_cookie[1], foreign]), 403);
            let program = ("Authorization", bearer.as_str());
            assert_eq!(status(&[with_cookie[0], program, foreign]), 403);
        }
        for name in [
            "site.example",
            &format!("site.example:{port}"),
            &format!("localhost:{port}"),
        ] {
            assert_eq!(status(&[("Host", name), ("Cookie", cookie)]), 403);
        }
        assert_eq!(status(&[("Cookie", cookie)]), 403);
        assert_eq!(
            status(&[("Host", host), ("Host", host), ("Cookie", cookie)]),
            400
        );
    }
    // A program that was sent the cookie cannot use it as the token.
    let stolen = format!("Bearer {}", cookie.split_once('=').unwrap().1);
    let stolen = [("Host", host), ("Authorization", stolen.as_str())];
    assert_eq!(send(host, "GET /api/works", &stolen, b"").status, 401);
    // The token in the address opens nothing but "/".
    let in_address = format!("GET /api/works?token={}", client.token);
    assert_eq!(send(host, &in_address, &[("Host", host)], b"").status, 401);
    // Nothing got through.
    assert_eq!(client.works(), json!([]));

    // A change with the cookie needs our origin.
    let call = "POST /api/files";
    assert_eq!(send(host, call, &with_cookie, work.as_bytes()).status, 403);
    let page = [
        with_cookie[0],
        with_cookie[1],
        ("Origin", &own),
        ("Sec-Fetch-Site", "same-origin"),
    ];
    let answer = send(host, call, &page, work.as_bytes());
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("access-control-allow-origin"), None);
    assert_eq!(answer.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(answer.header("cache-control"), Some("no-store"));
}

#[test]
fn a_removed_work_is_gone_and_can_be_added_again() {
    let folder = Folder::new();
    let client = Client::new(&folder.0);
    let chapters = [("Chapter 1", text("пирс")), ("Chapter 2", text("туман"))];
    let chapters = chapters.each_ref().map(|(title, text)| (*title, &**text));
    let whole = file("2026-12-05", &chapters);
    client.send("POST /api/files", &whole);
    let other = whole.replace("/works/123", "/works/124");
    assert_eq!(client.send("POST /api/files", &other).status, 200);
    assert_eq!(client.works().as_array().unwrap().len(), 2);

    let answer = client.send("DELETE /api/works/ao3/123", "");
    assert_eq!(
        (answer.status, answer.json()),
        (200, json!({ "removed": true }))
    );
    let left = client.works();
    assert_eq!(left.as_array().unwrap().len(), 1);
    assert_eq!(left[0]["id"], "124");
    assert!(!folder.0.join("books/ao3.123.epub").exists());
    assert!(folder.0.join("books/ao3.124.epub").exists());
    for call in [
        "DELETE /api/works/ao3/123",
        "GET /api/works/ao3/123/book",
        "POST /api/works/ao3/123/book",
        "POST /api/works/ao3/123/load",
        "POST /api/works/ao3/123/downloaded?state=1",
    ] {
        assert_eq!(
            client.send(call, "").error(),
            (404, "no_work".into()),
            "{call}"
        );
    }

    // An older file than the one before: there is nothing to compare it with.
    let older = file("2026-12-01", &chapters[..1]);
    let answer = client.send("POST /api/files", &older).json();
    assert_eq!(answer["new_work"], true);
    assert_eq!(answer["work"]["chapters"], 1);
}
