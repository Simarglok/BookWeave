//! The ZIP archive of an EPUB: written new, and read back with every check.
//!
//! From BookSplice `src/epub.rs`, commit 6f810c7: CRC-32, DEFLATE, the
//! writer of new archives and the reader. The reader is stricter here: it
//! accepts only archives like the ones this module writes.

use super::Error;

// ---------------------------------------------------------------- CRC-32

fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (i, v) in t.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb88320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
        *v = c;
    }
    t
}
pub(super) fn crc32(data: &[u8]) -> u32 {
    let t = crc_table();
    let mut c = !0u32;
    for &b in data {
        c = t[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

// ---------------------------------------------------------------- inflate

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
    count: u32,
}
impl Bits<'_> {
    fn need(&mut self, n: u32) -> Result<(), ()> {
        while self.count < n {
            let b = *self.data.get(self.pos).ok_or(())?;
            self.pos += 1;
            self.bit |= (b as u32) << self.count;
            self.count += 8;
        }
        Ok(())
    }
    fn get(&mut self, n: u32) -> Result<u32, ()> {
        if n == 0 {
            return Ok(0);
        }
        self.need(n)?;
        let v = self.bit & ((1u32 << n) - 1);
        self.bit >>= n;
        self.count -= n;
        Ok(v)
    }
}
// Canonical Huffman decoding table: counts per length and symbols in order.
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}
impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self, ()> {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        Ok(Huffman { counts, symbols })
    }
    fn decode(&self, b: &mut Bits) -> Result<u16, ()> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= b.get(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return self
                    .symbols
                    .get((index + (code - first)) as usize)
                    .copied()
                    .ok_or(());
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(())
    }
}
const LBASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEXT: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DBASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DEXT: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

// Raw DEFLATE with fixed Huffman codes and LZ77 matches (RFC 1951). Good
// enough for text: about a third of the stored size.
pub(super) fn deflate(data: &[u8]) -> Vec<u8> {
    struct W {
        out: Vec<u8>,
        acc: u32,
        n: u32,
    }
    impl W {
        fn bits(&mut self, v: u32, n: u32) {
            self.acc |= v << self.n;
            self.n += n;
            while self.n >= 8 {
                self.out.push(self.acc as u8);
                self.acc >>= 8;
                self.n -= 8;
            }
        }
        // Huffman codes go most significant bit first.
        fn code(&mut self, v: u32, n: u32) {
            let mut r = 0;
            for i in 0..n {
                r |= ((v >> i) & 1) << (n - 1 - i);
            }
            self.bits(r, n)
        }
        fn lit(&mut self, v: u32) {
            match v {
                0..=143 => self.code(0x30 + v, 8),
                144..=255 => self.code(0x190 + v - 144, 9),
                256..=279 => self.code(v - 256, 7),
                _ => self.code(0xc0 + v - 280, 8),
            }
        }
    }
    let mut w = W {
        out: Vec::with_capacity(data.len() / 2 + 16),
        acc: 0,
        n: 0,
    };
    w.bits(1, 1); // final block
    w.bits(1, 2); // fixed codes
    const WINDOW: usize = 32768;
    const HASH: usize = 1 << 15;
    let mut head = vec![usize::MAX; HASH];
    let mut prev = vec![usize::MAX; WINDOW];
    let hash = |i: usize| {
        ((data[i] as usize) << 10 ^ (data[i + 1] as usize) << 5 ^ data[i + 2] as usize) & (HASH - 1)
    };
    let insert = |i: usize, head: &mut Vec<usize>, prev: &mut Vec<usize>| {
        if i + 2 < data.len() {
            let h = hash(i);
            prev[i % WINDOW] = head[h];
            head[h] = i;
        }
    };
    let mut i = 0;
    while i < data.len() {
        let (mut best, mut dist) = (0, 0);
        if i + 2 < data.len() {
            let mut c = head[hash(i)];
            let mut tries = 48;
            let max = (data.len() - i).min(258);
            while c != usize::MAX && i - c <= WINDOW && tries > 0 {
                let mut l = 0;
                while l < max && data[c + l] == data[i + l] {
                    l += 1;
                }
                if l > best {
                    best = l;
                    dist = i - c;
                    if l == max {
                        break;
                    }
                }
                let next = prev[c % WINDOW];
                if next == usize::MAX || next >= c {
                    break;
                }
                c = next;
                tries -= 1;
            }
        }
        if best >= 3 {
            let li = LBASE.iter().rposition(|&b| b as usize <= best).unwrap();
            w.lit(257 + li as u32);
            w.bits((best - LBASE[li] as usize) as u32, LEXT[li] as u32);
            let di = DBASE.iter().rposition(|&b| b as usize <= dist).unwrap();
            w.code(di as u32, 5);
            w.bits((dist - DBASE[di] as usize) as u32, DEXT[di] as u32);
            for k in i..i + best {
                insert(k, &mut head, &mut prev);
            }
            i += best;
        } else {
            w.lit(data[i] as u32);
            insert(i, &mut head, &mut prev);
            i += 1;
        }
    }
    w.lit(256);
    if w.n > 0 {
        w.out.push(w.acc as u8);
    }
    w.out
}

