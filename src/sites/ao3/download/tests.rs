//! Invented files with the structure of AO3's templates.

use super::*;
use crate::{book, chapters};

const HEAD: &str = r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Strict//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd">
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="en" lang="en">
<head>
  <meta charset="utf-8" />
  <title>Lamp &amp; Tide - ink_otter - Invented Harbour</title>
  <style type="text/css">
    .toc-heading { display: none; }
  </style>
</head>
<body>
"#;

fn preface(chapters: &str) -> String {
    format!(
        r##"<div id="preface">
  <h2 class="toc-heading">Preface</h2>
  <p class="message">
    <b>Lamp &amp; Tide</b><br />
    Posted originally on the <a href="https://archiveofourown.org/">Archive of Our Own</a> at <a href="https://archiveofourown.org/works/123">https://archiveofourown.org/works/123</a>.
  </p>
  <div class="meta">
    <dl class="tags">
      <dt>Rating:</dt>
      <dd><a href="https://archiveofourown.org/tags/G">General Audiences</a></dd>
      <dt>Archive Warnings:</dt>
      <dd><a href="https://archiveofourown.org/tags/N">No Such Warning</a>, <a href="https://archiveofourown.org/tags/O">Other Warning</a></dd>
      <dt>Category:</dt>
      <dd><a href="https://archiveofourown.org/tags/Gen">Gen</a></dd>
      <dt>Fandom:</dt>
      <dd><a href="https://archiveofourown.org/tags/I">Invented Harbour, The</a></dd>
      <dt>Relationships:</dt>
      <dd><a href="https://archiveofourown.org/tags/R">Mira &amp; Old Tam</a></dd>
      <dt>Character:</dt>
      <dd><a href="https://archiveofourown.org/tags/M">Mira</a></dd>
      <dt>Additional Tags:</dt>
      <dd><a href="https://archiveofourown.org/tags/S">Slow Days</a>, <a href="https://archiveofourown.org/tags/B">Boats</a></dd>
      <dt>Language:</dt>
      <dd>Русский</dd>
      <dt>Series:</dt>
      <dd>Part 2 of <a href="https://archiveofourown.org/series/5">Part of Harbour Lights</a>, Part 1,001 of <a href="https://archiveofourown.org/series/6">Boats</a></dd>
      <dt>Stats:</dt>
      <dd>
        Published: 2026-01-31
          Updated: 2026-12-26
        Words: 1,234
        Chapters: {chapters}
      </dd>
    </dl>
    <h1>Lamp &amp; Tide</h1>
    <div class="byline">by <a rel="author" href="https://archiveofourown.org/users/ink_otter/pseuds/ink_otter">ink_otter</a>, <a rel="author" href="https://archiveofourown.org/users/b/pseuds/Second">Second (b)</a></div>
      <p>Summary</p>
      <blockquote class="userstuff"><p>A keeper loses <em>the</em> light.</p></blockquote>
      <p>Notes</p>
        <blockquote class="userstuff"><p>Thanks to everybody.</p></blockquote>
        <div class="endnote-link">
          See the end of the work for <a href="#endnotes">more notes</a>
        </div>
      <ul>
          <li>Inspired by <a href="https://archiveofourown.org/works/9">Another</a> by <a rel="author" href="https://archiveofourown.org/users/c/pseuds/c">c</a></li>
      </ul>
  </div>
</div>
"##
    )
}

const CHAPTERS: &str = r##"
<div id="chapters" class="userstuff">
<div class="meta group">
  <h2 class="heading">
      Chapter 1: The &lt;Pier&gt;
  </h2>
    <p class="byline">Chapter by <a rel="author" href="https://archiveofourown.org/users/b/pseuds/Second">Second (b)</a></p>
    <p>Chapter Summary</p>
    <blockquote class="userstuff"><p>Fog.</p></blockquote>
    <p>Chapter Notes</p>
      <blockquote class="userstuff"><p>Hello.</p></blockquote>
      <div class="endnote-link">
        See the end of the chapter for <a href="#endnotes1">more notes</a>
      </div>
</div>

<!--chapter content-->
<div class="userstuff">
  <h2>Shouted</h2><p>First &lt;/html&gt; text.<br />Line</p><div class="userstuff meta group"><p>Inner</p></div><img src="https://p.example/1.png" alt="a &quot;boat&quot;" /><hr />
