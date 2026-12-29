//! The requests one check or one loading needs, one after the other. The only
//! part of `follow` that knows the pages of AO3.

use super::problem::Problem;
use crate::sites::ao3::answer::NoWork;
use crate::sites::ao3::{address, page};
use crate::sites::{Answer, NotAllowed, Request};
use crate::store::{Follow, Loaded, Outline, Seen, Wish};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::SystemTime;

/// Which page is asked for.
pub(super) enum Stage {
    /// The page of a chapter. The last one is being asked, None for the work
    /// without a chapter; the others were tried.
    Check(Vec<Option<String>>),
    /// The whole work. `again`: it had grown between two requests.
    Whole { again: bool },
    /// The list of chapters, for the ID of the only one.
    List {
        whole: Box<page::Whole>,
        again: bool,
    },
}

/// What an answer leads to.
pub(super) enum Step {
    Next(Stage),
    Seen(Seen),
    Loaded(Box<Loaded>),
    Failed(Problem),
}

impl Stage {
    pub fn first(wish: Wish, follow: &Follow, saved: Option<&Outline>) -> Self {
        match wish {
            Wish::Load => Stage::Whole { again: false },
            Wish::Check => {
                let known = known(follow, saved);
                Stage::Check(vec![known.into_iter().next().flatten()])
            }
        }
    }

    pub fn request(&self, id: &str, adult: bool) -> Result<Request, NotAllowed> {
        match self {
            Stage::Check(asked) => {
                let chapter = asked.last().and_then(|c| c.as_deref());
                address::check(id, chapter, adult)
            }
            Stage::Whole { .. } => address::whole(id, adult),
            Stage::List { .. } => address::list(id),
        }
    }

    /// Reads the answer. A page that brings the reader down is one that
    /// cannot be read, and following goes on.
    pub fn step(
        self,
        answer: &Answer,
        follow: &Follow,
        saved: Option<&Outline>,
        now: SystemTime,
    ) -> Step {
        let read = || self.read(answer, follow, saved, now);
        catch_unwind(AssertUnwindSafe(read))
            .unwrap_or_else(|_| failed("the reader broke down"))
            .unwrap_or_else(|e| Step::Failed(Problem::Page(e)))
    }

    fn read(
        self,
        answer: &Answer,
        follow: &Follow,
        saved: Option<&Outline>,
        now: SystemTime,
    ) -> Result<Step, NoWork> {
        Ok(match self {
            Stage::Check(mut asked) => match page::check(answer) {
                Ok(check) => Step::Seen(Seen {
                    stamp: check.stamp,
                    words: check.words,
                    chapters: check.chapters,
                }),
                Err(NoWork::ChapterGone) => {
                    let known = known(follow, saved);
                    let next = known.into_iter().find(|c| !asked.contains(c));
                    asked.push(next.ok_or(NoWork::ChapterGone)?);
                    Step::Next(Stage::Check(asked))
                }
                Err(NoWork::Chapter(id)) if !asked.contains(&Some(id.clone())) => {
                    asked.push(Some(id));
                    Step::Next(Stage::Check(asked))
                }
                Err(e) => return Err(e),
            },
            Stage::Whole { again } => {
                let whole = Box::new(page::whole(answer)?);
                if whole.needs_list() {
                    Step::Next(Stage::List { whole, again })
                } else {
                    loaded(*whole, now)
                }
            }
            Stage::List { mut whole, again } => {
                if whole.name_chapter(&page::list(answer)?) {
                    loaded(*whole, now)
                } else if again {
                    return failed("the list has other chapters than the work");
                } else {
                    Step::Next(Stage::Whole { again: true })
                }
            }
        })
    }
}

fn failed(why: &str) -> Result<Step, NoWork> {
    Err(NoWork::Unknown(why.into()))
}

fn loaded(whole: page::Whole, at: SystemTime) -> Step {
    Step::Loaded(Box::new(Loaded {
        work: whole.work,
        at,
        stamp: whole.stamp,
        words: whole.words,
        damaged_details: whole.damaged_details,
        damaged_chapters: whole.damaged_chapters,
    }))
}

/// The chapters to ask for, the best one first: the last one, because a
/// deleted one costs a second request, then another, then the work itself. At
/// most four, so that a check ends.
fn known(follow: &Follow, saved: Option<&Outline>) -> Vec<Option<String>> {
    let seen = follow.seen.chapters.as_ref().and_then(|ids| ids.last());
    let chapters = saved.map_or(&[][..], |s| &s.chapters).iter();
    let mut present = chapters
        .filter(|c| !c.removed)
        .filter_map(|c| c.site_id.as_ref());
    let first = present.next();
    let last = present.next_back();
    let mut out: Vec<Option<String>> = vec![];
    for id in [seen, last, first].into_iter().flatten() {
        if !out.contains(&Some(id.clone())) {
            out.push(Some(id.clone()));
        }
    }
    out.push(None);
    out
}
