//! Temporary, for issue 57: writes invented books for the trial with Calibre.
//! `cargo run --example calibre_trial -- FOLDER COVER.png`

use bookweave::book::{build, Lang, Options};
use bookweave::work::{Chapter, Series, Status, Work};
use std::time::{Duration, SystemTime};

fn work(id: &str, title: &str, author: &str, chapters: usize) -> Work {
    let chapter = |n: usize| Chapter {
        site_id: Some(format!("{}", 100 + n)),
        title: format!("Глава {n}. Выдумка"),
        body: format!("<p>Выдуманный текст главы {n}.</p>").repeat(200),
        ..Chapter::default()
    };
    Work {
        site: "ao3".into(),
        id: id.into(),
        link: format!("https://archiveofourown.org/works/{id}"),
        title: title.into(),
        authors: vec![author.into()],
        language: "ru".into(),
        summary: "<p>Краткое описание.</p>".into(),
        fandoms: vec!["Выдуманная гавань".into()],
        tags: vec!["Море".into()],
        rating: "General Audiences".into(),
        series: vec![Series {
            title: "Огни гавани".into(),
            number: Some(2),
            link: String::new(),
        }],
        status: Status::InProgress,
        published: "2026-01-31".into(),
        updated: "2026-12-27".into(),
        chapters: (1..=chapters).map(chapter).collect(),
        ..Work::default()
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let folder = std::path::PathBuf::from(args.next().ok_or("name the folder")?);
    let cover = std::fs::read(args.next().ok_or("name the cover")?)?;
    let books = [
        ("a3", work("1", "Лампа и прилив", "Выдуманный Автор", 3)),
        ("a4", work("1", "Лампа и прилив", "Выдуманный Автор", 4)),
        ("a5", work("1", "Лампа и прилив", "Выдуманный Автор", 5)),
        ("b1", work("2", "-x \"кавычки\" <f:/etc/hosts> & |", "Выдуманный Автор", 1)),
        ("c1", work("3", "Книга без обложки", "Выдуманный Автор", 2)),
    ];
    for (n, (name, work)) in books.iter().enumerate() {
        let options = Options {
            lang: Lang::Ru,
            modified: SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + n as u64),
            cover: (*name != "c1").then_some(&cover[..]),
        };
        std::fs::write(folder.join(format!("{name}.epub")), build(work, &options)?)?;
    }
    Ok(())
}
