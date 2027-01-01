//! Tests of cleaning and building. All texts are invented.

mod pictures;

use super::clean::{plain, Cleaner};
use super::media::Files;
use super::soup::Node;
use super::*;
use crate::work::{Series, Status};
use std::time::{Duration, UNIX_EPOCH};

const LINK: &str = "https://site.example/works/7";

fn clean(html: &str) -> String {
    let [out] = Cleaner::new(LINK, Lang::En, true, &Files::new()).page([html]);
    out
}

// A small book with one chapter of this text.
fn with_body(html: &str) -> Result<Vec<u8>, Error> {
    let mut w = work();
    w.chapters.truncate(1);
    w.chapters[0].body = html.into();
    build(&w, &options())
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot more than a head";

pub fn options() -> Options<'static> {
    Options {
        lang: Lang::En,
        modified: UNIX_EPOCH + Duration::from_secs(1_798_329_600),
        // Not drawn: these tests build many books.
        cover: Some(PNG),
        illustrations: &[],
    }
}

pub fn work() -> Work {
    let chapter = |id: &str, title: &str, body: &str| Chapter {
        site_id: Some(id.into()),
        title: title.into(),
        body: body.into(),
        ..Chapter::default()
    };
    Work {
        site: "ao3".into(),
        id: "7".into(),
        link: LINK.into(),
        title: "The <Lamp> & the Tide".into(),
        authors: vec!["ink_otter".into(), "Second & Co".into()],
        language: "en".into(),
        summary: "<p>A keeper loses <i>the</i> light.</p><p>And finds it.</p>".into(),
        notes: "<p>Thanks to everybody.</p>".into(),
        end_notes: String::new(),
        fandoms: vec!["Invented Harbour".into()],
        characters: vec!["Mira".into(), "Old Tam".into()],
        relationships: vec!["Mira & Old Tam".into()],
        tags: vec!["Slow Days".into(), "Mira".into()],
        rating: "General Audiences".into(),
        warnings: vec!["No Warnings".into()],
        series: vec![Series {
            title: "Harbour Lights".into(),
            number: Some(2),
            link: "/series/3".into(),
        }],
        status: Status::InProgress,
        published: "2026-01-31".into(),
        updated: "2026-12-26".into(),
        chapters: vec![
            chapter("101", "1. Evening", "<p>The lamp was cold.</p>"),
            chapter("102", "", "<p>The tide came <a href='#n1'>in</a>.</p>"),
            chapter("103", "3. Dawn", "Plain<br><br>text"),
        ],
    }
}

fn file<'a>(files: &'a [(String, Vec<u8>)], name: &str) -> &'a str {
    let found = files.iter().find(|(n, _)| n == &format!("OEBPS/{name}"));
    std::str::from_utf8(&found.unwrap_or_else(|| panic!("{name}")).1).unwrap()
}

#[test]
fn messy_html_is_put_in_order() {
    for (from, to) in [
        ("<P ALIGN=center>One<p>Two &amp; &nbsp;three&mdash;<br>x", "<p style=\"text-align:center\">One</p><p>Two &amp; \u{a0}three—<br/>x</p>"),
        ("<ul><li>a<li>b</ul>", "<ul><li>a</li><li>b</li></ul>"),
        ("a < b && c &foo; <!-- c -->", "<p>a &lt; b &amp;&amp; c &amp;foo; </p>"),
        ("one<br>two<p>three</p>four", "<p>one<br/>two</p><p>three</p><p>four</p>"),
        // Formatting around paragraphs moves into them.
        ("<i>a<p>b</p>c</i>", "<p><i>a</i></p><p><i>b</i></p><p><i>c</i></p>"),
        ("<b><ul><li>x</ul></b>", "<ul><li><b>x</b></li></ul>"),
        ("<h1>Big<p>head</h1>", "<h2>Big<br/>head</h2>"),
        // Parts without their list or table, and the other way round.
        ("<li>a</li> <li>b</li>", "<ul><li>a</li> <li>b</li></ul>"),
        ("<ul>x<ul><li>y</ul></ul>", "<ul><li>x<ul><li>y</li></ul></li></ul>"),
        ("<td>a<td>b", "<table><tbody><tr><td>a</td><td>b</td></tr></tbody></table>"),
        ("<table>loose<tr><td colspan=2>a<tr><td>b</table>", "<p>loose</p><table><tbody><tr><td colspan=\"2\">a</td></tr><tr><td>b</td></tr></tbody></table>"),
        ("<table><tr>lost</tr></table>", "<p>lost</p>"),
        ("<dl><dt>t<dd>d</dl><dl><dd>d</dl>", "<dl><dt>t</dt><dd>d</dd></dl><div><div>d</div></div>"),
        ("<ruby>k<rp>(</rp><rt>r</rt></ruby><rt>q</rt>", "<p><ruby>k<rt>r</rt></ruby><span>q</span></p>"),
        // Old elements for the look; colours and fonts are the reader's.
        ("<center><font size=5 color=red face=x>c</font></center>", "<div style=\"text-align:center\"><span style=\"font-size:x-large\">c</span></div>"),
        ("<details><summary>s</summary>t</details>", "<div><div>s</div>t</div>"),
        ("<o:p>x</o:p><blah>y</blah>", "<p>xy</p>"),
    ] {
        assert_eq!(clean(from), to, "{from}");
    }
    assert_eq!(clean(" <p> </p><script>x()</script>"), "");
    assert_eq!(
        plain("<p>One &amp; <b>t</b>wo</p><p>three<br>four"),
        "One & two three four"
    );
}