// Raw DEFLATE (RFC 1951). `limit` caps the output against zip bombs.
fn inflate(data: &[u8], limit: usize) -> Result<Vec<u8>, ()> {
    let mut out = Vec::with_capacity(data.len() * 3);
    let mut b = Bits {
        data,
        pos: 0,
        bit: 0,
        count: 0,
    };
    loop {
        let last = b.get(1)?;
        match b.get(2)? {
            0 => {
                b.bit = 0;
                b.count = 0;
                let p = b.pos;
                let len =
                    u16::from_le_bytes([*data.get(p).ok_or(())?, *data.get(p + 1).ok_or(())?]);
                let nlen =
                    u16::from_le_bytes([*data.get(p + 2).ok_or(())?, *data.get(p + 3).ok_or(())?]);
                if len != !nlen {
                    return Err(());
                }
                let s = data.get(p + 4..p + 4 + len as usize).ok_or(())?;
                out.extend_from_slice(s);
                b.pos = p + 4 + len as usize;
            }
            kind @ (1 | 2) => {
                let (lit, dist) = if kind == 1 {
                    let mut l = [8u8; 288];
                    l[144..256].fill(9);
                    l[256..280].fill(7);
                    (Huffman::new(&l)?, Huffman::new(&[5u8; 30])?)
                } else {
                    let hlit = b.get(5)? as usize + 257;
                    let hdist = b.get(5)? as usize + 1;
                    let hclen = b.get(4)? as usize + 4;
                    const ORDER: [usize; 19] = [
                        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                    ];
                    let mut cl = [0u8; 19];
                    for &o in ORDER.iter().take(hclen) {
                        cl[o] = b.get(3)? as u8;
                    }
                    let ch = Huffman::new(&cl)?;
                    let mut lens = vec![0u8; hlit + hdist];
                    let mut i = 0;
                    while i < hlit + hdist {
                        let sym = ch.decode(&mut b)?;
                        let (val, rep) = match sym {
                            0..=15 => (sym as u8, 1),
                            16 => (
                                *lens.get(i.checked_sub(1).ok_or(())?).ok_or(())?,
                                3 + b.get(2)? as usize,
                            ),
                            17 => (0, 3 + b.get(3)? as usize),
                            18 => (0, 11 + b.get(7)? as usize),
                            _ => return Err(()),
                        };
                        if i + rep > lens.len() {
                            return Err(());
                        }
                        lens[i..i + rep].fill(val);
                        i += rep;
                    }
                    (Huffman::new(&lens[..hlit])?, Huffman::new(&lens[hlit..])?)
                };
                loop {
                    let sym = lit.decode(&mut b)? as usize;
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let s = sym - 257;
                        if s >= 29 {
                            return Err(());
                        }
                        let len = LBASE[s] as usize + b.get(LEXT[s] as u32)? as usize;
                        let d = dist.decode(&mut b)? as usize;
                        if d >= 30 {
                            return Err(());
                        }
                        let back = DBASE[d] as usize + b.get(DEXT[d] as u32)? as usize;
                        if back > out.len() {
                            return Err(());
                        }
                        let start = out.len() - back;
                        for k in 0..len {
                            let v = out[start + k];
                            out.push(v);
                        }
                    }
                    if out.len() > limit {
                        return Err(());
                    }
                }
            }
            _ => return Err(()),
        }
        if out.len() > limit {
            return Err(());
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

// ---------------------------------------------------------------- ZIP

const MIMETYPE: (&str, &[u8]) = ("mimetype", b"application/epub+zip");
/// No file of a book is larger; a damaged size must not fill the memory.
const LIMIT: usize = 1 << 28;
const LOCAL: u32 = 0x04034b50;
const CENTRAL: u32 = 0x02014b50;
const END: u32 = 0x06054b50;

fn put16(o: &mut Vec<u8>, v: u16) {
    o.extend_from_slice(&v.to_le_bytes())
}
fn put32(o: &mut Vec<u8>, v: u32) {
    o.extend_from_slice(&v.to_le_bytes())
}

/// What the local and the central header of a file have in common.
fn header(name: &str, method: u16, bytes: &[u8], packed: usize) -> Vec<u8> {
    let mut h = vec![];
    put16(&mut h, if method == 8 { 20 } else { 10 }); // version needed
    put16(&mut h, if name.is_ascii() { 0 } else { 0x800 }); // UTF-8 names
    put16(&mut h, method);
    put16(&mut h, 0); // time and date: 1 January 1980, the same every time
    put16(&mut h, 0x21);
    put32(&mut h, crc32(bytes));
    put32(&mut h, packed as u32);
    put32(&mut h, bytes.len() as u32);
    put16(&mut h, name.len() as u16);
    put16(&mut h, 0); // no extra field
    h
}

/// A new EPUB archive: "mimetype" first and stored, the rest compressed.
pub fn write(files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, Error> {
    let mut out = vec![];
    let mut dir = vec![];
    let first = (MIMETYPE.0, MIMETYPE.1);
    let rest = files.iter().map(|(n, b)| (n.as_str(), b.as_slice()));
    for (name, bytes) in std::iter::once(first).chain(rest) {
        if bytes.len() > LIMIT || name.len() > 0xffff {
            return Err(Error::TooLarge);
        }
        // Pictures are compressed already, and "mimetype" must not be.
        let stored =
            name == MIMETYPE.0 || [".jpg", ".png", ".gif"].iter().any(|x| name.ends_with(x));
        let packed = if stored { vec![] } else { deflate(bytes) };
        let (method, raw) = if !stored && packed.len() < bytes.len() {
            (8, packed.as_slice())
        } else {
            (0, bytes)
        };
        let h = header(name, method, bytes, raw.len());
        put32(&mut dir, CENTRAL);
        put16(&mut dir, 0x031e); // made by: Unix, 3.0
        dir.extend_from_slice(&h);
        put16(&mut dir, 0); // comment
        put16(&mut dir, 0); // disk
        put16(&mut dir, 0); // internal attributes
        put32(&mut dir, 0o100644 << 16);
        put32(&mut dir, out.len() as u32);
        dir.extend_from_slice(name.as_bytes());
        put32(&mut out, LOCAL);
        out.extend_from_slice(&h);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(raw);
        if out.len() > u32::MAX as usize {
            return Err(Error::TooLarge);
        }
    }
    let count = files.len() + 1;
    if out.len() + dir.len() > u32::MAX as usize || count > 0xffff {
        return Err(Error::TooLarge);
    }
    let start = out.len();
    out.extend_from_slice(&dir);
    put32(&mut out, END);
    put32(&mut out, 0);
    put16(&mut out, count as u16);
    put16(&mut out, count as u16);
    put32(&mut out, dir.len() as u32);
    put32(&mut out, start as u32);
    put16(&mut out, 0);
    Ok(out)
}

fn u16at(d: &[u8], p: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(p..p + 2)?.try_into().ok()?) as usize)
}
fn u32at(d: &[u8], p: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?) as usize)
}

