//! Invented pages with the structure of AO3's templates, as the pages the
//! owner has saved confirm it.

use super::*;
use crate::book::Lang;
use crate::chapters::{self, Found};
use crate::sites::ao3::download;
use crate::work::{Series, Status};

const STAMP: u64 = 1_798_300_000;

fn outer(kind: &str, main: &str) -> String {
    format!(
        r##"<!DOCTYPE html>
<html lang="en">
  <head><meta charset="utf-8"><title>Lamp &amp; Tide - ink_otter</title></head>
  <body class="logged-out" >
    <div id="outer" class="wrapper">
      <ul id="skiplinks"><li><a href="#main">Main Content</a></li></ul>
      <div id="inner" class="wrapper">
        <!-- BEGIN main -->
        <div id="main" class="{kind} region" role="main">
          <div class="flash"></div>
{main}
          <div class="clear"><!--presentational--></div>
        </div>
      </div>
      <div id="footer" role="contentinfo" class="region"><p>Footer</p></div>
    </div>
  </body>
</html>
"##
    )
}

const MENU: &str = r##"<li class="chapter entire"><a href="/works/123?view_full_work=true">Entire Work</a></li>
  <li class="chapter"><noscript><a href="/works/123/navigate">Chapter Index</a></noscript><button class="hidden">Chapter Index</button>
    <ul id="chapter_index" class="expandable secondary hidden">
      <li><form action="/works/123/chapters/502" accept-charset="UTF-8" method="get"><p>
        <select name="selected_id" id="selected_id"><option value="501">1. The &lt;Pier&gt; &am...</option>
<option selected="selected" value="502">2. Chapter 2</option></select>
        <span class="submit actions"><input type="submit" name="commit" value="Go"></span></p></form></li>
      <li><a href="/works/123/navigate">Full-page index</a></li>
    </ul>
  </li>"##;

const DOWNLOADS: &str = r##"<li class="download"><noscript><h4 class="heading">Download</h4></noscript><button class="hidden">Download</button>
    <ul class="expandable secondary">
      <li><a href="/downloads/123/Lamp_Tide.azw3?updated_at=1798300000">AZW3</a></li>
      <li><a href="/downloads/123/Lamp_Tide.html?updated_at=1798300000">HTML</a></li>
    </ul>
  </li>"##;