#[test]
fn hostile_html_becomes_harmless() {
    for (from, to) in [
        ("<p onclick=x() class=a data-x=1 style='color:red;text-align:right;background:url(http://e.example/a)'>x</p>", "<p style=\"text-align:right\">x</p>"),
        ("a<script>alert('<p>')</script><style>@import 'x'</style>b", "<p>ab</p>"),
        ("a<ScRiPt/x>evil", "<p>a</p>"),
        ("<svg onload=x()><script>x()</script><text>t</text></svg>", "<p>t</p>"),
        ("<form action=x>Say <input value=v><button>no</button><select><option>o</select></form>", "<div>Say no</div>"),
        // A stray menu does not swallow the rest.
        ("a<select>b<p>c", "<p>ab</p><p>c</p>"),
        ("<a href='java&#10;script:x()'>l</a>", "<p><span>l</span></p>"),
        ("<a href=' JAVASCRIPT:x()'>l</a><a href='data:text/html,x'>m</a>", "<p><span>l</span><span>m</span></p>"),
        ("<a href=\"http://e.example/a b?x=1&y='<\">l</a>", "<p><a href=\"http://e.example/a%20b?x=1&amp;y='%3C\">l</a></p>"),
        ("<a href=/works/8>l</a><a href=//e.example/>m</a><a href=x.html>n</a>", "<p><a href=\"https://site.example/works/8\">l</a><a href=\"https://e.example/\">m</a><span>n</span></p>"),
        ("<a href='http://\"><b>/'>l</a>", "<p><span>l</span></p>"),
        // Anchors: kept apart, unique, and links only to what is there.
        ("<p id='A 1'>x</p><p id='A 1'>y</p><a href='#A%201'>u</a><a href='#no'>v</a>", "<p id=\"u-_41_201\">x</p><p>y</p><p><a href=\"#u-_41_201\">u</a><a>v</a></p>"),
        ("x\u{0}\u{1}\u{ffff}y&#1;", "<p>xy&amp;#1;</p>"),
        ("<![CDATA[<b>&amp;]]>", "<p>&lt;b&gt;&amp;amp;</p>"),
        ("<p title='\"><script>'>x", "<p title=\"&quot;&gt;&lt;script&gt;\">x</p>"),
    ] {
        assert_eq!(clean(from), to, "{from}");
    }
}

#[test]
fn anchors_spaces_and_numbers_are_kept() {
    for (from, to) in [
        (
            "<ul><li value=5>x</ul><li value=3>y",
            "<ul><li>x</li></ul><ul><li>y</li></ul>",
        ),
        (
            "<span title=t><p>x</p><p>y</p></span>",
            "<p title=\"t\"><span>x</span></p><p><span>y</span></p>",
        ),
        (
            "<a href='http://a@b@c.example/'>x</a><a href='http://a.example:/'>y</a>",
            "<p><span>x</span><a href=\"http://a.example:/\">y</a></p>",
        ),
        (
            "<p><a href='#n'>1</a></p><a name=n><p>Note</p></a>",
            "<p><a href=\"#u-n\">1</a></p><p id=\"u-n\"><span>Note</span></p>",
        ),
        (
            "<a href='#n'>1</a><i id=n>\n<div id=m>x</div></i>",
            "<p><a href=\"#u-n\">1</a>\n<span id=\"u-n\"></span></p><div id=\"u-m\"><i>x</i></div>",
        ),
        (
            "<a href='#n'>1</a><h3><div id=n>x</div></h3>",
            "<p><a href=\"#u-n\">1</a></p><h3><span id=\"u-n\"></span>x</h3>",
        ),
        (
            "<pre><i>one</i>\n<i>two</i>\n    <b>three</b></pre>",
            "<pre><i>one</i>\n<i>two</i>\n    <b>three</b></pre>",
        ),
        (
            "<ol type=a reversed start=9><li value=5>x</ol>",
            "<ol type=\"a\" reversed=\"reversed\" start=\"9\"><li value=\"5\">x</li></ol>",
        ),
        (
            "<table><tfoot><tr><td>f<tbody><tr><td>b</table>",
            "<table><tbody><tr><td>b</td></tr><tr><td>f</td></tr></tbody></table>",
        ),
        (
            "<p style='text-align:center !important'>x",
            "<p style=\"text-align:center\">x</p>",
        ),
        (
            "<a href='http://a.example/#b#c'>x</a>",
            "<p><a href=\"http://a.example/#b%23c\">x</a></p>",
        ),
        (
            "<a href='http://a..b/'>x</a><a href='http://a.example:99999/'>y</a>",
            "<p><span>x</span><span>y</span></p>",
        ),
        (
            "<a href='https://a.example:8080/'>x</a>",
            "<p><a href=\"https://a.example:8080/\">x</a></p>",
        ),
    ] {
        assert_eq!(clean(from), to, "{from}");
    }
}

