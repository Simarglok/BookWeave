//! Why a work was not checked or loaded, as it is kept and as it is told.

use crate::book::Lang;
use crate::sites::ao3::answer::NoWork;
use crate::sites::Failure;

/// The last attempt at a work brought nothing. What is saved stays as it is.
/// That the site is busy is no problem of a work: see `Follower::site`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The answer of the site.
    Page(NoWork),
    Timeout,
    /// With the detail of the system.
    Connection(String),
    TooLarge,
    /// The site has refused for so long that the order was dropped.
    GaveUp,
    /// The work was read, but it cannot become a book.
    Unusable(String),
    /// This computer could not save it.
    Storage(String),
}

impl Problem {
    /// For programs and for the database: a code never changes.
    pub fn code(&self) -> &'static str {
        match self {
            Problem::Page(NoWork::Adult) => "adult",
            Problem::Page(NoWork::Restricted) => "restricted",
            Problem::Page(NoWork::Hidden) => "hidden",
            Problem::Page(NoWork::Unrevealed) => "unrevealed",
            Problem::Page(NoWork::NotFound) => "not_found",
            Problem::Page(NoWork::Failed(_)) => "site_error",
            Problem::Page(NoWork::CutOff) => "cut_off",
            Problem::Page(NoWork::FewChapters { .. }) => "few_chapters",
            Problem::Page(NoWork::Busy) => "busy",
            Problem::Page(NoWork::Unknown(_) | NoWork::ChapterGone | NoWork::Chapter(_)) => {
                "page_changed"
            }
            Problem::Timeout => "timeout",
            Problem::Connection(_) => "no_connection",
            Problem::TooLarge => "too_large",
            Problem::GaveUp => "gave_up",
            Problem::Unusable(_) => "unusable_work",
            Problem::Storage(_) => "storage",
        }
    }

    /// True when the reason is the site or the way to it, and says nothing
    /// about the work.
    pub fn of_the_site(&self) -> bool {
        matches!(
            self,
            Problem::Page(NoWork::Failed(_) | NoWork::Busy)
                | Problem::Timeout
                | Problem::Connection(_)
                | Problem::GaveUp
        )
    }

    /// May pass without the user or the author doing anything.
    pub(super) fn may_pass(&self) -> bool {
        matches!(
            self,
            Problem::Page(NoWork::Failed(_) | NoWork::Busy | NoWork::CutOff)
                | Problem::Timeout
                | Problem::Connection(_)
        )
    }

    pub(super) fn keep(&self) -> (String, String) {
        let detail = match self {
            Problem::Page(NoWork::Failed(status)) => status.to_string(),
            Problem::Page(NoWork::FewChapters { stated, found }) => format!("{stated} {found}"),
            Problem::Page(NoWork::Unknown(s)) => s.clone(),
            Problem::Page(NoWork::ChapterGone | NoWork::Chapter(_)) => "no chapter answers".into(),
            Problem::Connection(s) | Problem::Unusable(s) | Problem::Storage(s) => s.clone(),
            _ => String::new(),
        };
        (self.code().into(), detail)
    }

    /// The reverse of [`Problem::keep`].
    pub(super) fn kept((code, detail): &(String, String)) -> Self {
        let mut numbers = detail.split(' ').map(|n| n.parse().unwrap_or(0));
        let mut number = || numbers.next().unwrap_or(0);
        Problem::Page(match code.as_str() {
            "adult" => NoWork::Adult,
            "restricted" => NoWork::Restricted,
            "hidden" => NoWork::Hidden,
            "unrevealed" => NoWork::Unrevealed,
            "not_found" => NoWork::NotFound,
            "site_error" => NoWork::Failed(number().try_into().unwrap_or(500)),
            "cut_off" => NoWork::CutOff,
            "few_chapters" => NoWork::FewChapters {
                stated: number(),
                found: number(),
            },
            "busy" => NoWork::Busy,
            "timeout" => return Problem::Timeout,
            "no_connection" => return Problem::Connection(detail.clone()),
            "too_large" => return Problem::TooLarge,
            "gave_up" => return Problem::GaveUp,
            "unusable_work" => return Problem::Unusable(detail.clone()),
            "storage" => return Problem::Storage(detail.clone()),
            _ => NoWork::Unknown(detail.clone()),
        })
    }

    /// For the user. The detail after the colon is in English.
    pub fn message(&self, lang: Lang) -> String {
        let (ru, en) = match self {
            Problem::Page(page) => return page.message(lang),
            Problem::Timeout => (
                "AO3 не ответил вовремя.".into(),
                "AO3 did not answer in time.".into(),
            ),
            Problem::Connection(s) => (
                format!("Нет связи с AO3. Проверьте интернет: {s}"),
                format!("No connection to AO3. Check the internet: {s}"),
            ),
            Problem::TooLarge => (
                "Страница работы слишком большая.".into(),
                "The page of the work is too large.".into(),
            ),
            Problem::GaveUp => (
                "AO3 слишком долго отказывал, и BookWeave перестал пробовать. Нажмите ещё раз, чтобы попробовать снова.".into(),
                "AO3 has refused for too long, and BookWeave has stopped trying. Press again for another attempt.".into(),
            ),
            Problem::Unusable(s) => (
                format!("Работа загружена, но из неё нельзя сделать книгу: {s}"),
                format!("The work was loaded, but no book can be made of it: {s}"),
            ),
            Problem::Storage(s) => (
                format!("Не удалось сохранить данные на этом компьютере: {s}"),
                format!("The data could not be saved on this computer: {s}"),
            ),
        };
        match lang {
            Lang::Ru => ru,
            Lang::En => en,
        }
    }
}

impl From<Failure> for Problem {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Timeout => Problem::Timeout,
            Failure::Connection(s) => Problem::Connection(s),
            Failure::TooLarge => Problem::TooLarge,
            Failure::GaveUp => Problem::GaveUp,
            Failure::NotSaved(s) => Problem::Storage(s),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_comes_back_as_it_was_kept() {
        for problem in [
            Problem::Page(NoWork::Adult),
            Problem::Page(NoWork::Restricted),
            Problem::Page(NoWork::Hidden),
            Problem::Page(NoWork::Unrevealed),
            Problem::Page(NoWork::NotFound),
            Problem::Page(NoWork::Failed(502)),
            Problem::Page(NoWork::CutOff),
            Problem::Page(NoWork::FewChapters {
                stated: 5,
                found: 3,
            }),
            Problem::Page(NoWork::Busy),
            Problem::Page(NoWork::Unknown("no main part".into())),
            Problem::Timeout,
            Problem::Connection("no route".into()),
            Problem::TooLarge,
            Problem::GaveUp,
            Problem::Unusable("no title".into()),
            Problem::Storage("disk full".into()),
        ] {
            assert_eq!(Problem::kept(&problem.keep()), problem);
            for lang in [Lang::Ru, Lang::En] {
                assert!(!problem.message(lang).is_empty());
            }
        }
    }
}