/// The page of a work or a chapter.
fn work_page(buttons: &str, status: &str, count: &str, skin: &str) -> String {
    let main = format!(
        r##"<ul class="landmark skip"><li><a name="top">&nbsp;</a></li></ul>
<!-- BEGIN revealed -->
<div class="work">
<h3 class="landmark heading">Actions</h3>
<ul class="work navigation actions">
  {buttons}
  <li class="comments" id="show_comments_link_top"><a href="#comments">Comments</a></li>
</ul>
<h3 class="landmark heading">Work Header</h3>
<div class="wrapper">
  <dl class="work meta group">
    <dt class="rating tags">Rating:</dt>
    <dd class="rating tags"><ul class="commas"><li><a class="tag" href="/tags/G/works">General Audiences</a></li></ul></dd>
    <dt class="warning tags">Archive Warnings:</dt>
    <dd class="warning tags"><ul class="commas"><li><a class="tag" href="/tags/N/works">No Such Warning</a></li><li class="last"><a class="tag" href="/tags/O/works">Other Warning</a></li></ul></dd>
    <dt class="category tags">Category:</dt>
    <dd class="category tags"><ul class="commas"><li><a class="tag" href="/tags/Gen/works">Gen</a></li></ul></dd>
    <dt class="fandom tags">Fandom:</dt>
    <dd class="fandom tags"><ul class="commas"><li><a class="tag" href="/tags/I/works">Invented Harbour, The</a></li></ul></dd>
    <dt class="relationship tags">Relationships:</dt>
    <dd class="relationship tags"><ul class="commas"><li><a class="tag" href="/tags/R/works">Mira &amp; Old Tam</a></li></ul></dd>
    <dt class="character tags">Character:</dt>
    <dd class="character tags"><ul class="commas"><li><a class="tag" href="/tags/M/works">Mira</a></li></ul></dd>
    <dt class="freeform tags">Additional Tags:</dt>
    <dd class="freeform tags"><ul class="commas"><li><a class="tag" href="/tags/S/works">Slow Days</a></li><li><a class="tag" href="/tags/B/works">Boats</a></li></ul></dd>
    <dt class="language">Language:</dt>
    <dd class="language" lang="ru">Русский</dd>
    <dt class="series">Series:</dt>
    <dd class="series"><span class="series"><a class="previous" href="/works/9">&#8592; Previous Work</a><span class="divider"> </span><span class="position">Part 2 of <a href="/series/5">Part of Harbour Lights</a></span><span class="divider"> </span><a class="next" href="/works/10">Next Work &#8594;</a></span><span class="series"><span class="position">Part 1 of <a href="/series/6">Boats</a></span></span></dd>
    <dt class="collections">Collections:</dt>
    <dd class="collections"><a href="/collections/Tide">Tide</a></dd>
    <dt class="stats">Stats:</dt>
    <dd class="stats"><dl class="stats"><dt class="published">Published:</dt><dd class="published">2026-01-31</dd>{status}<dt class="words">Words:</dt><dd class="words">1,234</dd><dt class="chapters">Chapters:</dt><dd class="chapters">{count}</dd><dt class="hits">Hits:</dt><dd class="hits">7</dd></dl></dd>
  </dl>
</div>
<div id="work-skin" class="wrapper">
  <style type="text/css">#workskin p {{ color: red }}</style>
  <!-- BEGIN section where work skin applies -->
  <div id="workskin">
{skin}
  </div>
  <!-- END work skin -->
</div>
</div>
<!-- END work -->
<div id="feedback" class="feedback"><h3 class="landmark heading">Actions</h3><p>A comment.</p></div>
<!-- END revealed -->
<script>1</script>"##
    );
    outer("works-show", &main)
}

const HEAD: &str = r##"<div class="preface group">
  <h2 class="title heading">
      Lamp &amp; Tide
  </h2>
  <h3 class="byline heading">
    <a rel="author" href="/users/ink_otter/pseuds/ink_otter">ink_otter</a>, <a rel="author" href="/users/b/pseuds/Second">Second (b)</a>
  </h3>
  <div class="summary module">
    <h3 class="heading">Summary:</h3>
    <blockquote class="userstuff">
      <p>A keeper loses <em>the</em> light.</p>
    </blockquote>
  </div>
  <div class="notes module">
    <h3 class="heading">Notes:</h3>
    <ul class="associations">
      <li>For <a href="/users/c/gifts">c</a>.</li>
      <li>Inspired by <a href="/works/9">Another</a> by <a rel="author" href="/users/c/pseuds/c">c</a></li>
    </ul>
    <blockquote class="userstuff">
      <p>Thanks to everybody.</p>
    </blockquote>
    <p class="jump">(See the end of the work for <a href="#work_endnotes">more notes</a>.)</p>
  </div>
</div>
"##;

