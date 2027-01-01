//! Text on the cover: which of it the font can show, in what size it fits,
//! and its letters as lines.

use super::canvas::{Canvas, Ink};
use harfrust::{Buffer, ShapeOptions, ShaperFont};
use skrifa::{DrawMemory, Font, GlyphId, PathSink, ScalerFont};
use std::sync::LazyLock;

/// Of a longer text nothing could be read on a cover.
const LONGEST: usize = 600;
/// Straight pieces that stand for one curve.
const PIECES: u32 = 8;

/// One of the two fonts, and how its texts are set. Sizes are in pixels, all
/// other measures here in shares of the size.
pub struct Style {
    font: LazyLock<Font>,
    line: f32,
    /// From the top of a line to the foot of its letters.
    foot: f32,
    /// The size goes down to this one before a word is cut.
    smallest: f32,
    /// The largest size for a text in which a word is cut anyway.
    cut: f32,
}

pub static TITLE: Style = Style {
    font: LazyLock::new(|| load(include_bytes!("literata.ttf"))),
    line: 1.14,
    foot: 0.9,
    smallest: 64.0,
    cut: 104.0,
};
pub static AUTHORS: Style = Style {
    font: LazyLock::new(|| load(include_bytes!("inter.ttf"))),
    line: 1.2,
    foot: 0.96,
    smallest: 56.0,
    cut: 72.0,
};

fn load(file: &'static [u8]) -> Font {
    Font::new(file, 0).expect("a font of the program is damaged")
}

/// Lines of text in the size that fits.
pub struct Block {
    style: &'static Style,
    pub size: f32,
    pub lines: Vec<String>,
}

/// A part of a text after which a line may end.
struct Piece<'a> {
    text: &'a str,
    /// Where each sign begins in `text`, and its width.
    signs: Vec<(usize, f32)>,
}
impl Piece<'_> {
    fn width(&self) -> f32 {
        self.signs.iter().map(|s| s.1).sum()
    }
    /// Without the space at the end, which may stand outside.
    fn bare(&self) -> f32 {
        let end = self.text.trim_end().len();
        let seen = self.signs.iter().filter(|s| s.0 < end);
        seen.map(|s| s.1).sum()
    }
}

impl Style {
    fn has(&self, c: char) -> bool {
        self.font.charmap().map_unicode(c).is_some()
    }

    /// What the font can show of a text, so that no empty boxes stand on the
    /// cover. Signs such as emoji are left out, and words in another script:
    /// "Lantern (灯笼)" becomes "Lantern". None when too little is left to
    /// stand for the whole.
    pub fn known(&self, text: &str) -> Option<String> {
        // One more than `fit` takes, so that it still sees a text as cut.
        let text: String = text.chars().take(LONGEST + 1).filter_map(plain).collect();
        if text.chars().all(|c| self.has(c)) {
            return Some(text).filter(|t| !t.is_empty());
        }
        let (mut kept, mut lost) = (0, 0);
        let mut out = String::new();
        // Words and what stands between them.
        for part in text.split_inclusive(|c: char| !is_word(c)) {
            let word = part.trim_end_matches(|c| !is_word(c));
            let letters = word.chars().filter(|c| c.is_alphanumeric()).count();
            // Half a word would be a wrong one.
            if word.chars().any(|c| c.is_alphanumeric() && !self.has(c)) {
                lost += letters;
            } else {
                kept += letters;
                out.extend(word.chars().filter(|&c| self.has(c)));
            }
            let sign = |c: char| if self.has(c) { c } else { ' ' };
            out.extend(part[word.len()..].chars().map(sign));
        }
        if kept == 0 || kept <= 2 * lost {
            return None;
        }
        if lost > 0 {
            for empty in ["()", "[]", "«»", "“”", "\"\""] {
                out = out.replace(empty, " ");
            }
            let loose = |c: char| c.is_whitespace() || "-–—/|\\:;,·•~=+&".contains(c);
            out = out.trim_matches(loose).to_string();
        }
        out = out.split_whitespace().collect::<Vec<_>>().join(" ");
        if lost > 0 {
            for sign in [',', '.', ';', ':', '!', '?', ')', ']', '»', '”'] {
                out = out.replace(&format!(" {sign}"), &sign.to_string());
            }
        }
        Some(out)
    }

