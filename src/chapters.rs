//! Which saved chapter is which newly read one.
//!
//! A site's own chapter IDs settle it. A downloaded file has none, so there
//! the text, the title and the place among the neighbours have to show it.
//! Where they do not, the answer is [`Found::Unclear`], never a guess.
//!
//! No site, no storage: the caller passes the chapters and keeps the result.
//! The rules in words: `docs/chapters.md`.

#[cfg(test)]
mod tests;

use crate::book::entities::squash;
use crate::book::soup::{self, Node};
use crate::work::Chapter;
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

/// What a newly read chapter is. The numbers are places in the saved list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// A saved chapter. With both marks false it is the same. A changed look,
    /// such as new italics, and a changed number ("Chapter 3" is now
    /// "Chapter 4") are no marks: take title and HTML from the new one.
    Known {
        saved: usize,
        /// The title is another one, apart from the number in front.
        renamed: bool,
        /// Other words or pictures in the text, the summary or the notes.
        corrected: bool,
    },
    New,
    /// It may be one of these saved chapters, or new. Somebody has to decide.
    Unclear(Vec<usize>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    /// One entry for each newly read chapter, in their order.
    pub read: Vec<Found>,
    /// Saved chapters that are certainly not among the new ones. Those that
    /// an [`Found::Unclear`] names are not here.
    pub missing: Vec<usize>,
}

/// Compares and gives the newly read chapters their IDs.
///
/// `saved` is in reading order and also holds the chapters that have
/// disappeared earlier. Known chapters take over the `own_id`, and the
/// `site_id` if they came without one. New ones without a `site_id` get an
/// `own_id` from `new_id`, such as `Library::new_own_id`, which must never give the same one twice for a
/// work. Unclear ones get nothing: after the decision call [`keep_ids`], or
/// treat the chapter as new.
pub fn identify<E>(
    saved: &[Chapter],
    read: &mut [Chapter],
    mut new_id: impl FnMut() -> Result<String, E>,
) -> Result<Comparison, E> {
    let result = compare(saved, read);
    for (chapter, found) in read.iter_mut().zip(&result.read) {
        match found {
            Found::Known { saved: s, .. } => keep_ids(&saved[*s], chapter),
            Found::New if chapter.site_id.is_none() && chapter.own_id.is_none() => {
                chapter.own_id = Some(new_id()?);
            }
            Found::New | Found::Unclear(_) => {}
        }
    }
    Ok(result)
}

/// The newly read chapter is this saved one: it goes on with its IDs.
pub fn keep_ids(saved: &Chapter, read: &mut Chapter) {
    read.own_id.clone_from(&saved.own_id);
    if read.site_id.is_none() {
        read.site_id.clone_from(&saved.site_id);
    }
}