#[test]
fn pictures_become_links() {
    for (from, to) in [
        ("<img src='https://e.example/a.png' alt='A map'>", "<p><a class=\"media\" href=\"https://e.example/a.png\">[Picture: A map]</a></p>"),
        ("<img src='data:image/png;base64,xx'>", "<p><span class=\"media\">[Picture]</span></p>"),
        ("<a href=/x><img src=/a.png alt=B></a>", "<p><a href=\"https://site.example/x\"><span class=\"media\">[Picture: B]</span></a></p>"),
        ("<iframe src='https://e.example/v'>no frames</iframe>", "<p><a class=\"media\" href=\"https://e.example/v\">[Media]</a></p>"),
        ("<video><source src='https://e.example/v.mp4'>old</video>", "<p><a class=\"media\" href=\"https://e.example/v.mp4\">[Media]</a>old</p>"),
    ] {
        assert_eq!(clean(from), to, "{from}");
    }
}

// Pieces of HTML in any order. Each of the words has to survive.
fn soup(seed: u32) -> (String, usize) {
    const PIECES: &[&str] = &[
        "<p>",
        "</p>",
        "<b>",
        "</b>",
        "<i id=a>",
        "</i>",
        "<div>",
        "</div>",
        "<ul>",
        "</ul>",
        "<li>",
        "</li>",
        "<table>",
        "</table>",
        "<tr>",
        "</tr>",
        "<td>",
        "</td>",
        "<th>",
        "<tbody>",
        "</tbody>",
        "<caption>",
        "</caption>",
        "<dl>",
        "</dl>",
        "<dt>",
        "<dd>",
        "</dd>",
        "<ruby>",
        "</ruby>",
        "<rt>",
        "</rt>",
        "<a href=#a>",
        "<a href=/x>",
        "</a>",
        "<a name=b>",
        "<h1>",
        "</h1>",
        "<h3>",
        "<pre>",
        "</pre>",
        "<blockquote>",
        "</blockquote>",
        "<hr>",
        "<br/>",
        "<img src=//e.example/i alt=i>",
        "<ol start=x>",
        "<li value=4>",
        "<i title=t>",
        "</ol>",
        "<span title='>'",
        "<font size=2>",
        "</font>",
        "<center>",
        "</center>",
        "<bdo dir=rtl>",
        "<q>",
        "&",
        "&lt;",
        "<",
        ">",
        "'",
        "\"",
        " ",
        "\n",
        "<!-- - -->",
        "<select>",
        "<del>",
        "</del>",
        "<figure>",
        "<ins/>",
        "é",
    ];
    let mut x = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
    let mut next = |n: usize| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x as usize % n
    };
    let (mut out, mut words) = (String::new(), 0);
    for _ in 0..5 + next(60) {
        let piece = PIECES[next(PIECES.len())];
        out.push_str(piece);
        // An open quote or tag may swallow a word, as in a browser.
        if next(3) == 0 && !piece.starts_with("<span title") && piece != "<" {
            out.push_str("Wort ");
            words += 1;
        }
    }
    (out, words)
}

#[test]
fn any_soup_becomes_a_book_and_keeps_its_words() {
    for seed in 0..3000 {
        let (html, words) = soup(seed);
        let out = clean(&html);
        if !html.contains("<span") {
            assert_eq!(out.matches("Wort").count(), words, "{html}\n{out}");
        }
        if seed < 300 {
            with_body(&format!("x{html}")).unwrap_or_else(|e| panic!("{e}: {html}"));
        }
    }
}

