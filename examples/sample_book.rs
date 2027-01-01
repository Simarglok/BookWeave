//! Writes a book with invented text, to look at it in a reader:
//! `cargo run --example sample_book -- OUTPUT.epub [COVER.png]`

use bookweave::book::{build, Illustration, Lang, Options};
use bookweave::pictures::still;
use bookweave::work::{Chapter, Series, Status, Work};
use image::{Rgb, RgbImage};
use std::time::SystemTime;

const LONG: &[&str] = &[
    "Смотритель поднялся по лестнице, считая ступени, и на сорок третьей, как всегда, сбился.",
    "Внизу шумела вода. Она шумела так давно, что тишина показалась бы ему чужим звуком.",
    "«Масла хватит до утра», – сказал он вслух и сам себе не поверил.",
    "На подоконнике лежала верёвка, старая карта и яблоко, которое никто не собирался есть.",
    "Далеко в темноте мигнул огонёк, погас и мигнул снова, уже ближе.",
];

/// A moon over the sea, as a picture of the author.
fn scene(key: i64, name: &str, width: u32, height: u32, high: [f32; 3]) -> Illustration {
    let (wide, tall) = (width as f32, height as f32);
    let size = wide.min(tall);
    let low = [244.0, 168.0, 120.0];
    let picture = RgbImage::from_fn(width, height, |x, y| {
        let (x, y) = (x as f32, y as f32);
        let mix = |t: f32| [0, 1, 2].map(|i| (high[i] + (low[i] - high[i]) * t) as u8);
        let wave = tall * 0.7 + (x / size * 9.0).sin() * size * 0.02;
        let moon = (x - wide * 0.68).hypot(y - tall * 0.34);
        Rgb(if y > wave {
            mix(0.25 + ((y - wave) / size * 40.0).sin() * 0.12)
        } else if moon < size * 0.16 {
            [255, 246, 222]
        } else {
            mix(y / tall)
        })
    });
    Illustration {
        key,
        address: format!("https://example.org/{name}.png"),
        file: still::jpeg(&picture).unwrap_or_default(),
    }
}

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
        <p>Широкая картинка:</p><center><img src='https://example.org/wide.png' alt='Луна над заливом'></center>\
        <p>Высокая картинка:</p><center><img src='https://example.org/tall.png' alt='Луна над узким проливом'></center>\
        <p>Маленькая картинка <img src='https://example.org/small.png' alt='луна' height=24> стоит прямо в строке.</p>\
        <p>Эта картинка не загрузилась: <img src='https://example.org/map.png' alt='Карта бухты'></p>\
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
    let illustrations = [
        scene(1, "wide", 1600, 900, [40.0, 30.0, 84.0]),
        scene(2, "tall", 900, 2100, [14.0, 54.0, 84.0]),
        scene(3, "small", 64, 64, [60.0, 20.0, 60.0]),
    ];
    let options = Options {
        lang: Lang::Ru,
        modified: SystemTime::now(),
        cover: cover.as_deref(),
        illustrations: &illustrations,
    };
    std::fs::write(&output, build(&work, &options)?)?;
    println!("{}", output.to_string_lossy());
    Ok(())
}
