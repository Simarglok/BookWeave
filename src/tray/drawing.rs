//! Draws the book of `web/icon.svg` in any size, so that there is one picture
//! to change. Knows only what that file uses: paths of `M`, `C`, `c`, `V` and
//! `v`, drawn as lines of one width with round ends.

const SVG: &str = include_str!("../../web/icon.svg");
/// Straight pieces that stand for one curve.
const PIECES: u32 = 16;

type Point = (f32, f32);

/// The dot for something new, in the free corner beside the top of the left page
/// at the right: middle and radius in the SVG, and the gap around it.
const DOT: (Point, f32, f32) = ((27.5, 6.5), 6.0, 2.0);

/// The book with a dot of this colour.
pub fn marked(size: u32, colour: [u8; 3], dot: [u8; 3]) -> Vec<u8> {
    let mut picture = book(size, colour);
    let pixel = number(between("viewBox=\"0 0 ", " ")) / size as f32;
    let (middle, radius, gap) = DOT;
    for (i, rgba) in picture.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % size, i as u32 / size);
        let at = ((x as f32 + 0.5) * pixel, (y as f32 + 0.5) * pixel);
        let away = distance(at, middle, middle);
        let covered = |radius: f32| ((radius - away) / pixel + 0.5).clamp(0.0, 1.0);
        if covered(radius) > 0.0 {
            rgba[..3].copy_from_slice(&dot);
            rgba[3] = (covered(radius) * 255.0).round() as u8;
        } else {
            rgba[3] = (f32::from(rgba[3]) * (1.0 - covered(radius + gap))).round() as u8;
        }
    }
    picture
}

/// `size` x `size` pixels of red, green, blue and opacity.
pub fn book(size: u32, colour: [u8; 3]) -> Vec<u8> {
    let side = number(between("viewBox=\"0 0 ", " "));
    let half = number(between("stroke-width=\"", "\"")) / 2.0;
    let lines = lines();
    let pixel = side / size as f32;
    let mut picture = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let at = ((x as f32 + 0.5) * pixel, (y as f32 + 0.5) * pixel);
            let nearest = lines
                .iter()
                .map(|(a, b)| distance(at, *a, *b))
                .fold(f32::MAX, f32::min);
            // A pixel on the edge is covered in part.
            let covered = ((half - nearest) / pixel + 0.5).clamp(0.0, 1.0);
            picture.extend(colour);
            picture.push((covered * 255.0).round() as u8);
        }
    }
    picture
}

fn between(before: &str, after: &str) -> &'static str {
    let (_, rest) = SVG.split_once(before).expect("icon.svg has changed");
    rest.split_once(after).expect("icon.svg has changed").0
}

fn number(text: &str) -> f32 {
    text.parse().expect("a number in icon.svg")
}

fn lines() -> Vec<(Point, Point)> {
    let mut lines = Vec::new();
    for path in SVG.split("<path d=\"").skip(1) {
        let path = path.split('"').next().unwrap_or_default();
        let mut now = (0.0, 0.0);
        let starts: Vec<usize> = path
            .match_indices(|c: char| c.is_ascii_alphabetic())
            .map(|(at, _)| at)
            .chain([path.len()])
            .collect();
        for part in starts.windows(2) {
            let (command, values) = path[part[0]..part[1]].split_at(1);
            let values = numbers(values);
            match command {
                "M" => now = (values[0], values[1]),
                "V" | "v" => {
                    let from = if command == "v" { now.1 } else { 0.0 };
                    let next = (now.0, from + values[0]);
                    lines.push((now, next));
                    now = next;
                }
                "C" | "c" => {
                    for v in values.chunks_exact(6) {
                        let from = if command == "c" { now } else { (0.0, 0.0) };
                        let point = |i: usize| (from.0 + v[i], from.1 + v[i + 1]);
                        let curve = [now, point(0), point(2), point(4)];
                        for piece in 1..=PIECES {
                            let next = on_curve(curve, piece as f32 / PIECES as f32);
                            lines.push((now, next));
                            now = next;
                        }
                    }
                }
                _ => panic!("icon.svg has the unknown command {command}"),
            }
        }
    }
    lines
}

/// "5-1 10-1": a minus also begins a new number.
fn numbers(text: &str) -> Vec<f32> {
    text.replace('-', " -")
        .split_whitespace()
        .map(number)
        .collect()
}

fn on_curve([a, b, c, d]: [Point; 4], t: f32) -> Point {
    let s = 1.0 - t;
    let mix =
        |a, b, c, d| s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d;
    (mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1))
}

/// From a point to the line between `a` and `b`.
fn distance(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx * dx + dy * dy;
    let along = if length == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length).clamp(0.0, 1.0)
    };
    (p.0 - a.0 - along * dx).hypot(p.1 - a.1 - along * dy)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How strong the pixel at a place of the SVG is.
    fn opacity(picture: &[u8], size: u32, (x, y): Point) -> u8 {
        let place = |v: f32| (v / 34.0 * size as f32) as u32;
        picture[((place(y) * size + place(x)) * 4 + 3) as usize]
    }

    #[test]
    fn the_book_is_where_the_svg_has_it() {
        for size in [16, 20, 32, 36, 64] {
            let picture = book(size, [1, 2, 3]);
            assert_eq!(picture.len() as u32, size * size * 4);
            assert_eq!(picture[..3], [1, 2, 3]);
            // The spine, the left and the right edge.
            for place in [(17.0, 20.0), (3.0, 22.0), (31.0, 22.0)] {
                assert!(opacity(&picture, size, place) > 100, "{size}: {place:?}");
            }
            for place in [(1.0, 1.0), (33.0, 1.0), (17.0, 3.0), (1.0, 33.0)] {
                assert_eq!(opacity(&picture, size, place), 0, "{size}: {place:?}");
            }
        }
    }

    #[test]
    fn the_dot_stands_free_of_the_book() {
        for size in [16, 20, 32, 36, 64] {
            let picture = marked(size, [1, 2, 3], [9, 8, 7]);
            assert!(opacity(&picture, size, DOT.0) > 250, "{size}");
            let pixels: Vec<&[u8]> = picture.chunks_exact(4).collect();
            let dots = pixels.iter().filter(|p| p[..3] == [9, 8, 7]).count();
            let whole = (size * size) as usize;
            assert!((whole / 20..whole / 8).contains(&dots), "{size}: {dots}");
            // The left page is as before.
            let left = (3.0, 22.0);
            let plain = book(size, [1, 2, 3]);
            let (now, before) = (opacity(&picture, size, left), opacity(&plain, size, left));
            assert_eq!(now, before);
        }
    }

    /// Curves end where the next command goes on: the last one of the cover
    /// closes the right page at the spine.
    #[test]
    fn the_paths_are_read_to_their_end() {
        let lines = lines();
        assert_eq!(lines.len(), 6 * PIECES as usize + 3);
        let spine = lines.iter().find(|(a, b)| a.0 == 17.0 && b.0 == 17.0);
        assert_eq!(spine, Some(&((17.0, 9.0), (17.0, 28.0))));
    }
}