#[test]
fn huge_and_deep_html() {
    let n = 50_000;
    for html in [
        "<div>".repeat(n) + "x",
        "<b><i>".repeat(n) + "x" + &"<p>y</p>".repeat(100),
        "<ul><li>".repeat(n) + "x",
        "<select>".repeat(n) + "x",
        "<table><tr><td>".repeat(n) + "x",
        "x<p ".to_string() + &(0..n).map(|i| format!("a{i} ")).collect::<String>(),
        "&".repeat(n) + "x",
        "<p>x</b></i>".repeat(n),
    ] {
        assert!(clean(&html).contains('x'));
    }
    // Long attributes are not repeated for every paragraph without end.
    let long = "y".repeat(100_000);
    for start in [
        format!("<span title='{long}'>"),
        format!("<a href='http://e.example/{}'>", &long[..3900]),
    ] {
        let out = clean(&(start + &"<p>x</p>".repeat(3000)));
        assert_eq!(
            out.matches('x').count() - out.matches("example").count(),
            3000
        );
        assert!(out.len() < 200_000, "{}", out.len());
    }
}

#[test]
fn a_link_around_blocks_stays_one_link() {
    for (from, to) in [
        (
            "<a id=n href='/x' title=t>One<p>Two</p>Three<p>Four</p>Five</a>",
            "<p><a id=\"u-n\" href=\"https://site.example/x\" title=\"t\">One</a></p><a href=\"https://site.example/x\"><p>Two</p><p>Three</p><p>Four</p></a><p><a href=\"https://site.example/x\">Five</a></p>",
        ),
        (
            "<i><a id=n href='/x'><p>a</p><ul><li>b</ul></a></i>",
            "<a id=\"u-n\" href=\"https://site.example/x\"><p><i>a</i></p><ul><li><i>b</i></li></ul></a>",
        ),
        (
            "<h2><a href='/x'><div>a</div><div>b</div></a></h2>",
            "<h2><a href=\"https://site.example/x\">a<br/>b</a></h2>",
        ),
        (
            "<a id=n href='/x'><hr></a>y",
            "<hr/><p><span id=\"u-n\"></span>y</p>",
        ),
    ] {
        assert_eq!(clean(from), to, "{from}");
        with_body(&format!("x{from}")).unwrap();
    }
}

// 20 chapters like this took 10 s and 1.5 GB.
#[test]
fn a_long_address_around_paragraphs_is_written_once() {
    let address = format!("http://e.example/{}", "&".repeat(3900));
    let html = format!("<a href='{address}'>{}</a>", "<p>x</p>".repeat(3000));
    let mut w = work();
    w.chapters = (0..20)
        .map(|i| Chapter {
            site_id: Some(i.to_string()),
            body: html.clone(),
            ..Chapter::default()
        })
        .collect();
    let files = package::files(&w, &options()).unwrap();
    let size: usize = files.iter().map(|(_, b)| b.len()).sum();
    assert!(size < 2 * 20 * html.len(), "{size}");
    let page = file(&files, "chapter-19.xhtml");
    assert_eq!(page.matches("<p>x</p>").count(), 3000);
    assert_eq!(page.matches("href=\"http://e").count(), 1);
    build(&w, &options()).unwrap();

    // Many such links, with text around the blocks.
    let link = format!("<a href='{address}'>x<p>y</p>z</a>");
    let out = clean(&link.repeat(50));
    assert_eq!(out.matches("<p>x</p><p>y</p><p>z</p></a>").count(), 50);
    assert_eq!(out.matches("href").count(), 50);
}

#[test]
fn short_paragraphs_keep_nested_formats() {
    let n = 5000;
    for (start, copy) in [
        ("<i><b><u>", "<p><i><b><u>x</u></b></i></p>"),
        (
            "<b><font size=4><strong>",
            "<p><b><span style=\"font-size:large\"><strong>x</strong></span></b></p>",
        ),
    ] {
        let out = clean(&(start.to_string() + &"<p>x</p>".repeat(n)));
        assert_eq!(out.matches(copy).count(), n);
    }
}

