//! A work as BookWeave keeps it in memory, whatever site it comes from.
//!
//! The readers of the sites fill it in, [`crate::book`] makes an EPUB of it.
//! Texts marked as HTML may come from the site as they are: the book cleans
//! them. All other texts are plain, without entities.

/// A work with its details and chapters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Work {
    /// A short name of the site that never changes, such as "ao3": lower-case
    /// letters, digits and "-". With `id` it is the key of the work.
    pub site: String,
    /// The work's ID on the site.
    pub id: String,
    /// The address of the work, with `https://`.
    pub link: String,
    pub title: String,
    /// Empty when the site does not name any.
    pub authors: Vec<String>,
    /// A language tag such as "en" or "pt-BR"; empty when unknown, and
    /// anything else counts as unknown.
    pub language: String,
    /// HTML.
    pub summary: String,
    /// HTML. The author's notes on the whole work.
    pub notes: String,
    /// HTML. The author's notes after the last chapter. They may tell how the
    /// story ends.
    pub end_notes: String,
    pub fandoms: Vec<String>,
    pub characters: Vec<String>,
    pub relationships: Vec<String>,
    pub tags: Vec<String>,
    pub rating: String,
    pub warnings: Vec<String>,
    /// The first one counts where a book can have only one.
    pub series: Vec<Series>,
    pub status: Status,
    /// `YYYY-MM-DD`, or empty when unknown.
    pub published: String,
    /// `YYYY-MM-DD`, or empty when unknown.
    pub updated: String,
    /// In reading order.
    pub chapters: Vec<Chapter>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Series {
    pub title: String,
    pub number: Option<u32>,
    /// The address of the series; may be empty.
    pub link: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Unknown,
    InProgress,
    Complete,
    /// The author has stopped, for a time or for good.
    OnHold,
}

/// A chapter. It needs `site_id`, `own_id` or both: its file name in the book
/// comes from there, so that a reader finds the place again after an update.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chapter {
    /// The chapter's ID on the site.
    pub site_id: Option<String>,
    /// An ID that BookWeave gave the chapter because the site's was not
    /// known, for example in a downloaded file. It must be stored and never
    /// change, also when `site_id` becomes known later: it names the file.
    pub own_id: Option<String>,
    /// As it should be shown, "Chapter 3" included. Without a title the page
    /// has no heading, and the contents show the number of the chapter.
    pub title: String,
    /// HTML.
    pub summary: String,
    /// HTML. Notes before the text.
    pub notes: String,
    /// HTML. The text itself. A chapter without any is an error.
    pub body: String,
    /// HTML. Notes after the text.
    pub end_notes: String,
}
