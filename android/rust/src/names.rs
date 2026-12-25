//! Names that stand where a book has none of its own: "Chapter 5" of a file without a title, the pages before the first chapter, an author that
//! nobody has written. The core makes them in Russian and keeps them with the book; the app says them in the language of its reader.
use orbit_core::{books::NO_AUTHOR, shelf::Entry};
use std::{collections::BTreeSet, sync::RwLock};

/// What stands before the first chapter that the contents name: a title page, a page of the publisher.
pub const FRONT: &str = "Начало";

#[derive(Clone, uniffi::Record)]
pub struct Names {
    /// With "{n}" for the number, as the next one.
    pub chapter: String,
    pub part: String,
    pub notes: String,
    pub comments: String,
    /// The whole of a plain text without chapters.
    pub text: String,
    /// What stands before the first chapter.
    pub beginning: String,
    pub no_author: String,
    /// Favourite books that have no group of their own among the favourites.
    pub favorites: String,
    /// A book that was read on another device, and of which no more is known.
    pub elsewhere: String,
}

/// There is one app, and it speaks one language at a time.
static NAMES: RwLock<Option<Names>> = RwLock::new(None);

/// From now on the names that no book has written are said like this.
#[uniffi::export]
pub fn speak(names: Names) {
    *NAMES.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(names);
}

fn or(name: impl FnOnce(&Names) -> String, before: &str) -> String {
    let names = NAMES.read().unwrap_or_else(|poisoned| poisoned.into_inner());
    names.as_ref().map(name).filter(|name| !name.is_empty()).unwrap_or_else(|| before.to_owned())
}

pub fn elsewhere() -> String {
    or(|names| names.elsewhere.clone(), "Книга с другого устройства")
}

pub fn favorites() -> String {
    or(|names| names.favorites.clone(), "Избранное")
}

pub fn author(name: String) -> String {
    if name == NO_AUTHOR { or(|names| names.no_author.clone(), NO_AUTHOR) } else { name }
}

/// A title that the core has made.
pub fn title(made: &str) -> String {
    or(|names| names.title(made), made)
}

impl Names {
    fn title(&self, made: &str) -> String {
        let numbered = |before: &str, words: &str| {
            let number = made.strip_prefix(before).filter(|number| number.parse::<u32>().is_ok());
            number.map(|number| words.replace("{n}", number))
        };
        match made {
            FRONT => self.beginning.clone(),
            "Примечания" => self.notes.clone(),
            "Комментарии" => self.comments.clone(),
            "Текст книги" => self.text.clone(),
            _ => numbered("Глава ", &self.chapter).or_else(|| numbered("Часть ", &self.part)).unwrap_or_default(),
        }
    }
}

/// The titles of a book that the core has made: a book may have a "Глава 5" of its own, and that one stays as it is.
pub struct Made<'a>(BTreeSet<&'a str>);

impl<'a> Made<'a> {
    pub fn of(entry: &'a Entry) -> Self {
        let files = entry.chapters.iter().filter(|chapter| chapter.unnamed).map(|chapter| chapter.title.as_str());
        let lines = entry.toc.iter().filter(|line| line.unnamed).map(|line| line.title.as_str());
        Self(files.chain(lines).chain([FRONT]).collect())
    }

    pub fn say(&self, name: &str) -> String {
        if self.0.contains(name) { title(name) } else { name.to_owned() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_nobody_has_written_is_said_in_the_language_of_the_reader() {
        let word = |text: &str| text.to_owned();
        let names = Names {
            chapter: word("Chapter {n}"), part: word("Part {n}"), notes: word("Notes"), comments: word("Comments"), text: word("Text of the book"),
            beginning: word("Beginning"), no_author: word("No author given"), favorites: word("Favourites"), elsewhere: word("A book from another device"),
        };
        let said = ["Глава 12", "Часть 3", "Примечания", "Комментарии", "Текст книги", FRONT].map(|made| names.title(made));
        assert_eq!(said, ["Chapter 12", "Part 3", "Notes", "Comments", "Text of the book", "Beginning"]);
        // Something that this list does not know stays as the core has it.
        assert_eq!([names.title("Глава пятая"), names.title("Маяк")], ["", ""]);
        assert_eq!((title("Глава 12"), author("Лев Островский".into())), (word("Глава 12"), word("Лев Островский")));
    }
}
