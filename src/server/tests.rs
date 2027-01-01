//! The calls about works on their sites, over a real connection to this
//! computer, with an invented site (`src/follow/tests/world.rs`). Nothing here
//! can reach a real one: its queue has another transport.

mod by_hand;
mod covers;
mod scenes;

use super::*;
use crate::follow::tests::world::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::SystemTime;

/// The server of a test, and its token.
struct Client {
    host: String,
    token: String,
    cookie: String,
}

impl Client {
    fn new(t: &Test) -> Self {
        let (library, follower) = t.parts();
        Self::of(open(&t.folder, 0, library, follower).unwrap())
    }
    fn of(server: Server) -> Self {
        let shared = server.shared.clone();
        std::thread::spawn(move || server.run());
        Self {
            host: shared.host.clone(),
            token: shared.token.clone(),
            cookie: shared.cookie.clone(),
        }
    }
    /// Exactly these headers.
    fn raw(&self, call: &str, headers: &str, body: &str) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.host).unwrap();
        let length = body.len();
        let head = format!("{call} HTTP/1.1\r\nConnection: close\r\nContent-Length: {length}\r\n{headers}\r\n{body}");
        stream.write_all(head.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let status = head[9..12].parse().unwrap();
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }
    fn send(&self, call: &str, body: &str) -> (u16, Value) {
        let (host, token) = (&self.host, &self.token);
        let headers = format!("Host: {host}\r\nAuthorization: Bearer {token}\r\n");
        self.raw(call, &headers, body)
    }
    fn list(&self) -> Value {
        self.send("GET /api/works", "").1
    }
    /// "follow" of the first saved work.
    fn follow(&self) -> Value {
        self.list()["works"][0]["follow"].clone()
    }
}

fn two() -> There {
    There::new(&[(11, "Pier", "pier"), (12, "Fog", "fog")])
}
const LINK: &str = "https://archiveofourown.org/works/1/chapters/12?view_adult=true#top";
const WHOLE: &str = "/works/1?view_full_work=true";

#[test]
fn a_work_is_added_by_its_link_and_updated() {
    let mut t = Test::new();
    t.put("1", two());
    let client = Client::new(&t);
    assert_eq!(
        client.list(),
        json!({ "works": [], "links": [], "site": { "state": "free" }, "loads_adult": false })
    );
    let (status, answer) = client.send("POST /api/links", LINK);
    assert_eq!((status, &answer["known"]), (202, &json!(false)));
    assert_eq!(
        (&answer["site"], &answer["id"]),
        (&json!("ao3"), &json!("1"))
    );
    assert_eq!(client.send("POST /api/links", LINK).1["known"], true);
    let list = client.list();
    assert_eq!(list["works"], json!([]));
    assert_eq!(list["links"][0]["id"], "1");
    assert_eq!(list["links"][0]["follow"]["wanted"], "load");

    t.run(HOUR);
    // The link itself was not opened.
    assert_eq!(t.paths(), [WHOLE]);
    let list = client.list();
    assert_eq!(list["links"], json!([]));
    assert_eq!(list["works"][0]["title"], "Lamp 1");
    let follow = client.follow();
    assert_eq!(
        (&follow["followed"], &follow["wanted"]),
        (&json!(true), &json!(null))
    );

    // A new chapter is seen, and in the book only after loading.
    t.change("1", |w| w.chapters.push((13, "", text("storm"))));
    t.forget();
    let (status, answer) = client.send("POST /api/works/ao3/1/check", "");
    assert_eq!(
        (status, &answer["follow"]["wanted"]),
        (202, &json!("check"))
    );
    t.run(HOUR);
    assert_eq!(t.paths(), ["/works/1/chapters/12"]);
    let list = client.list();
    assert_eq!(list["works"][0]["chapters"], 2);
    assert_eq!(list["works"][0]["follow"]["found"]["new"], 1);
    assert_eq!(client.send("POST /api/works/ao3/1/load", "").0, 202);
    t.run(HOUR);
    assert_eq!(t.paths()[1..], [WHOLE]);
    let list = client.list();
    assert_eq!(list["works"][0]["chapters"], 3);
    assert_eq!(list["works"][0]["follow"]["found"]["new"], 0);

    let (status, answer) = client.send("DELETE /api/works/ao3/1/follow", "");
    assert_eq!(
        (status, &answer["follow"]["followed"]),
        (202, &json!(false))
    );
    t.forget();
    t.run(3 * DAY);
    assert_eq!(t.paths(), [""; 0]);
    assert_eq!(client.list()["works"][0]["chapters"], 3);
    assert_eq!(client.send("POST /api/works/ao3/1/follow", "").0, 202);
    assert_eq!(client.follow()["followed"], true);
}

