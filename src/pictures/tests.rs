//! No test here leaves this computer: the invented site is a listener on it,
//! which only the relaxed rules of a test let through.

use super::address::{allowed, is_near, is_outside, of_page, Outside};
use super::loader::{read, step, Next};
use super::web::{ask, config, follow};
use super::*;
use crate::store::{Library, Offer};
use crate::work::{Chapter, Work};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use std::io::{Cursor, Read, Write};
use std::net::{IpAddr, TcpListener};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use ureq::unversioned::resolver::DefaultResolver;
use url::Url;

#[test]
fn only_https_to_other_sites() {
    let asked = |address: &str| of_page(address).map(String::from);
    let same = "https://p.example/a.pnj?x=1";
    assert_eq!(asked(same).as_deref(), Some(same));
    assert_eq!(
        asked("http://p.example/a#b").as_deref(),
        Some("https://p.example/a")
    );
    for refused in [
        "ftp://p.example/a",
        "data:image/png;base64,AAAA",
        "/a.png",
        "https://p.example:8443/a",
        "http://p.example:8080/a",
        "https://user@p.example/a",
        "https://:secret@p.example/a",
        "https://archiveofourown.org/a.png",
        "https://media.ArchiveOfOurOwn.org./a.png",
        "https://ficbook.net/a.png",
    ] {
        assert_eq!(asked(refused), None, "{refused}");
    }
    assert!(asked("https://notao3.org/a").is_some());
    assert!(!allowed(&Url::parse("http://p.example/a").unwrap()));
}

#[test]
fn own_computer_and_home_network_are_refused() {
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    for inside in [
        "0.0.0.0",
        "10.1.2.3",
        "100.64.0.1",
        "100.127.9.9",
        "127.0.0.1",
        "127.9.9.9",
        "169.254.169.254",
        "172.16.0.1",
        "172.31.255.1",
        "192.0.0.1",
        "192.168.1.1",
        "198.18.0.1",
        "224.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "::127.0.0.1",
        "::ffff:127.0.0.1",
        "::ffff:192.168.1.1",
        "64:ff9b::192.168.1.1",
        "64:ff9b:1::1",
        "2002:c0a8:0101::1",
        "2001::1",
        "2001:db8::1",
        "fc00::1",
        "fd12::1",
        "fe80::1",
        "fec0::1",
        "ff02::1",
    ] {
        assert!(!is_outside(ip(inside)), "{inside}");
    }
    for outside in [
        "1.1.1.1",
        "100.63.0.1",
        "100.128.0.1",
        "172.15.0.1",
        "172.32.0.1",
        "192.167.1.1",
        "223.255.255.1",
        "::ffff:1.1.1.1",
        "64:ff9b::1.1.1.1",
        "2606:4700::1111",
        "2a00:1450::1",
        "2002:101:101::1",
    ] {
        assert!(is_outside(ip(outside)), "{outside}");
    }
    // The printer at home has a public address too.
    let own = Some(ip("2a00:1450:7:1::5"));
    assert!(is_near(ip("2a00:1450:7:2::9"), own));
    assert!(!is_near(ip("2a00:1450:8:1::5"), own));
    assert!(is_near(ip("1.2.3.9"), Some(ip("1.2.3.4"))));
    assert!(!is_near(ip("1.2.3.9"), None));
}

/// Answers one request after the other and returns what was asked.
fn site(answers: Vec<String>) -> (Url, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/a", listener.local_addr().unwrap());
    let served = std::thread::spawn(move || {
        let answer = |answer: String| {
            let (mut stream, _) = listener.accept().unwrap();
            let mut head = vec![];
            while !head.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                stream.read_exact(&mut byte).unwrap();
                head.push(byte[0]);
            }
            let _ = stream.write_all(answer.as_bytes());
            String::from_utf8(head).unwrap()
        };
        answers.into_iter().map(answer).collect()
    });
    (Url::parse(&url).unwrap(), served)
}

fn load(url: Url, allowed: fn(&Url) -> bool, size: u64) -> Result<Vec<u8>, Trouble> {
    follow(url, allowed, size, Duration::from_secs(20), |url, left| {
        ask(url, config(left, false), DefaultResolver::default())
    })
}

