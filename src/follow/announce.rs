//! Which chapters are news for somebody who does not look at the list.
//!
//! Only a check that BookWeave makes on its own announces something, and each
//! chapter once: what an earlier check has seen, what is saved and what was
//! announced before is no news. Nothing is announced a second time after a
//! restart, because this is saved together with the result of the check. If the
//! program ends between that and the notification, the list still has it.

use super::state;
use crate::store::{Follow, Outline, Seen};

/// New chapters of one work, for a notification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fresh {
    pub site: String,
    pub id: String,
    pub title: String,
    /// How many chapters, at least one.
    pub new: usize,
}

/// Called after a check with what was seen before it. Notes in `now` what is
/// announced, and says how many chapters these are.
pub(super) fn announce(before: &Seen, now: &mut Follow, saved: &Outline) -> usize {
    // Less than the unknown IDs when chapters from a file have none yet.
    let found = state::found(now, saved).new;
    let seen = now.seen.chapters.as_deref().unwrap_or_default();
    let known = |id: &String| {
        let before = before.chapters.as_deref().unwrap_or_default();
        before.contains(id)
            || now.announced.contains(id)
            || saved
                .chapters
                .iter()
                .any(|c| c.site_id.as_ref() == Some(id))
    };
    let fresh: Vec<String> = seen.iter().filter(|id| !known(id)).cloned().collect();
    let new = fresh.len().min(found);
    if new > 0 {
        let is_saved = |id: &String| {
            let mut all = saved.chapters.iter();
            all.any(|c| c.site_id.as_ref() == Some(id))
        };
        now.announced.retain(|id| !is_saved(id));
        now.announced.extend(fresh);
    }
    new
}