const ONE: &str = r##"<div class="chapter" id="chapter-1">
  <!-- chapter management -->
  <div class="chapter preface group">
    <h3 class="title">
      <a href="/works/123/chapters/501">Chapter 1</a>: The &lt;Pier&gt;
    </h3>
    <h4 class="heading byline">Chapter by <a rel="author" href="/users/b/pseuds/Second">Second (b)</a></h4>
    <div id="summary" class="summary module">
      <h3 class="heading">Summary:</h3>
      <blockquote class="userstuff"><p>Fog.</p></blockquote>
    </div>
    <div id="notes" class="notes module">
      <h3 class="heading">Notes:</h3>
      <blockquote class="userstuff"><p>Hello.</p></blockquote>
      <p>(See the end of the chapter for  <a href="#chapter_1_endnotes">more notes</a>.)</p>
    </div>
  </div>
  <!--main content-->
  <div class="userstuff module" role="article">
    <h3 class="landmark heading" id="work">Chapter Text</h3>
    <h2>Shouted</h2><p>First &lt;/html&gt; text.<br />Line</p><div class="userstuff preface"><h3 class="landmark">Inner</h3></div><img src="https://p.example/1.png" alt="a &quot;boat&quot;" /><hr />
  </div>
  <!--/main-->
  <div class="chapter preface group">
    <div class="end notes module" id="chapter_1_endnotes">
      <h3 class="heading">Notes:</h3>
      <blockquote class="userstuff"><p>Bye.</p></blockquote>
    </div>
  </div>
</div>
"##;

const TWO: &str = r##"<div class="chapter" id="chapter-2">
  <div class="chapter preface group">
    <h3 class="title">
      <a href="/works/123/chapters/502">Chapter 2</a>
    </h3>
  </div>
  <div class="userstuff module" role="article">
    <h3 class="landmark heading" id="work">Chapter Text</h3>
    <p>Second text.</p>
  </div>
</div>
"##;

const END: &str = r##"<div class="afterword preface group">
  <div id="work_endnotes" class="end notes module">
    <h3 class="heading">Notes:</h3>
    <blockquote class="userstuff"><p>The keeper was Tam.</p></blockquote>
  </div>
  <div id="series" class="series module"><h3 class="heading">Series this work belongs to:</h3><ul><li>x</li></ul></div>
  <div id="children" class="children module"><h3 class="heading">Works inspired by this one:</h3><ul><li><a href="/works/11">Third</a></li></ul></div>
</div>
"##;

const UPDATED: &str = r#"<dt class="status">Updated:</dt><dd class="status">2026-12-26</dd>"#;

fn whole_page() -> String {
    let skin = format!("{HEAD}<div id=\"chapters\" role=\"article\">{ONE}{TWO}</div>{END}");
    work_page(DOWNLOADS, UPDATED, "2/?", &skin)
}
fn chapter_page() -> String {
    let skin = format!("{HEAD}<div id=\"chapters\">{TWO}</div>");
    work_page(&format!("{MENU}{DOWNLOADS}"), UPDATED, "2/?", &skin)
}
/// Planned with one chapter: no heading and no ID.
fn single_page() -> String {
    let skin = format!("{HEAD}<div id=\"chapters\" role=\"article\"><h3 class=\"landmark heading\" id=\"work\">Work Text:</h3><div class=\"userstuff\"><p>Only text.</p></div></div>{END}");
    work_page(DOWNLOADS, "", "1/1", &skin)
}
fn list_page(ids: &[u32]) -> String {
    let line = |id| {
        format!("<li><a href=\"/works/123/chapters/{id}\">1. Chapter 1</a> <span class=\"datetime\">(2026-01-31)</span></li>")
    };
    let lines: String = ids.iter().map(line).collect();
    let main = format!("<h2 class=\"heading\">Chapter Index for <a href=\"/works/123\">Lamp</a></h2><ol class=\"chapter index group\" role=\"navigation\">{lines}</ol>");
    outer("works-navigate", &main)
}
fn adult_page(class: &str) -> String {
    outer(
        "works-show",
        &format!(
            r##"<h2 class="landmark heading">Adult Content Warning</h2>
<p class="caution notice">This work could have adult content.</p>
<ul class="actions"><li><a href="/works/123?view_adult=true">Yes, Continue</a></li></ul>
<p class="message footnote">If you accept cookies</p>
<ol class="work index group"><li id="work_123" class="{class}work blurb group" role="article"><div class="{class}header module"><h4 class="heading">Lamp</h4></div><blockquote class="userstuff summary"><p class="mystery header">Fog.</p></blockquote></li></ol>"##
        ),
    )
}