    /// The text in the largest size, up to `largest`, in which it fits into
    /// the width and the height without a word being cut. If there is none,
    /// words are cut, and at last the text itself, which then ends with "…".
    pub fn fit(&'static self, text: &str, largest: f32, width: f32, height: f32) -> Block {
        let end = text.char_indices().nth(LONGEST).map(|(at, _)| at);
        let short = end.map(|at| format!("{}…", text[..at].trim_end()));
        let text = short.as_deref().unwrap_or(text);
        let pieces = self.pieces(text);
        let rows = |size: f32| ((height / (size * self.line) + 0.01) as usize).max(1);
        let block = |size, lines| Block {
            style: self,
            size,
            lines,
        };
        let widest = pieces.iter().map(Piece::bare).fold(0.0, f32::max);
        let whole = sizes(largest, self.smallest).filter(|size| widest * size <= width);
        for size in whole {
            let lines = broken(&pieces, width / size);
            if lines.len() <= rows(size) {
                return block(size, lines);
            }
        }
        for size in sizes(largest.min(self.cut), self.smallest) {
            let lines = broken(&pieces, width / size);
            if lines.len() <= rows(size) {
                return block(size, lines);
            }
        }
        let size = self.smallest;
        let mut lines = broken(&pieces, width / size);
        lines.truncate(rows(size));
        if let Some(last) = lines.last_mut() {
            self.shorten(last, width / size);
        }
        block(size, lines)
    }

    /// Puts "…" at the end, after a whole word if the line has several.
    fn shorten(&self, line: &mut String, width: f32) {
        loop {
            let text = line.trim_end_matches(|c: char| !c.is_alphanumeric());
            let short = format!("{text}…");
            if text.is_empty() || self.width(&short) <= width {
                *line = short;
                return;
            }
            let end = match text.rfind(' ') {
                Some(space) => space,
                None => text.char_indices().last().map_or(0, |(at, _)| at),
            };
            line.truncate(end);
        }
    }

    fn pieces<'a>(&self, text: &'a str) -> Vec<Piece<'a>> {
        let mut pieces = vec![];
        let mut start = 0;
        let mut chars = text.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            let Some(&(next, after)) = chars.peek() else {
                break;
            };
            // After a hyphen inside a word, but not before one that begins it.
            let hyphen = "-–—/".contains(c)
                && after.is_alphanumeric()
                && text[start..at].chars().any(char::is_alphanumeric);
            if c == ' ' || hyphen {
                pieces.push(&text[start..next]);
                start = next;
            }
        }
        pieces.push(&text[start..]);
        let piece = |text| Piece {
            text,
            signs: self.signs(text),
        };
        pieces.into_iter().map(piece).collect()
    }

    fn signs(&self, text: &str) -> Vec<(usize, f32)> {
        let mut signs: Vec<(usize, f32)> = vec![];
        for glyph in self.shape(text) {
            match signs.last_mut() {
                // A letter and its accent are one sign.
                Some(last) if last.0 == glyph.start => last.1 += glyph.width,
                _ => signs.push((glyph.start, glyph.width)),
            }
        }
        signs
    }

    fn width(&self, text: &str) -> f32 {
        self.shape(text).iter().map(|g| g.width).sum()
    }

    pub(super) fn shape(&self, text: &str) -> Vec<Glyph> {
        let mut buffer = Buffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        // The fonts hold no script that is written from right to left.
        buffer.set_direction(harfrust::Direction::LeftToRight);
        if harfrust::shape(
            &ShaperFont::new(&self.font),
            &mut buffer,
            ShapeOptions::new(),
        )
        .is_err()
        {
            return vec![];
        }
        let em = f32::from(self.font.units_per_em());
        let glyphs = buffer.glyph_infos().iter().zip(buffer.glyph_positions());
        glyphs
            .map(|(info, place)| Glyph {
                id: GlyphId::new(info.glyph_id),
                start: info.cluster as usize,
                width: place.x_advance as f32 / em,
                right: place.x_offset as f32 / em,
                up: place.y_offset as f32 / em,
            })
            .collect()
    }
}

pub(super) struct Glyph {
    pub(super) id: GlyphId,
    /// Where its sign begins in the text.
    start: usize,
    width: f32,
    right: f32,
    up: f32,
}