/// The comparison alone, without giving IDs.
pub fn compare(saved: &[Chapter], read: &[Chapter]) -> Comparison {
    let mut m = Matcher {
        saved: saved.iter().map(Side::new).collect(),
        read: read.iter().map(Side::new).collect(),
        to_read: vec![None; saved.len()],
        to_saved: vec![None; read.len()],
    };
    for (s, chapter) in saved.iter().enumerate() {
        let same = |c: &Chapter| c.site_id.is_some() && c.site_id == chapter.site_id;
        if let Some(r) = read.iter().position(same) {
            if m.to_saved[r].is_none() {
                m.pair(s, r);
            }
        }
    }

    // From the surest sign to the weakest. Each round sees only what the
    // earlier ones have left.
    m.settle(|a, b, _, _| a.same_text(b) && a.same_name(b));
    m.settle(|a, b, _, _| a.same_text(b) && a.words >= SHORT);
    m.follow();
    let alike = m.likeness();
    let like = |s, r| alike.get(&(s, r)).copied();
    m.settle(|a, b, s, r| {
        let enough = if a.other_name(b) {
            Alike::Nearly
        } else {
            Alike::Mostly
        };
        like(s, r) >= Some(enough)
    });
    // Less is enough only where the chapter was before.
    let places = m.places();
    m.settle(|a, b, s, r| {
        a.same_name(b) && places.alone(s, r) && like(s, r) >= Some(Alike::Partly)
    });
    let places = m.places();
    m.settle(|a, b, s, r| {
        !a.other_name(b) && places.same(s, r) && like(s, r) >= Some(Alike::Inside)
    });
    m.follow();

    let places = m.places();
    let mut open = HashSet::new();
    let mut found = vec![];
    for (r, b) in m.read.iter().enumerate() {
        if let Some(s) = m.to_saved[r] {
            let a = &m.saved[s];
            found.push(Found::Known {
                saved: s,
                renamed: a.name != b.name,
                corrected: a.text != b.text || a.notes != b.notes,
            });
            continue;
        }
        let maybe = |s: &usize| {
            let a = &m.saved[*s];
            m.free(*s, r)
                && (like(*s, r).is_some()
                    || a.same_text(b)
                    || a.same_name(b)
                    || places.same(*s, r) && !a.other_name(b))
        };
        let candidates: Vec<usize> = (0..m.saved.len()).filter(maybe).collect();
        open.extend(candidates.iter().copied());
        found.push(if candidates.is_empty() {
            Found::New
        } else {
            Found::Unclear(candidates)
        });
    }
    let gone = |s: &usize| m.to_read[*s].is_none() && !open.contains(s);
    Comparison {
        read: found,
        missing: (0..m.saved.len()).filter(gone).collect(),
    }
}

/// A text with fewer words, such as "Coming soon", can stand in several
/// chapters: alone it proves nothing.
const SHORT: usize = 40;
/// Words in a row that are compared.
const RUN: usize = 4;

/// How much two texts share, from little to much. All but the first count
/// only words that stand in no other chapter of the work, and need at least
/// [`SHORT`] of them in both texts.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
enum Alike {
    /// At least a tenth of a short text, or half of a text with words that
    /// other chapters have too: no proof.
    Doubtful,
    /// At least a tenth of the shorter text.
    Partly,
    /// At least half of the shorter text.
    Inside,
    /// At least half of both.
    Mostly,
    /// At least four fifths of both.
    Nearly,
}
/// Words in more saved chapters than this are not followed to each of them.
const COMMON: usize = 20;

/// What counts of a chapter.
struct Side<'a> {
    site_id: Option<&'a str>,
    name: String,
    text: String,
    notes: [String; 3],
    words: usize,
}
impl<'a> Side<'a> {
    fn new(c: &'a Chapter) -> Self {
        let text = visible(&c.body);
        Side {
            site_id: c.site_id.as_deref(),
            name: name(&c.title),
            notes: [&c.summary, &c.notes, &c.end_notes].map(|h| visible(h)),
            words: words(&text).len(),
            text,
        }
    }
    fn same_text(&self, other: &Side) -> bool {
        !self.text.is_empty() && self.text == other.text
    }
    fn same_name(&self, other: &Side) -> bool {
        !self.name.is_empty() && self.name == other.name
    }
    /// Both have a title, and not the same one.
    fn other_name(&self, other: &Side) -> bool {
        !self.name.is_empty() && !other.name.is_empty() && self.name != other.name
    }
}