const WHOLE: &str = "/works/123?view_full_work=true";
const CHAPTER: &str = "/works/123/chapters/502";
const WORK: &str = "/works/123";
const LIST: &str = "/works/123/navigate";

fn respond(path: &str, status: u16, headers: &[(&str, &str)], body: &str) -> Answer {
    let headers = headers.iter().map(|(n, v)| (n.to_string(), v.to_string()));
    Answer {
        url: Url::parse(&format!("https://archiveofourown.org{path}")).unwrap(),
        status,
        headers: headers.collect(),
        body: body.into(),
    }
}
fn ok(path: &str, body: &str) -> Answer {
    let html = ("content-type", "text/html; charset=utf-8");
    respond(path, 200, &[html], body)
}
fn read(body: &str) -> Result<Whole, NoWork> {
    whole(&ok(WHOLE, body))
}
fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

#[test]
fn whole_work() {
    let got = read(&whole_page()).unwrap();
    assert_eq!(got.stamp, Some(STAMP));
    assert!(!got.damaged_details && got.damaged_chapters.is_empty());
    assert!(!got.needs_list());
    let texts = |l: &[&str]| -> Vec<String> { ids(l) };
    let series = |title: &str, number, link: &str| Series {
        title: title.into(),
        number: Some(number),
        link: link.into(),
    };
    let wanted = Work {
        site: "ao3".into(),
        id: "123".into(),
        link: "https://archiveofourown.org/works/123".into(),
        title: "Lamp & Tide".into(),
        authors: texts(&["ink_otter", "Second (b)"]),
        language: "ru".into(),
        summary: "<p>A keeper loses <em>the</em> light.</p>".into(),
        notes: "<p>Thanks to everybody.</p>".into(),
        end_notes: "<p>The keeper was Tam.</p>".into(),
        fandoms: texts(&["Invented Harbour, The"]),
        characters: texts(&["Mira"]),
        relationships: texts(&["Mira & Old Tam"]),
        tags: texts(&["Slow Days", "Boats"]),
        rating: "General Audiences".into(),
        warnings: texts(&["No Such Warning", "Other Warning"]),
        series: vec![
            series("Part of Harbour Lights", 2, "https://archiveofourown.org/series/5"),
            series("Boats", 1, "https://archiveofourown.org/series/6"),
        ],
        status: Status::InProgress,
        published: "2026-01-31".into(),
        updated: "2026-12-26".into(),
        chapters: vec![
            Chapter {
                site_id: Some("501".into()),
                own_id: None,
                title: "Chapter 1: The <Pier>".into(),
                summary: "<p>Fog.</p>".into(),
                notes: "<p>Hello.</p>".into(),
                body: "<h2>Shouted</h2><p>First &lt;/html&gt; text.<br/>Line</p><div class=\"userstuff preface\"><h3 class=\"landmark\">Inner</h3></div><img src=\"https://p.example/1.png\" alt=\"a &quot;boat&quot;\"/><hr/>".into(),
                end_notes: "<p>Bye.</p>".into(),
            },
            Chapter {
                site_id: Some("502".into()),
                title: "Chapter 2".into(),
                body: "<p>Second text.</p>".into(),
                ..Chapter::default()
            },
        ],
    };
    assert_eq!(got.work, wanted);
}

