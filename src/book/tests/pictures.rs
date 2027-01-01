//! Pictures of the text that stand in the book.

use super::*;
use crate::pictures::still;
use image::{Rgb, RgbImage};

fn jpeg(red: u8) -> Vec<u8> {
    still::jpeg(&RgbImage::from_pixel(30, 20, Rgb([red * 30, 90, 40]))).unwrap()
}
pub fn loaded(key: i64, name: &str, red: u8) -> Illustration {
    Illustration {
        key,
        address: format!("https://e.example/{name}"),
        file: jpeg(red),
    }
}

fn read(work: &Work, options: &Options) -> Vec<(String, Vec<u8>)> {
    zip::read(&build(work, options).unwrap()).unwrap()
}

#[test]
fn a_picture_stands_at_its_place() {
    let files = Files::from([("https://e.example/a.png".into(), "picture-1.jpg".into())]);
    let shown = |html: &str| {
        let [out] = Cleaner::new(LINK, Lang::En, true, &files).page([html]);
        out
    };
    let image = |more: &str| format!("<img class=\"picture\" src=\"picture-1.jpg\" {more}/>");
    let plain = image("alt=\"A &quot;map&quot;\"");
    for (from, to) in [
        ("One <img src='https://e.example/a.png' alt='A \"map\"'> two", format!("<p>One {plain} two</p>")),
        ("<center><img src='https://e.example/a.png' title='A \"map\"' onload=x srcset=y style='width:9px'></center>", format!("<div style=\"text-align:center\">{plain}</div>")),
        ("<a href=/x><img src=//e.example/a.png></a>", format!("<p><a href=\"https://site.example/x\">{}</a></p>", image("alt=\"Picture\""))),
        ("<h3><img src=https://e.example/a.png width=40 height=9></h3>", format!("<h3>{}</h3>", image("alt=\"Picture\" width=\"40\""))),
        ("<img src=https://e.example/a.png width=50%>", format!("<p>{}</p>", image("alt=\"Picture\" style=\"width:50%\""))),
        ("<img src=https://e.example/a.png width=0 height=20px>", format!("<p>{}</p>", image("alt=\"Picture\" style=\"height:20px\""))),
        ("<b><p>One</p><img src=https://e.example/a.png width=x height=900></b>", format!("<p><b>One</b></p><p><b>{}</b></p>", image("alt=\"Picture\""))),
        ("<img src=https://e.example/b.png alt=B>", "<p><a class=\"media\" href=\"https://e.example/b.png\">[Picture: B]</a></p>".into()),
        ("<video src=https://e.example/a.png></video>", "<p><a class=\"media\" href=\"https://e.example/a.png\">[Media]</a></p>".into()),
    ] {
        assert_eq!(shown(from), to, "{from}");
    }
}

#[test]
fn a_book_with_pictures() {
    let mut w = work();
    let picture = |name: &str| format!("<img src='https://e.example/{name}' alt='{name}'>");
    w.summary = picture("s");
    w.chapters[0].notes = picture("n");
    w.chapters[0].body = format!("One{}{}{}", picture("a"), picture("b"), picture("a"));
    // Nothing but a picture is enough for a chapter.
    w.chapters[1].body = picture("c");
    w.chapters[1].end_notes = picture("gone");
    w.end_notes = picture("e");
    let names = ["s", "n", "a", "b", "c", "gone", "e"];
    assert_eq!(
        addresses(&w),
        names.map(|n| format!("https://e.example/{n}"))
    );

    let bare = read(&w, &options());
    let illustrations = [
        loaded(1, "s", 1),
        loaded(2, "n", 2),
        loaded(3, "a", 3),
        // The same picture at another address.
        loaded(4, "b", 3),
        loaded(5, "c", 5),
        loaded(6, "e", 6),
    ];
    let with = Options {
        illustrations: &illustrations,
        ..options()
    };
    let files = read(&w, &with);
    let pictures: Vec<&str> = files
        .iter()
        .filter_map(|(n, _)| n.strip_prefix("OEBPS/picture-"))
        .collect();
    assert_eq!(pictures, ["1.jpg", "2.jpg", "3.jpg", "5.jpg", "6.jpg"]);
    let page = file(&files, "chapter-101.xhtml");
    assert_eq!(page.matches("src=\"picture-3.jpg\"").count(), 3);
    let page = file(&files, "chapter-102.xhtml");
    assert!(page.contains("picture-5.jpg") && page.contains("[Picture: gone]"));
    assert!(file(&files, "end-notes.xhtml").contains("picture-6.jpg"));
    assert!(file(&files, "content.opf")
        .contains("<item id=\"picture-1\" href=\"picture-1.jpg\" media-type=\"image/jpeg\"/>"));
    // Pages, their order and their anchors are the same, and so is the page
    // that says whether a chapter was corrected.
    let pages = |files: &[(String, Vec<u8>)]| -> Vec<String> {
        let names = files.iter().map(|(n, _)| n.clone());
        names.filter(|n| !n.contains("picture-")).collect()
    };
    assert_eq!(pages(&files), pages(&bare));
    for name in ["nav.xhtml", "toc.ncx"] {
        assert_eq!(file(&files, name), file(&bare, name));
    }

    let broken = [Illustration {
        file: b"<html>".to_vec(),
        ..loaded(1, "a", 1)
    }];
    let broken = Options {
        illustrations: &broken,
        ..options()
    };
    assert_eq!(build(&w, &broken), Err(Error::Picture));
}

/// Wherever a picture stands in messy HTML, the page is one for a book, and
/// every picture of the source is there.
#[test]
fn pictures_in_any_soup() {
    let illustrations = [loaded(1, "i", 1)];
    let with = Options {
        illustrations: &illustrations,
        ..options()
    };
    let mut w = work();
    w.chapters.truncate(1);
    for seed in 0..300 {
        let (html, _) = soup(seed);
        let html = html.replace("//e.example", "https://e.example");
        w.chapters[0].body = format!("x<br>{html}");
        let count = {
            let none = Files::new();
            let [out] = Cleaner::new(LINK, Lang::En, true, &none).page([&w.chapters[0].body]);
            out.matches("[Picture: i]").count()
        };
        let book = build(&w, &with).unwrap_or_else(|e| panic!("{e}: {html}"));
        let files = zip::read(&book).unwrap();
        let page = file(&files, "chapter-101.xhtml");
        assert_eq!(
            page.matches("src=\"picture-1.jpg\"").count(),
            count,
            "{html}"
        );
    }
}
