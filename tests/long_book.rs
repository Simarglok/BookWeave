//! A long work from outside the crate, as the other parts of BookWeave use it.

use bookweave::book::{build, check, Lang, Options};
use bookweave::work::{Chapter, Work};
use std::time::{Instant, SystemTime};

#[test]
fn three_hundred_chapters() {
    let paragraph = |c: usize, p: usize| {
        let words = [
            "лампа",
            "tide",
            "берег",
            "stone",
            "вечер",
            "<i>rope</i>",
            "тихо",
            "&mdash;",
        ];
        let text: Vec<String> = (0..60)
            .map(|w| format!("{}{}", words[(c * 7 + p * 3 + w * w) % 8], (c + p + w) % 13))
            .collect();
        format!("<p>{}.</p>\n", text.join(" "))
    };
    let work = Work {
        site: "example".into(),
        id: "300".into(),
        link: "https://site.example/works/300".into(),
        title: "A long one".into(),
        chapters: (1..=300)
            .map(|c| Chapter {
                site_id: Some((1000 + c).to_string()),
                title: format!("Chapter {c}"),
                body: (0..50).map(|p| paragraph(c, p)).collect(),
                ..Chapter::default()
            })
            .collect(),
        ..Work::default()
    };
    let source: usize = work.chapters.iter().map(|c| c.body.len()).sum();
    let options = Options {
        lang: Lang::Ru,
        modified: SystemTime::now(),
        cover: None,
        illustrations: &[],
    };
    let start = Instant::now();
    let book = build(&work, &options).unwrap();
    let time = start.elapsed();
    println!(
        "{source} bytes of HTML, {} bytes of EPUB, {time:?}",
        book.len()
    );
    assert_eq!(check(&book).unwrap().toc.len(), 301);
    // Generous, for a debug build on a busy machine.
    assert!(time.as_secs() < 60, "{time:?}");
}