#[test]
fn a_book_past_the_limit_has_no_copies_of_formatting() {
    let mut w = work();
    let long = "The tide came in. ".repeat(100);
    w.chapters[0].body = format!("<b><p>One</p><p>{long}</p></b><p><i>Two</i></p>");
    w.chapters[1].body = "<b><p>Three</p></b>".into();
    let size = |files: &[(String, Vec<u8>)]| -> usize {
        let text = |n: &str| n.contains("chapter-") || n.contains("about");
        let pages = files.iter().filter(|(n, _)| text(n));
        pages.map(|(_, b)| b.len()).sum()
    };
    let whole = package::files(&w, &options()).unwrap();
    let limit = size(&whole);
    let same = package::files_within(&w, &options(), limit).unwrap();
    assert!(same == whole);
    assert!(file(&whole, "chapter-101.xhtml").contains("<p><b>One</b></p>"));
    // Also when the text alone is above the limit: the book is there.
    for limit in [limit - 1, 10] {
        let files = package::files_within(&w, &options(), limit).unwrap();
        let page = file(&files, "chapter-101.xhtml");
        assert!(page.contains(&format!("<p>One</p><p>{long}</p><p><i>Two</i></p>")));
        assert!(file(&files, "chapter-102.xhtml").contains("<p>Three</p>"));
        // The order of the chapters does not matter.
        let mut turned = w.clone();
        turned.chapters.reverse();
        let turned = package::files_within(&turned, &options(), limit).unwrap();
        assert_eq!(file(&turned, "chapter-101.xhtml"), page);
        check(&zip::write(&files).unwrap()).unwrap();
    }
}

#[test]
fn paragraphs_stay_apart_without_copies() {
    let html = "<p id=a align=center>one<object><div>two</div></object>three</p><p>four<object><div>five</div></object>six</p>";
    let [out] = Cleaner::new(LINK, Lang::En, false, &Files::new()).page([html]);
    assert_eq!(
        out,
        "<p id=\"u-a\">one</p><div>two</div><p>three</p><p>four</p><div>five</div><p>six</p>"
    );
}

// The limit grows with the source, so it holds for a book of any chapters.
#[test]
fn copies_of_formatting_are_limited_by_the_source() {
    let style = "text-align:center;text-indent:1.00000000000000000000000000001em";
    let start = format!("<i style='{style}'>").repeat(12);
    for n in [1000, 4000] {
        let html = start.clone() + &"<p>x".repeat(n);
        let out = clean(&html);
        assert_eq!(out.matches("x<").count(), n);
        assert!(out.len() < 151 * html.len(), "{}", out.len());
        // The formats farthest out go first, at most one of them in the middle
        // of the page.
        let kept: Vec<usize> = out.split("</p>").map(|p| p.matches("<i").count()).collect();
        let (first, last) = (kept[0], kept[n - 1]);
        assert!(kept[..n].is_sorted_by(|a, b| a >= b), "{kept:?}");
        assert!(
            first < 12 && last >= 1 && first - last <= 1,
            "{first} {last}"
        );
    }
}

#[test]
fn a_book_with_everything() {
    let mut w = work();
    w.chapters[0].notes = "<p>Look at <a href='#x'>the end</a>.</p>".into();
    w.chapters[0].end_notes = "<p id=x>Here.</p>".into();
    let mut o = options();
    let book = build(&w, &o).unwrap();
    let toc = |file: &str, title: &str| (file.to_string(), title.to_string());
    assert_eq!(
        check(&book).unwrap(),
        Contents {
            identifier: "urn:bookweave:ao3:7".into(),
            title: w.title.clone(),
            toc: vec![
                toc("about.xhtml", "About this work"),
                toc("chapter-101.xhtml", "1. Evening"),
                toc("chapter-102.xhtml", "Chapter 2"),
                toc("chapter-103.xhtml", "3. Dawn"),
            ],
        }
    );
    let files = zip::read(&book).unwrap();
    let opf = file(&files, "content.opf");
    for part in [
        "<dc:title>The &lt;Lamp&gt; &amp; the Tide</dc:title>",
        "<dc:language>en</dc:language>",
        "<dc:source>https://site.example/works/7</dc:source>",
        "<dc:creator id=\"author1\">Second &amp; Co</dc:creator>",
        "<dc:date>2026-01-31</dc:date>",
        "<dc:description>A keeper loses the light. And finds it.</dc:description>",
        "<dc:subject>Invented Harbour</dc:subject>",
        "<dc:subject>General Audiences</dc:subject>",
        "<meta property=\"belongs-to-collection\" id=\"series0\">Harbour Lights</meta>",
        "<meta refines=\"#series0\" property=\"group-position\">2</meta>",
        "<meta name=\"calibre:series_index\" content=\"2\"/>",
        "<meta property=\"dcterms:modified\">2026-12-27T00:00:00Z</meta>",
        "<item id=\"cover-image\" href=\"cover.png\" media-type=\"image/png\" properties=\"cover-image\"/>",
        "<meta name=\"cover\" content=\"cover-image\"/>",
        "<spine toc=\"ncx\">\n<itemref idref=\"about\"/>",
    ] {
        assert!(opf.contains(part), "{part}\n{opf}");
    }
    assert_eq!(opf.matches("<dc:subject>Mira</dc:subject>").count(), 1);
    let about = file(&files, "about.xhtml");
    for part in [
        "<a href=\"https://site.example/works/7\">",
        "<b>Status:</b> in progress",
        "<b>Updated:</b> 2026-12-26",
        "<a href=\"https://site.example/series/3\">Harbour Lights</a>, #2",
        "Thanks to everybody.",
    ] {
        assert!(about.contains(part), "{part}\n{about}");
    }
    let cover = |files: &[(String, Vec<u8>)]| {
        let found = files.iter().find(|(name, _)| name == "OEBPS/cover.png");
        found.unwrap().1.clone()
    };
    assert_eq!(cover(&files), PNG);
    // Without a given picture the cover is drawn, in the same place.
    o.cover = None;
    let drawn = zip::read(&build(&w, &o).unwrap()).unwrap();
    assert_eq!(file(&drawn, "content.opf"), opf);
    assert!(cover(&drawn).len() > 10_000);
    // A link from the notes to the end notes works.
    let first = file(&files, "chapter-101.xhtml");
    assert!(first.contains("href=\"#u-x\"") && first.contains("<p id=\"u-x\">"));

    // The title is not the key.
    let mut renamed = w.clone();
    renamed.title = "Another".into();
    assert_eq!(identifier(&renamed), identifier(&w));
}