/// The same work from the page and from the file: no false corrections.
#[test]
fn the_same_as_the_file() {
    let page = read(&whole_page()).unwrap().work;
    let group = |title: &str, c: &Chapter| {
        let part = |label: &str, html: &str| {
            if html.is_empty() {
                return String::new();
            }
            format!("<p>{label}</p><blockquote class=\"userstuff\">{html}</blockquote>")
        };
        format!(
            "<div class=\"meta group\"><h2 class=\"heading\">\n {title}\n</h2>{}{}</div><div class=\"userstuff\">\n  {}\n</div><div class=\"meta\" id=\"endnotes1\">{}</div>",
            part("Chapter Summary", &c.summary),
            part("Chapter Notes", &c.notes),
            c.body,
            part("Chapter End Notes", &c.end_notes),
        )
    };
    let chapters = [
        group("Chapter 1: The &lt;Pier&gt;", &page.chapters[0]),
        group("Chapter 2", &page.chapters[1]),
    ]
    .concat()
    .replace("<div class=\"meta\" id=\"endnotes1\"></div>", "");
    let file = format!("<html><body><div id=\"preface\"><p class=\"message\"><a href=\"https://archiveofourown.org/works/123\">x</a></p><div class=\"meta\"><dl class=\"tags\"><dt>Stats:</dt><dd>Published: 2026-01-31 Updated: 2026-12-26 Chapters: 2/?</dd></dl><h1>Lamp &amp; Tide</h1></div></div><div id=\"chapters\">{chapters}</div><div id=\"afterword\"></div></body></html>");
    let file = download::read(file.as_bytes()).unwrap().work;
    for (a, b) in [(&page, &file), (&file, &page)] {
        let result = chapters::compare(&a.chapters, &b.chapters);
        let same = |saved| Found::Known {
            saved,
            renamed: false,
            corrected: false,
        };
        assert_eq!(result.read, [same(0), same(1)]);
        assert!(result.missing.is_empty());
    }
    assert_eq!((page.status, &page.updated), (file.status, &file.updated));
}

#[test]
fn work_planned_with_one_chapter() {
    let mut got = read(&single_page()).unwrap();
    assert_eq!(got.work.status, Status::Complete);
    assert_eq!(got.work.updated, "");
    assert_eq!(got.work.end_notes, "<p>The keeper was Tam.</p>");
    let only = Chapter {
        body: "<p>Only text.</p>".into(),
        ..Chapter::default()
    };
    assert_eq!(got.work.chapters, [only]);
    assert!(got.needs_list());

    assert!(!got.name_chapter(&ids(&["501", "502"])));
    assert!(got.needs_list());
    let list = list(&ok(LIST, &list_page(&[501]))).unwrap();
    assert!(got.name_chapter(&list));
    assert!(!got.needs_list());
    assert_eq!(got.work.chapters[0].site_id.as_deref(), Some("501"));
}

#[test]
fn details_that_differ() {
    let page = whole_page();
    let change = |from: &str, to: &str| {
        assert!(page.contains(from), "{from}");
        read(&page.replace(from, to)).unwrap().work
    };
    // The file leaves this day out, so the page does too.
    let same_day = change("2026-12-26", "2026-01-31");
    assert_eq!(same_day.updated, "");
    assert_eq!(change("2026-01-31", "2026-02-30").published, "");
    assert_eq!(change("2/?", "2/2").status, Status::Complete);
    assert_eq!(change("Русский", "Kiswahili").language, "ru");
    let authors = |byline: &str| {
        let start = page.find("<h3 class=\"byline heading\">").unwrap() + 27;
        let end = start + page[start..].find("</h3>").unwrap();
        let page = format!("{}{byline}{}", &page[..start], &page[end..]);
        read(&page).unwrap().work.authors
    };
    assert!(authors("Anonymous").is_empty());
    let archived = "Old Tam [archived by <a rel=\"author\" href=\"/users/a/pseuds/a\">a</a>]";
    assert_eq!(authors(archived), ["Old Tam"]);
}

