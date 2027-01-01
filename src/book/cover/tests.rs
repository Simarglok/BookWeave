use super::super::zip::crc32;
use super::*;

fn work(id: &str, title: &str, authors: &[&str]) -> Work {
    Work {
        site: "ao3".into(),
        id: id.into(),
        title: title.into(),
        authors: authors.iter().map(|a| a.to_string()).collect(),
        ..Work::default()
    }
}
fn title(title: &str) -> Block {
    blocks(&work("1", title, &["northlamp"])).0.unwrap()
}
/// The words of a text, each of which has to stand whole in a line.
fn uncut(block: &Block, text: &str) {
    let lines: Vec<&str> = block.lines.iter().flat_map(|l| l.split(' ')).collect();
    let words: Vec<&str> = text.split(' ').collect();
    assert_eq!(lines, words);
}

/// The same bytes on every system (GitHub runs this on three), and after
/// every change of the program: a reader knows a book by its cover.
#[test]
fn the_cover_of_a_work_stays() {
    for (id, name, authors, sum) in [
        ("7", "The Last Ferry", ["tealeaf_atlas"], 0x0333_eb6e),
        ("1002", "Верёвочный мо\u{301}ст", ["Ёжик"], 0x0d3b_3b5c),
    ] {
        let png = draw(&work(id, name, &authors));
        assert_eq!(png, draw(&work(id, name, &authors)));
        assert_eq!(crc32(&png), sum, "{id}: {:#x}", crc32(&png));
    }
}

/// Width, height, and what a program needs to show the rest.
#[test]
fn the_file_is_a_png_of_two_to_three() {
    let png = draw(&work("7", "The Last Ferry", &["tealeaf_atlas"]));
    assert_eq!(png[..16], *b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR");
    assert_eq!(png[16..24], [0, 0, 6, 64, 0, 0, 9, 96]);
    assert!(png.len() < 250_000, "{}", png.len());
}

#[test]
fn threads_and_colour_belong_to_the_work() {
    let picture = |site: &str, id: &str| {
        let mut canvas = Canvas::new(WIDTH, HEIGHT);
        let mut chance = Chance::new(site, id);
        let colour = chance.below(COLOURS.len());
        threads(&mut canvas, &mut chance);
        // One colour for all: only the threads differ.
        (colour, crc32(&canvas.png([0; 3], [255; 3])))
    };
    let seven = picture("ao3", "7");
    assert_ne!(seven.1, picture("ao3", "8").1);
    assert_ne!(seven.1, picture("ficbook", "7").1);
    let mut used = [0; COLOURS.len()];
    for id in 0..1000 {
        used[Chance::new("ao3", &id.to_string()).below(COLOURS.len())] += 1;
    }
    assert!(used.iter().all(|&n| n > 60), "{used:?}");
}

#[test]
fn colours_carry_white_letters_and_differ_in_grey() {
    // As WCAG counts it: 4.5 is enough for small text.
    let bright = |c: [u8; 3]| {
        let part = |v: u8| ((f32::from(v) / 255.0 + 0.055) / 1.055).powf(2.4);
        0.2126 * part(c[0]) + 0.7152 * part(c[1]) + 0.0722 * part(c[2])
    };
    let grey =
        |c: [u8; 3]| 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2]);
    for (i, (ground, light)) in COLOURS.into_iter().enumerate() {
        let contrast = |c| (bright(c) + 0.05) / (bright(ground) + 0.05);
        assert!(contrast([255; 3]) > 6.0, "{i}: {}", contrast([255; 3]));
        assert!(contrast(light) > 4.0, "{i}: {}", contrast(light));
        for (other, _) in &COLOURS[..i] {
            let apart = (grey(ground) - grey(*other)).abs();
            assert!(apart > 4.5, "{ground:?} and {other:?}: {apart}");
        }
    }
}

