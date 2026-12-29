//! What is known of a work, for the user.

use super::problem::Problem;
use crate::sites::ao3::answer::NoWork;
use crate::store::{Follow, Outline, Wish};
use crate::work::Status;
use std::time::{Duration, SystemTime};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// A work and its site, as the interface shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Followed {
    pub site: String,
    pub id: String,
    /// False: known from an earlier order, but not checked on its own.
    pub followed: bool,
    /// It is in the library. A work added by its link is not until it has been loaded.
    pub saved: bool,
    /// The order of the user that waits or runs.
    pub wanted: Option<Wish>,
    /// Not before this time comes the next attempt at the order, or the next
    /// check. None: as soon as the site lets us, or never. While the site is
    /// busy, [`super::Follower::site`] says until when.
    pub next: Option<SystemTime>,
    /// When the site was last asked for it.
    pub asked: Option<SystemTime>,
    /// The last check or loading that brought an answer.
    pub checked: Option<SystemTime>,
    /// Since then the saved texts are known to be those of the site. None:
    /// they came by file and were not compared yet. Loading does that.
    pub compared: Option<SystemTime>,
    pub found: Found,
    pub problem: Option<Problem>,
    /// Ask [`super::Follower::question`]: the loaded work waits for an answer.
    pub question: bool,
    /// E-mail addresses were lost at the last loading in the title, summary
    /// or notes ...
    pub damaged_details: bool,
    /// ... and in these chapters, by number in the book.
    pub damaged_chapters: Vec<usize>,
}

/// What the last check has seen on the site and the saved work lacks. Nothing
/// of it is loaded before the user asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub new: usize,
    /// Saved chapters that are no longer on the site. They are kept.
    pub gone: usize,
    /// Saved as gone, and there again.
    pub returned: usize,
    /// The work has changed, but not its set of chapters: perhaps a
    /// correction, perhaps only another order or other details. Loading shows it.
    pub possible_correction: bool,
    /// The site gives no time of the last change: a correction may go
    /// unnoticed.
    pub corrections_unseen: bool,
}
impl Found {
    pub fn anything(&self) -> bool {
        self.new + self.gone + self.returned > 0 || self.possible_correction
    }
}

/// The time between two checks, as `docs/sites/ao3.md` (Pace) has it.
pub(super) fn period(status: Status) -> Duration {
    match status {
        Status::Complete => 30 * DAY,
        _ => DAY,
    }
}

pub(super) fn found(follow: &Follow, saved: &Outline) -> Found {
    if follow.checked_at.is_none() {
        return Found::default();
    }
    let seen = &follow.seen;
    let mut out = Found {
        corrections_unseen: seen.stamp.is_none(),
        ..Found::default()
    };
    let compared = follow.compared_at.is_some();
    let present = || saved.chapters.iter().filter(|c| !c.removed);
    let changed = match (follow.stamp, seen.stamp) {
        (Some(old), Some(new)) => old != new,
        _ => matches!((follow.words, seen.words), (Some(old), Some(new)) if old != new),
    };
    let Some(ids) = &seen.chapters else {
        // One chapter without an ID on the page.
        out.possible_correction = compared && (changed || present().count() != 1);
        return out;
    };
    let on_site = |id: &Option<String>| id.as_ref().is_some_and(|id| ids.contains(id));
    let has = |id: &&String| {
        let mut all = saved.chapters.iter();
        all.any(|c| c.site_id.as_ref() == Some(*id))
    };
    // From a file and not recognised yet: each may be one of the unknown ones.
    let nameless = present().filter(|c| c.site_id.is_none()).count();
    let unknown = ids.iter().filter(|id| !has(id)).count();
    out.new = unknown.saturating_sub(nameless);
    out.gone = present()
        .filter(|c| c.site_id.is_some() && !on_site(&c.site_id))
        .count();
    let gone_before = saved.chapters.iter().filter(|c| c.removed);
    out.returned = gone_before.filter(|c| on_site(&c.site_id)).count();
    if compared && out.new + out.gone + out.returned == 0 {
        let order = present().filter_map(|c| c.site_id.as_ref());
        out.possible_correction = changed || !order.eq(ids.iter());
    }
    out
}

pub(super) fn followed(
    follow: Follow,
    saved: Option<&Outline>,
    question: bool,
    adult: bool,
) -> Followed {
    let problem = follow.problem.as_ref().map(Problem::kept);
    let asks = problem == Some(Problem::Page(NoWork::Adult)) && !adult;
    let next = match (follow.wanted, saved) {
        (Some(_), _) => (follow.tries > 0).then_some(follow.retry_at),
        (None, Some(_)) if follow.followed && !question && !asks => Some(follow.next_check),
        _ => None,
    };
    let chapters = saved.map_or(&[][..], |s| &s.chapters);
    let damaged = chapters
        .iter()
        .enumerate()
        .filter(|(_, c)| follow.damaged_chapters.contains(&c.key));
    Followed {
        followed: follow.followed,
        saved: saved.is_some(),
        wanted: follow.wanted,
        next,
        asked: follow.asked_at,
        checked: follow.checked_at,
        compared: follow.compared_at,
        found: saved.map(|s| found(&follow, s)).unwrap_or_default(),
        problem,
        question,
        damaged_details: follow.damaged_details,
        damaged_chapters: damaged.map(|(i, _)| i + 1).collect(),
        site: follow.site,
        id: follow.id,
    }
}