#[test]
fn a_request_says_only_who_asks() {
    let answers = vec![
        "HTTP/1.1 302 Found\r\nLocation: /b?c\r\nSet-Cookie: a=b\r\nContent-Length: 0\r\n\r\n"
            .into(),
        "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc".into(),
    ];
    let (url, served) = site(answers);
    let host = format!("host: 127.0.0.1:{}", url.port().unwrap());
    assert_eq!(load(url, |_| true, 3).unwrap(), b"abc");
    let asked = served.join().unwrap();
    for (head, path) in asked.iter().zip(["/a", "/b?c"]) {
        let mut lines: Vec<String> = head.trim_end().lines().map(str::to_lowercase).collect();
        assert_eq!(lines.remove(0), format!("get {path} http/1.1"));
        lines.sort();
        let agent = format!("user-agent: {}", crate::sites::user_agent()).to_lowercase();
        let accept = "accept: image/jpeg, image/png, image/webp, image/gif";
        assert_eq!(lines, ["accept-encoding: gzip", accept, &host, &agent]);
    }
}

#[test]
fn limits_of_an_answer() {
    let ok = |body: &str| format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}");
    let (url, _) = site(vec![ok("abcd")]);
    let large = load(url, |_| true, 3).unwrap_err();
    assert_eq!((large.why.as_str(), large.again), ("too large", None));

    let status = |line: &str| {
        let (url, _) = site(vec![format!(
            "HTTP/1.1 {line}\r\nContent-Length: 0\r\n\r\n"
        )]);
        load(url, |_| true, 3).unwrap_err().again
    };
    assert_eq!(status("404 Not Found"), None);
    assert_eq!(status("403 Forbidden"), None);
    assert_eq!(status("503 Busy"), Some(Duration::ZERO));
    let wait = status("429 Busy\r\nRetry-After: 7200");
    assert_eq!(wait, Some(Duration::from_secs(7200)));

    // For ever in a circle.
    let to = "HTTP/1.1 301 Moved\r\nLocation: /a\r\nContent-Length: 0\r\n\r\n";
    let (url, _) = site(vec![to.into(); 6]);
    assert_eq!(
        load(url, |_| true, 3).unwrap_err().why,
        "too many redirects"
    );
}

/// The target of a redirect is looked at like the first address.
#[test]
fn a_redirect_leads_nowhere_else() {
    let to =
        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/secret\r\nContent-Length: 0\r\n\r\n";
    let (url, _) = site(vec![to.into()]);
    let refused = load(url, |url| url.port() != Some(1), 3).unwrap_err();
    assert_eq!(refused.again, None);
    assert!(refused.why.contains("redirect"), "{}", refused.why);
}

/// With the resolver of the program no connection is made to this computer,
/// whether it is named by number or by name.
#[test]
fn a_name_that_leads_here_is_refused() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    for host in [
        "localhost",
        "127.0.0.1",
        "2130706433",
        "[::1]",
        "[::ffff:127.0.0.1]",
    ] {
        let url = Url::parse(&format!("http://{host}:{port}/")).unwrap();
        let config = config(Duration::from_secs(20), false);
        let error = ask(&url, config, Outside::default()).unwrap_err();
        assert!(error.to_string().contains("its network"), "{host}: {error}");
    }
    assert!(listener.accept().is_err());
}

fn file(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    let picture = RgbaImage::from_fn(width, height, |x, _| {
        Rgba([200, (x * 255 / width) as u8, 40, 255])
    });
    let picture = DynamicImage::from(picture);
    let picture = match format {
        ImageFormat::Jpeg => picture.to_rgb8().into(),
        _ => picture,
    };
    let mut out = Cursor::new(vec![]);
    picture.write_to(&mut out, format).unwrap();
    out.into_inner()
}