#[test]
fn check_of_a_chapter() {
    let wanted = Check {
        stamp: Some(STAMP),
        chapters: Some(ids(&["501", "502"])),
        words: Some(1234),
    };
    assert_eq!(check(&ok(CHAPTER, &chapter_page())), Ok(wanted.clone()));
    // The whole work tells the same.
    assert_eq!(check(&ok(WHOLE, &whole_page())), Ok(wanted.clone()));

    // One chapter so far, more are planned: no menu, the ID is in the heading.
    let skin = format!("{HEAD}<div id=\"chapters\">{TWO}</div>");
    let first = work_page(DOWNLOADS, UPDATED, "1/?", &skin);
    let got = check(&ok(CHAPTER, &first)).unwrap();
    assert_eq!(got.chapters, Some(ids(&["502"])));

    let got = check(&ok(WORK, &single_page())).unwrap();
    assert_eq!((got.stamp, got.chapters), (Some(STAMP), None));

    let without = chapter_page().replace(DOWNLOADS, "");
    let got = check(&ok(CHAPTER, &without)).unwrap();
    assert_eq!(
        got,
        Check {
            stamp: None,
            ..wanted
        }
    );
}

/// What an author writes is not taken for a part of the page.
#[test]
fn author_imitates_the_page() {
    let trap = "<ul><li class=\"download\"><a href=\"/downloads/123/x?updated_at=5\">x</a></li></ul><p title='name=\"selected_id\"><option value=\"9\"></select'>Second text.</p>";
    let skin = format!("{HEAD}<div id=\"chapters\">{TWO}</div>");
    let page = work_page("", UPDATED, "1/?", &skin).replace("<p>Second text.</p>", trap);
    // The author's style sheet stands before the work.
    let style =
        "#workskin p { content: 'name=\"selected_id\"><option value=\"9\"></option></select' }";
    let page = page.replace("#workskin p { color: red }", style);
    assert!(page.contains(style));
    let got = check(&ok(CHAPTER, &page)).unwrap();
    assert_eq!((got.stamp, got.chapters), (None, Some(ids(&["502"]))));
    assert!(read(&page).unwrap().stamp.is_none());
}

#[test]
fn damaged_checks() {
    for (from, to) in [
        ("value=\"501\"", "value=\"\""),
        ("value=\"501\"", "value=\"502\""),
        ("</select>", ""),
        ("2/?", "3/?"),
        ("2/?", "?"),
        ("/downloads/123/", "/downloads/124/"),
        ("id=\"chapters\"", "id=\"text\""),
    ] {
        let page = chapter_page();
        assert!(page.contains(from), "{from}");
        let got = check(&ok(CHAPTER, &page.replace(from, to)));
        // The last one only matters where the menu does not help.
        assert_eq!(got.is_err(), to != "id=\"text\"", "{from} {to}: {got:?}");
    }
}

#[test]
fn list_of_chapters() {
    let read = |page: &str| list(&ok(LIST, page));
    assert_eq!(read(&list_page(&[501, 502])), Ok(ids(&["501", "502"])));
    assert!(read(&list_page(&[])).is_err());
    assert!(read(&list_page(&[501, 501])).is_err());
    let other = list_page(&[501]).replace("/works/123/", "/works/124/");
    assert!(read(&other).is_err());
    assert!(read(&whole_page()).is_err());
}

fn all(answer: &Answer) -> [Option<NoWork>; 3] {
    [whole(answer).err(), check(answer).err(), list(answer).err()]
}

#[test]
fn pages_without_a_work() {
    let notice = |text: &str| outer("works-show", &format!("<p class=\"notice\">{text}</p>"));
    let unrevealed = notice("This work is part of an ongoing challenge and will be revealed soon!");
    for (page, wanted) in [
        (adult_page(""), NoWork::Adult),
        (adult_page("mystery "), NoWork::Unrevealed),
        (unrevealed, NoWork::Unrevealed),
        ("<title>One moment</title></html>".into(), NoWork::Busy),
    ] {
        for path in [WORK, WHOLE, CHAPTER, LIST] {
            let got = all(&ok(path, &page));
            assert!(got.iter().all(|g| g.as_ref() == Some(&wanted)), "{got:?}");
        }
    }
    for page in [
        notice("Something else."),
        outer("works-show", ""),
        outer("home", "<h2>Welcome</h2>"),
        outer("works-show", "<p class=\"caution notice\">New.</p>"),
        "<div id=\"main\"></div></html>".into(),
    ] {
        let got = all(&ok(WORK, &page));
        let unknown = |g: &Option<NoWork>| matches!(g, Some(NoWork::Unknown(_)));
        assert!(got.iter().all(unknown), "{got:?}");
    }
}

