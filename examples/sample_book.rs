//! Writes a book with invented text, to look at it in a reader:
//! `cargo run --example sample_book -- OUTPUT.epub [COVER.png]`

use bookweave::book::{build, Lang, Options};
use bookweave::work::{Chapter, Series, Status, Work};
use std::time::SystemTime;

const LONG: &[&str] = &[
    "Смотритель поднялся по лестнице, считая ступени, и на сорок третьей, как всегда, сбился.",
    "Внизу шумела вода. Она шумела так давно, что тишина показалась бы ему чужим звуком.",
    "«Масла хватит до утра», – сказал он вслух и сам себе не поверил.",
    "На подоконнике лежала верёвка, старая карта и яблоко, которое никто не собирался есть.",
    "Далеко в темноте мигнул огонёк, погас и мигнул снова, уже ближе.",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let output = args.next().ok_or("name the file to write")?;
    let cover = args.next().map(std::fs::read).transpose()?;
    let long = |from: usize| -> String {
        (0..40)
            .map(|i| {
                format!(
                    "<p>{} {}</p>",
                    LONG[(from + i) % 5],
                    LONG[(from + i * 2 + 1) % 5]
                )
            })
            .collect()
    };
    let chapter = |id: &str, title: &str, body: String| Chapter {
        site_id: Some(id.into()),
        title: title.into(),
        body,
        ..Chapter::default()
    };
    let mut first = chapter(
        "101",
        "Глава 1. Лампа",
        format!(
            "<p>Это <i>выдуманный</i> текст для проверки книги, <b>жирный</b> и <s>зачёркнутый</s>.<a href='#note'><sup>1</sup></a></p>{}",
            long(0)
        ),
    );
    first.notes = "<p>Примечание автора перед главой.</p>".into();
    first.end_notes = "<p id='note'>1. Сноска: ссылка в начале главы ведёт сюда.</p>".into();
    let mixed = "<center>* * *</center><p align=right>Письмо справа</p>\
        <blockquote>Цитата в две<br>строки</blockquote><ul><li>верёвка<li>карта<li>яблоко</ul>\
        <table><tr><th>День<th>Огней<tr><td>Первый<td>3<tr><td>Второй<td>5</table><hr>\
        <p>Картинка: <img src='https://example.org/map.png' alt='Карта бухты'></p>\
        <p>Ссылка: <a href='https://example.org/'>example.org</a></p>";
    let work = Work {
        site: "example".into(),
        id: "1".into(),
        link: "https://example.org/works/1".into(),
        title: "Лампа и прилив".into(),
        authors: vec!["Выдуманный Автор".into()],
        language: "ru".into(),
        summary: "<p>Смотритель маяка теряет свет и находит его там, где не искал.</p>".into(),
        fandoms: vec!["Выдуманная гавань".into()],
        characters: vec!["Мира".into(), "Старый Том".into()],
        relationships: vec!["Мира и Старый Том".into()],
        tags: vec!["Море".into(), "Неспешный сюжет".into()],
        rating: "Для всех".into(),
        warnings: vec!["Нет".into()],
        series: vec![Series {
            title: "Огни гавани".into(),
            number: Some(2),
            link: String::new(),
        }],
        status: Status::InProgress,
        published: "2026-01-31".into(),
        updated: "2026-12-27".into(),
        chapters: vec![
            first,
            chapter("102", "Глава 2. Разное", format!("{mixed}{}", long(1))),
            chapter("103", "", long(2)),
        ],
        ..Work::default()
    };
    let options = Options {
        lang: Lang::Ru,
        modified: SystemTime::now(),
        cover: cover.as_deref(),
        illustrations: &[],
    };
    std::fs::write(&output, build(&work, &options)?)?;
    println!("{}", output.to_string_lossy());
    Ok(())
}