struct Matcher<'a> {
    saved: Vec<Side<'a>>,
    read: Vec<Side<'a>>,
    to_read: Vec<Option<usize>>,
    to_saved: Vec<Option<usize>>,
}
impl Matcher<'_> {
    fn pair(&mut self, s: usize, r: usize) {
        self.to_read[s] = Some(r);
        self.to_saved[r] = Some(s);
    }
    /// Can the two still be the same chapter? Two IDs of the site are two
    /// chapters.
    fn free(&self, s: usize, r: usize) -> bool {
        self.to_read[s].is_none()
            && self.to_saved[r].is_none()
            && (self.saved[s].site_id.is_none() || self.read[r].site_id.is_none())
    }
    /// Pairs chapters that fit each other and no third one.
    fn settle(&mut self, fits: impl Fn(&Side, &Side, usize, usize) -> bool) {
        let mut saved_fits = vec![0; self.saved.len()];
        let mut found = vec![];
        for r in 0..self.read.len() {
            let mut last = None;
            let mut count = 0;
            for (s, fits_saved) in saved_fits.iter_mut().enumerate() {
                if self.free(s, r) && fits(&self.saved[s], &self.read[r], s, r) {
                    *fits_saved += 1;
                    count += 1;
                    last = Some(s);
                }
            }
            if let (Some(s), 1) = (last, count) {
                found.push((s, r));
            }
        }
        for (s, r) in found {
            if saved_fits[s] == 1 {
                self.pair(s, r);
            }
        }
    }
    /// The same text and title right after a chapter that is known, or at
    /// the beginning: also enough for a short text.
    fn follow(&mut self) {
        for s in 0..self.saved.len() {
            let r = match s.checked_sub(1) {
                None => 0,
                Some(before) => match self.to_read[before] {
                    Some(r) => r + 1,
                    None => continue,
                },
            };
            if r < self.read.len() && self.free(s, r) {
                let (a, b) = (&self.saved[s], &self.read[r]);
                if a.same_text(b) && a.name == b.name {
                    self.pair(s, r);
                }
            }
        }
    }
    /// How much of their text the chapters without a partner share.
    fn likeness(&self) -> HashMap<(usize, usize), Alike> {
        let mut out = HashMap::new();
        if !self.to_read.contains(&None) || !self.to_saved.contains(&None) {
            return out;
        }
        // Where each run of words stands, and in how many chapters of its
        // side. An author's greeting in every chapter must not count.
        let runs_of =
            |sides: &[Side]| -> Vec<HashSet<u64>> { sides.iter().map(|c| runs(&c.text)).collect() };
        let (saved, read) = (runs_of(&self.saved), runs_of(&self.read));
        let mut at: HashMap<u64, Vec<usize>> = HashMap::new();
        for (s, runs) in saved.iter().enumerate() {
            for run in runs {
                at.entry(*run).or_default().push(s);
            }
        }
        let mut times: HashMap<u64, usize> = HashMap::new();
        for run in read.iter().flatten() {
            *times.entry(*run).or_default() += 1;
        }
        let once_saved = |run: &u64| at.get(run).is_none_or(|l| l.len() == 1);
        let once_read = |run: &u64| times.get(run).is_none_or(|n| *n == 1);
        let own = |runs: &HashSet<u64>| {
            let own = |run: &&u64| once_saved(run) && once_read(run);
            runs.iter().filter(own).count()
        };
        let saved_own: Vec<usize> = saved.iter().map(own).collect();
        for (r, runs) in read.iter().enumerate() {
            if self.to_saved[r].is_some() {
                continue;
            }
            // All shared runs, and those that stand nowhere else.
            let mut shared: HashMap<usize, (usize, usize)> = HashMap::new();
            for run in runs {
                let places = at.get(run).filter(|l| l.len() <= COMMON);
                for s in places.into_iter().flatten() {
                    if self.to_read[*s].is_none() {
                        let n = shared.entry(*s).or_default();
                        n.0 += 1;
                        n.1 += usize::from(once_saved(run) && once_read(run));
                    }
                }
            }
            let read_own = own(runs);
            for (s, (all, alone)) in shared {
                let (less, more) = (saved_own[s].min(read_own), saved_own[s].max(read_own));
                let alike = if less >= SHORT && alone * 10 >= less {
                    match alone {
                        n if n * 5 >= more * 4 => Alike::Nearly,
                        n if n * 2 >= more => Alike::Mostly,
                        n if n * 2 >= less => Alike::Inside,
                        _ => Alike::Partly,
                    }
                } else if alone > 0 && alone * 10 >= less
                    || all * 2 >= saved[s].len().min(runs.len())
                {
                    Alike::Doubtful
                } else {
                    continue;
                };
                out.insert((s, r), alike);
            }
        }
        out
    }
    fn places(&self) -> Places {
        // For each chapter the nearest known ones around it, both as places
        // in the new list.
        fn around(known: &[Option<usize>]) -> Vec<Place> {
            let mut out = vec![(None, None); known.len()];
            let mut last = None;
            for (i, k) in known.iter().enumerate() {
                out[i].0 = last;
                last = k.or(last);
            }
            last = None;
            for (i, k) in known.iter().enumerate().rev() {
                out[i].1 = last;
                last = k.or(last);
            }
            out
        }
        let read = self.to_saved.iter().enumerate();
        let read: Vec<_> = read.map(|(r, s)| s.map(|_| r)).collect();
        let open = |places: &[Place], known: &[Option<usize>]| -> Vec<Place> {
            let both = places.iter().zip(known);
            both.filter(|(_, k)| k.is_none()).map(|(p, _)| *p).collect()
        };
        let (saved, read) = (around(&self.to_read), around(&read));
        Places {
            open_saved: open(&saved, &self.to_read),
            open_read: open(&read, &self.to_saved),
            saved,
            read,
        }
    }
}

