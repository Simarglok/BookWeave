//! A picture from outside as plain points of colour, and as a new file.
//!
//! What the file is, is told by its first bytes, never by its address or what
//! the site calls it. Of a moving picture the first image is taken.

use super::webp;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgb, RgbImage};
use std::io::Cursor;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// The most points and bytes of a picture once it is decoded, looked up
/// before. A few hundred bytes can claim to be a picture that fills the
/// memory. A photo with 24 million points passes.
const POINTS: u64 = 25_000_000;
const BYTES: u64 = 100_000_000;
const SIDE: u32 = 16_000;
/// Good to the eye, and a fifth of the best.
const QUALITY: u8 = 88;

/// The picture, turned as the camera noted, not larger than `width` and
/// `height`. None for anything that is no JPEG, PNG, WebP or GIF, is damaged
/// or too large.
pub fn read(data: &[u8], width: u32, height: u32) -> Option<RgbImage> {
    // A file that brings the decoder down is a damaged one.
    catch_unwind(AssertUnwindSafe(|| decode(data, width, height)))
        .ok()
        .flatten()
}

fn decode(data: &[u8], width: u32, height: u32) -> Option<RgbImage> {
    let format = image::guess_format(data).ok()?;
    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP | ImageFormat::Gif
    ) {
        return None;
    }
    let plain;
    let data = if format == ImageFormat::WebP {
        plain = webp::plain(data)?;
        &plain
    } else {
        data
    };
    let mut limits = Limits::default();
    limits.max_image_width = Some(SIDE);
    limits.max_image_height = Some(SIDE);
    limits.max_alloc = Some(2 * BYTES);
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > POINTS || decoder.total_bytes() > BYTES {
        return None;
    }
    let turned = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    // Made smaller first: turning and mixing then need little memory.
    let longest = width.max(height);
    if w > longest || h > longest {
        picture = picture.thumbnail(longest, longest);
    }
    if let Some(turned) = turned {
        picture.apply_orientation(turned);
    }
    if picture.width() > width || picture.height() > height {
        picture = picture.thumbnail(width, height);
    }
    Some(on_white(picture))
}

/// What shows through is white, as on the page of the site.
fn on_white(picture: DynamicImage) -> RgbImage {
    if !picture.color().has_alpha() {
        return picture.into_rgb8();
    }
    let picture = picture.into_rgba8();
    RgbImage::from_fn(picture.width(), picture.height(), |x, y| {
        let [r, g, b, a] = picture.get_pixel(x, y).0;
        let a = u32::from(a);
        Rgb([r, g, b].map(|c| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8))
    })
}

/// A JPEG file with nothing in it but the picture.
pub fn jpeg(picture: &RgbImage) -> Option<Vec<u8>> {
    let mut file = vec![];
    JpegEncoder::new_with_quality(&mut file, QUALITY)
        .encode_image(picture)
        .ok()?;
    Some(file)
}