#[test]
fn a_link_that_is_no_work_changes_nothing() {
    let mut t = Test::new();
    let client = Client::new(&t);
    for link in [
        "",
        "lamp",
        "https://site.example/works/1",
        "https://ao3.org/series/1",
        "\u{0}",
    ] {
        let (status, answer) = client.send("POST /api/links?lang=ru", link);
        assert_eq!(
            (status, &answer["error"]["code"]),
            (422, &json!("unusable_link")),
            "{link}"
        );
    }
    let long = format!("https://ao3.org/works/1?{}", "a".repeat(5000));
    assert_eq!(client.send("POST /api/links", &long).0, 413);
    for call in [
        "POST /api/works/ao3/1/load",
        "POST /api/works/ao3/1/follow",
        "DELETE /api/works/ao3/1/follow",
        "POST /api/works/other/1/check",
    ] {
        let (status, answer) = client.send(call, "");
        assert_eq!(
            (status, &answer["error"]["code"]),
            (404, &json!("no_work")),
            "{call}"
        );
    }
    t.run(DAY);
    assert_eq!(t.paths(), [""; 0]);
    assert_eq!(client.list()["links"], json!([]));
}

#[test]
fn the_state_of_the_site_is_one_line() {
    let mut t = Test::with(two());
    let client = Client::new(&t);
    t.first(busy());
    client.send("POST /api/works/ao3/1/load", "");
    t.run(MIN);
    let site = client.list()["site"].clone();
    assert_eq!(site["state"], "busy");
    assert!(site["until"].is_string() && site["message"].is_string());
    let follow = client.follow();
    assert_eq!(follow["wanted"], "load");
    assert!(follow.get("problem").is_none());
    t.run(HOUR);
    assert_eq!(client.list()["site"], json!({ "state": "free" }));

    // Without a connection: a problem of the site until something arrives.
    t.first(no_connection());
    client.send("POST /api/works/ao3/1/load", "");
    t.run(2 * MIN);
    let site = client.list()["site"].clone();
    assert_eq!(site["state"], "free");
    let follow = client.follow();
    assert_eq!(site["message"], follow["problem"]["message"]);
    assert_eq!(follow["problem"]["of_the_site"], true);
    assert!(follow["next"].is_string());
    // Nobody waits any more: nothing to tell.
    client.send("DELETE /api/works/ao3/1/follow", "");
    assert_eq!(client.list()["site"], json!({ "state": "free" }));
    assert!(client.follow().get("problem").is_none());
    t.first(no_connection());
    client.send("POST /api/works/ao3/1/load", "");
    t.run(2 * MIN);
    assert!(client.list()["site"]["message"].is_string());
    t.put("2", two());
    client.send("POST /api/links", "ao3.org/works/2");
    t.run(3 * MIN);
    assert_eq!(client.list()["works"].as_array().unwrap().len(), 2);
    assert_eq!(client.follow()["problem"]["code"], "no_connection");
    assert_eq!(client.list()["site"], json!({ "state": "free" }));
}