</div>
<!--/chapter content-->

  <div class="meta" id="endnotes1">
    <p>Chapter End Notes</p>
    <blockquote class="userstuff"><p>Bye.</p></blockquote>
  </div>
<div class="meta group">
  <h2 class="heading">
      Chapter 2
  </h2>
</div>

<!--chapter content-->
<div class="userstuff">
  <p>Second text.</p>
</div>
<!--/chapter content-->
</div>
"##;

const AFTERWORD: &str = r##"
<div id="afterword">
  <h2 class="toc-heading">Afterword</h2>
    <div class="meta">
        <div id="endnotes">
          <p>End Notes</p>
          <blockquote class="userstuff"><p>The keeper was Tam.</p></blockquote>
        </div>
        <dl>
          <dt>Works inspired by this one</dt>
            <dd><a href="https://archiveofourown.org/works/10">Third</a> by <a rel="author" href="https://archiveofourown.org/users/d/pseuds/d">d</a></dd>
        </dl>
    </div>
  <p class="message">Please <a href="https://archiveofourown.org/works/123/comments/new">drop by the Archive and comment</a> to let the creator know if you enjoyed their work!</p>
</div>

</body>
</html>
"##;

fn file() -> String {
    format!("{HEAD}{}{CHAPTERS}{AFTERWORD}", preface("2/?"))
}
fn read_str(s: &str) -> Result<Download, Error> {
    read(s.as_bytes())
}
fn work(s: &str) -> Work {
    read_str(s).unwrap().work
}

#[test]
fn whole_work() {
    let d = read_str(&file()).unwrap();
    assert!(!d.damaged_details && d.damaged_chapters.is_empty());
    let expected = Work {
        site: "ao3".into(),
        id: "123".into(),
        link: "https://archiveofourown.org/works/123".into(),
        title: "Lamp & Tide".into(),
        authors: vec!["ink_otter".into(), "Second (b)".into()],
        language: "ru".into(),
        summary: "<p>A keeper loses <em>the</em> light.</p>".into(),
        notes: "<p>Thanks to everybody.</p>".into(),
        end_notes: "<p>The keeper was Tam.</p>".into(),
        fandoms: vec!["Invented Harbour, The".into()],
        characters: vec!["Mira".into()],
        relationships: vec!["Mira & Old Tam".into()],
        tags: vec!["Slow Days".into(), "Boats".into()],
        rating: "General Audiences".into(),
        warnings: vec!["No Such Warning".into(), "Other Warning".into()],
        series: vec![
            Series {
                title: "Part of Harbour Lights".into(),
                number: Some(2),
                link: "https://archiveofourown.org/series/5".into(),
            },
            Series {
                title: "Boats".into(),
                number: Some(1001),
                link: "https://archiveofourown.org/series/6".into(),
            },
        ],
        status: Status::InProgress,
        published: "2026-01-31".into(),
        updated: "2026-12-26".into(),
        chapters: vec![
            Chapter {
                title: "Chapter 1: The <Pier>".into(),
                summary: "<p>Fog.</p>".into(),
                notes: "<p>Hello.</p>".into(),
                body: "<h2>Shouted</h2><p>First &lt;/html&gt; text.<br/>Line</p><div class=\"userstuff meta group\"><p>Inner</p></div><img src=\"https://p.example/1.png\" alt=\"a &quot;boat&quot;\"/><hr/>".into(),
                end_notes: "<p>Bye.</p>".into(),
                ..Chapter::default()
            },
            Chapter {
                title: "Chapter 2".into(),
                body: "<p>Second text.</p>".into(),
                ..Chapter::default()
            },
        ],
    };
    assert_eq!(d.work, expected);
}

#[test]
fn becomes_a_book() {
    let mut w = work(&file());
    let mut n = 0;
    chapters::identify(&[], &mut w.chapters, || {
        n += 1;
        Ok::<_, ()>(n.to_string())
    })
    .unwrap();
    let options = book::Options {
        lang: Lang::En,
        modified: std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_329_600),
        cover: None,
        illustrations: &[],
    };
    let epub = book::build(&w, &options).unwrap();
    assert_eq!(book::check(&epub).unwrap().toc.len(), 4);
}

