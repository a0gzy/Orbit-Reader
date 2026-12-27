//! What has to be counted in the text of a book: words of every chapter and the first words of every bookmark. Counting takes
//! some tenths of a second for a volume of 1.6 million letters, so it is done once and kept in `index.json`.
use super::texts::Texts;
use crate::book::{Place, letters};
use orbit_core::{shelf::Entry, statistics};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// By book id.
pub type Index = HashMap<String, Counted>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Counted {
    /// The text these numbers belong to, `Entry::text_revision`.
    pub revision: String,
    pub words: Vec<usize>,
    /// Chapter, offset, first words.
    pub marks: Vec<(usize, usize, String)>,
}

impl Counted {
    /// Reads the whole book: only for the background.
    pub fn of(texts: &Texts, entry: &Entry) -> Self {
        if matches!(entry.format.as_str(), "PDF" | "CBZ") {
            return Self { revision: entry.text_revision.clone(), words: vec![0; entry.chapters.len()], marks: Vec::new() };
        }
        let words = (0..entry.chapters.len()).map(|i| texts.chapter(i).map_or(0, |c| statistics::words(&c.text)));
        Self { revision: entry.text_revision.clone(), words: words.collect(), marks: Vec::new() }
    }

    pub fn fits(&self, entry: &Entry) -> bool {
        self.revision == entry.text_revision && self.words.len() == entry.chapters.len()
    }

    /// The first words of a bookmark, when they are known.
    pub fn beginning(&self, place: Place) -> Option<&str> {
        self.marks.iter().find(|m| (m.0, m.1) == (place.chapter, place.offset)).map(|m| m.2.as_str())
    }
}

/// The first words of a place in a book.
pub fn beginning(texts: &Texts, place: Place) -> String {
    texts.chapter(place.chapter).map(|chapter| letters::beginning(&chapter.text, &chapter.title, place.offset)).unwrap_or_default()
}

/// A guess for a book that is not counted yet: Russian prose has a word in between six and seven characters, with the space.
pub fn guess(chars: usize) -> usize {
    (chars as f32 / 6.5).round() as usize
}
