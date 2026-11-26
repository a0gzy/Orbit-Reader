//! What the Android app sees of the core. Kotlin never parses books or merges
//! progress itself; it calls these functions through UniFFI.
//!
//! All offsets are in characters (Unicode scalar values) of the chapter text,
//! the unit shared with the Windows app. Kotlin strings count UTF-16 units, so
//! the app converts at the edge (`CharOffsets` in the reader).
use orbit_core::{
    books,
    progress::Progress,
    shelf::{Entry, Shelf},
};
use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};

uniffi::setup_scaffolding!();

/// An error with a message that can be shown to the reader as is.
#[derive(Debug, uniffi::Error)]
#[uniffi(flat_error)]
pub enum OrbitError {
    Failed(String),
}

impl std::fmt::Display for OrbitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self::Failed(message) = self;
        f.write_str(message)
    }
}

impl From<String> for OrbitError {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

type Outcome<T> = Result<T, OrbitError>;

/// A book as the library screen shows it.
#[derive(uniffi::Record)]
pub struct BookCard {
    pub id: String,
    pub title: String,
    pub author: String,
    pub format: String,
    pub description: String,
    /// Absolute path of the cover image file, if the book has one.
    pub cover_path: Option<String>,
    pub chapters: u32,
    pub size: u64,
    /// Whether reading has started (a position beyond the very beginning).
    pub started: bool,
    /// Share of the book read, from 0 to 1.
    pub percent: f32,
    /// When the position last changed, seconds since the Unix epoch.
    pub updated_at: u64,
}

#[derive(uniffi::Record)]
pub struct ChapterInfo {
    pub title: String,
    /// Length of the chapter text in characters.
    pub length: u32,
    /// Characters of the book before this chapter.
    pub start: u64,
}

#[derive(uniffi::Record)]
pub struct TocItem {
    pub title: String,
    pub chapter: u32,
    pub offset: u32,
}

#[derive(uniffi::Record)]
pub struct Outline {
    pub title: String,
    pub author: String,
    pub text_revision: String,
    pub chapters: Vec<ChapterInfo>,
    pub toc: Vec<TocItem>,
    /// Characters in the whole book.
    pub length: u64,
}

#[derive(uniffi::Record)]
pub struct ImageRef {
    /// Offset of the U+FFFC placeholder in the chapter text.
    pub offset: u32,
    /// Absolute path of the image file.
    pub path: String,
    pub alt: String,
}

#[derive(uniffi::Record)]
pub struct ChapterContent {
    pub title: String,
    pub text: String,
    pub images: Vec<ImageRef>,
}

#[derive(uniffi::Record)]
pub struct Mark {
    pub chapter: u32,
    pub offset: u32,
}

#[derive(uniffi::Record)]
pub struct Position {
    pub chapter: u32,
    pub offset: u32,
    pub percent: f32,
    pub updated_at: u64,
    /// Device that read to this position last.
    pub device: String,
    /// Whether that device is this one.
    pub own: bool,
    pub bookmarks: Vec<Mark>,
}

/// The library of this device: books, positions, bookmarks and statistics,
/// stored under one folder of the app.
#[derive(uniffi::Object)]
pub struct OrbitLibrary {
    shelf: Mutex<Shelf>,
}

impl OrbitLibrary {
    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        // A panic in another call must not make the library unusable.
        self.shelf.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn card(shelf: &Shelf, entry: &Entry) -> BookCard {
    let progress = shelf.progress(&entry.id);
    BookCard {
        id: entry.id.clone(),
        title: entry.title.clone(),
        author: entry.author.clone(),
        format: entry.format.clone(),
        description: entry.description.clone(),
        cover_path: entry
            .cover
            .as_ref()
            .map(|file| shelf.image_path(&entry.id, file).to_string_lossy().into_owned()),
        chapters: entry.chapters.len() as u32,
        size: entry.size,
        started: progress.is_some_and(|p| p.chapter != 0 || p.offset != 0),
        percent: progress.map_or(0., |p| p.percent),
        updated_at: progress.map_or(0, |p| p.updated_at),
    }
}

fn position(shelf: &Shelf, progress: &Progress) -> Position {
    Position {
        chapter: progress.chapter as u32,
        offset: progress.offset as u32,
        percent: progress.percent,
        updated_at: progress.updated_at,
        own: progress.device == shelf.device(),
        device: progress.device.clone(),
        bookmarks: progress
            .bookmarks
            .iter()
            .map(|&(chapter, offset)| Mark {
                chapter: chapter as u32,
                offset: offset as u32,
            })
            .collect(),
    }
}

#[uniffi::export]
impl OrbitLibrary {
    /// Opens the library kept in `dir`, creating it on the first start.
    #[uniffi::constructor]
    pub fn open(dir: String) -> Outcome<Arc<Self>> {
        Ok(Arc::new(Self {
            shelf: Mutex::new(Shelf::open(Path::new(&dir), "android")?),
        }))
    }

    /// Identifier of this device in the reading statistics.
    pub fn device(&self) -> String {
        self.shelf().device().to_owned()
    }

    /// Books, the most recently read first.
    pub fn books(&self) -> Vec<BookCard> {
        let shelf = self.shelf();
        shelf.books().into_iter().map(|entry| card(&shelf, entry)).collect()
    }

