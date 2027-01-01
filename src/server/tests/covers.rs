//! The author's pictures as covers, over the API.

use super::scenes::{element, Scenes};
use super::*;
use crate::pictures::loader::{step, Next};
use std::sync::Arc;

fn picture(client: &Client, path: &str) -> (String, Vec<u8>) {
    let mut stream = TcpStream::connect(&client.host).unwrap();
    let (host, token) = (&client.host, &client.token);
    let head = format!("GET /api/works/ao3/1/covers/{path} HTTP/1.1\r\nConnection: close\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\n\r\n");
    stream.write_all(head.as_bytes()).unwrap();
    let mut answer = vec![];
    stream.read_to_end(&mut answer).unwrap();
    let end = answer.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&answer[..end]).to_lowercase();
    (head, answer[end + 4..].to_vec())
}

#[test]
fn the_reader_chooses_a_cover() {
    let mut there = two();
    there.chapters[0].2.insert_str(0, &element("640x360-dusk"));
    let mut t = Test::with(there);
    let client = Client::new(&t);
    let cover = || client.list()["works"][0]["cover"].clone();
    let expected = |offer: Value, loading: bool, changed: bool| json!({ "offer": offer, "loading": loading, "changed": changed });
    // The book is there before the picture.
    assert_eq!(client.list()["works"][0]["book"]["state"], "ready");
    assert_eq!(cover(), expected(Value::Null, true, false));
    let library = Arc::downgrade(&t.parts().0);
    assert_eq!(step(&library, &Scenes, SystemTime::now()), Next::Pause);
    assert_eq!(cover(), expected("ask".into(), false, false));

    let (status, list) = client.send("GET /api/works/ao3/1/covers", "");
    assert_eq!((status, &list["chosen"]), (200, &Value::Null));
    assert_eq!(list["pictures"][0]["about"], "Cover");
    assert_eq!(list["pictures"][0]["new"], true);
    let key = list["pictures"][0]["key"].to_string();

    // Asked once; the mark stays until the reader has seen the picture.
    assert_eq!(client.send("POST /api/covers/asked", "").0, 200);
    assert_eq!(cover()["offer"], "new");
    assert_eq!(client.send("POST /api/works/ao3/1/covers/seen", "").0, 200);
    assert_eq!(cover()["offer"], "new");
    let seen = format!("POST /api/works/ao3/1/covers/seen?cover={key}&cover=999");
    assert_eq!(client.send(&seen, "").0, 200);
    assert_eq!(cover(), expected("there".into(), false, false));

    let (head, drawn) = picture(&client, "drawn");
    assert!(head.contains("image/png"), "{head}");
    let (head, chosen) = picture(&client, &key);
    assert!(head.contains("image/jpeg"), "{head}");
    assert!(head.contains("default-src 'none'"), "{head}");
    for (path, status) in [("999", 404), ("../x", 404), ("x", 404)] {
        assert_eq!(
            client
                .send(&format!("GET /api/works/ao3/1/covers/{path}"), "")
                .0,
            status
        );
    }
    assert_eq!(client.send("GET /api/works/ao3/2/covers", "").0, 404);
    assert_eq!(client.send("POST /api/works/ao3/1/covers", "").0, 404);

    let book = |t: &Test| {
        let library = t.library();
        let listed = library.listed_work("ao3", "1").unwrap().unwrap();
        library.read_book(&listed).unwrap().unwrap().1
    };
    let holds = |book: &[u8], cover: &[u8]| book.windows(cover.len()).any(|w| w == cover);
    // Already in the book: nothing is built.
    let before = book(&t);
    let choose =
        |name: &str| client.send(&format!("POST /api/works/ao3/1/covers?cover={name}"), "");
    assert_eq!(choose("drawn").0, 200);
    assert_eq!(cover()["changed"], false);
    assert_eq!(book(&t), before);

    let (status, answer) = choose(&key);
    assert_eq!(status, 200);
    assert_eq!(answer["work"]["book"]["state"], "ready");
    assert_eq!(cover(), expected("there".into(), false, true));
    // Exactly as it was shown.
    assert!(holds(&book(&t), &chosen));

    // It stays after an update. What the author adds later is only marked.
    t.change("1", |w| {
        let second = element("400x600-sea");
        w.chapters[0].2 = second + &text("pier");
    });
    t.load("1");
    t.run(HOUR);
    assert!(holds(&book(&t), &chosen));
    assert_eq!(step(&library, &Scenes, SystemTime::now()), Next::Pause);
    assert_eq!(cover()["offer"], "new");
    assert_eq!(choose("drawn").0, 200);
    assert!(!holds(&book(&t), &chosen));
    assert_eq!(picture(&client, "drawn").1, drawn);
    // The first one stands no more in the work and is not the cover either.
    let list = client.send("GET /api/works/ao3/1/covers", "").1;
    assert_eq!(list["pictures"].as_array().unwrap().len(), 1);
}

/// Pictures of the text are no news, and the reader can do without them.
#[test]
fn pictures_of_the_text() {
    let mut there = two();
    there.chapters[1].2.push_str(&element("640x360-dusk"));
    let t = Test::with(there);
    let client = Client::new(&t);
    let pictures = || client.list()["works"][0]["pictures"].clone();
    let expected = |loading: bool, changed: bool| json!({ "loading": loading, "missing": 0, "left_out": 0, "changed": changed });
    assert_eq!(pictures(), expected(true, false));
    assert_eq!(client.send("POST /api/settings?pictures=x", "").0, 400);
    let (status, answer) = client.send("POST /api/settings?pictures=no", "");
    assert_eq!((status, &answer["pictures"]), (200, &json!(false)));
    assert_eq!(pictures(), expected(false, false));
    let library = Arc::downgrade(&t.parts().0);
    let step = || step(&library, &Scenes, SystemTime::now());
    assert!(matches!(step(), Next::Wait(_)));
    client.send("POST /api/settings?pictures=yes", "");
    assert_eq!((step(), step()), (Next::Pause, Next::Go));
    let work = client.list()["works"][0].clone();
    assert_eq!(work["pictures"], expected(false, true));
    assert_eq!(work["book"]["state"], "ready");
    assert_eq!(work["news"]["corrected"], json!([]));
    assert_eq!(work["cover"]["changed"], false);
}
