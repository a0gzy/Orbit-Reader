//! What is known about a book besides its text, and what a person changes of it: names, tags, its file. And its places on other devices.
use super::{Device, keeper::Names, shelf::Book, store::CloudBook};
use crate::{
    book::Place,
    ui::{numbers::decimal, t},
};
use gpui::SharedString;
use orbit_core::{
    catalog::{Card, Edits, FileMeta, parse_index, parse_tags},
    partner::Kind,
    shelf::Entry,
};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// Where a book lies that is not on this computer's shelf yet: in the books folder, in one cloud or in both.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Away {
    /// In the books folder: nothing has to be downloaded.
    pub folder: bool,
    pub dropbox: bool,
    pub drive: bool,
}

impl Away {
    pub const FOLDER: Self = Self { folder: true, dropbox: false, drive: false };

    /// In these clouds, and not in the folder.
    pub fn of(clouds: impl IntoIterator<Item = Kind>) -> Self {
        clouds.into_iter().fold(Self::default(), Self::and)
    }

    /// The same, and in this cloud too.
    pub fn and(self, cloud: Kind) -> Self {
        match cloud {
            Kind::Dropbox => Self { dropbox: true, ..self },
            Kind::Drive => Self { drive: true, ..self },
        }
    }

    pub fn is_in(self, cloud: Kind) -> bool {
        match cloud {
            Kind::Dropbox => self.dropbox,
            Kind::Drive => self.drive,
        }
    }

    /// The clouds it lies in, Dropbox first.
    pub fn clouds(self) -> impl Iterator<Item = Kind> {
        Kind::ALL.into_iter().filter(move |cloud| self.is_in(*cloud))
    }

    /// The cloud it lies in, when there is only one.
    pub fn only(self) -> Option<Kind> {
        let mut clouds = self.clouds();
        clouds.next().filter(|_| clouds.next().is_none())
    }
}

/// The names of a book as a person types them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Words {
    pub title: String,
    pub author: String,
    pub series: String,
    /// "4", "2,5"; empty for none.
    pub number: String,
    /// Divided by commas.
    pub tags: String,
    /// The group of a favourite.
    pub category: String,
}

impl Words {
    pub(super) fn of(book: &Book, category: &str) -> Self {
        let tags: Vec<&str> = book.tags.iter().map(|tag| tag.as_ref()).collect();
        Self {
            title: book.title.to_string(),
            author: book.author.to_string(),
            series: book.series.as_ref().map(SharedString::to_string).unwrap_or_default(),
            number: book.number.map(|number| decimal(number).to_string()).unwrap_or_default(),
            tags: tags.join(", "),
            category: category.to_owned(),
        }
    }

    /// The number in the series, None for an empty field; a sentence when it is none.
    pub(super) fn number(&self) -> Result<Option<f32>, SharedString> {
        match self.number.trim() {
            "" => Ok(None),
            text => parse_index(text).map(Some).ok_or_else(|| t("model.words.number")),
        }
    }

    /// What is another name in these than in the old ones.
    pub(super) fn changed(&self, old: &Self, number: Option<f32>) -> Names {
        let other = |new: &str, old: &str| (new.trim() != old.trim()).then(|| new.trim().to_owned());
        Names {
            title: other(&self.title, &old.title),
            author: other(&self.author, &old.author),
            series: other(&self.series, &old.series),
            number: other(&self.number, &old.number).map(|_| number),
            tags: Some(parse_tags(&self.tags)).filter(|tags| *tags != parse_tags(&old.tags)),
            category: other(&self.category, &old.category),
        }
    }
}

/// What the file says about a book and what somebody has written over it. A field that somebody has set wins.
#[derive(Clone, Debug, Default)]
pub(super) struct Facts {
    pub title: String,
    pub author: String,
    pub meta: FileMeta,
    pub description: String,
    pub edits: Edits,
    /// The text of the book, `Entry::text_revision`; empty for one that is not here.
    pub revision: String,
    /// By this Dropbox knows its contents.
    pub hash: Option<String>,
    pub digest: Option<String>,
    pub editions: Vec<String>,
    /// None for a book that is not here.
    pub file: Option<FileFacts>,
}

impl Facts {
    pub fn of(folder: &Path, entry: &Entry) -> Self {
        Self {
            title: entry.title.trim().to_owned(),
            author: entry.author.trim().to_owned(),
            meta: entry.meta.clone().unwrap_or_default(),
            description: entry.description.clone(),
            edits: entry.edits.clone(),
            revision: entry.text_revision.clone(),
            hash: entry.dropbox_hash.clone(),
            digest: Some(entry.file_id().into()),
            editions: entry.editions.clone(),
            file: Some(FileFacts::of(folder, entry)),
        }
    }