#[test]
fn works_for_adults_wait_for_the_setting() {
    let mut t = Test::new();
    t.put(
        "1",
        There {
            adult: true,
            ..two()
        },
    );
    let client = Client::new(&t);
    assert_eq!(
        client.send("GET /api/settings", "").1,
        json!({ "loads_adult": false, "notifications": null, "pictures": true })
    );
    client.send("POST /api/links", LINK);
    t.run(HOUR);
    let list = client.list();
    assert_eq!(list["links"][0]["follow"]["problem"]["code"], "adult");
    assert_eq!(client.send("POST /api/settings", "").0, 400);
    assert_eq!(client.send("POST /api/settings?adult=1", "").0, 400);
    assert_eq!(client.list()["loads_adult"], false);
    t.run(DAY);
    assert_eq!(t.paths(), [WHOLE]);

    let (status, answer) = client.send("POST /api/settings?adult=yes", "");
    assert_eq!(
        (status, answer),
        (
            200,
            json!({ "loads_adult": true, "notifications": null, "pictures": true })
        )
    );
    t.run(HOUR);
    let list = client.list();
    assert_eq!(
        (&list["loads_adult"], &list["links"]),
        (&json!(true), &json!([]))
    );
    client.send("POST /api/settings?adult=no", "");
    assert_eq!(client.list()["loads_adult"], false);

    // A saved work asks again, and the user allows it there: one request.
    client.send("POST /api/works/ao3/1/load", "");
    t.run(HOUR);
    assert_eq!(client.follow()["problem"]["code"], "adult");
    t.forget();
    let wrong = client.send("POST /api/settings?adult=yes&load=ao3/9", "");
    assert_eq!(wrong.0, 404);
    assert_eq!(client.list()["loads_adult"], false);
    client.send("POST /api/settings?adult=yes&load=ao3/1", "");
    assert_eq!(client.follow()["wanted"], "load");
    t.run(HOUR);
    assert_eq!(t.paths(), [format!("{WHOLE}&view_adult=true")]);
}

#[test]
fn unclear_chapters_of_a_loaded_work_are_answered() {
    let mut t = Test::new();
    t.put(
        "1",
        There::new(&[(11, "Pier", "pier"), (12, "Fog", "storm")]),
    );
    t.save_file("1", &[("Pier", "pier"), ("Fog", "fog")]);
    let client = Client::new(&t);
    assert_eq!(
        client.follow(),
        json!({ "followed": false, "wanted": null, "question": false })
    );
    let path = "/api/works/ao3/1/question";
    assert_eq!(
        client.send(&format!("GET {path}"), "").1["error"]["code"],
        "no_question"
    );
    client.send("POST /api/works/ao3/1/load", "");
    t.run(HOUR);
    assert_eq!(client.follow()["question"], true);
    let (status, question) = client.send(&format!("GET {path}"), "");
    assert_eq!(
        (status, &question["chapters"][0]["number"]),
        (200, &json!(2))
    );
    let key = &question["chapters"][0]["candidates"][0]["key"];

    let (status, answer) = client.send(&format!("POST {path}"), "");
    assert_eq!(
        (status, &answer["error"]["code"]),
        (409, &json!("unclear_chapters"))
    );
    assert_eq!(answer["chapters"], question["chapters"]);
    let (status, answer) = client.send(&format!("POST {path}?chapter=2:999"), "");
    assert_eq!(
        (status, &answer["error"]["code"]),
        (400, &json!("wrong_decision"))
    );
    let (status, answer) = client.send(&format!("POST {path}?chapter=2:{key}"), "");
    assert_eq!(
        (status, &answer["follow"]["question"]),
        (200, &json!(false))
    );
    assert_eq!(client.list()["works"][0]["chapters"], 2);
}