#[test]
fn refusals_and_errors() {
    let body = whole_page();
    for (status, wanted) in [
        (403, NoWork::Busy),
        (429, NoWork::Busy),
        (503, NoWork::Busy),
        (404, NoWork::NotFound),
        (445, NoWork::Failed(445)),
        (500, NoWork::Failed(500)),
        (525, NoWork::Failed(525)),
    ] {
        // Whatever the page says, it is not the work.
        let got = all(&respond(WHOLE, status, &[], &body));
        assert!(got.iter().all(|g| g.as_ref() == Some(&wanted)), "{status}");
    }
    let got = whole(&respond(WHOLE, 418, &[], &body));
    assert!(matches!(got, Err(NoWork::Unknown(_))));
    let challenge = [("cf-mitigated", "challenge")];
    let got = whole(&respond(WHOLE, 200, &challenge, &body));
    assert_eq!(got, Err(NoWork::Busy));
}

#[test]
fn redirects() {
    let to = |path: &str, target: &str| {
        whole(&respond(path, 302, &[("location", target)], "")).unwrap_err()
    };
    let login = "https://archiveofourown.org/users/login";
    let restricted = format!("{login}?restricted=true&return_to=%2Fworks%2F123");
    assert_eq!(to(WHOLE, &restricted), NoWork::Restricted);
    let hidden = format!("{login}?return_to=%2Fworks%2F123%3Frestricted%3Dtrue");
    assert_eq!(to(WHOLE, &hidden), NoWork::Hidden);
    assert_eq!(to(LIST, "https://archiveofourown.org/"), NoWork::Hidden);
    assert_eq!(to(CHAPTER, "/works/123"), NoWork::ChapterGone);
    let first = NoWork::Chapter("501".into());
    assert_eq!(to(WORK, "/works/123/chapters/501"), first);
    assert_eq!(to(WORK, "/timeout_error"), NoWork::Failed(504));
    for (path, target) in [
        (WORK, "/"),
        (WORK, "/404"),
        (WORK, "/works/123"),
        (WORK, "/works/124/chapters/501"),
        (CHAPTER, "/works/123/chapters/501"),
        (WORK, "https://example.org/users/login?restricted=true"),
        (WORK, "/lost_cookie"),
    ] {
        let got = to(path, target);
        assert!(
            matches!(got, NoWork::Unknown(_)),
            "{path} {target}: {got:?}"
        );
    }
    let nowhere = whole(&respond(WORK, 302, &[], ""));
    assert!(matches!(nowhere, Err(NoWork::Unknown(_))));
}

#[test]
fn cut_off_anywhere() {
    let page = whole_page();
    let end = page.find("</html").unwrap();
    for i in (0..end).step_by(7) {
        let mut answer = ok(WHOLE, "");
        answer.body = page.as_bytes()[..i].to_vec();
        let got = whole(&answer);
        assert!(matches!(got, Err(NoWork::CutOff | NoWork::Busy)), "{i}");
    }
}

