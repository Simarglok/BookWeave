//! The picture while it is drawn, and its PNG file.
//!
//! A pixel is the ground, or the ground mixed with the light colour of the
//! threads or with white, in [`STEPS`] steps. So 8 bits are enough for it.

use super::super::zip::{crc32, deflate};

const STEPS: u8 = 64;

#[derive(Clone, Copy)]
pub enum Ink {
    Light,
    White,
}

pub struct Canvas {
    width: usize,
    height: usize,
    /// 0 is the ground, 1 to STEPS the light colour, then white.
    pixels: Vec<u8>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Canvas {
            width,
            height,
            pixels: vec![0; width * height],
        }
    }

    /// Puts a pixel over what is there. Text and threads never meet, so a
    /// pixel has only one of the two colours.
    fn cover(&mut self, x: usize, y: usize, amount: f32, ink: Ink) {
        let base = match ink {
            Ink::Light => 0,
            Ink::White => STEPS,
        };
        let pixel = &mut self.pixels[y * self.width + x];
        let steps = f32::from(STEPS);
        let before = f32::from(pixel.saturating_sub(base)) / steps;
        let after = 1.0 - (1.0 - before) * (1.0 - amount);
        let step = (after * steps + 0.5) as u8;
        if step > 0 {
            *pixel = base + step.min(STEPS);
        }
    }

    /// A line across the whole picture at the heights that `at` gives.
    pub fn thread(&mut self, at: impl Fn(f32) -> f32, thick: f32, opacity: f32) {
        for x in 0..self.width {
            let middle = x as f32 + 0.5;
            let y = at(middle);
            let slope = at(middle + 0.5) - at(middle - 0.5);
            // The way straight down is longer than the one across the line.
            let longer = (1.0 + slope * slope).sqrt();
            let reach = (thick / 2.0 + 0.5) * longer;
            let first = (y - reach).max(0.0) as usize;
            let last = ((y + reach).max(0.0) as usize).min(self.height - 1);
            for row in first..=last {
                let away = (row as f32 + 0.5 - y).abs() / longer;
                let amount = (thick / 2.0 - away + 0.5).clamp(0.0, 1.0);
                if amount > 0.0 {
                    self.cover(x, row, amount * opacity, Ink::Light);
                }
            }
        }
    }

    /// Fills the area inside closed lines.
    pub fn fill(&mut self, lines: &[[(f32, f32); 2]], ink: Ink) {
        let ends = || lines.iter().flatten();
        let low = |value: fn(&(f32, f32)) -> f32| ends().map(value).fold(f32::MAX, f32::min);
        let high = |value: fn(&(f32, f32)) -> f32| ends().map(value).fold(0.0, f32::max);
        let left = low(|p| p.0).max(0.0) as usize;
        let top = low(|p| p.1).max(0.0) as usize;
        let right = (high(|p| p.0) as usize + 1).min(self.width);
        let bottom = (high(|p| p.1) as usize + 1).min(self.height);
        if left >= right || top >= bottom {
            return;
        }
        let mut area = Area {
            // A line ends in the column after its own.
            width: right - left + 2,
            height: bottom - top,
            change: vec![0.0; (right - left + 2) * (bottom - top)],
        };
        for line in lines {
            area.line(line.map(|(x, y)| (x - left as f32, y - top as f32)));
        }
        for y in 0..area.height {
            let mut inside = 0.0;
            for x in 0..right - left {
                inside += area.change[y * area.width + x];
                let amount = inside.abs().min(1.0);
                // Less than a step: what rounding left behind.
                if amount > 0.004 {
                    self.cover(left + x, top + y, amount, ink);
                }
            }
        }
    }

    /// The colours of the values a pixel can have, one after the other.
    fn palette(ground: [u8; 3], light: [u8; 3]) -> Vec<u8> {
        let mut palette = ground.to_vec();
        for ink in [light, [255; 3]] {
            for step in 1..=u32::from(STEPS) {
                let all = u32::from(STEPS);
                palette.extend(ground.iter().zip(ink).map(|(&from, to)| {
                    let mixed = u32::from(from) * (all - step) + u32::from(to) * step;
                    ((mixed + all / 2) / all) as u8
                }));
            }
        }
        palette
    }

    /// Three bytes for each pixel.
    pub fn rgb(&self, ground: [u8; 3], light: [u8; 3]) -> Vec<u8> {
        let palette = Self::palette(ground, light);
        let colour = |&pixel: &u8| {
            let at = usize::from(pixel) * 3;
            &palette[at..at + 3]
        };
        self.pixels.iter().flat_map(colour).copied().collect()
    }

    pub fn png(&self, ground: [u8; 3], light: [u8; 3]) -> Vec<u8> {
        let palette = Self::palette(ground, light);
        // Before each row stands the filter it was written with: none.
        let mut rows = Vec::with_capacity(self.pixels.len() + self.height);
        for row in self.pixels.chunks(self.width) {
            rows.push(0);
            rows.extend(row);
        }
        let mut data = vec![0x78, 0x01];
        data.extend(deflate(&rows));
        data.extend(adler32(&rows).to_be_bytes());

        let mut header = vec![];
        header.extend((self.width as u32).to_be_bytes());
        header.extend((self.height as u32).to_be_bytes());
        // 8 bits, a palette, the usual compression and filters, not interlaced.
        header.extend([8, 3, 0, 0, 0]);
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        let parts: [(&[u8; 4], &[u8]); 4] = [
            (b"IHDR", &header),
            (b"PLTE", &palette),
            (b"IDAT", &data),
            (b"IEND", &[]),
        ];
        for (name, bytes) in parts {
            png.extend((bytes.len() as u32).to_be_bytes());
            let start = png.len();
            png.extend(name);
            png.extend(bytes);
            let sum = crc32(&png[start..]);
            png.extend(sum.to_be_bytes());
        }
        png
    }
}