/// `tests/server.rs` has the same for the calls that ask no site.
#[test]
fn only_the_own_page_and_programs_with_the_token_give_orders() {
    let mut t = Test::with(two());
    let client = Client::new(&t);
    let host = &client.host;
    let port = host.split_once(':').unwrap().1;
    let cookie = format!("Cookie: bookweave-{port}={}\r\n", client.cookie);
    let own = format!("Host: {host}\r\n");
    for call in [
        "POST /api/links",
        "POST /api/settings?adult=yes",
        "POST /api/works/ao3/1/load",
        "POST /api/works/ao3/1/check",
        "POST /api/works/ao3/1/question",
        "POST /api/works/ao3/1/follow",
        "DELETE /api/works/ao3/1/follow",
    ] {
        let status = |headers: String| client.raw(call, &headers, "ao3.org/works/7").0;
        assert_eq!(status(own.clone()), 401, "{call}");
        // The cookie alone: a change needs our origin.
        assert_eq!(status(format!("{own}{cookie}")), 403, "{call}");
        for foreign in ["https://site.example", "null", "http://127.0.0.1:1"] {
            let origin = format!("Origin: {foreign}\r\n");
            assert_eq!(status(format!("{own}{cookie}{origin}")), 403, "{call}");
        }
        let other = format!("Host: site.example\r\n{cookie}Origin: http://{host}\r\n");
        assert_eq!(status(other), 403, "{call}");
    }
    t.run(HOUR);
    assert_eq!(t.paths(), [""; 0]);
    let list = client.list();
    assert_eq!(
        (&list["loads_adult"], &list["links"]),
        (&json!(false), &json!([]))
    );
    assert_eq!(list["works"][0]["follow"]["followed"], true);
    let page = format!("{own}{cookie}Origin: http://{host}\r\n");
    assert_eq!(client.raw("POST /api/works/ao3/1/load", &page, "").0, 202);
}

#[test]
fn notifications_are_a_choice_of_the_user() {
    let mut t = Test::new();
    t.put("1", two());
    let (library, follower) = t.parts();
    let server = open(&t.folder, 0, library, follower).unwrap();
    let (sender, wishes) = std::sync::mpsc::channel();
    let act = move |wish| sender.send(wish).unwrap();
    let server = server.with(Desktop::new(None, act, || Allowed::No));
    let choices = server.choices();
    let client = Client::of(server);
    assert!(choices.notifies() && !choices.follows());
    assert_eq!(choices.language(), None);
    let settings = client.send("GET /api/settings", "").1;
    let want = json!({ "on": true, "system": "denied" });
    assert_eq!(settings["notifications"], want);

    for wrong in ["notifications=1", "language=de", "notifications=no&adult=1"] {
        let call = format!("POST /api/settings?{wrong}");
        assert_eq!(client.send(&call, "").0, 400, "{wrong}");
    }
    assert!(choices.notifies() && wishes.try_recv().is_err());
    // The language of the page alone is no choice about notifications.
    client.send("POST /api/settings?language=ru", "");
    assert_eq!(choices.language(), Some(Lang::Ru));
    assert!(wishes.try_recv().is_err());
    let settings = client.send("POST /api/settings?notifications=no", "").1;
    assert_eq!(settings["notifications"]["on"], false);
    assert_eq!(settings["loads_adult"], false);
    assert_eq!(wishes.try_recv(), Ok(Wish::Notify(false)));
    assert!(!choices.notifies());
    client.send("POST /api/notifications/settings", "");
    assert_eq!(wishes.try_recv(), Ok(Wish::NotificationSettings));

    // What a check finds reaches the program, whatever was chosen.
    client.send("POST /api/links", LINK);
    t.run(HOUR);
    assert!(choices.follows());
    assert!(wishes.try_recv().is_err());
    t.change("1", |w| w.chapters.push((13, "", text("storm"))));
    t.run(DAY);
    let Ok(Wish::News(fresh)) = wishes.try_recv() else {
        panic!("no news");
    };
    assert_eq!((fresh.title.as_str(), fresh.new), ("Lamp 1", 1));
}
