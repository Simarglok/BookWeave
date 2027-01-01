//! A page made to do harm does not fill the memory. Alone in its program,
//! because it counts the bytes that all threads hold.

use bookweave::book::{build, Illustration, Lang, Options};
use bookweave::work::{Chapter, Work};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::UNIX_EPOCH;

struct Counting;
static HELD: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
/// All memory that was asked for. Large pieces that are given back may stay
/// with the program for a while, so it must not be much more than the peak.
static ASKED: AtomicUsize = AtomicUsize::new(0);

fn add(n: usize) {
    PEAK.fetch_max(HELD.fetch_add(n, Relaxed) + n, Relaxed);
    ASKED.fetch_add(n, Relaxed);
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        add(l.size());
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        HELD.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
}
#[global_allocator]
static COUNTING: Counting = Counting;

/// The peak and the sum of the memory for a book of one chapter, in MB.
fn cost(body: String, illustrations: &[Illustration]) -> (usize, usize) {
    let work = Work {
        site: "example".into(),
        id: "1".into(),
        link: "https://site.example/works/1".into(),
        title: "Small elements".into(),
        chapters: vec![Chapter {
            site_id: Some("1".into()),
            body,
            ..Chapter::default()
        }],
        ..Work::default()
    };
    let options = Options {
        lang: Lang::En,
        modified: UNIX_EPOCH,
        cover: None,
        illustrations,
    };
    let (held, asked) = (HELD.load(Relaxed), ASKED.load(Relaxed));
    PEAK.store(held, Relaxed);
    build(&work, &options).unwrap();
    let mb = |n: usize| n / 1_000_000;
    (
        mb(PEAK.load(Relaxed) - held),
        mb(ASKED.load(Relaxed) - asked),
    )
}

#[test]
fn many_small_elements() {
    // Before #40: 52 at the peak; with formats 129, and 1223 in all, of which
    // the Mac kept most.
    let paragraphs = "<p>x".repeat(100_000);
    let (peak, _) = cost(paragraphs.clone(), &[]);
    assert!(peak < 35, "{peak} MB");
    let formats = "<i style=\"font-weight:bold\">".repeat(12);
    let (peak, asked) = cost(formats + &paragraphs, &[]);
    assert!(peak < 115 && asked < 650, "{peak} MB, {asked} MB in all");

    // As many pictures as one work may have, and as large together.
    let pictures: Vec<Illustration> = (0..300)
        .map(|key| Illustration {
            key,
            address: format!("https://p.example/{key}"),
            file: [
                b"\xff\xd8\xff".as_slice(),
                &vec![(key % 251) as u8; 166_000 + key as usize],
            ]
            .concat(),
        })
        .collect();
    let text = pictures
        .iter()
        .map(|p| format!("<img src='{}'>", p.address));
    let (peak, _) = cost(text.collect(), &pictures);
    // Beside the 50 MB of the pictures themselves.
    assert!(peak < 160, "{peak} MB");
}