/// The files of an archive written by [`write`], without "mimetype". Every
/// byte is accounted for: headers agree, files follow each other without a
/// gap, contents match their size and CRC.
pub fn read(d: &[u8]) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let broken = |s: &str| Error::Damaged(format!("ZIP: {s}"));
    let end = d.len().checked_sub(22).ok_or_else(|| broken("too short"))?;
    if u32at(d, end) != Some(END as usize) {
        return Err(broken("the end is missing"));
    }
    let at = |o| u16at(d, end + o).unwrap_or(0);
    let count = at(10);
    let (size, start) = (
        u32at(d, end + 12).unwrap_or(0),
        u32at(d, end + 16).unwrap_or(0),
    );
    if at(4) != 0 || at(6) != 0 || at(8) != count || at(20) != 0 || start + size != end {
        return Err(broken("the end record is wrong"));
    }
    let mut files: Vec<(String, Vec<u8>)> = vec![];
    let mut names = std::collections::HashSet::new();
    let mut p = start; // in the directory
    let mut next = 0; // where the next file has to begin
    for _ in 0..count {
        let bad = || broken("the directory is wrong");
        let h = d.get(p + 6..p + 32).ok_or_else(bad)?;
        let name_len = u16at(h, 22).ok_or_else(bad)?;
        let name = d.get(p + 46..p + 46 + name_len).ok_or_else(bad)?;
        if u32at(d, p) != Some(CENTRAL as usize)
            || u32at(d, p + 42) != Some(next)
            || p + 46 + name_len > end
        {
            return Err(bad());
        }
        let data = next + 30 + name_len;
        if u32at(d, next) != Some(LOCAL as usize)
            || d.get(next + 4..next + 30) != Some(h)
            || d.get(next + 30..data) != Some(name)
        {
            return Err(broken("two headers of a file differ"));
        }
        let name = std::str::from_utf8(name).map_err(|_| broken("a file name"))?;
        let bad = || broken(name);
        let field = |o| u32at(h, o).ok_or_else(bad);
        let (crc, packed, len) = (field(10)?, field(14)?, field(18)?);
        let raw = d
            .get(data..data + packed)
            .filter(|_| data + packed <= start && len <= LIMIT)
            .ok_or_else(bad)?;
        let bytes = match u16at(h, 4) {
            Some(0) => raw.to_vec(),
            Some(8) => inflate(raw, len).map_err(|_| bad())?,
            _ => return Err(bad()),
        };
        if bytes.len() != len
            || crc32(&bytes) as usize != crc
            || h != header(name, u16at(h, 4).unwrap_or(0) as u16, &bytes, packed)
        {
            return Err(bad());
        }
        if !names.insert(name.to_string()) {
            return Err(broken("a file is there twice"));
        }
        files.push((name.to_string(), bytes));
        next = data + packed;
        p += 46 + name_len;
    }
    if next != start || p != end {
        return Err(broken("the directory is wrong"));
    }
    if files.first().map(|(n, b)| (n.as_str(), b.as_slice())) != Some(MIMETYPE) {
        return Err(broken("mimetype"));
    }
    files.remove(0);
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deflate_round_trip() {
        let text = "Глава первая. Он шёл по улице, и улица шла за ним. ".repeat(400);
        let mut noise = vec![];
        let mut x = 12345u32;
        for _ in 0..70000 {
            x = x.wrapping_mul(1103515245).wrapping_add(12345);
            noise.push((x >> 16) as u8);
        }
        for data in [text.as_bytes(), &noise[..], b"", b"a", &[b'a'; 37]] {
            let d = deflate(data);
            assert_eq!(inflate(&d, 1 << 24).unwrap(), data);
        }
        assert!(deflate(text.as_bytes()).len() < text.len() / 10);
    }

    #[test]
    fn every_damaged_byte_is_noticed() {
        let files = vec![
            (
                "a.txt".to_string(),
                "text text text text text ".repeat(9).into_bytes(),
            ),
            ("b.png".to_string(), vec![1, 2, 3]),
        ];
        let good = write(&files).unwrap();
        assert_eq!(read(&good).unwrap(), files);
        for i in 0..good.len() {
            let mut bad = good.clone();
            bad[i] ^= 0x10;
            // The attributes in the directory say nothing about the content.
            if let Ok(back) = read(&bad) {
                assert_eq!(back, files, "byte {i}");
            }
            assert!(read(&good[..i]).is_err(), "cut at {i}");
        }
        let twice = write(&[files[0].clone(), files[0].clone()]).unwrap();
        assert!(read(&twice).is_err());
    }
}