#[test]
fn unchanged_chapters_stay_the_same() {
    let w = work();
    let old = zip::read(&build(&w, &options()).unwrap()).unwrap();
    let mut changed = w.clone();
    // One in front, one at the end, one corrected and renamed.
    changed.chapters.insert(
        0,
        Chapter {
            own_id: Some("a1".into()),
            body: "<p id=n1>New.</p>".into(),
            ..Chapter::default()
        },
    );
    changed.chapters.push(Chapter {
        site_id: Some("104".into()),
        title: "4".into(),
        body: "Last.".into(),
        ..Chapter::default()
    });
    changed.chapters[3].title = "Morning".into();
    changed.chapters[3].body = "<p>Rewritten.</p>".into();
    changed.title = "New name".into();
    changed.tags.clear();
    changed.updated = "2026-12-27".into();
    let new = zip::read(&build(&changed, &options()).unwrap()).unwrap();
    for name in ["chapter-101.xhtml", "chapter-102.xhtml"] {
        assert_eq!(file(&old, name), file(&new, name));
        let anchor = format!("id=\"{}\"", name.trim_end_matches(".xhtml"));
        assert!(file(&new, name).contains(&anchor));
    }
    assert_ne!(
        file(&old, "chapter-103.xhtml"),
        file(&new, "chapter-103.xhtml")
    );
    assert!(file(&new, "own-a1.xhtml").contains("New."));
}

#[test]
fn end_notes_stand_after_the_last_chapter() {
    let read = |w: &Work, o: &Options| zip::read(&build(w, o).unwrap()).unwrap();
    let mut w = work();
    let without = read(&w, &options());
    // Nothing to read is no page.
    w.end_notes = "<p> </p><script>x()</script>".into();
    assert_eq!(read(&w, &options()), without);

    w.end_notes = "<p>Tam <b>did</b> it. <a href='#n'>1</a></p><p id=n>Really.".into();
    let book = build(&w, &options()).unwrap();
    let toc = check(&book).unwrap().toc;
    assert_eq!(toc.len(), 5);
    assert_eq!(toc[4], ("end-notes.xhtml".into(), "End notes".into()));
    let with = zip::read(&book).unwrap();
    let page = file(&with, "end-notes.xhtml");
    assert!(page.contains("Tam <b>did</b> it. <a href=\"#u-n\">"));
    // The first page and the chapters do not know of it.
    for name in ["about", "chapter-101", "chapter-102", "chapter-103"] {
        let name = format!("{name}.xhtml");
        assert_eq!(file(&with, &name), file(&without, &name));
    }
    // Another chapter changes neither the page nor its place.
    w.chapters.push(Chapter {
        site_id: Some("104".into()),
        body: "Last.".into(),
        ..Chapter::default()
    });
    let book = build(&w, &options()).unwrap();
    let toc = check(&book).unwrap().toc;
    assert_eq!(toc[4].0, "chapter-104.xhtml");
    assert_eq!(toc[5].0, "end-notes.xhtml");
    let more = zip::read(&book).unwrap();
    for name in ["chapter-103.xhtml", "end-notes.xhtml"] {
        assert_eq!(file(&more, name), file(&with, name));
    }
    let ru = Options {
        lang: Lang::Ru,
        ..options()
    };
    let title = "<h1>Примечания в конце</h1>";
    assert!(file(&read(&w, &ru), "end-notes.xhtml").contains(title));
}