#[test]
fn a_title_of_any_length_fits() {
    let long = "Как смотритель маяка и очень упрямый почтальон искали дорогу домой через три моря, два пролива и одну бесконечно длинную зиму, не теряя надежды и ни разу не поссорившись из-за карты, которую забыли на";
    assert_eq!(long.chars().count(), 200);
    let crowd = vec!["a_rather_long_name"; 40];
    for authors in [&["northlamp"][..], &crowd] {
        for name in ["Ил", "The Last Ferry", "Верёвочный мост", long] {
            let (title, names) = blocks(&work("1", name, authors));
            let (title, names) = (title.unwrap(), names.unwrap());
            uncut(&title, name);
            assert!(TOP + title.height() + GAP + names.height() <= BOTTOM + 1.0);
        }
    }
    let (_, names) = blocks(&work("1", "Ил", &crowd));
    let names = names.unwrap();
    assert!(names.lines.last().unwrap().ends_with("name…"));
    // Short ones are large.
    assert!(title("Ил").size > 240.0);
    assert!(title(long).size > 90.0);
}

#[test]
fn a_word_is_cut_only_when_no_size_helps() {
    let word = "Достопримечательностями";
    let block = title(word);
    assert_eq!(block.lines, [word]);
    assert!(block.size < 200.0);
    uncut(
        &title(&format!("{word} и мосты")),
        &format!("{word} и мосты"),
    );
    // A hyphen is a place to end a line.
    let block = title("Water-Under-Bridges");
    assert_eq!(block.lines.concat(), "Water-Under-Bridges");
    assert!(block
        .lines
        .iter()
        .all(|l| l.ends_with('-') || l == "Bridges"));

    let endless = "Ы\u{301}".repeat(100);
    let block = title(&endless);
    assert_eq!(block.lines.concat(), endless);
    assert!(block.lines.iter().all(|l| l.starts_with('Ы')));
    for text in ["мост ".repeat(5000), "Ы".repeat(50_000)] {
        let block = title(text.trim());
        assert!(block.lines.last().unwrap().ends_with('…'));
        assert!(TOP + block.height() < BOTTOM);
    }
}

#[test]
fn letters_the_fonts_have() {
    let alphabets = "Ёё Її Єє Ґґ Ўў Ђђ Љљ Џџ Ѓѓ Әә Ғғ Ққ Ңң Өө Ұұ Үү Һһ Ææ Łł Şş İı ẞß Őő Đđ Ệệ Ων «…» „“ – — № €";
    for style in [&TITLE, &AUTHORS] {
        assert_eq!(style.known(alphabets).as_deref(), Some(alphabets));
    }
}

#[test]
fn no_empty_boxes() {
    for (text, shown) in [
        ("灯塔与最后一封信", None),
        ("등대", None),
        ("المنارة", None),
        ("מגדלור", None),
        ("灯塔 2", None),
        ("Мост桥", None),
        ("🌊🌊", None),
        ("Мосты 🌊 и реки ♥", Some("Мосты и реки")),
        ("Lantern (灯笼), again", Some("Lantern, again")),
        ("Последний паром / 渡船", Some("Последний паром")),
        ("...", Some("...")),
        ("\u{200b}", None),
        ("Памʼять", Some("Пам’ять")),
        ("Hawaiʻi nights", Some("Hawai‘i nights")),
        ("Мо\u{ad}ст\u{fe0f}ик", Some("Мостик")),
        (
            "Долгая дорога через Мост桥 домой",
            Some("Долгая дорога через домой"),
        ),
        ("Мо\u{301}ст", Some("Мо\u{301}ст")),
    ] {
        assert_eq!(TITLE.known(text).as_deref(), shown, "{text}");
        for glyph in shown.iter().flat_map(|s| TITLE.shape(s)) {
            assert_ne!(glyph.id, skrifa::GlyphId::new(0), "{text}");
        }
    }
    // A title made to do harm: millions of signs that are left out.
    let harm = format!("Last Ferry{}, 灯", "🌊".repeat(3_000_000));
    assert_eq!(TITLE.known(&harm).as_deref(), Some("Last Ferry"));
    // The cover does without that text, and keeps the other.
    let (title, names) = blocks(&work("1", "灯塔", &["桥", "saltglass"]));
    assert!(title.is_none());
    assert_eq!(names.unwrap().lines, ["saltglass"]);
    draw(&work("1", "灯塔", &[]));
}