/// How much of each pixel is inside, as the change from the pixel before it.
struct Area {
    width: usize,
    height: usize,
    change: Vec<f32>,
}
impl Area {
    /// Each row the line passes gets its height there, shared between the
    /// pixels to the right of the line by how much of them lies there.
    fn line(&mut self, [a, b]: [(f32, f32); 2]) {
        if a.1 == b.1 {
            return;
        }
        let (down, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
        let slope = (b.0 - a.0) / (b.1 - a.1);
        let last = (b.1.max(0.0) as usize).min(self.height - 1);
        for y in a.1.max(0.0) as usize..=last {
            let from = a.1.max(y as f32);
            let to = b.1.min(y as f32 + 1.0);
            if to <= from {
                continue;
            }
            let (x0, x1) = (a.0 + (from - a.1) * slope, a.0 + (to - a.1) * slope);
            let (x0, x1) = (x0.min(x1), x0.max(x1));
            self.piece(y, x0, x1, (to - from) * down);
        }
    }
    /// A piece within one row, from `x0` to `x1`.
    fn piece(&mut self, y: usize, x0: f32, x1: f32, height: f32) {
        let end = (self.width - 2) as f32;
        let (x0, x1) = (x0.clamp(0.0, end), x1.clamp(0.0, end));
        let row = y * self.width;
        let (first, last) = (x0 as usize, x1 as usize);
        for x in first..=last {
            let (from, to) = (x0.max(x as f32), x1.min(x as f32 + 1.0));
            let part = if x1 > x0 {
                (to - from) / (x1 - x0) * height
            } else {
                height
            };
            // The share of this pixel that is left of the line's middle here.
            let left = (from + to) / 2.0 - x as f32;
            self.change[row + x] += part * (1.0 - left);
            self.change[row + x + 1] += part * left;
        }
    }
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    // So many bytes cannot make the sums too large.
    for part in data.chunks(5552) {
        for &byte in part {
            a += u32::from(byte);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}