/// Invisible signs are left out, and an apostrophe that counts as a letter, as
/// in "Памʼять" and "Hawaiʻi", becomes the usual one, which the fonts have.
fn plain(c: char) -> Option<char> {
    match c {
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' => {
            None
        }
        '\u{2b9}' | '\u{2bc}' => Some('’'),
        '\u{2bb}' => Some('‘'),
        _ => Some(c),
    }
}

/// Part of a word: letters, digits, and accents of their own.
fn is_word(c: char) -> bool {
    c.is_alphanumeric() || ('\u{300}'..='\u{36f}').contains(&c)
}

/// From the largest to the smallest, each a little smaller.
fn sizes(largest: f32, smallest: f32) -> impl Iterator<Item = f32> {
    let next = move |size: &f32| (*size > smallest).then(|| (size * 0.96).max(smallest));
    std::iter::successors(Some(largest.max(smallest)), next)
}

/// The lines of a text, at most `width` wide. A piece that is wider alone is
/// cut between two signs.
fn broken(pieces: &[Piece], width: f32) -> Vec<String> {
    let mut lines = vec![];
    let (mut line, mut used) = (String::new(), 0.0);
    for piece in pieces {
        if !line.is_empty() && used + piece.bare() > width {
            lines.push(std::mem::take(&mut line));
            used = 0.0;
        }
        if piece.bare() <= width {
            line.push_str(piece.text);
            used += piece.width();
            continue;
        }
        let ends = piece.signs.iter().skip(1).map(|s| s.0);
        let ends = ends.chain([piece.text.len()]);
        for (&(start, wide), end) in piece.signs.iter().zip(ends) {
            let sign = &piece.text[start..end];
            if !line.is_empty() && used + wide > width && sign != " " {
                lines.push(std::mem::take(&mut line));
                used = 0.0;
            }
            line.push_str(sign);
            used += wide;
        }
    }
    lines.push(line);
    lines.iter().map(|l| l.trim_end().to_string()).collect()
}

impl Block {
    pub fn height(&self) -> f32 {
        self.lines.len() as f32 * self.size * self.style.line
    }

    pub fn draw(&self, canvas: &mut Canvas, left: f32, top: f32, ink: Ink) {
        let font = ScalerFont::unhinted(Font::clone(&self.style.font), Some(self.size));
        for (i, line) in self.lines.iter().enumerate() {
            let foot = top + (i as f32 * self.style.line + self.style.foot) * self.size;
            let mut x = left;
            for glyph in self.style.shape(line) {
                let mut outline = Outline {
                    left: x + glyph.right * self.size,
                    foot: foot - glyph.up * self.size,
                    ..Outline::default()
                };
                x += glyph.width * self.size;
                let drawn = font.outline(glyph.id);
                // None for a space.
                if drawn.is_some_and(|o| o.draw(DrawMemory::Scratch, &mut outline).is_ok()) {
                    canvas.fill(&outline.lines, ink);
                }
            }
        }
    }
}

/// The outline of one letter on the picture, in straight lines.
#[derive(Default)]
struct Outline {
    left: f32,
    foot: f32,
    lines: Vec<[(f32, f32); 2]>,
    /// In the measures of the font, where up is more.
    start: (f32, f32),
    now: (f32, f32),
}
impl Outline {
    fn to(&mut self, next: (f32, f32)) {
        let place = |(x, y): (f32, f32)| (self.left + x, self.foot - y);
        self.lines.push([place(self.now), place(next)]);
        self.now = next;
    }
}
impl PathSink for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        (self.start, self.now) = ((x, y), (x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.to((x, y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (from, third) = (self.now, 2.0 / 3.0);
        let c = |a: f32, b: f32| a + (b - a) * third;
        self.curve_to(c(from.0, cx), c(from.1, cy), c(x, cx), c(y, cy), x, y);
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let from = self.now;
        for i in 1..=PIECES {
            let t = i as f32 / PIECES as f32;
            let s = 1.0 - t;
            let mix = |p: f32, a: f32, b: f32, q: f32| {
                s * s * s * p + 3.0 * s * s * t * a + 3.0 * s * t * t * b + t * t * t * q
            };
            self.to((mix(from.0, ax, bx, x), mix(from.1, ay, by, y)));
        }
    }
    fn close(&mut self) {
        if self.now != self.start {
            self.to(self.start);
        }
    }
}