#[test]
fn pictures_before_the_text_are_offered() {
    let found = |body: &str| -> Vec<(String, String)> {
        let found = offered(body, "https://site.example/works/7");
        found.into_iter().map(|o| (o.address, o.about)).collect()
    };
    let one = |address: &str, about: &str| vec![(address.to_string(), about.to_string())];
    let begin = "<p align=\"center\"><img src=\"https://p.example/a.pnj\" alt=\"Cover \n &amp; more\" width=\"7\"></p>";
    let a = one("https://p.example/a.pnj", "Cover & more");
    assert_eq!(
        found(&format!(
            "{begin}<p>Text</p><img src=\"https://p.example/b\" alt=\"cover\">"
        )),
        a
    );
    assert_eq!(
        found(&format!(
            "<p>&nbsp;</p><hr><p>* * *</p><a href=\"/x\">{begin}</a>{begin}"
        )),
        a
    );
    assert_eq!(found(&format!("<p>Text</p>{begin}")), []);
    assert_eq!(
        found("<img src=\"data:image/png;base64,AA\"><img><img src=\"mailto:a@b\">Text"),
        []
    );
    let base = one("https://site.example/b.png", "");
    assert_eq!(found("<img src=\"/b.png\">Text"), base);
    let many: String = (0..9)
        .map(|n| format!("<img src=\"https://p.example/{n}\">"))
        .collect();
    assert_eq!(found(&many).len(), 5);
}

#[test]
fn a_picture_as_the_cover() {
    use crate::pictures::still;
    use image::{Rgb, RgbImage};
    for (width, height, fits_cover) in [
        (1280, 720, true),
        (800, 1200, true),
        (600, 600, true),
        (400, 200, true),
        (399, 300, false),
        (500, 199, false),
        (1500, 500, false),
        (300, 1000, false),
    ] {
        assert_eq!(fits(width, height), fits_cover, "{width} x {height}");
    }
    let lamp = Work {
        site: "ao3".into(),
        id: "7".into(),
        ..Work::default()
    };
    let file = |w, h| {
        let edge = |x, y| x < 40 || y < 40 || x + 40 >= w || y + 40 >= h;
        still::jpeg(&RgbImage::from_fn(w, h, |x, y| {
            Rgb(if edge(x, y) {
                [250, 10, 10]
            } else {
                [10, 250, 10]
            })
        }))
        .unwrap()
    };
    // An upright one is the cover as it is.
    let upright = file(800, 1200);
    assert_eq!(with_picture(&lamp, &upright).unwrap(), upright);
    // A wide one is there with all its edges, on the ground of the work.
    let cover = with_picture(&lamp, &file(1280, 720)).unwrap();
    assert_eq!(cover, with_picture(&lamp, &file(1280, 720)).unwrap());
    let cover = still::read(&cover, 1600, 2400).unwrap();
    assert_eq!(cover.dimensions(), (1600, 2400));
    let red = |x, y| cover.get_pixel(x, y).0[0] > 200 && cover.get_pixel(x, y).0[1] < 60;
    let (top, bottom) = (776 - 450, 776 + 450);
    for (x, y) in [
        (20, top + 20),
        (1580, top + 20),
        (20, bottom - 20),
        (1580, bottom - 20),
    ] {
        assert!(red(x, y), "{x} {y}");
    }
    assert!(!red(800, top - 20) && !red(800, bottom + 20) && !red(800, 776));
    assert!(with_picture(&lamp, b"no picture").is_none());
}
