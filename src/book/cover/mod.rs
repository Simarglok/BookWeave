//! The cover of a book: a picture the author put at the beginning of the work
//! (`offered.rs`, `picture.rs`), if the reader has chosen it, or the one that
//! BookWeave draws.
//!
//! The drawn one has a dark ground, the title, the authors and seven interwoven
//! threads (the look "Threads", see docs/decisions.md).
//!
//! Colour and threads come from the site and the ID of the work, so they stay
//! after every update. A change of [`COLOURS`] or [`threads`] gives the books
//! that readers already know another cover.
//!
//! The same work gives the same bytes on every system. So the numbers here are
//! only added, multiplied, divided and rooted: `f32::sin` and the like may
//! differ in the last digit from one system to the next.

mod canvas;
mod offered;
mod picture;
mod text;

#[cfg(test)]
mod tests;

pub use offered::{offered, Offered};
pub use picture::{fits, with_picture};

use crate::work::Work;
use canvas::Canvas;
use text::{Block, AUTHORS, TITLE};

/// Two to three, and large enough for what Apple, Amazon and Kobo ask for.
pub const WIDTH: usize = 1600;
pub const HEIGHT: usize = 2400;
/// Most measures were set for a cover 200 wide.
const UNIT: f32 = WIDTH as f32 / 200.0;

const SIDE: f32 = 18.0 * UNIT;
const TOP: f32 = 22.0 * UNIT;
/// The text ends here, above the highest thread.
const BOTTOM: f32 = 172.0 * UNIT;
/// Between the title and the authors.
const GAP: f32 = 10.0 * UNIT;

/// Ground and threads. White letters are easy to read on every ground, and
/// each ground has a brightness of its own, for readers that show only grey.
const COLOURS: [([u8; 3], [u8; 3]); 10] = [
    ([0x16, 0x24, 0x4a], [0xa3, 0xb4, 0xf0]), // ink
    ([0x4a, 0x1a, 0x35], [0xe6, 0xa3, 0xc8]), // plum
    ([0x1b, 0x3f, 0x24], [0x9f, 0xd3, 0xa4]), // forest
    ([0x3a, 0x2a, 0x6a], [0xb9, 0x9c, 0xf0]), // violet
    ([0x1d, 0x4a, 0x46], [0x8f, 0xd0, 0xc4]), // teal
    ([0x2c, 0x44, 0x70], [0x9d, 0xb9, 0xea]), // blue
    ([0x77, 0x32, 0x40], [0xeb, 0xa9, 0xa4]), // wine
    ([0x6b, 0x45, 0x28], [0xe5, 0xbf, 0x95]), // umber
    ([0x56, 0x5a, 0x27], [0xd6, 0xd5, 0x90]), // olive
    ([0x4c, 0x5f, 0x6b], [0xb9, 0xd0, 0xde]), // slate
];

/// A PNG file for the work. Its texts have tidy lines, see [`super::checked`].
pub fn draw(work: &Work) -> Vec<u8> {
    let (mut canvas, ground, light) = ground(work);
    let (title, authors) = blocks(work);
    let mut top = TOP;
    if let Some(title) = title {
        title.draw(&mut canvas, SIDE, top, canvas::Ink::White);
        top += title.height() + GAP;
    }
    if let Some(authors) = authors {
        authors.draw(&mut canvas, SIDE, top, canvas::Ink::Light);
    }
    canvas.png(ground, light)
}

/// The ground of the work with its threads, and the two colours.
fn ground(work: &Work) -> (Canvas, [u8; 3], [u8; 3]) {
    let mut chance = Chance::new(&work.site, &work.id);
    let (ground, light) = COLOURS[chance.below(COLOURS.len())];
    let mut canvas = Canvas::new(WIDTH, HEIGHT);
    threads(&mut canvas, &mut chance);
    (canvas, ground, light)
}

/// Title and authors in the sizes that fit. None for a text whose letters the
/// fonts do not have.
fn blocks(work: &Work) -> (Option<Block>, Option<Block>) {
    let width = WIDTH as f32 - 2.0 * SIDE;
    let names: Vec<String> = work
        .authors
        .iter()
        .filter_map(|a| AUTHORS.known(a))
        .collect();
    let authors = (!names.is_empty()).then(|| {
        let largest = 12.4 * UNIT;
        AUTHORS.fit(&names.join(", "), largest, width, 3.0 * 1.2 * largest)
    });
    let title = TITLE.known(&work.title).map(|title| {
        let letters = title.chars().count();
        let word = title.split(' ').map(|w| w.chars().count()).max();
        let largest = if letters > 40 {
            19.2
        } else if letters > 16 || word > Some(8) {
            26.0
        } else {
            31.0
        };
        let below = authors.as_ref().map_or(0.0, |a| a.height() + GAP);
        TITLE.fit(&title, largest * UNIT, width, BOTTOM - TOP - below)
    });
    (title, authors)
}

/// Seven waves of one length, each with its own height, place and strength.
fn threads(canvas: &mut Canvas, chance: &mut Chance) {
    const COUNT: usize = 7;
    let waves = chance.between(0.8, 1.5);
    for i in 0..COUNT {
        let start = i as f32 / COUNT as f32 + chance.between(0.0, 0.08);
        let swing = chance.between(16.0, 34.0) * UNIT;
        let middle = (222.0 + chance.between(-8.0, 8.0)) * UNIT;
        let thick = [1.2, 1.8, 2.6][chance.below(3)] * UNIT;
        let opacity = [0.45, 0.7, 1.0][chance.below(3)];
        let height = |x: f32| middle + swing * sine(x / WIDTH as f32 * waves + start);
        canvas.thread(height, thick, opacity);
    }
}

/// The sine of a number of whole turns, from 0.
fn sine(turns: f32) -> f32 {
    let t = turns - turns.floor();
    // To a quarter turn on either side of 0, where the series is short.
    let t = if t > 0.75 {
        t - 1.0
    } else if t > 0.25 {
        0.5 - t
    } else {
        t
    };
    let x = t * std::f32::consts::TAU;
    let s = x * x;
    x * (1.0 - s / 6.0 * (1.0 - s / 20.0 * (1.0 - s / 42.0 * (1.0 - s / 72.0))))
}

/// Numbers that look like chance but follow from the work (SplitMix64, begun
/// with the FNV-1a hash of its key).
struct Chance(u64);
impl Chance {
    fn new(site: &str, id: &str) -> Self {
        let key = site.bytes().chain([b':']).chain(id.bytes());
        Chance(key.fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        }))
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn between(&mut self, low: f32, high: f32) -> f32 {
        // 16 bits, which a number of this size holds exactly.
        low + (high - low) * ((self.next() >> 48) as f32 / 65536.0)
    }
}
