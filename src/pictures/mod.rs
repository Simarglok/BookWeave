//! Pictures from other sites: the covers that authors put at the beginning of
//! a work, and the pictures in its text (`loader.rs`).
//!
//! An author's page names the address, so nothing here trusts it. `address.rs`
//! says what may be asked, also after a redirect and after the name was looked
//! up; `web.rs` loads, with limits for time and size; `still.rs` decodes with
//! limits and writes the picture anew, without anything else that was in the
//! file. None of it knows what the picture is for.
//!
//! The sites of the works themselves are never asked here: that is the
//! business of their queue (`src/sites/`).

mod address;
pub mod loader;
pub mod still;
#[cfg(test)]
mod tests;
mod web;
mod webp;

pub use web::Internet;

use std::time::Duration;

/// Why there is no picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Trouble {
    /// In English, without the address.
    pub why: String,
    /// Another attempt may bring it, but not sooner than after this time.
    /// None: it is of no use.
    pub again: Option<Duration>,
    /// The site wants to be left alone, not only about this address.
    pub busy: bool,
    /// The file itself is at fault: it would be loaded for nothing again.
    pub useless: bool,
}
impl Trouble {
    fn lasting(why: &str) -> Self {
        Self {
            why: why.into(),
            again: None,
            busy: false,
            useless: false,
        }
    }
    fn useless(why: &str) -> Self {
        Self {
            useless: true,
            ..Self::lasting(why)
        }
    }
    fn passing(why: &str) -> Self {
        Self {
            why: why.into(),
            again: Some(Duration::ZERO),
            busy: false,
            useless: false,
        }
    }
}

/// The internet, or an invented one in tests.
pub trait Web: Send {
    /// The file at this address, whatever it holds.
    fn load(&self, address: &str) -> Result<Vec<u8>, Trouble>;
}