#[test]
fn work_planned_with_one_chapter() {
    let one = |stats: &str| {
        let chapters = "<div id=\"chapters\" class=\"userstuff\"><h2 class=\"toc-heading\">Lamp</h2><div class=\"userstuff\"><p>All of it.</p></div></div>";
        format!("{HEAD}{}{chapters}{AFTERWORD}", preface(stats)).replace("Updated: 2026-12-26", "")
    };
    let w = work(&one("1/1"));
    assert_eq!(w.chapters.len(), 1);
    assert_eq!(
        (w.chapters[0].title.as_str(), w.chapters[0].body.as_str()),
        ("", "<p>All of it.</p>")
    );
    assert_eq!((w.status, w.updated.as_str()), (Status::Complete, ""));
    assert_eq!(w.end_notes, "<p>The keeper was Tam.</p>");
    // As files were before April 2023.
    assert_eq!(work(&one("1/1").replace("Chapters: 1/1", "")), w);
}

#[test]
fn details_that_differ() {
    let f = file();
    let with = |from: &str, to: &str| {
        assert!(f.contains(from), "{from}");
        work(&f.replace(from, to))
    };
    assert_eq!(
        with("Chapters: 2/?", "Chapters: 2/2").status,
        Status::Complete
    );
    assert_eq!(
        with("Chapters: 2/?", "Chapters: 2/5").status,
        Status::InProgress
    );
    assert_eq!(with("Updated:", "Completed:").updated, "2026-12-26");
    // A day that does not exist is unknown, the rest of the file counts.
    let odd = with("Updated: 2026-12-26", "Updated: 2026-13-45");
    assert_eq!((odd.updated.as_str(), odd.chapters.len()), ("", 2));
    assert_eq!(with("2026-01-31", "2026-02-29").published, "");
    assert_eq!(with("Русский", "Invented").language, "");
    // Old files have links without TLS.
    let old = with(
        "https://archiveofourown.org/works/123",
        "http://archiveofourown.org/works/123",
    );
    assert_eq!(old.link, "https://archiveofourown.org/works/123");

    let byline = |html: &str| {
        let start = f.find("<div class=\"byline\">").unwrap();
        let end = start + f[start..].find("</div>").unwrap();
        work(&format!(
            "{}<div class=\"byline\">{html}{}",
            &f[..start],
            &f[end..]
        ))
        .authors
    };
    assert!(byline("by Anonymous").is_empty());
    assert_eq!(
        byline("by <a href=\"/users/x\">Anonymous</a>"),
        ["Anonymous"]
    );
    let archived = "by Old Name [archived by <a rel=\"author\" href=\"/users/k\">keeper</a>], Next [archived by <a rel=\"author\" href=\"/users/k\">keeper</a>], <a rel=\"author\" href=\"/users/z\">z</a>";
    assert_eq!(byline(archived), ["Old Name", "Next", "z"]);
}

#[test]
fn hidden_addresses() {
    let mail = "<a href=\"/cdn-cgi/l/email-protection\" class=\"__cf_email__\" data-cfemail=\"2a4b6a48\">[email&#160;protected]</a>";
    let f = file().replace("Second text.", &format!("Write to {mail}."));
    let d = read_str(&f).unwrap();
    assert_eq!(d.work.chapters[1].body, "<p>Write to a@b.</p>");
    assert!(d.damaged_chapters.is_empty());

    let lost = mail.replace("2a4b6a48", "");
    let f = file();
    let d = read_str(&f.replace("Second text.", &lost)).unwrap();
    assert_eq!((d.damaged_details, d.damaged_chapters), (false, vec![1]));
    // In the text and in the notes after it: named once.
    let both = f.replace("Inner", &lost).replace("Bye.", &lost);
    assert_eq!(read_str(&both).unwrap().damaged_chapters, [0]);
    for place in ["The keeper was Tam.", "A keeper loses", "Slow Days"] {
        let d = read_str(&f.replace(place, &lost)).unwrap();
        assert!(
            d.damaged_details && d.damaged_chapters.is_empty(),
            "{place}"
        );
    }
}

#[test]
fn cut_off_anywhere() {
    let f = file();
    let end = f.find("</html").unwrap();
    for i in 0..end {
        let e = read(&f.as_bytes()[..i]).unwrap_err();
        let early = i < HEAD.len() + "<div id=\"preface".len();
        let expected = if early {
            Error::NotADownload
        } else {
            Error::CutOff
        };
        assert_eq!(e, expected, "{i}");
    }
}