#[test]
fn no_text_is_lost_silently() {
    let page = whole_page();
    let lost = |from: &str, to: &str| {
        assert!(page.contains(from), "{from}");
        let got = read(&page.replacen(from, to, 1));
        assert!(got.is_err(), "{from} -> {to}");
    };
    // A quote or a text that ends too early.
    for text in [
        "<p>A keeper loses <em>the</em> light.</p>",
        "<p>Thanks to everybody.</p>",
        "<p>Fog.</p>",
        "<p>Hello.</p>",
        "<p>Bye.</p>",
        "<p>The keeper was Tam.</p>",
    ] {
        for more in [
            "<p>More</p>",
            "<h3 class=\"heading\">More</h3>",
            "<p>(See the end of the story for more.)</p>",
            "<p>(See the end of the chapter for <a href=\"#x\">more</a>.)</p><p>More</p>",
            "<blockquote>More</blockquote>",
            "<ul class=\"associations\"><li>More</li></ul>",
        ] {
            lost(text, &format!("{text}</blockquote>{more}"));
        }
    }
    for more in [
        "<h3 class=\"title\">More</h3>",
        "<h4 class=\"byline\">More</h4>",
    ] {
        let end = "</blockquote></div>";
        lost("<p>Hello.</p>", &format!("<p>Hello.</p>{end}{more}"));
        lost(
            "<p>Thanks to everybody.</p>",
            &format!("<p>Thanks to everybody.</p>{end}{more}"),
        );
    }
    for ends in 1..12 {
        for text in ["<p>Hello.</p>", "<p>Second text.</p>", "<p>Bye.</p>"] {
            lost(text, &format!("{text}{}<p>More</p>", "</div>".repeat(ends)));
        }
    }
    for (from, to) in [
        ("2/?", "3/?"),
        ("2/?", "?"),
        ("<p>Second text.</p>", ""),
        (
            "<p>Second text.</p>",
            "</div><div class=\"userstuff\">Third",
        ),
        ("chapters/502", "chapters/501"),
        ("works/123/chapters/502", "works/124/chapters/502"),
        (
            "<a href=\"/works/123/chapters/502\">Chapter 2</a>",
            "Chapter 2",
        ),
        ("id=\"work_endnotes\"", "id=\"other\""),
        ("class=\"work meta group\"", ""),
        ("id=\"workskin\"", "id=\"skin\""),
        ("id=\"chapters\"", "id=\"text\""),
        ("Lamp &amp; Tide\n  </h2>", "</h2>"),
        ("class=\"afterword preface group\"", "class=\"afterword\""),
    ] {
        lost(from, to);
    }
    let deep = |n: usize| {
        let text = format!("{}deep{}", "<div>".repeat(n), "</div>".repeat(n));
        let got = read(&page.replace("Second text.", &text));
        got.map(|w| w.work.chapters[1].body.matches("deep").count())
    };
    assert_eq!(deep(30), Ok(1));
    assert!(deep(70).is_err());
}

#[test]
fn hidden_addresses() {
    // The key is 0x2a.
    let link = "<a href=\"/cdn-cgi/l/email-protection\" class=\"__cf_email__\" data-cfemail=\"2a4b6a48\">[email&#160;protected]</a>";
    let page = whole_page().replace("Second text.", link);
    let got = read(&page).unwrap();
    assert_eq!(got.work.chapters[1].body, "<p>a@b</p>");
    assert!(got.damaged_chapters.is_empty() && !got.damaged_details);

    let lost = "[email&#160;protected]";
    let got = read(&whole_page().replace("Second text.", lost)).unwrap();
    assert_eq!(got.damaged_chapters, [1]);
    assert!(!got.damaged_details);
    for text in ["Thanks to everybody.", "The keeper was Tam.", "Slow Days"] {
        let got = read(&whole_page().replace(text, lost)).unwrap();
        assert!(got.damaged_details, "{text}");
        assert!(got.damaged_chapters.is_empty());
    }
}

#[test]
fn messages() {
    for reason in [
        NoWork::Adult,
        NoWork::Restricted,
        NoWork::Hidden,
        NoWork::Unrevealed,
        NoWork::NotFound,
        NoWork::ChapterGone,
        NoWork::Chapter("1".into()),
        NoWork::Busy,
        NoWork::Failed(500),
        NoWork::CutOff,
        NoWork::FewChapters {
            stated: 3,
            found: 2,
        },
        NoWork::Unknown("a notice".into()),
    ] {
        let russian = |c: char| ('а'..='я').contains(&c);
        assert!(reason.message(Lang::Ru).contains(russian));
        assert!(!reason.message(Lang::En).contains(russian));
    }
}