    pub fn of_away(book: &CloudBook) -> Self {
        let mut edits = book.edits.clone().unwrap_or_default();
        edits.favorite |= book.favorite;
        edits.rating = edits.rating.max(book.stars);
        Self {
            title: book.title.trim().to_owned(),
            author: book.author.trim().to_owned(),
            meta: FileMeta { series: book.series.clone(), series_index: book.number, tags: Vec::new() },
            description: book.description.clone(),
            edits,
            revision: String::new(),
            hash: book.hash.clone(),
            digest: book.id.clone(),
            editions: Vec::new(),
            file: None,
        }
    }

    /// Changes what somebody has written; what the file says too is not kept.
    pub fn write(&mut self, change: impl FnOnce(&mut Edits)) {
        change(&mut self.edits);
        self.edits = std::mem::take(&mut self.edits).normalized(&self.title, &self.author, &self.meta, &self.description);
    }

    /// The names as they are shown.
    pub fn card(&self) -> Card {
        Card::new("", &self.title, &self.author, "", &self.meta, &self.edits)
    }

    /// The same without what somebody has written.
    pub fn in_file(&self) -> Card {
        Card::new("", &self.title, &self.author, "", &self.meta, &Edits::default())
    }
}

/// Names that the shelf has already, each once and in the order of the alphabet: suggestions for somebody who types.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Known {
    pub series: Vec<SharedString>,
    pub tags: Vec<SharedString>,
    pub categories: Vec<SharedString>,
    pub authors: Vec<SharedString>,
}

impl Known {
    pub(super) fn of<'a>(books: impl Iterator<Item = &'a Book> + Clone, categories: impl Iterator<Item = &'a String>) -> Self {
        fn list<T: Into<SharedString>>(names: impl Iterator<Item = T>) -> Vec<SharedString> {
            let names: BTreeSet<SharedString> = names.map(Into::into).filter(|name| !name.trim().is_empty()).collect();
            names.into_iter().collect()
        }
        Self {
            series: list(books.clone().filter_map(|book| book.series.clone())),
            tags: list(books.clone().flat_map(|book| book.tags.iter().cloned())),
            categories: list(categories.cloned()),
            authors: list(books.map(|book| book.author.clone())),
        }
    }
}

/// The file of a book that is here.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileFacts {
    /// Where it lies, or where it came from.
    pub path: PathBuf,
    /// Its name as it was added.
    pub name: SharedString,
    /// "EPUB"
    pub format: SharedString,
    pub bytes: u64,
    /// Seconds since 1970.
    pub added: u64,
    /// It is nowhere: a book of the old program whose file was gone. It can be read, but not sent or read anew until its file is added again.
    pub missing: bool,
}

impl FileFacts {
    /// Where the reader keeps the file himself, and where its copy in the library is.
    pub(super) fn places(folder: &Path, entry: &Entry) -> Vec<PathBuf> {
        let copy = folder.join("books").join(&entry.id).join("source");
        entry.original.iter().map(PathBuf::from).chain([copy]).collect()
    }

    /// As the library knows it. Whether it is really there is looked for in the background, see `Desk::files`.
    fn of(folder: &Path, entry: &Entry) -> Self {
        Self {
            path: Self::places(folder, entry).swap_remove(0),
            name: entry.filename.clone().unwrap_or_default().into(),
            format: entry.format.clone().into(),
            bytes: entry.size,
            added: entry.added_at,
            missing: false,
        }
    }
}

/// A place of this book on another device, newer than the one here: the reader has not said yes or no.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Elsewhere {
    pub place: Place,
    /// Part of the book before it, 0 to 1.
    pub share: f32,
    pub from: Device,
    /// Seconds since 1970.
    pub at: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_in_a_series_is_a_number_or_nothing() {
        let number = |text: &str| Words { number: text.into(), ..Words::default() }.number();
        assert_eq!((number(" "), number("4"), number("2,5")), (Ok(None), Ok(Some(4.)), Ok(Some(2.5))));
        assert!(number("four").is_err());
    }

    #[test]
    fn known_names_stand_there_once() {
        let book = |author: &str, tags: &[&str]| Book {
            author: author.to_owned().into(),
            tags: tags.iter().map(|tag| tag.to_string().into()).collect(),
            ..Book::default()
        };
        let known = Known::of([book("B", &["sea", "hill"]), book("A", &["sea"]), book("", &[])].iter(), [].iter());
        assert_eq!((known.authors, known.tags), (vec!["A".into(), "B".into()], vec!["hill".into(), "sea".into()]));
    }
}