#[test]
fn lacks_a_part() {
    let f = file();
    let without = |from: &str, to: &str| {
        let a = f.find(from).unwrap();
        let b = a + f[a..].find(to).unwrap();
        read_str(&format!("{}{}", &f[..a], &f[b..])).unwrap_err()
    };
    for (from, to) in [
        ("<div id=\"preface\">", "<div id=\"chapters\""),
        ("<div id=\"chapters\"", "<div id=\"afterword\">"),
        ("<div id=\"afterword\">", "</body>"),
        ("<h1>", "<div class=\"byline\">"),
        ("<p class=\"message\">", "<div class=\"meta\">"),
        ("<dt>Stats:", "</dl>"),
        ("Chapter 1: ", "</h2>"),
        ("<h2>Shouted", "</div>\n<!--/chapter content-->"),
        ("<p>Second text.", "</div>\n<!--/chapter content-->"),
        // The heading of the second chapter: a text too many.
        (
            "<div class=\"meta group\">\n  <h2 class=\"heading\">\n      Chapter 2",
            "<!--chapter content-->\n<div class=\"userstuff\">\n  <p>Second",
        ),
    ] {
        assert!(matches!(without(from, to), Error::Part(_)), "{from}");
    }
    let second = "<div class=\"meta group\">\n  <h2 class=\"heading\">\n      Chapter 2";
    assert_eq!(
        without(second, "</div>\n\n<div id=\"afterword\">"),
        Error::FewChapters {
            stated: 2,
            found: 1
        }
    );
}

#[test]
fn no_text_is_lost_silently() {
    // An end tag too many closes a part early, as does nesting deeper than
    // the parser follows.
    let nest = |tag: &str, n: usize| {
        format!(
            "{}deep{}<p>after</p>",
            format!("<{tag}>").repeat(n),
            format!("</{tag}>").repeat(n)
        )
    };
    let f = file();
    for place in [
        "<p>A keeper loses <em>the</em> light.</p>",
        "<p>Thanks to everybody.</p>",
        "<p>Fog.</p>",
        "<p>Hello.</p>",
        "<p>Second text.</p>",
        "<p>Bye.</p>",
        "<p>The keeper was Tam.</p>",
    ] {
        assert!(f.contains(place), "{place}");
        for n in 40..90 {
            for tag in ["div", "blockquote"] {
                match read_str(&f.replace(place, &nest(tag, n))) {
                    Ok(d) => {
                        let all = format!("{:?}", d.work);
                        assert!(all.contains("<p>after</p>"), "{place} {tag} {n}");
                    }
                    Err(e) => assert!(matches!(e, Error::Part(_)), "{place} {tag} {n}: {e}"),
                }
            }
        }
        for end in [
            "</div>",
            "</blockquote>",
            "</blockquote></div>",
            "</div></div></div>",
        ] {
            let r = read_str(&f.replace(place, &format!("x{end}<p>outside</p>")));
            let kept = r
                .as_ref()
                .is_ok_and(|d| format!("{:?}", d.work).contains("outside"));
            assert!(
                kept || matches!(r, Err(Error::Part(_))),
                "{place} {end}: {r:?}"
            );
        }
    }
    for (from, to) in [
        ("<div id=\"preface\">", "<p>loose</p><div id=\"preface\">"),
        ("</body>", "<p>loose</p></body>"),
    ] {
        assert!(matches!(
            read_str(&f.replace(from, to)),
            Err(Error::Part(_))
        ));
    }
}

#[test]
fn other_files() {
    for (data, error) in [
        (&b""[..], Error::NotADownload),
        (b"Just some words.", Error::NotADownload),
        (b"<html><body><p>A page</p></body></html>", Error::NotADownload),
        (b"\xff\xfe<\0h\0", Error::NotADownload),
        (b"<html><body class=\"logged-out\"><div id=\"outer\"><div id=\"main\">x</div></div></body></html>", Error::SitePage),
        (b"PK\x03\x04rest", Error::OtherFormat),
        (b"%PDF-1.4", Error::OtherFormat),
    ] {
        assert_eq!(read(data).unwrap_err(), error);
        assert!(!error.message(Lang::Ru).is_empty());
    }
    // The same structure from another archive that uses AO3's program.
    let other = file().replace("archiveofourown.org", "archive.example");
    assert!(matches!(read_str(&other), Err(Error::Part(_))));
    // A mark at the beginning and other line ends change nothing.
    let marked = format!("\u{feff}{}", file().replace('\n', "\r\n"));
    assert_eq!(work(&marked), work(&file()));
}
