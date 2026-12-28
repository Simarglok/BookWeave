//! Everything that goes wrong, as the caller gets it.

use crate::book::Lang;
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

    pub fn not_found() -> Self {
        let (ru, en) = ("Здесь ничего нет.", "There is nothing here.");
        Self::new(StatusCode::NOT_FOUND, "not_found", ru, en)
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
