//! Which saved chapters a newly read work holds: for a file and for a work
//! from its site.

use crate::book::soup;
use crate::chapters::{identify, keep_ids, Found};
use crate::sites::ao3::tree;
use crate::store::{self, Library, SavedChapter};
use crate::work::{Chapter, Work};
use std::collections::{HashMap, HashSet};

/// What the user has decided. By the number of the chapter in the new work:
/// the key of the saved chapter it is, or None for a new one.
pub type Decisions = HashMap<usize, Option<i64>>;

/// Chapters that somebody has to recognise. See `docs/chapters.md`.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    /// The work's.
    pub title: String,
    pub chapters: Vec<Unclear>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unclear {
    /// In the new work, from 1.
    pub number: usize,
    pub title: String,
    /// The first words of the text.
    pub begins: String,
    /// The saved chapters it may be.
    pub candidates: Vec<Candidate>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub key: i64,
    /// In the book, from 1.
    pub number: usize,
    pub title: String,
    pub begins: String,
    /// Gone from the site.
    pub removed: bool,
}

/// Why the work cannot be saved yet.
#[derive(Debug)]
pub enum Unsettled {
    Open(Question),
    /// A decision about a chapter that the new work does not have.
    NoChapter(usize),
    /// This chapter cannot be the saved one with this key.
    NoCandidate(usize, i64),
    /// This chapter was clear.
    NothingToDecide(usize),
    Store(store::Error),
}
impl From<store::Error> for Unsettled {
    fn from(e: store::Error) -> Self {
        Unsettled::Store(e)
    }
}

/// Gives every chapter its ID, or says which ones somebody has to decide.
pub fn settle(
    library: &Library,
    old: &[SavedChapter],
    work: &mut Work,
    decisions: &Decisions,
) -> Result<(), Unsettled> {
    let texts: Vec<Chapter> = old.iter().map(|c| c.chapter.clone()).collect();
    let found = identify(&texts, &mut work.chapters, || library.new_own_id())?.read;
    let odd = |n: &&usize| !(1..=found.len()).contains(*n);
    if let Some(n) = decisions.keys().find(odd) {
        return Err(Unsettled::NoChapter(*n));
    }
    let mut used = HashSet::new();
    let mut open = vec![];
    for (i, found) in found.iter().enumerate() {
        let n = i + 1;
        match (found, decisions.get(&n)) {
            (Found::Unclear(may_be), Some(Some(key))) => {
                let saved = may_be.iter().find(|&&s| old[s].key == *key);
                let Some(&saved) = saved.filter(|s| used.insert(**s)) else {
                    return Err(Unsettled::NoCandidate(n, *key));
                };
                keep_ids(&texts[saved], &mut work.chapters[i]);
            }
            // The site's ID names it from now on.
            (Found::Unclear(_), Some(None)) if work.chapters[i].site_id.is_some() => {}
            (Found::Unclear(may_be), Some(None)) => {
                // Saved as new by the same call before: no second copy.
                let read = &work.chapters[i];
                let same = |s: &&usize| {
                    old[**s].removed.is_none()
                        && !used.contains(*s)
                        && same_texts(&texts[**s], read)
                };
                if let Some(&saved) = may_be.iter().find(same) {
                    used.insert(saved);
                    keep_ids(&texts[saved], &mut work.chapters[i]);
                } else {
                    work.chapters[i].own_id = Some(library.new_own_id()?);
                }
            }
            (Found::Unclear(may_be), None) => open.push((i, may_be)),
            // The file was handed over again after it had been saved.
            (Found::Known { saved, .. }, Some(Some(key))) if old[*saved].key == *key => {}
            (
                Found::Known {
                    renamed: false,
                    corrected: false,
                    ..
                },
                Some(None),
            ) => {}
            (_, Some(_)) => return Err(Unsettled::NothingToDecide(n)),
            (_, None) => {}
        }
    }
    if open.is_empty() {
        return Ok(());
    }
    let chapters = open.iter().map(|(i, may_be)| {
        let candidates = may_be.iter().filter(|s| !used.contains(*s)).map(|&s| {
            let saved = &old[s];
            Candidate {
                key: saved.key,
                number: s + 1,
                title: saved.chapter.title.clone(),
                begins: begins(&saved.chapter),
                removed: saved.removed.is_some(),
            }
        });
        Unclear {
            number: i + 1,
            title: work.chapters[*i].title.clone(),
            begins: begins(&work.chapters[*i]),
            candidates: candidates.collect(),
        }
    });
    Err(Unsettled::Open(Question {
        title: work.title.clone(),
        chapters: chapters.collect(),
    }))
}

/// The same but for the IDs.
fn same_texts(a: &Chapter, b: &Chapter) -> bool {
    let texts = |c: &Chapter| Chapter {
        site_id: None,
        own_id: None,
        ..c.clone()
    };
    texts(a) == texts(b)
}

/// Enough of a chapter to recognise it.
fn begins(chapter: &Chapter) -> String {
    let text = tree::text(&soup::parse(&chapter.body));
    let mut begins: String = text.chars().take(200).collect();
    if begins.len() < text.len() {
        begins.push('…');
    }
    begins
}