type Place = (Option<usize>, Option<usize>);
struct Places {
    saved: Vec<Place>,
    read: Vec<Place>,
    /// The same, only of the chapters without a partner.
    open_saved: Vec<Place>,
    open_read: Vec<Place>,
}
impl Places {
    /// Do both stand between the same two known chapters?
    fn same(&self, s: usize, r: usize) -> bool {
        self.saved[s] == self.read[r]
    }
    /// And is no other chapter without a partner there?
    fn alone(&self, s: usize, r: usize) -> bool {
        let count = |l: &[Place]| l.iter().filter(|p| **p == self.saved[s]).count();
        self.same(s, r) && count(&self.open_saved) == 1 && count(&self.open_read) == 1
    }
}

/// The title without the number in front, which changes when a chapter is
/// inserted: "Chapter 3: Storm" is "Storm", and "Chapter 3" has no name.
/// `Library::save` asks here too, so that both ignore the same.
pub(crate) fn name(title: &str) -> String {
    let title = squash(title);
    let numbered = || {
        let (word, rest) = title.split_once(' ')?;
        let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        if !word.eq_ignore_ascii_case("chapter") || after.len() == rest.len() {
            return None;
        }
        if after.is_empty() {
            return Some(String::new());
        }
        after.strip_prefix(':').map(|s| s.trim().to_string())
    };
    numbered().unwrap_or(title)
}

/// The words of a fragment and the addresses of its pictures, as one line.
fn visible(html: &str) -> String {
    fn add(nodes: &[Node], out: &mut String) {
        for n in nodes {
            match n {
                Node::Text(t) => out.push_str(t),
                Node::El(e) => {
                    let apart = !soup::INLINE.contains(&e.name.as_str());
                    out.push_str(if apart { " " } else { "" });
                    if let (true, Some(src)) = (apart, e.attr("src")) {
                        out.push_str(src);
                    }
                    add(&e.kids, out);
                    out.push_str(if apart { " " } else { "" });
                }
            }
        }
    }
    let mut out = String::new();
    add(&soup::parse(html), &mut out);
    squash(&out)
}

/// Small letters, without punctuation. In scripts without spaces between the
/// words each character is one.
fn words(text: &str) -> Vec<String> {
    let alone = |c: char| {
        matches!(c, '\u{e00}'..='\u{eff}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17ff}'
            | '\u{2e80}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
    };
    let mut out = vec![];
    let mut word = String::new();
    for c in text.chars() {
        if !c.is_alphanumeric() || alone(c) {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            if c.is_alphanumeric() {
                out.push(c.into());
            }
        } else {
            word.extend(c.to_lowercase());
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

fn runs(text: &str) -> HashSet<u64> {
    let words = words(text);
    let hash = |w: &[String]| {
        let mut h = DefaultHasher::new();
        w.hash(&mut h);
        h.finish()
    };
    if words.is_empty() {
        HashSet::new()
    } else if words.len() < RUN {
        HashSet::from([hash(&words)])
    } else {
        words.windows(RUN).map(hash).collect()
    }
}