#[test]
fn names_of_chapters() {
    let name = |site: Option<&str>, own: Option<&str>| {
        chapter_name(&Chapter {
            site_id: site.map(str::to_string),
            own_id: own.map(str::to_string),
            ..Chapter::default()
        })
    };
    assert_eq!(name(Some("12"), None).unwrap(), "chapter-12");
    // A site's ID that becomes known later does not move the file.
    assert_eq!(name(None, Some("12")).unwrap(), "own-12");
    assert_eq!(name(Some("99"), Some("12")).unwrap(), "own-12");
    assert_eq!(
        name(Some("A/../b"), None).unwrap(),
        "chapter-_41_2f_2e_2e_2fb"
    );
    assert_ne!(name(Some("A"), None), name(Some("a"), None));
    assert_eq!(name(None, None), None);
    assert_eq!(name(Some(" "), None), None);
    assert_eq!(name(Some(&"x".repeat(151)), None), None);
}

#[test]
fn what_is_missing_is_an_error() {
    type Case = (&'static str, fn(&mut Work));
    let cases: &[Case] = &[
        ("site", |w| w.site = "AO 3".into()),
        ("work ID", |w| w.id = " ".into()),
        ("title", |w| w.title.clear()),
        ("link", |w| w.link = "javascript:x".into()),
        ("date", |w| w.updated = "26 Dec 2026".into()),
        ("no chapters", |w| w.chapters.clear()),
        ("chapter 2 has no text", |w| {
            w.chapters[1].body = "\n".into()
        }),
        ("chapter 2 has no text", |w| {
            w.chapters[1].body = "<p> <br></p><!-- x --><script>x</script>".into()
        }),
        ("chapter 3 has the ID", |w| {
            w.chapters[2].site_id = Some("101".into())
        }),
        ("chapter 1 has no usable ID", |w| {
            w.chapters[0].site_id = None
        }),
    ];
    for (part, change) in cases {
        let mut w = work();
        change(&mut w);
        match build(&w, &options()) {
            Err(Error::Work(s)) => assert!(s.contains(part), "{part}: {s}"),
            other => panic!("{part}: {:?}", other.map(|b| b.len())),
        }
    }
    let mut o = options();
    o.cover = Some(b"<html>");
    assert_eq!(build(&work(), &o), Err(Error::Cover));
    // What a site does not say is no error.
    let few = Work {
        site: "x".into(),
        id: "1".into(),
        language: "\"en".into(),
        link: LINK.into(),
        title: "T\u{1}\n  t".into(),
        chapters: work().chapters,
        ..Work::default()
    };
    assert_eq!(
        check(&build(&few, &options()).unwrap()).unwrap().title,
        "T t"
    );
}

#[test]
fn a_damaged_book_is_an_error() {
    let good = build(&work(), &options()).unwrap();
    for i in (0..good.len()).step_by(7) {
        assert!(check(&good[..i]).is_err());
    }
    let files = zip::read(&good).unwrap();
    type Files = Vec<(String, Vec<u8>)>;
    let expect = |change: &dyn Fn(&mut Files), part: &str| {
        let mut f = files.clone();
        change(&mut f);
        match check(&zip::write(&f).unwrap()) {
            Err(Error::Damaged(s)) => assert!(s.contains(part), "{part}: {s}"),
            other => panic!("{part}: {other:?}"),
        }
    };
    let edit = |name: &'static str, from: &'static str, to: &'static str| {
        move |f: &mut Files| {
            let entry = f.iter_mut().find(|(n, _)| n.ends_with(name)).unwrap();
            let text = String::from_utf8(entry.1.clone()).unwrap();
            assert!(text.contains(from), "{from}");
            entry.1 = text.replacen(from, to, 1).into_bytes();
        }
    };
    let page = "chapter-101.xhtml";
    expect(&|f| f.retain(|(n, _)| !n.contains("102")), "is missing");
    expect(&|f| f.push(("x.txt".into(), vec![])), "not listed");
    expect(&edit(page, "</p>", ""), "closed by");
    expect(&edit(page, "<p>", "<p onclick=\"x\">"), "onclick");
    expect(&edit(page, "<p>", "<p style=\"a:url(x)\">"), "style");
    expect(&edit(page, "<p>", "<script/><p>"), "script");
    expect(
        &edit(page, "<p>", "<img src=\"https://e.example/\" alt=\"\"/><p>"),
        "nowhere",
    );
    let no_picture = "<img src=\"about.xhtml\" alt=\"\"/><p>";
    expect(&edit(page, "<p>", no_picture), "nowhere");
    let silent = "<img src=\"cover.png\"/><p>";
    expect(&edit(page, "<p>", silent), "description");
    expect(&edit(page, "<p>", "<a href=\"#q\">x</a><p>"), "nowhere");
    expect(&edit("style.css", "body", "@import 'x';body"), "loads");
    expect(&edit("nav.xhtml", "chapter-103", "chapter-101"), "contents");
    expect(&edit("toc.ncx", "3. Dawn", "Dawn"), "contents");
    expect(
        &edit("content.opf", "<dc:title>", "<dc:title/><dc:title>"),
        "title",
    );
    expect(
        &edit("content.opf", "<itemref idref=\"chapter-102\"/>", ""),
        "contents",
    );
}

