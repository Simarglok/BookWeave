//! A picture of the author as the cover. Nothing of it is cut off.

use super::{ground, HEIGHT, WIDTH};
use crate::pictures::still;
use crate::work::Work;
use image::imageops::{replace, resize, FilterType};
use image::RgbImage;

/// Up to this share of the height the width makes an upright picture, which is
/// the cover itself. Wider ones get the ground of the work above and below.
const UPRIGHT: f32 = 0.8;
/// Where a picture across the whole width has its middle: the one of the place
/// that a drawn cover keeps for its text.
const MIDDLE: i64 = 97 * 8;

/// Whether a picture of this size can be a cover: no button, no line of
/// ornament, no banner.
pub fn fits(width: u32, height: u32) -> bool {
    let (w, h) = (width as f32, height as f32);
    width.min(height) >= 200 && width.max(height) >= 400 && (0.4..=2.5).contains(&(w / h))
}

/// The file of the cover. `file` is one that [`still::jpeg`] has written.
pub fn with_picture(work: &Work, file: &[u8]) -> Option<Vec<u8>> {
    let (width, height) = (WIDTH as u32, HEIGHT as u32);
    let picture = still::read(file, width, height)?;
    if picture.width() as f32 / picture.height() as f32 <= UPRIGHT {
        return Some(file.to_vec());
    }
    let (canvas, dark, light) = ground(work);
    let mut cover = RgbImage::from_raw(width, height, canvas.rgb(dark, light))?;
    let tall = picture.height() as f32 * width as f32 / picture.width() as f32;
    let tall = (tall.round() as u32).clamp(1, height);
    // No filter with a sine: see the top of `mod.rs`.
    let picture = resize(&picture, width, tall, FilterType::CatmullRom);
    let top = (MIDDLE - i64::from(tall / 2)).max(0);
    replace(&mut cover, &picture, 0, top);
    still::jpeg(&cover)
}