    /// The book that was open last, if it is still in the library.
    pub fn last_book(&self) -> Option<String> {
        self.shelf().last_book().map(str::to_owned)
    }

    /// Parses a book file (EPUB, FB2, TXT) and adds it to the library.
    pub fn add_book(&self, filename: String, bytes: Vec<u8>) -> Outcome<BookCard> {
        let mut shelf = self.shelf();
        let entry = shelf.add(&filename, &bytes)?;
        Ok(card(&shelf, &entry))
    }

    pub fn remove_book(&self, id: String) -> Outcome<()> {
        Ok(self.shelf().remove(&id)?)
    }

    /// Chapters and table of contents of a book.
    pub fn outline(&self, id: String) -> Outcome<Outline> {
        let shelf = self.shelf();
        let entry = shelf.book(&id)?;
        let starts = entry.starts();
        Ok(Outline {
            title: entry.title.clone(),
            author: entry.author.clone(),
            text_revision: entry.text_revision.clone(),
            chapters: entry
                .chapters
                .iter()
                .zip(&starts)
                .map(|(chapter, start)| ChapterInfo {
                    title: chapter.title.clone(),
                    length: chapter.length as u32,
                    start: *start as u64,
                })
                .collect(),
            toc: entry
                .toc
                .iter()
                .map(|item| TocItem {
                    title: item.title.clone(),
                    chapter: item.chapter as u32,
                    offset: item.offset as u32,
                })
                .collect(),
            length: starts.last().copied().unwrap_or(0) as u64,
        })
    }

    /// Text and illustrations of one chapter.
    pub fn chapter(&self, id: String, index: u32) -> Outcome<ChapterContent> {
        let shelf = self.shelf();
        let chapter = shelf.chapter(&id, index as usize)?;
        Ok(ChapterContent {
            title: chapter.title,
            text: chapter.text,
            images: chapter
                .images
                .into_iter()
                .map(|image| ImageRef {
                    offset: image.offset as u32,
                    path: shelf.image_path(&id, &image.file).to_string_lossy().into_owned(),
                    alt: image.alt,
                })
                .collect(),
        })
    }

    /// Marks the book as the one being read and returns where to open it.
    pub fn open_book(&self, id: String) -> Outcome<Position> {
        let mut shelf = self.shelf();
        let progress = shelf.opened(&id)?;
        Ok(position(&shelf, &progress))
    }

    /// Saves the page the reader is on.
    pub fn set_position(&self, id: String, chapter: u32, offset: u32) -> Outcome<Position> {
        let mut shelf = self.shelf();
        let progress = shelf.set_position(&id, chapter as usize, offset as usize)?;
        Ok(position(&shelf, &progress))
    }

    /// Adds a bookmark at the position or removes the one that is there;
    /// returns whether the position is bookmarked now.
    pub fn toggle_bookmark(&self, id: String, chapter: u32, offset: u32) -> Outcome<bool> {
        Ok(self.shelf().toggle_bookmark(&id, chapter as usize, offset as usize)?)
    }

    /// Adds reading time and words to the statistics of this device.
    pub fn add_reading(&self, id: String, seconds: f64, words: u32) -> Outcome<()> {
        Ok(self.shelf().add_reading(&id, seconds, words as usize)?)
    }
}

/// Version of the text extraction; positions are comparable between devices
/// only when it matches.
#[uniffi::export]
pub fn parser_version() -> u32 {
    books::PARSER
}

/// A small built-in EPUB, used for checks of the build.
#[uniffi::export]
pub fn sample_book() -> Vec<u8> {
    books::golden::epub()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_works_through_the_interface() {
        let dir = format!("target/test-fixtures/ffi-{:x}", rand_suffix());
        let library = OrbitLibrary::open(dir.clone()).unwrap();
        assert!(library.books().is_empty());
        let card = library.add_book("sample.epub".into(), sample_book()).unwrap();
        assert_eq!((card.title.as_str(), card.chapters, card.started), ("Golden EPUB", 4, false));
        let outline = library.outline(card.id.clone()).unwrap();
        assert_eq!(outline.chapters[1].title, "Глава первая");
        assert_eq!(outline.chapters[1].start, outline.chapters[0].length as u64);
        assert_eq!(outline.toc.len(), 5);
        let chapter = library.chapter(card.id.clone(), 1).unwrap();
        assert!(chapter.text.starts_with("Глава первая"));
        assert!(Path::new(&chapter.images[0].path).is_file());
        assert_eq!(library.open_book(card.id.clone()).unwrap().offset, 0);
        let saved = library.set_position(card.id.clone(), 1, 40).unwrap();
        assert!(saved.own && saved.percent > 0.);
        assert!(library.toggle_bookmark(card.id.clone(), 1, 40).unwrap());

        // A restart of the app sees the same state.
        let library = OrbitLibrary::open(dir).unwrap();
        assert_eq!(library.last_book(), Some(card.id.clone()));
        let reopened = library.open_book(card.id.clone()).unwrap();
        assert_eq!((reopened.chapter, reopened.offset, reopened.bookmarks.len()), (1, 40, 1));
        assert!(library.books()[0].started);
        assert!(library.add_book("sample.pdf".into(), vec![1, 2, 3]).is_err());
        library.remove_book(card.id).unwrap();
        assert!(library.books().is_empty());
    }

    fn rand_suffix() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    }
}