#[test]
fn a_picture_is_told_by_its_content_and_written_anew() {
    for format in [
        ImageFormat::Jpeg,
        ImageFormat::Png,
        ImageFormat::WebP,
        ImageFormat::Gif,
    ] {
        let picture = still::read(&file(640, 360, format), 1600, 2400).unwrap();
        assert_eq!(picture.dimensions(), (640, 360), "{format:?}");
    }
    // What a camera notes, with the order to turn it.
    let mut turned = file(640, 360, ImageFormat::Jpeg);
    let exif =
        b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0Secret Street 5";
    let mut part = vec![0xff, 0xe1];
    part.extend((exif.len() as u16 + 2).to_be_bytes());
    part.extend(exif);
    turned.splice(2..2, part);
    let picture = still::read(&turned, 1600, 2400).unwrap();
    assert_eq!(picture.dimensions(), (360, 640));
    let new = still::jpeg(&picture).unwrap();
    assert!(!new.windows(6).any(|w| w == b"Secret") && !new.windows(4).any(|w| w == b"Exif"));
    // Larger than any cover.
    let picture = still::read(&file(4000, 3000, ImageFormat::Jpeg), 1600, 2400).unwrap();
    assert_eq!(picture.dimensions(), (1600, 1200));
}

#[test]
fn what_is_no_picture_or_too_much_is_refused() {
    let read = |data: &[u8]| still::read(data, 1600, 2400);
    assert!(read(b"").is_none());
    assert!(read(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>").is_none());
    assert!(read(b"BM\0\0\0\0\0\0\0\0\0\0\0\0").is_none());
    let png = file(640, 360, ImageFormat::Png);
    assert!(read(&png[..60]).is_none());
    // A few bytes that claim to be a picture of 15 000 by 15 000.
    let mut claims = png.clone();
    claims[16..20].copy_from_slice(&15_000u32.to_be_bytes());
    claims[20..24].copy_from_slice(&15_000u32.to_be_bytes());
    let sum = crc32(&claims[12..29]);
    claims[29..33].copy_from_slice(&sum.to_be_bytes());
    let begun = std::time::Instant::now();
    assert!(read(&claims).is_none());
    assert!(begun.elapsed() < Duration::from_secs(1));
    let mut gif = file(64, 64, ImageFormat::Gif);
    gif[6..10].copy_from_slice(&[0xff; 4]);
    assert!(read(&gif).is_none());
}

/// A file that is at fault is not loaded again, an answer of the site is.
#[test]
fn what_another_attempt_would_not_change() {
    let useless = |data: &[u8]| read(data).unwrap_err().useless;
    assert!(useless(&file(90, 60, ImageFormat::Png)[..60]));
    assert!(useless(&vec![0; 2_000_000]));
    assert!(!useless(b"<html>Come back later</html>"));
}

/// A part of a WebP file that says it has this length.
fn claimed(name: &[u8], length: u32, body: &[u8]) -> Vec<u8> {
    [name, &length.to_le_bytes(), body].concat()
}
fn whole(name: &[u8], body: &[u8]) -> Vec<u8> {
    let mut part = claimed(name, body.len() as u32, body);
    part.resize(part.len().next_multiple_of(2), 0);
    part
}
fn webp(parts: &[Vec<u8>]) -> Vec<u8> {
    let all = [b"WEBP".to_vec(), parts.concat()].concat();
    whole(b"RIFF", &all)
}

#[test]
fn a_webp_file_is_not_believed() {
    let read = |data: &[u8]| still::read(data, 1600, 2400).map(|p| p.dimensions());
    let simple = file(640, 360, ImageFormat::WebP);
    assert_eq!(&simple[12..16], b"VP8L");
    let image = simple[12..].to_vec();
    let canvas = |flags: u8, w: u32, h: u32| {
        let (w, h) = ((w - 1).to_le_bytes(), (h - 1).to_le_bytes());
        whole(b"VP8X", &[&[flags, 0, 0, 0], &w[..3], &h[..3]].concat())
    };
    // Notes of four gigabytes that are not there.
    let notes = claimed(b"EXIF", 0xffff_fff0, b"MM");
    let bomb = webp(&[canvas(8, 640, 360), image.clone(), notes]);
    assert!(webp::plain(&bomb).unwrap().len() < bomb.len() + 20);
    assert_eq!(read(&bomb), Some((640, 360)));
    // A small canvas around an image that is far too large.
    let large = [
        b"\x10\0\0\x9d\x01\x2a".as_slice(),
        &[0xff, 0x3f, 0xff, 0x3f],
        &[0; 90],
    ];
    let large = whole(b"VP8 ", &large.concat());
    assert_eq!(read(&webp(&[canvas(0, 640, 360), large.clone()])), None);
    assert_eq!(read(&webp(&[large])), None);
    // Its tables could fill the memory.
    let mut packed = image[8..].to_vec();
    packed.resize((4 << 20) + 1, 0);
    assert_eq!(read(&webp(&[whole(b"VP8L", &packed)])), None);
    // What is honest: turned by the camera, moving, cut off.
    let turn = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    let turned = webp(&[canvas(8, 640, 360), image.clone(), whole(b"EXIF", turn)]);
    assert_eq!(read(&turned), Some((360, 640)));
    let frame = whole(b"ANMF", &[&[0; 16][..], &image].concat());
    let moving = webp(&[
        canvas(2, 640, 360),
        whole(b"ANIM", &[0; 6]),
        frame.clone(),
        frame,
    ]);
    assert_eq!(read(&moving), Some((640, 360)));
    assert_eq!(read(&simple[..simple.len() - 9]), None);
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |sum, &byte| {
        (0..8).fold(sum ^ u32::from(byte), |s, _| {
            (s >> 1) ^ (0xedb8_8320 & (s & 1).wrapping_neg())
        })
    })
}

/// Answers by address, and keeps what was asked.
#[derive(Default)]
struct Invented {
    asked: Mutex<Vec<String>>,
}
impl Web for Arc<Invented> {
    fn load(&self, address: &str) -> Result<Vec<u8>, Trouble> {
        self.asked.lock().unwrap().push(address.into());
        match address.rsplit('/').next().unwrap() {
            "wide.pnj" => Ok(file(1280, 720, ImageFormat::Jpeg)),
            "line.png" => Ok(file(900, 60, ImageFormat::Png)),
            "busy.png" => Err(Trouble {
                busy: true,
                ..Trouble::passing("HTTP 503")
            }),
            "page.jpg" => Ok(b"<html>".to_vec()),
            _ => Err(Trouble::lasting("HTTP 404")),
        }
    }
}

#[test]
fn each_picture_is_loaded_once() {
    let name = format!("bookweave-pictures-{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&folder);
    let library = Arc::new(Mutex::new(Library::open(&folder).unwrap()));
    let (web, weak) = (Arc::new(Invented::default()), Arc::downgrade(&library));
    // The busy site is another one.
    let at = |name: &str| {
        let host = if name.starts_with("busy") { "q" } else { "p" };
        format!("http://{host}.example/{name}")
    };
    let images = ["wide.pnj", "line.png", "gone.png", "page.jpg", "busy.png"]
        .map(|name| format!("<img src=\"{}\">", at(name)));
    let work = Work {
        site: "ao3".into(),
        id: "7".into(),
        link: "https://site.example/works/7".into(),
        title: "The Lamp".into(),
        chapters: vec![Chapter {
            site_id: Some("1".into()),
            body: format!("<p>{}</p><p>Text</p>", images.concat()),
            ..Chapter::default()
        }],
        ..Work::default()
    };
    let now = UNIX_EPOCH + Duration::from_secs(1_798_329_600);
    library.lock().unwrap().save(&work, now).unwrap();
    let cover = || {
        let library = library.lock().unwrap();
        library.listed_work("ao3", "7").unwrap().unwrap().cover
    };
    for _ in 0..5 {
        // Nobody is asked before all have been tried.
        assert!(cover().loading);
        assert_eq!(cover().offer, Offer::Nothing);
        assert_eq!(step(&weak, &web, now), Next::Pause);
    }
    assert_eq!((cover().loading, cover().offer), (false, Offer::Ask));
    let covers = library.lock().unwrap().covers("ao3", "7").unwrap().unwrap();
    assert_eq!(covers.pictures.len(), 1);
    assert_eq!(web.asked.lock().unwrap().len(), 5);

    // After an update those that gave no picture once more, but not at once.
    // Then only the busy one.
    let hours = |n: u64| now + Duration::from_secs(n * 60 * 60);
    let wait = Duration::from_secs(600);
    library.lock().unwrap().save(&work, now).unwrap();
    for (early, due) in [(0, 1), (24, 25), (192, 193)] {
        assert_eq!(step(&weak, &web, hours(early)), Next::Wait(wait));
        assert_eq!(step(&weak, &web, hours(due)), Next::Pause);
        if due == 1 {
            assert_eq!(step(&weak, &web, hours(due)), Next::Pause);
            assert_eq!(step(&weak, &web, hours(due)), Next::Pause);
        }
    }
    assert_eq!(step(&weak, &web, hours(9999)), Next::Wait(wait));
    let asked = web.asked.lock().unwrap()[5..].to_vec();
    let names = ["busy.png", "gone.png", "page.jpg", "busy.png", "busy.png"];
    assert_eq!(asked, names.map(at));
    // After its last attempt too, the site is left alone for other works.
    let mut other = work.clone();
    other.id = "8".into();
    other.chapters[0].body = format!("<img src=\"{}\">Text", at("busy.png"));
    library.lock().unwrap().save(&other, hours(194)).unwrap();
    assert_eq!(step(&weak, &web, hours(194)), Next::Wait(wait));
    assert_eq!(step(&weak, &web, hours(193 + 168)), Next::Pause);
    drop(library);
    assert_eq!(step(&weak, &web, SystemTime::now()), Next::End);
    let _ = std::fs::remove_dir_all(&folder);
}

/// From the page of a site to the book, with one request for each address.
#[test]
fn the_pictures_of_the_text_come_into_the_book() {
    let name = format!("bookweave-illustrations-{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&folder);
    let library = Arc::new(Mutex::new(Library::open(&folder).unwrap()));
    let (web, weak) = (Arc::new(Invented::default()), Arc::downgrade(&library));
    let image = |name: &str| format!("<img src=\"http://p.example/{name}\">");
    let chapter = |id: &str, body: String| Chapter {
        site_id: Some(id.into()),
        body,
        ..Chapter::default()
    };
    let (wide, line) = (image("wide.pnj"), image("line.png"));
    let work = Work {
        site: "ao3".into(),
        id: "7".into(),
        link: "https://site.example/works/7".into(),
        title: "The Lamp".into(),
        chapters: vec![
            chapter("1", format!("{wide}One")),
            chapter("2", format!("Two{line}Three{line}{}", image("gone.png"))),
        ],
        ..Work::default()
    };
    let now = UNIX_EPOCH + Duration::from_secs(1_798_329_600);
    let listed = || {
        let library = library.lock().unwrap();
        library.listed_work("ao3", "7").unwrap().unwrap()
    };
    library.lock().unwrap().save(&work, now).unwrap();
    let lang = crate::book::Lang::En;
    let build = || library.lock().unwrap().build_book("ao3", "7", lang);
    build().unwrap();
    for _ in 0..3 {
        assert_eq!(step(&weak, &web, now), Next::Pause);
    }
    assert_eq!(listed().cover.offer, Offer::Ask);
    assert!(!listed().pictures.changed);
    assert_eq!(step(&weak, &web, now), Next::Go);
    assert!(matches!(step(&weak, &web, now), Next::Wait(_)));
    assert_eq!(web.asked.lock().unwrap().len(), 3);
    let now = listed();
    assert!(now.pictures.changed && !now.pictures.loading);
    assert_eq!(now.pictures.missing, 1);
    let epub = library.lock().unwrap().read_book(&now).unwrap().unwrap().1;
    let has = |name: &[u8]| epub.windows(name.len()).any(|w| w == name);
    assert!(has(b"OEBPS/picture-1.jpg") && has(b"OEBPS/picture-2.jpg"));
    assert!(!has(b"OEBPS/picture-3.jpg"));
    drop(library);
    let _ = std::fs::remove_dir_all(&folder);
}
