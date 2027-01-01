//! Everything that goes wrong, as the caller gets it.

use crate::book::Lang;
use crate::follow;
use crate::follow::settle::{Question, Unsettled};
use crate::sites::ao3::download;
use crate::store;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

/// An error with a message in both languages. `guard` knows the language of
/// the request and writes the answer.
#[derive(Clone, Debug)]
pub struct Problem {
    pub status: StatusCode,
    /// For programs. It never changes.
    code: &'static str,
    ru: String,
    en: String,
    /// More fields of the answer, or null.
    more: Value,
}

impl Problem {
    pub fn new(
        status: StatusCode,
        code: &'static str,
        ru: impl Into<String>,
        en: impl Into<String>,
    ) -> Self {
        Self {
            status,
            code,
            ru: ru.into(),
            en: en.into(),
            more: Value::Null,
        }
    }

    /// With more fields beside "error". `more` is an object.
    pub fn with(self, more: Value) -> Self {
        Self { more, ..self }
    }

    pub fn wrong_decision(ru: impl Into<String>, en: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "wrong_decision", ru, en)
    }

    pub fn not_found() -> Self {
        let (ru, en) = ("Здесь ничего нет.", "There is nothing here.");
        Self::new(StatusCode::NOT_FOUND, "not_found", ru, en)
    }

    pub fn no_book() -> Self {
        let ru = "Книги ещё нет. Соберите её.";
        Self::new(
            StatusCode::NOT_FOUND,
            "no_book",
            ru,
            "There is no book yet. Build it.",
        )
    }

    pub fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Внутренняя ошибка BookWeave. Сохранённое не пострадало.",
            "An internal error of BookWeave. What was saved is still there.",
        )
    }

    pub fn message(&self, lang: Lang) -> &str {
        match lang {
            Lang::Ru => &self.ru,
            Lang::En => &self.en,
        }
    }

    pub fn body(&self, lang: Lang) -> Value {
        let message = self.message(lang);
        let mut body = self.more.clone();
        body["error"] = json!({ "code": self.code, "message": message });
        body
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let mut answer = self.status.into_response();
        answer.extensions_mut().insert(self);
        answer
    }
}

impl From<store::Error> for Problem {
    fn from(e: store::Error) -> Self {
        let (status, code) = match e {
            store::Error::Work(_) => (StatusCode::UNPROCESSABLE_ENTITY, "unusable_work"),
            store::Error::Book(_) => (StatusCode::INTERNAL_SERVER_ERROR, "no_book_built"),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "storage"),
        };
        Self::new(status, code, e.message(Lang::Ru), e.message(Lang::En))
    }
}

impl From<download::Error> for Problem {
    fn from(e: download::Error) -> Self {
        let (status, code) = match e {
            download::Error::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "too_large"),
            _ => (StatusCode::UNPROCESSABLE_ENTITY, "unusable_file"),
        };
        Self::new(status, code, e.message(Lang::Ru), e.message(Lang::En))
    }
}

impl From<follow::Error> for Problem {
    fn from(e: follow::Error) -> Self {
        let (status, code) = match e {
            follow::Error::Link(_) => (StatusCode::UNPROCESSABLE_ENTITY, "unusable_link"),
            follow::Error::NoWork => (StatusCode::NOT_FOUND, "no_work"),
            follow::Error::NoQuestion => (StatusCode::NOT_FOUND, "no_question"),
            follow::Error::Store(e) | follow::Error::Answer(Unsettled::Store(e)) => {
                return e.into()
            }
            follow::Error::Answer(Unsettled::Open(ref question)) => {
                let (ru, en) = (e.message(Lang::Ru), e.message(Lang::En));
                let more = question_json(question);
                return Self::new(StatusCode::CONFLICT, "unclear_chapters", ru, en).with(more);
            }
            follow::Error::Answer(_) => (StatusCode::BAD_REQUEST, "wrong_decision"),
        };
        Self::new(status, code, e.message(Lang::Ru), e.message(Lang::En))
    }
}

impl From<Unsettled> for Problem {
    fn from(e: Unsettled) -> Self {
        match e {
            Unsettled::Open(question) => Self::new(
                StatusCode::CONFLICT,
                "unclear_chapters",
                "Не ясно, какие это главы: уже сохранённые или новые. Ничего не сохранено. Выберите и передайте файл ещё раз.",
                "It is not clear whether these chapters are saved ones or new. Nothing was saved. Choose, and hand over the file again.",
            )
            .with(question_json(&question)),
            Unsettled::NoChapter(n) => Self::wrong_decision(
                format!("В файле нет главы {n}."),
                format!("The file has no chapter {n}."),
            ),
            Unsettled::NoCandidate(n, key) => Self::wrong_decision(
                format!("Глава {n} файла не может быть сохранённой главой {key}."),
                format!("Chapter {n} of the file cannot be the saved chapter {key}."),
            ),
            Unsettled::NothingToDecide(n) => Self::wrong_decision(
                format!("О главе {n} нечего решать. Передайте файл без решения о ней."),
                format!("There is nothing to decide about chapter {n}. Hand over the file without a decision about it."),
            ),
            Unsettled::Store(e) => e.into(),
        }
    }
}

pub fn question_json(question: &Question) -> Value {
    let chapters = question.chapters.iter().map(|c| {
        let candidates = c.candidates.iter().map(|s| {
            json!({
                "key": s.key, "number": s.number, "title": s.title, "begins": s.begins,
                "removed": s.removed,
            })
        });
        json!({
            "number": c.number, "title": c.title, "begins": c.begins,
            "candidates": candidates.collect::<Vec<_>>(),
        })
    });
    json!({ "title": question.title, "chapters": chapters.collect::<Vec<_>>() })
}
