//! Orbit Reader core: everything that must behave identically on every
//! device. A reading position is "chapter + character offset" into the text
//! built by `books`, so all apps link this crate instead of parsing books
//! themselves.
pub mod books;
pub mod catalog;
pub mod cloud;
pub mod drive;
pub mod dropbox;
pub mod edition;
pub mod history;
pub mod http;
pub mod legacy;
pub mod marks;
pub mod moon;
pub mod partner;
pub mod progress;
pub mod sample;
pub mod search;
pub mod session;
pub mod shelf;
pub mod statistics;
pub mod trouble;
pub mod updates;

pub use progress::{Progress, Snapshot};

/// Identity of the extracted text of a book; positions are only valid for it.
pub fn text_revision(book: &books::Book) -> String {
    books::text_revision(book.chapters.iter().map(|c| c.text.as_str()))
}
