//! Takes a WebP file apart and puts together a plain one with its first image.
//!
//! The decoder (image-webp 0.2.5) believes what such a file says of itself: it
//! sets memory aside for a part of four gigabytes that is not there, and
//! decodes an image far larger than the one it announced. So it only gets
//! parts that were found whole, under the size the image itself has.

/// A file without loss, and transparency packed in the same way, bring their
/// own tables. They can take a hundred times the room of the file.
const PACKED: usize = 4 << 20;
/// What a camera notes is needed only for the way up.
const NOTES: usize = 64 << 10;

/// None when there is no whole image in it.
pub fn plain(file: &[u8]) -> Option<Vec<u8>> {
    if file.get(..4)? != b"RIFF" || file.get(8..12)? != b"WEBP" {
        return None;
    }
    let outer = || Parts(&file[12..]);
    // In a moving picture the images lie one level deeper.
    let frame = outer().find(|(name, _)| *name == b"ANMF");
    let inner = || match frame {
        Some((_, body)) => Parts(body.get(16..).unwrap_or_default()),
        None => outer(),
    };
    let (name, image) = inner().find(|(name, _)| matches!(*name, b"VP8 " | b"VP8L"))?;
    let (width, height, mut clear) = size(name, image)?;
    if name == b"VP8L" && image.len() > PACKED {
        return None;
    }
    let mut parts = vec![];
    if name == b"VP8 " {
        if let Some((_, body)) = inner().find(|(name, _)| *name == b"ALPH") {
            if body.len() > PACKED && body[0] & 3 == 1 {
                return None;
            }
            clear = true;
            part(&mut parts, b"ALPH", body);
        }
    }
    part(&mut parts, name, image);
    let notes = outer().find(|(name, body)| *name == b"EXIF" && body.len() <= NOTES);
    if let Some((name, body)) = notes {
        part(&mut parts, name, body);
    }

    let mut head = vec![
        u8::from(clear) << 4 | u8::from(notes.is_some()) << 3,
        0,
        0,
        0,
    ];
    head.extend(&(width - 1).to_le_bytes()[..3]);
    head.extend(&(height - 1).to_le_bytes()[..3]);
    let mut all = b"WEBP".to_vec();
    part(&mut all, b"VP8X", &head);
    all.extend(parts);
    let mut new = vec![];
    part(&mut new, b"RIFF", &all);
    Some(new)
}

/// Width, height and whether anything shows through, from the image itself.
fn size(name: &[u8; 4], image: &[u8]) -> Option<(u32, u32, bool)> {
    let (width, height, clear) = if name == b"VP8L" {
        let bits = u32::from_le_bytes(image.get(1..5)?.try_into().ok()?);
        let side = |bits: u32| (bits & 0x3fff) + 1;
        (side(bits), side(bits >> 14), bits >> 28 & 1 == 1)
    } else {
        let side = |at| {
            let two = image.get(at..at + 2)?.try_into().ok()?;
            Some(u32::from(u16::from_le_bytes(two) & 0x3fff))
        };
        (side(6)?, side(8)?, false)
    };
    (width > 0 && height > 0).then_some((width, height, clear))
}

fn part(to: &mut Vec<u8>, name: &[u8; 4], body: &[u8]) {
    to.extend(name);
    to.extend((body.len() as u32).to_le_bytes());
    to.extend(body);
    to.extend(vec![0; body.len() % 2]);
}

/// The parts that are there from their first to their last byte. One that
/// reaches past the end is the last, and is left out.
struct Parts<'a>(&'a [u8]);
impl<'a> Iterator for Parts<'a> {
    type Item = (&'a [u8; 4], &'a [u8]);
    fn next(&mut self) -> Option<Self::Item> {
        let (name, rest) = self.0.split_first_chunk::<4>()?;
        let (length, rest) = rest.split_first_chunk::<4>()?;
        let length = u32::from_le_bytes(*length) as usize;
        let body = rest.get(..length)?;
        self.0 = rest.get(length + length % 2..).unwrap_or_default();
        Some((name, body))
    }
}