#[test]
fn times() {
    let at = |s| package::timestamp(UNIX_EPOCH + Duration::from_secs(s));
    assert_eq!(at(0), "1970-01-01T00:00:00Z");
    assert_eq!(at(951_868_799), "2000-02-29T23:59:59Z");
    assert_eq!(at(951_868_800), "2000-03-01T00:00:00Z");
    assert_eq!(at(4_107_542_399), "2100-02-28T23:59:59Z");
}

/// After the limit the rest is one text, with every word in its place and
/// the blocks apart; before it nothing changes.
#[test]
fn a_full_tree_keeps_its_text() {
    use super::soup::{parse, parse_within};
    let html = "<div><p>a1<b class=c>b1</b>c1</p><p>d1<i>e1</i>f1<br>g1<ul><li>h1</ul></div>i1\
        <!-- k --><script>l</script>&amp;<ruby>j1<rp>(</rp><rt>k1</rt><rp>)</rp></ruby><p>l1</p>\
        <table><tr><td>m1</td><td>n1</td></tr><tr><td>o1</td></tr></table><p>p1</p>\
        <dl><dt>q1<dd>r1</dl><tr><td>s1</td></tr><p>t1<a href=\"/w\"><div>u1</div>v1</a><p>w1";
    let all: String = ('a'..='w').map(|c| format!("{c}1")).collect();
    let page = |limit| {
        let files = Files::new();
        let mut cleaner = Cleaner::new(LINK, Lang::En, true, &files);
        cleaner.limit = limit;
        let [out] = cleaner.page([html]);
        out
    };
    for limit in 0..120 {
        let text = plain(&page(limit));
        let words: String = text.chars().filter(char::is_ascii_alphanumeric).collect();
        assert_eq!(words, all, "{limit}");
    }
    assert_eq!(page(120), clean(html));
    assert_eq!(parse_within(html, 120), parse(html));
    let full = parse_within("<p>a<b>b</b></p>c<p>d<br>e", 0);
    assert_eq!(full, [Node::Text("\nab\nc\nd\ne".into())]);
}

/// A page has the limit, see `soup::PAGE`: it is reached by attributes here.
#[test]
fn a_page_of_too_many_parts_keeps_its_text() {
    let attrs: String = (0..40).map(|i| format!(" a{i}")).collect();
    let many = format!("<b{attrs}>x</b>").repeat(23_000);
    let out = clean(&format!("{many}<p>one<p><i>two</i>"));
    assert_eq!(out.matches("<b>x</b>").count(), 23_000);
    assert!(out.ends_with("<p>one</p><p><i>two</i></p>"));
    let out = clean(&format!("{many}{many}<p>one<p><i>two</i>"));
    assert!((23_000..24_000).contains(&out.matches("<b>x</b>").count()));
    assert_eq!(out.matches('x').count(), 46_000);
    assert!(out.ends_with("x\none\ntwo</p>"));
}

/// A book of soup for EPUBCheck: `cargo test write_soup -- --ignored`.
#[test]
#[ignore]
fn write_soup() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/scratch");
    std::fs::create_dir_all(&dir).unwrap();
    let mut w = work();
    w.end_notes = format!("x{}", soup(1).0);
    w.chapters = (0..3000)
        .map(|i| Chapter {
            own_id: Some(i.to_string()),
            body: format!("x{}", soup(i).0),
            ..Chapter::default()
        })
        .collect();
    // Half of them with a picture, the others with the link in its place.
    let mut illustration = pictures::loaded(1, "i", 1);
    for c in w.chapters.iter_mut().step_by(2) {
        c.body = c.body.replace("//e.example/i", "https://e.example/2");
    }
    illustration.address = "https://e.example/2".into();
    let cover = pictures::loaded(2, "cover", 2).file;
    let options = Options {
        illustrations: &[illustration],
        cover: Some(&cover),
        ..options()
    };
    std::fs::write(dir.join("soup.epub"), build(&w, &options).unwrap()).unwrap();
}
