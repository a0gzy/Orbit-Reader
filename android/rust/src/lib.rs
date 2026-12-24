//! What the Android app sees of the core. Kotlin never parses books or merges
//! progress itself; it calls these functions through UniFFI.
//!
//! All offsets are in characters (Unicode scalar values) of the chapter text,
//! the unit shared with the Windows app. Kotlin strings count UTF-16 units, so
//! the app converts at the edge (`CharOffsets` in the reader).
use orbit_core::{
    books, catalog, cloud, dropbox,
    history::{self, History},
    sample,
    statistics::{self, ByBook, Counters},
    progress::Progress,
    shelf::{Entry, Shelf},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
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
    /// Series with the reader's edits applied.
    pub series: Option<String>,
    pub series_index: Option<f32>,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub category: String,
    pub rating: u8,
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

/// An illustration of the book, in the order the text shows them.
#[derive(uniffi::Record)]
pub struct BookImage {
    pub chapter: u32,
    /// Offset of the picture in the chapter text, in characters.
    pub offset: u32,
    pub path: String,
    pub alt: String,
}

fn place(mark: &Mark) -> (usize, usize) {
    (mark.chapter as usize, mark.offset as usize)
}

/// A bookmark as the list of bookmarks shows it.
#[derive(uniffi::Record)]
pub struct BookmarkInfo {
    pub chapter: u32,
    pub offset: u32,
    /// Title of the contents entry the bookmark lies in.
    pub section: String,
    /// The beginning of the marked text, on one line.
    pub snippet: String,
    pub percent: f32,
}

/// What the reader needs to tell how long reading will take.
#[derive(uniffi::Record)]
pub struct ReadingPace {
    /// Words per minute: measured on this book, else on all books, else a default.
    pub words_per_minute: i32,
    /// Words in each chapter of the book.
    pub chapter_words: Vec<u32>,
}

/// How the shelf groups books (the menu "Все книги" of Moon+).
#[derive(Clone, Copy, uniffi::Enum)]
pub enum ShelfGroup {
    All,
    Favorites,
    Series,
    Author,
    Tag,
    Rating,
    Format,
}

/// Order of books inside a group.
#[derive(Clone, Copy, uniffi::Enum)]
pub enum ShelfSort {
    Recent,
    Title,
    Author,
    Added,
    Progress,
}

#[derive(uniffi::Record)]
pub struct ShelfView {
    pub group: ShelfGroup,
    pub sort: ShelfSort,
    pub unread: bool,
    pub reading: bool,
    pub finished: bool,
    pub query: String,
}

/// One group of the shelf; `title` is empty when the shelf is not grouped.
#[derive(uniffi::Record)]
pub struct ShelfSection {
    pub title: String,
    pub books: Vec<BookCard>,
}

/// The information dialog of a book: what the file says and what the reader
/// changed, as separate values so the dialog can show both.
#[derive(uniffi::Record)]
pub struct BookInfo {
    pub card: BookCard,
    pub file_title: String,
    pub file_author: String,
    pub file_series: Option<String>,
    pub file_series_index: Option<f32>,
    pub filename: String,
    pub added_at: u64,
    pub reading_seconds: f64,
    pub words_read: u64,
}

/// What the information dialog saves. Blank title or author means "as in
/// the file"; a blank series removes the series.
#[derive(uniffi::Record)]
pub struct BookEdit {
    pub title: String,
    pub author: String,
    pub series: String,
    /// Number in the series as typed: "2", "2.5"; blank for none.
    pub series_index: String,
    /// Tags separated by commas.
    pub tags: String,
    pub favorite: bool,
    pub category: String,
    pub rating: u8,
}

/// Names already used on the shelf, offered while typing.
#[derive(uniffi::Record)]
pub struct ShelfNames {
    pub series: Vec<String>,
    pub authors: Vec<String>,
    pub tags: Vec<String>,
    pub categories: Vec<String>,
}

impl From<ShelfGroup> for catalog::Group {
    fn from(group: ShelfGroup) -> Self {
        match group {
            ShelfGroup::All => Self::All,
            ShelfGroup::Favorites => Self::Favorites,
            ShelfGroup::Series => Self::Series,
            ShelfGroup::Author => Self::Author,
            ShelfGroup::Tag => Self::Tag,
            ShelfGroup::Rating => Self::Rating,
            ShelfGroup::Format => Self::Format,
        }
    }
}

impl From<ShelfSort> for catalog::Sort {
    fn from(sort: ShelfSort) -> Self {
        match sort {
            ShelfSort::Recent => Self::Recent,
            ShelfSort::Title => Self::Title,
            ShelfSort::Author => Self::Author,
            ShelfSort::Added => Self::Added,
            ShelfSort::Progress => Self::Progress,
        }
    }
}

/// The library of this device: books, positions, bookmarks and statistics,
/// stored under one folder of the app.
#[derive(uniffi::Object)]
pub struct OrbitLibrary {
    shelf: Mutex<Shelf>,
    /// Words per chapter by book id, with the text revision they were counted on.
    words: Mutex<HashMap<String, (String, Vec<u32>)>>,
    /// Folder of the library; covers of books in Dropbox are kept under it.
    dir: std::path::PathBuf,
    /// An open Dropbox session and who it is for. It renews its access itself.
    dropbox: Mutex<Option<(String, Arc<dropbox::Dropbox>)>>,
}

/// From this share on a book counts as read: the last pages are often notes.
const FINISHED: f32 = 0.995;

impl OrbitLibrary {
    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        // A panic in another call must not make the library unusable.
        self.shelf.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Words of every chapter of a book, counted once for each text of it.
    fn chapter_words(&self, shelf: &Shelf, entry: &Entry) -> Vec<u32> {
        let mut cache = self.words.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((revision, counts)) = cache.get(&entry.id) {
            if *revision == entry.text_revision {
                return counts.clone();
            }
        }
        let counts: Vec<u32> = (0..entry.chapters.len())
            .map(|index| shelf.chapter(&entry.id, index).map_or(0, |c| statistics::words(&c.text) as u32))
            .collect();
        cache.insert(entry.id.clone(), (entry.text_revision.clone(), counts.clone()));
        counts
    }
}

/// Everything read of a book, all devices together.
fn sum(devices: &BTreeMap<String, Counters>) -> Counters {
    let mut total = Counters::default();
    for device in devices.values() {
        total.add(*device);
    }
    total
}

/// Words per minute by the rule of Moon+: this book after ten minutes of
/// reading, else all books (also those read only elsewhere), else 220.
fn pace(totals: &ByBook, id: &str) -> i32 {
    let book = totals.get(id).map(sum).unwrap_or_default();
    let mut all = Counters::default();
    for devices in totals.values() {
        all.add(sum(devices));
    }
    statistics::reading_speed(book.seconds, book.words, all.seconds, all.words, false).words_per_minute
}

/// How a report shows a book, which need not be on this shelf.
#[derive(Default)]
struct Shown {
    title: String,
    author: String,
    /// Empty when there is none.
    series: String,
    number: String,
    cover_path: Option<String>,
    percent: f32,
    on_shelf: bool,
}

/// The number of a book in its series as the reports show it.
fn number_text(index: Option<f32>) -> String {
    index.map(catalog::index_text).unwrap_or_default()
}

fn shown(shelf: &Shelf, id: &str) -> Shown {
    if let Ok(entry) = shelf.book(id) {
        let card = card(shelf, entry);
        return Shown {
            title: card.title,
            author: card.author,
            series: card.series.unwrap_or_default(),
            number: number_text(card.series_index),
            cover_path: card.cover_path,
            percent: card.percent,
            on_shelf: !entry.hidden,
        };
    }
    let record = shelf.last_record(id);
    let edits = shelf.foreign_edits(id);
    // Of a book that is not here only a series set by hand is known.
    let series = edits.and_then(|e| e.series.clone()).unwrap_or_default();
    Shown {
        title: edits
            .and_then(|e| e.title.clone())
            .or_else(|| record.map(|p| p.title.clone()))
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| "Книга с другого устройства".into()),
        author: edits.and_then(|e| e.author.clone()).unwrap_or_default(),
        number: number_text(edits.and_then(|e| e.series_index).filter(|_| !series.is_empty())),
        series,
        cover_path: None,
        percent: record.map_or(0., |p| p.percent),
        on_shelf: false,
    }
}

fn card(shelf: &Shelf, entry: &Entry) -> BookCard {
    let progress = shelf.progress(&entry.id);
    let shown = catalog::Card::new(
        &entry.id,
        &entry.title,
        &entry.author,
        &entry.format,
        entry.meta.as_ref().unwrap_or(&catalog::FileMeta::default()),
        &entry.edits,
    );
    BookCard {
        id: entry.id.clone(),
        title: shown.title,
        author: shown.author,
        format: entry.format.clone(),
        series: shown.series,
        series_index: shown.series_index,
        tags: shown.tags,
        favorite: shown.favorite,
        category: shown.category,
        rating: shown.rating,
        description: entry.edits.description.clone().unwrap_or_else(|| entry.description.clone()),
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
    /// `installation` is a mark of this installation of the app that no backup
    /// carries to another device, or empty when there is none; `installed_at` is
    /// the time of the first installation here in Unix seconds, 0 if unknown.
    #[uniffi::constructor]
    pub fn open(dir: String, installation: String, installed_at: u64) -> Outcome<Arc<Self>> {
        Ok(Arc::new(Self {
            shelf: Mutex::new({
                let mut shelf = Shelf::open(Path::new(&dir), "android")?;
                shelf.settle(&installation, installed_at)?;
                // Books added before series and tags were read get them once.
                shelf.fill_meta();
                shelf
            }),
            words: Mutex::new(HashMap::new()),
            dir: Path::new(&dir).to_path_buf(),
            dropbox: Mutex::new(None),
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

    /// Deletes a book from the device (files and all; the position stays).
    pub fn remove_book(&self, id: String) -> Outcome<()> {
        Ok(self.shelf().remove(&id)?)
    }

    /// Takes a book off the shelf but keeps it on the device.
    pub fn hide_book(&self, id: String) -> Outcome<()> {
        Ok(self.shelf().hide(&id)?)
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

    /// Saves the page the reader is on, turned from `from`; None, and nothing
    /// written, when a newer place came from another device in the meantime.
    /// `sure` is false while the other devices are still being asked: the page
    /// then gives way to anything read elsewhere since the place before it.
    pub fn move_position(&self, id: String, from: Mark, to: Mark, sure: bool) -> Outcome<Option<Position>> {
        let mut shelf = self.shelf();
        let progress = shelf.move_position(&id, place(&from), place(&to), sure)?;
        Ok(progress.map(|progress| position(&shelf, &progress)))
    }

    /// Nobody has read on elsewhere: the page saved without being sure is read
    /// now. None when a newer place came from another device after all.
    pub fn confirm_position(&self, id: String, at: Mark) -> Outcome<Option<Position>> {
        let mut shelf = self.shelf();
        let progress = shelf.confirm_position(&id, place(&at))?;
        Ok(progress.map(|progress| position(&shelf, &progress)))
    }

    /// Adds a bookmark at the position or removes the one that is there;
    /// returns whether the position is bookmarked now.
    pub fn toggle_bookmark(&self, id: String, chapter: u32, offset: u32) -> Outcome<bool> {
        Ok(self.shelf().toggle_bookmark(&id, chapter as usize, offset as usize)?)
    }

    /// Adds reading time and words to the statistics of this device. `hour` is
    /// the local hour of the moment, yyyymmddhh.
    pub fn add_reading(&self, id: String, seconds: f64, words: u32, hour: u32) -> Outcome<()> {
        Ok(self.shelf().add_reading(&id, seconds, words as usize, hour)?)
    }

    /// Every illustration of the book in reading order: by chapter, then by
    /// place in the chapter (not by file name). A picture used several times
    /// is listed at its first place only.
    pub fn images(&self, id: String) -> Outcome<Vec<BookImage>> {
        let shelf = self.shelf();
        let count = shelf.book(&id)?.chapters.len();
        let mut seen = std::collections::HashSet::new();
        let mut found = Vec::new();
        for index in 0..count {
            let mut images = shelf.chapter(&id, index)?.images;
            images.sort_by_key(|image| image.offset);
            for image in images {
                if seen.insert(image.file.clone()) {
                    found.push(BookImage {
                        chapter: index as u32,
                        offset: image.offset as u32,
                        path: shelf.image_path(&id, &image.file).to_string_lossy().into_owned(),
                        alt: image.alt,
                    });
                }
            }
        }
        Ok(found)
    }

    /// Bookmarks of the book in reading order, with where they are and how
    /// the marked text begins.
    pub fn bookmarks(&self, id: String) -> Outcome<Vec<BookmarkInfo>> {
        let shelf = self.shelf();
        let entry = shelf.book(&id)?;
        let mut marks = shelf.progress(&id).map(|p| p.bookmarks.clone()).unwrap_or_default();
        marks.sort_unstable();
        let mut text: Option<(usize, String)> = None;
        let mut list = Vec::with_capacity(marks.len());
        for (chapter, offset) in marks {
            if text.as_ref().map(|(index, _)| *index) != Some(chapter) {
                let loaded = shelf.chapter(&id, chapter).map(|c| c.text).unwrap_or_default();
                text = Some((chapter, loaded));
            }
            let chapter_text = text.as_ref().map(|(_, t)| t.as_str()).unwrap_or("");
            list.push(BookmarkInfo {
                chapter: chapter as u32,
                offset: offset as u32,
                section: section_title(entry, chapter, offset),
                snippet: snippet(chapter_text, offset, 160),
                percent: entry.fraction(chapter, offset),
            });
        }
        Ok(list)
    }

    /// Reading speed and the size of every chapter in words, for the time
    /// left in the chapter and in the book. Speed follows the rule of Moon+:
    /// this book after ten minutes of reading, else all books, else 220.
    pub fn reading_pace(&self, id: String) -> Outcome<ReadingPace> {
        let shelf = self.shelf();
        let entry = shelf.book(&id)?;
        Ok(ReadingPace {
            words_per_minute: pace(&shelf.all_statistics(), &id),
            chapter_words: self.chapter_words(&shelf, entry),
        })
    }
}

#[uniffi::export]
impl OrbitLibrary {
    /// The shelf grouped, filtered and sorted as the view asks.
    pub fn arrange_shelf(&self, view: ShelfView) -> Vec<ShelfSection> {
        let shelf = self.shelf();
        let view = catalog::View {
            group: view.group.into(),
            sort: view.sort.into(),
            unread: view.unread,
            reading: view.reading,
            finished: view.finished,
            query: view.query,
        };
        catalog::arrange(&shelf.cards(), &view)
            .into_iter()
            .map(|section| ShelfSection {
                title: section.title,
                books: section
                    .ids
                    .iter()
                    .filter_map(|id| shelf.book(id).ok())
                    .map(|entry| card(&shelf, entry))
                    .collect(),
            })
            .collect()
    }

    /// Everything the information dialog of a book shows.
    pub fn book_info(&self, id: String) -> Outcome<BookInfo> {
        let shelf = self.shelf();
        let entry = shelf.book(&id)?;
        let meta = entry.meta.clone().unwrap_or_default();
        let stats = sum(&shelf.statistics(&id));
        Ok(BookInfo {
            card: card(&shelf, entry),
            file_title: entry.title.clone(),
            file_author: entry.author.clone(),
            file_series: meta.series,
            file_series_index: meta.series_index,
            filename: entry.filename.clone().unwrap_or_default(),
            added_at: entry.added_at,
            reading_seconds: stats.seconds,
            words_read: stats.words as u64,
        })
    }

    /// Saves the information dialog of a book.
    pub fn edit_book(&self, id: String, edit: BookEdit) -> Outcome<BookCard> {
        let mut shelf = self.shelf();
        let index = edit.series_index.trim();
        let series_index = if index.is_empty() {
            None
        } else {
            Some(catalog::parse_index(index).ok_or_else(|| "Номер в серии — это число, например 2 или 2,5".to_string())?)
        };
        let edits = catalog::Edits {
            title: Some(edit.title),
            author: Some(edit.author),
            series: Some(edit.series),
            series_index,
            tags: Some(catalog::parse_tags(&edit.tags)),
            favorite: edit.favorite,
            category: edit.category,
            rating: edit.rating,
            description: shelf.book(&id)?.edits.description.clone(),
            updated_at: 0,
        };
        shelf.set_edits(&id, edits)?;
        Ok(card(&shelf, shelf.book(&id)?))
    }

    /// Series, authors, tags and favourite categories used on the shelf.
    pub fn shelf_names(&self) -> ShelfNames {
        let cards = self.shelf().cards();
        let collect = |values: Vec<String>| {
            let mut list: Vec<String> = values.into_iter().filter(|v| !v.trim().is_empty()).collect();
            list.sort_by(|a, b| catalog::natural(a, b));
            list.dedup();
            list
        };
        ShelfNames {
            series: collect(cards.iter().filter_map(|c| c.series.clone()).collect()),
            authors: collect(cards.iter().map(|c| c.author.clone()).collect()),
            tags: collect(cards.iter().flat_map(|c| c.tags.clone()).collect()),
            categories: collect(cards.iter().map(|c| c.category.clone()).collect()),
        }
    }
}

/// Where the books are in Dropbox. The refresh token is not part of it: the
/// app keeps the token in the Android Keystore and passes it with each call.
#[derive(uniffi::Record)]
pub struct CloudConfig {
    pub app_key: String,
    pub root: String,
    /// A local stand-in for Dropbox (`http://127.0.0.1:…`), for checks.
    pub test_server: Option<String>,
    /// Exchange positions with Moon+ Reader through its .po files.
    pub moon: bool,
}

impl CloudConfig {
    fn core(&self) -> dropbox::Config {
        dropbox::Config {
            app_key: self.app_key.trim().to_owned(),
            root: self.root.trim().to_owned(),
            enabled: true,
            test_server: self.test_server.clone().filter(|s| !s.trim().is_empty()),
            moon: self.moon,
        }
    }
}

#[derive(uniffi::Record)]
pub struct LoginStart {
    /// The page where the reader allows access and gets a code.
    pub url: String,
    /// Secret of this attempt, for `dropbox_finish_login`.
    pub verifier: String,
}

/// A book file in the Dropbox folder.
#[derive(uniffi::Record)]
pub struct RemoteBook {
    pub name: String,
    pub size: u64,
    pub rev: String,
    pub content_hash: Option<String>,
    pub server_modified: String,
    /// The book on this shelf made from exactly this file, if any.
    pub book_id: Option<String>,
}

impl RemoteBook {
    fn file(&self) -> dropbox::File {
        dropbox::File {
            name: self.name.clone(),
            path_display: String::new(),
            size: self.size,
            rev: self.rev.clone(),
            server_modified: self.server_modified.clone(),
            content_hash: self.content_hash.clone(),
        }
    }
}

/// Title, author, series and cover of a book in Dropbox.
#[derive(uniffi::Record)]
pub struct RemotePeek {
    pub title: String,
    pub author: String,
    pub series: Option<String>,
    pub series_index: Option<f32>,
    pub cover_path: Option<String>,
}

impl From<cloud::Peek> for RemotePeek {
    fn from(peek: cloud::Peek) -> Self {
        Self {
            title: peek.title,
            author: peek.author,
            series: peek.series,
            series_index: peek.series_index,
            cover_path: peek.cover.map(|p| p.to_string_lossy().into_owned()),
        }
    }
}

/// Where this device was in a book before another position replaced it.
#[derive(uniffi::Record)]
pub struct PlaceLeft {
    pub book_id: String,
    pub chapter: u32,
    pub offset: u32,
    pub percent: f32,
}

#[derive(uniffi::Record)]
pub struct SyncReport {
    /// Messages for the reader, one line each.
    pub log: Vec<String>,
    /// Books whose position was replaced by another device or Moon+ Reader.
    pub moved: Vec<String>,
    /// The places this device was at before, for "stay here".
    pub replaced: Vec<PlaceLeft>,
    /// Everything that had to reach Dropbox got there.
    pub complete: bool,
}

/// Opens the sign-in page of Dropbox (code flow, no redirect needed).
#[uniffi::export]
pub fn dropbox_begin_login(config: CloudConfig) -> Outcome<LoginStart> {
    let login = dropbox::begin_login_with(&config.core())?;
    Ok(LoginStart {
        url: login.url,
        verifier: login.verifier,
    })
}

/// What an error or a line of `SyncReport.log` contains when Dropbox no longer
/// accepts the sign-in of this device: trying again later does not help.
#[uniffi::export]
pub fn dropbox_signed_out() -> String {
    dropbox::SIGNED_OUT.to_owned()
}

/// The same for a Dropbox that cannot be reached: the next round may get through.
#[uniffi::export]
pub fn dropbox_offline() -> String {
    dropbox::OFFLINE.to_owned()
}

/// Exchanges the code from the sign-in page for a refresh token.
#[uniffi::export]
pub fn dropbox_finish_login(config: CloudConfig, verifier: String, code: String) -> Outcome<String> {
    Ok(dropbox::finish_login_with(&config.core(), &verifier, &code)?)
}

impl OrbitLibrary {
    /// The Dropbox session for the configuration and token, opened once.
    fn session(&self, config: &CloudConfig, token: &str) -> Outcome<Arc<dropbox::Dropbox>> {
        let core = config.core();
        let who = books::digest(
            format!("{}\n{}\n{:?}\n{token}", core.app_key, core.root, core.test_server).as_bytes(),
        );
        let mut slot = self.dropbox.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((key, session)) = slot.as_ref() {
            if *key == who {
                return Ok(session.clone());
            }
        }
        if token.trim().is_empty() {
            return Err("Сначала войдите в Dropbox в настройках".to_string().into());
        }
        let session = Arc::new(dropbox::Dropbox::connect(&core, token)?);
        *slot = Some((who, session.clone()));
        Ok(session)
    }

    fn with_session<T>(
        &self,
        config: &CloudConfig,
        token: &str,
        call: impl FnOnce(&dropbox::Dropbox) -> Result<T, String>,
    ) -> Outcome<T> {
        Ok(call(&*self.session(config, token)?)?)
    }

    fn covers(&self) -> cloud::Covers {
        cloud::Covers::new(&self.dir.join("remote"))
    }
}

#[uniffi::export]
impl OrbitLibrary {
    /// Book files in the Dropbox folder, with the book each one is on this shelf.
    pub fn remote_books(&self, config: CloudConfig, token: String) -> Outcome<Vec<RemoteBook>> {
        let files = self.with_session(&config, &token, cloud::remote_books)?;
        let mut shelf = self.shelf();
        cloud::follow_names(&mut shelf, &files)?;
        let by_hash = shelf.by_dropbox_hash();
        Ok(files
            .into_iter()
            .map(|file| RemoteBook {
                book_id: file.content_hash.as_ref().and_then(|h| by_hash.get(h).cloned()),
                name: file.name,
                size: file.size,
                rev: file.rev,
                content_hash: file.content_hash,
                server_modified: file.server_modified,
            })
            .collect())
    }

    /// What is already known of a book in Dropbox, without the network.
    pub fn remote_known(&self, book: RemoteBook) -> Option<RemotePeek> {
        self.covers().known(&book.file()).map(Into::into)
    }

    /// Title, author, series and cover of a book in Dropbox; reads only the
    /// parts of the file it needs and keeps the result.
    pub fn remote_peek(&self, config: CloudConfig, token: String, book: RemoteBook) -> Outcome<RemotePeek> {
        let covers = self.covers();
        let file = book.file();
        Ok(self
            .with_session(&config, &token, |client| covers.fetch(client, &file))?
            .into())
    }

    /// Downloads a book from Dropbox onto the shelf.
    pub fn download_remote(&self, config: CloudConfig, token: String, book: RemoteBook) -> Outcome<BookCard> {
        let file = book.file();
        let entry = self.with_session(&config, &token, |client| cloud::download(&self.shelf, client, &file))?;
        let shelf = self.shelf();
        Ok(card(&shelf, &entry))
    }

    /// Text of a file of the app (such as "orbit-settings-v1.json") in the
    /// Dropbox folder, or None when it is not there.
    pub fn read_cloud_file(&self, config: CloudConfig, token: String, name: String) -> Outcome<Option<String>> {
        let bytes = self.with_session(&config, &token, |client| client.read_app_file(&name))?;
        match bytes {
            None => Ok(None),
            Some(data) => Ok(Some(String::from_utf8(data).map_err(|_| "Файл в Dropbox не в UTF-8".to_string())?)),
        }
    }

    /// Saves a file of the app in the Dropbox folder, replacing the old one.
    pub fn write_cloud_file(&self, config: CloudConfig, token: String, name: String, text: String) -> Outcome<()> {
        let bytes = text.into_bytes();
        self.with_session(&config, &token, |client| client.write_app_file(&name, bytes))
    }

    /// Saves the original file of a book in the Dropbox folder, so Moon+
    /// Reader and the other devices can open it.
    pub fn upload_to_dropbox(&self, config: CloudConfig, token: String, id: String) -> Outcome<String> {
        self.with_session(&config, &token, |client| cloud::upload(&self.shelf, client, &id))
    }

    /// One exchange with the other devices and Moon+ Reader. `current` is the
    /// book being read; its position is offered to Moon+ when it moved.
    pub fn sync(&self, config: CloudConfig, token: String, current: Option<String>) -> Outcome<SyncReport> {
        let round = self.with_session(&config, &token, |client| {
            Ok(cloud::sync(&self.shelf, client, current.as_deref(), config.moon))
        })?;
        let moved = round.moved;
        let replaced = round
            .replaced
            .into_iter()
            .map(|p| PlaceLeft { book_id: p.book_id, chapter: p.chapter as u32, offset: p.offset as u32, percent: p.percent })
            .collect();
        Ok(SyncReport {
            log: round.log,
            moved,
            replaced,
            complete: round.complete,
        })
    }

    /// Whether something read here has not reached Dropbox yet.
    pub fn sync_pending(&self) -> bool {
        self.shelf().dirty()
    }

    /// Reading time and words of all books, all devices together: the books on
    /// the shelf, and those taken off it or read only on another device.
    #[uniffi::method(default(sample = false))]
    pub fn reading_summary(&self, sample: bool) -> ReadingSummary {
        let shelf = self.shelf();
        if sample {
            let example = Example::new(shelf.device(), None);
            return summary(&example.totals(), example.books.iter().map(|book| book.percent));
        }
        let totals = shelf.all_statistics();
        let read = totals.iter().filter(|(_, devices)| sum(devices) != Counters::default());
        let mut books: BTreeSet<&str> = read.map(|(id, _)| id.as_str()).collect();
        books.extend(shelf.books().into_iter().map(|entry| entry.id.as_str()));
        summary(&totals, books.into_iter().map(|id| shown(&shelf, id).percent))
    }
}

/// The counters of all books together; `shares` are what is read of each book.
fn summary(totals: &ByBook, shares: impl Iterator<Item = f32>) -> ReadingSummary {
    let mut total = Counters::default();
    for devices in totals.values() {
        total.add(sum(devices));
    }
    let speed = statistics::reading_speed(0., 0, total.seconds, total.words, false);
    let (mut started, mut finished) = (0, 0);
    for percent in shares {
        started += u32::from(percent > 0.);
        finished += u32::from(percent >= FINISHED);
    }
    ReadingSummary {
        seconds: total.seconds,
        words: total.words as u64,
        words_per_minute: speed.words_per_minute,
        measured: speed.source != statistics::SpeedSource::Default,
        started,
        finished,
    }
}

#[derive(uniffi::Record)]
pub struct ReadingSummary {
    pub seconds: f64,
    pub words: u64,
    pub words_per_minute: i32,
    /// The speed is measured (more than ten minutes read), not the default.
    pub measured: bool,
    /// Books begun and read to the end.
    pub started: u32,
    pub finished: u32,
}

/// The period a report covers.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq)]
pub enum ReportSpan {
    Day,
    Week,
    Month,
    Year,
    All,
}

impl From<ReportSpan> for history::Span {
    fn from(span: ReportSpan) -> Self {
        match span {
            ReportSpan::Day => Self::Day,
            ReportSpan::Week => Self::Week,
            ReportSpan::Month => Self::Month,
            ReportSpan::Year => Self::Year,
            ReportSpan::All => Self::All,
        }
    }
}

#[derive(uniffi::Record)]
pub struct ReportQuery {
    pub span: ReportSpan,
    /// Any day inside the wanted period, yyyymmdd (ignored for `All`).
    pub date: u32,
    pub today: u32,
    /// Only this book, or everything.
    pub book_id: Option<String>,
    /// Not the reading of this reader but the invented one of the example.
    #[uniffi(default = false)]
    pub sample: bool,
}

#[derive(uniffi::Record)]
pub struct DayTotal {
    /// yyyymmdd
    pub date: u32,
    pub seconds: f64,
    pub words: u64,
}

impl From<history::Day> for DayTotal {
    fn from(day: history::Day) -> Self {
        Self {
            date: day.date,
            seconds: day.read.seconds,
            words: day.read.words as u64,
        }
    }
}

#[derive(uniffi::Record)]
pub struct ReportBar {
    /// Day: hour 0..=23. Week, Month: yyyymmdd. Year, All: yyyymm.
    pub key: u32,
    pub seconds: f64,
    pub words: u64,
    /// Seconds by device, in the order of `ReadingReport.devices`.
    pub devices: Vec<f64>,
    /// Seconds and words by book, in the order of `ReadingReport.books`.
    pub books: Vec<f64>,
    pub book_words: Vec<u64>,
}

#[derive(uniffi::Record)]
pub struct ReportDevice {
    pub device: String,
    /// Whether it is this device.
    pub own: bool,
    pub seconds: f64,
    pub words: u64,
}

#[derive(uniffi::Record)]
pub struct ReportBook {
    pub id: String,
    pub title: String,
    pub author: String,
    /// Empty when there is none, like the number in it ("2", "2.5").
    pub series: String,
    pub number: String,
    /// Absolute path of the cover; `sample:<name>` for the drawn one of a book of
    /// the example.
    pub cover_path: Option<String>,
    pub seconds: f64,
    pub words: u64,
    pub percent: f32,
    /// False for a book read elsewhere or taken off this shelf; its title then
    /// comes from the position record.
    pub on_shelf: bool,
}

/// Reading within one period.
#[derive(uniffi::Record)]
pub struct ReadingReport {
    /// First and last day of the period, yyyymmdd (`All`: the first day with
    /// reading .. today).
    pub from: u32,
    pub to: u32,
    /// Always complete and dense: 24 hours, 7 days, all days of the month, 12
    /// months; `All`: every month from the first reading to today.
    pub bars: Vec<ReportBar>,
    pub seconds: f64,
    pub words: u64,
    /// Words / minutes, 0 when less than a minute was read.
    pub words_per_minute: i32,
    /// The same length of time just before; for a period that is still going
    /// on, only its same elapsed part. 0 for `All`.
    pub previous_seconds: f64,
    pub previous_words: u64,
    /// Something was read before the period.
    pub has_earlier: bool,
    /// The period ended before today, so there is a later one to go to.
    pub has_later: bool,
    /// Days with at least a minute of reading.
    pub active_days: u32,
    /// Days of the period that have passed, today included.
    pub days: u32,
    pub best_day: Option<DayTotal>,
    /// Seconds by hour of the day (24).
    pub hours: Vec<f64>,
    /// Seconds by weekday and hour (7 * 24, Monday first).
    pub week_hours: Vec<f64>,
    /// The most read first.
    pub books: Vec<ReportBook>,
    pub devices: Vec<ReportDevice>,
    /// Counted before reading had dates; only for `All`, and included in its
    /// totals (not in the bars).
    pub undated_seconds: f64,
    pub undated_words: u64,
    /// Every day from `from` to the last one that has passed, dense.
    pub by_day: Vec<DayTotal>,
}

/// Days in a row with reading.
#[derive(uniffi::Record)]
pub struct ReadingStreak {
    /// Up to today; a today still without reading does not break the row that
    /// ended yesterday.
    pub current: u32,
    pub best: u32,
    pub today_seconds: f64,
    pub today_words: u64,
    /// The last 53 weeks, dense, from a Monday to today.
    pub days: Vec<DayTotal>,
}

/// Everything about the reading of one book.
#[derive(uniffi::Record)]
pub struct BookReport {
    pub id: String,
    pub title: String,
    pub author: String,
    /// Both empty when there is none.
    pub series: String,
    pub number: String,
    pub cover_path: Option<String>,
    pub on_shelf: bool,
    pub percent: f32,
    pub seconds: f64,
    pub words: u64,
    /// Measured on this book, 0 when less than a minute was read.
    pub words_per_minute: i32,
    /// First and last day with reading, None when nothing has a date yet.
    pub first_day: Option<u32>,
    pub last_day: Option<u32>,
    pub active_days: u32,
    /// Words of the whole book and after the current position; 0 when the text
    /// is not on this device.
    pub total_words: u64,
    pub words_left: u64,
    /// At the speed of `reading_pace`; None when unknown or finished.
    pub minutes_left: Option<u32>,
    /// The day the book ends at the pace of the last 14 days; None when
    /// unknown, finished, or over 5 years away.
    pub finish_date: Option<u32>,
    /// Every day from `first_day` to `last_day`, dense.
    pub days: Vec<DayTotal>,
    pub best_day: Option<DayTotal>,
    /// Seconds by hour of the day (24).
    pub hours: Vec<f64>,
    pub devices: Vec<ReportDevice>,
    pub undated_seconds: f64,
    pub undated_words: u64,
}

/// A chapter as the map of a book shows it.
#[derive(uniffi::Record)]
pub struct MapChapter {
    pub title: String,
    pub words: u32,
    pub bookmarks: u32,
}

/// The chapters of a book with the place of the reader.
#[derive(uniffi::Record)]
pub struct BookMap {
    pub chapters: Vec<MapChapter>,
    /// The chapter the reader is in, and the part of it that is read, 0 to 1.
    pub chapter: u32,
    pub within: f32,
    /// The speed of `reading_pace`.
    pub words_per_minute: i32,
}

/// The invented shelf of the example and its reading, made anew for every call:
/// nothing of it is kept.
struct Example {
    books: Vec<sample::Book>,
    history: History,
}

impl Example {
    /// Today is shown as it looks in the evening: at breakfast the page of the day
    /// would have nothing to show.
    const HOUR: u32 = 22;

    /// The reading up to this day; None when only the totals are wanted, which are
    /// the same on every day. The first of its three devices is this one.
    fn new(device: &str, today: Option<u32>) -> Self {
        let books = sample::library();
        let plans: Vec<sample::Plan> = books.iter().map(sample::Book::plan).collect();
        let devices = [device, "android-example", "desktop-example"];
        let history = sample::reading(&plans, devices, today.unwrap_or(20261201), Self::HOUR);
        Self { books, history }
    }

    fn book(&self, id: &str) -> Option<&sample::Book> {
        self.books.iter().find(|book| book.id == id)
    }

    /// Counters by book and device. Not for the reports: they take what the hours
    /// do not explain for reading without a date.
    fn totals(&self) -> ByBook {
        let of_device = |hours: &BTreeMap<history::Hour, history::Slot>| {
            hours.values().fold(Counters::default(), |mut total, slot| {
                total.add(Counters { seconds: slot.0, words: slot.1 });
                total
            })
        };
        self.history
            .iter()
            .map(|(id, devices)| (id.clone(), devices.iter().map(|(name, hours)| (name.clone(), of_device(hours))).collect()))
            .collect()
    }

    fn shown(&self, id: &str) -> Shown {
        self.book(id).map_or_else(Shown::default, |book| Shown {
            title: book.title.into(),
            author: book.author.into(),
            series: book.series.into(),
            number: book.number.into(),
            cover_path: Some(format!("sample:{}", book.cover)),
            percent: book.percent,
            on_shelf: true,
        })
    }

    fn map(&self, id: &str) -> Option<BookMap> {
        let book = self.book(id)?;
        let (chapter, within) = book.place();
        let chapters = book.chapters.iter().enumerate().map(|(index, chapter)| MapChapter {
            // As most files name their chapters.
            title: format!("Глава {}. {}", index + 1, chapter.title),
            words: chapter.words as u32,
            bookmarks: chapter.marks as u32,
        });
        Some(BookMap {
            chapters: chapters.collect(),
            chapter: chapter as u32,
            within,
            words_per_minute: pace(&self.totals(), id),
        })
    }
}

/// `own`: the identifier of this device.
fn report_devices(own: &str, devices: Vec<history::Share>) -> Vec<ReportDevice> {
    devices
        .into_iter()
        .map(|share| ReportDevice {
            own: share.id == own,
            device: share.id,
            seconds: share.read.seconds,
            words: share.read.words as u64,
        })
        .collect()
}

/// The report of the core with what it does not know: how the books are called and
/// which device is this one.
fn with_titles(report: history::Report, own: &str, shown: impl Fn(&str) -> Shown) -> ReadingReport {
    ReadingReport {
        from: report.from,
        to: report.to,
        bars: report
            .bars
            .into_iter()
            .map(|bar| ReportBar {
                key: bar.key,
                seconds: bar.read.seconds,
                words: bar.read.words as u64,
                devices: bar.devices,
                books: bar.books.iter().map(|read| read.seconds).collect(),
                book_words: bar.books.iter().map(|read| read.words as u64).collect(),
            })
            .collect(),
        seconds: report.total.seconds,
        words: report.total.words as u64,
        words_per_minute: history::words_per_minute(report.total),
        previous_seconds: report.previous.seconds,
        previous_words: report.previous.words as u64,
        has_earlier: report.has_earlier,
        has_later: report.has_later,
        active_days: report.active_days,
        days: report.days,
        best_day: report.best_day.map(Into::into),
        hours: report.hours,
        week_hours: report.week_hours,
        books: report
            .books
            .into_iter()
            .map(|share| {
                let shown = shown(&share.id);
                ReportBook {
                    id: share.id,
                    title: shown.title,
                    author: shown.author,
                    series: shown.series,
                    number: shown.number,
                    cover_path: shown.cover_path,
                    seconds: share.read.seconds,
                    words: share.read.words as u64,
                    percent: shown.percent,
                    on_shelf: shown.on_shelf,
                }
            })
            .collect(),
        devices: report_devices(own, report.devices),
        undated_seconds: report.undated.seconds,
        undated_words: report.undated.words as u64,
        by_day: report.by_day.into_iter().map(Into::into).collect(),
    }
}

/// What is still to be read of a book.
struct Left {
    /// Words of the whole book and after the place of the reader.
    total: u64,
    words: u64,
    /// The speed of `reading_pace`.
    words_per_minute: i32,
}

fn about_book(id: String, today: u32, read: history::BookDays, own: &str, shown: Shown, left: Left) -> BookReport {
    let minutes_left = (left.words > 0 && shown.percent < FINISHED)
        .then(|| statistics::remaining_minutes(left.words as usize, left.words_per_minute))
        .flatten()
        .map(|minutes| minutes as u32);
    BookReport {
        title: shown.title,
        author: shown.author,
        series: shown.series,
        number: shown.number,
        cover_path: shown.cover_path,
        on_shelf: shown.on_shelf,
        percent: shown.percent,
        seconds: read.total.seconds,
        words: read.total.words as u64,
        words_per_minute: history::words_per_minute(read.total),
        first_day: read.days.first().map(|day| day.date),
        last_day: read.days.last().map(|day| day.date),
        active_days: read.active_days,
        total_words: left.total,
        words_left: left.words,
        finish_date: minutes_left.and_then(|minutes| history::finish_date(&read.days, minutes, today)),
        minutes_left,
        days: read.days.into_iter().map(Into::into).collect(),
        best_day: read.best_day.map(Into::into),
        hours: read.hours,
        devices: report_devices(own, read.devices),
        undated_seconds: read.undated.seconds,
        undated_words: read.undated.words as u64,
        id,
    }
}

/// The statistics. With `sample` they are those of the example, an invented shelf
/// with a year of reading, whatever is in the library.
#[uniffi::export]
impl OrbitLibrary {
    /// Reading within a day, week, month, year or all time.
    pub fn reading_report(&self, query: ReportQuery) -> ReadingReport {
        let shelf = self.shelf();
        let ask = history::Query {
            span: query.span.into(),
            date: query.date,
            today: query.today,
            book: query.book_id.as_deref(),
        };
        if query.sample {
            let example = Example::new(shelf.device(), Some(query.today));
            let report = history::report(&example.history, &ByBook::new(), ask);
            return with_titles(report, shelf.device(), |id| example.shown(id));
        }
        let report = history::report(shelf.history(), &shelf.all_statistics(), ask);
        with_titles(report, shelf.device(), |id| shown(&shelf, id))
    }

    /// Days in a row with reading, and every day of the last year.
    #[uniffi::method(default(sample = false))]
    pub fn reading_streak(&self, today: u32, sample: bool) -> ReadingStreak {
        let shelf = self.shelf();
        let streak = if sample {
            history::streak(&Example::new(shelf.device(), Some(today)).history, today)
        } else {
            history::streak(shelf.history(), today)
        };
        ReadingStreak {
            current: streak.current,
            best: streak.best,
            today_seconds: streak.today.seconds,
            today_words: streak.today.words as u64,
            days: streak.days.into_iter().map(Into::into).collect(),
        }
    }

    /// When and how fast a book was read, and when it will end. Works for every
    /// book this device has heard of, on the shelf or not.
    #[uniffi::method(default(sample = false))]
    pub fn book_report(&self, id: String, today: u32, sample: bool) -> Outcome<BookReport> {
        let shelf = self.shelf();
        if sample {
            let example = Example::new(shelf.device(), Some(today));
            let book = example.book(&id).ok_or_else(|| "Неизвестная книга".to_string())?;
            let left = Left {
                total: book.words() as u64,
                words: (book.words() - book.words_read()) as u64,
                words_per_minute: pace(&example.totals(), &id),
            };
            let read = history::book_days(&example.history, &ByBook::new(), &id, today);
            return Ok(about_book(id, today, read, shelf.device(), example.shown(book.id), left));
        }
        let totals = shelf.all_statistics();
        let entry = shelf.book(&id);
        let heard_of = totals.contains_key(&id) || shelf.history().contains_key(&id) || shelf.last_record(&id).is_some();
        let entry = match entry {
            Ok(entry) => Some(entry),
            Err(_) if heard_of => None,
            Err(error) => return Err(error.into()),
        };
        let (total, words) = match entry {
            None => (0, 0),
            Some(entry) => {
                let words = self.chapter_words(&shelf, entry);
                let total: u64 = words.iter().map(|count| u64::from(*count)).sum();
                let left = match shelf.progress(&id) {
                    None => total,
                    Some(place) => {
                        let here = shelf
                            .chapter(&id, place.chapter)
                            .map_or(0, |c| statistics::words_after(&c.text, place.offset));
                        here as u64 + words.iter().skip(place.chapter + 1).map(|count| u64::from(*count)).sum::<u64>()
                    }
                };
                (total, left)
            }
        };
        let left = Left { total, words, words_per_minute: pace(&totals, &id) };
        let read = history::book_days(shelf.history(), &totals, &id, today);
        let shown = shown(&shelf, &id);
        Ok(about_book(id, today, read, shelf.device(), shown, left))
    }

    /// The chapters of a book with the place of the reader; None when its text is
    /// not on this device.
    #[uniffi::method(default(sample = false))]
    pub fn book_map(&self, id: String, sample: bool) -> Option<BookMap> {
        let shelf = self.shelf();
        if sample {
            return Example::new(shelf.device(), None).map(&id);
        }
        let entry = shelf.book(&id).ok()?;
        let progress = shelf.progress(&id);
        let (chapter, offset) = progress.map_or((0, 0), |place| (place.chapter, place.offset));
        let mut bookmarks = vec![0; entry.chapters.len()];
        for (chapter, _) in progress.into_iter().flat_map(|place| &place.bookmarks) {
            // A mark from another device may lie behind the end of this text.
            if let Some(count) = bookmarks.get_mut(*chapter) {
                *count += 1;
            }
        }
        let length = entry.chapters.get(chapter).map_or(0, |chapter| chapter.length);
        let words = self.chapter_words(&shelf, entry);
        Some(BookMap {
            chapters: entry
                .chapters
                .iter()
                .zip(words)
                .zip(bookmarks)
                .map(|((chapter, words), bookmarks)| MapChapter { title: chapter.title.clone(), words, bookmarks })
                .collect(),
            chapter: chapter as u32,
            within: (offset as f32 / length.max(1) as f32).min(1.),
            words_per_minute: pace(&shelf.all_statistics(), &id),
        })
    }
}

/// One place where the searched words were found.
#[derive(uniffi::Record)]
pub struct SearchHit {
    pub chapter: u32,
    pub offset: u32,
    pub section: String,
    /// The text around the place, on one line.
    pub snippet: String,
    /// Where the match is in `snippet`, in characters, and how long it is.
    pub mark_start: u32,
    pub mark_length: u32,
    pub percent: f32,
}

#[uniffi::export]
impl OrbitLibrary {
    /// Places of `query` in the book, in reading order, at most 500.
    pub fn search(&self, id: String, query: String) -> Outcome<Vec<SearchHit>> {
        const LIMIT: usize = 500;
        let shelf = self.shelf();
        let entry = shelf.book(&id)?;
        let mut hits = Vec::new();
        for index in 0..entry.chapters.len() {
            if hits.len() >= LIMIT {
                break;
            }
            let text = shelf.chapter(&id, index)?.text;
            let found = orbit_core::search::find(&text, &query, LIMIT - hits.len());
            if found.is_empty() {
                continue;
            }
            let chars: Vec<char> = text.chars().collect();
            for (offset, length) in found {
                let from = offset.saturating_sub(50);
                let to = (offset + length + 90).min(chars.len());
                let mut line = String::new();
                let mut mark = 0;
                let mut space = false;
                for (at, c) in chars[from..to].iter().enumerate() {
                    if from + at == offset {
                        mark = line.chars().count();
                    }
                    if *c == '\u{fffc}' {
                        continue;
                    }
                    if c.is_whitespace() {
                        if !space && !line.is_empty() {
                            line.push(' ');
                        }
                        space = true;
                    } else {
                        line.push(*c);
                        space = false;
                    }
                }
                let prefix = if from > 0 { "…" } else { "" };
                hits.push(SearchHit {
                    chapter: index as u32,
                    offset: offset as u32,
                    section: section_title(entry, index, offset),
                    snippet: format!("{prefix}{line}…"),
                    mark_start: (mark + prefix.chars().count()) as u32,
                    mark_length: length as u32,
                    percent: entry.fraction(index, offset),
                });
            }
        }
        Ok(hits)
    }
}

/// Title of the contents entry that holds the position.
fn section_title(entry: &Entry, chapter: usize, offset: usize) -> String {
    entry
        .toc
        .iter()
        .rfind(|t| t.chapter < chapter || (t.chapter == chapter && t.offset <= offset))
        .map(|t| t.title.clone())
        .or_else(|| entry.chapters.get(chapter).map(|c| c.title.clone()))
        .unwrap_or_default()
}

/// Up to `limit` characters of text from `offset`, on one line, without
/// picture placeholders.
fn snippet(text: &str, offset: usize, limit: usize) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in text.chars().skip(offset) {
        if c == '\u{fffc}' {
            continue;
        }
        if c.is_whitespace() {
            space = !out.is_empty();
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
        if out.chars().count() >= limit {
            out.push('…');
            break;
        }
    }
    out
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
        let dir = folder("library");
        let library = OrbitLibrary::open(dir.clone(), "mark".into(), 0).unwrap();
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
        let marks = library.bookmarks(card.id.clone()).unwrap();
        assert_eq!((marks.len(), marks[0].chapter, marks[0].offset), (1, 1, 40));
        assert!(!marks[0].snippet.is_empty() && !marks[0].snippet.contains('\n'));
        assert!(!marks[0].section.is_empty());

        // Pictures come in the order of the text, whatever their file names.
        let images = library.images(card.id.clone()).unwrap();
        assert!(!images.is_empty());
        assert!(images
            .windows(2)
            .all(|w| (w[0].chapter, w[0].offset) <= (w[1].chapter, w[1].offset)));

        let pace = library.reading_pace(card.id.clone()).unwrap();
        assert_eq!(pace.chapter_words.len(), 4);
        assert_eq!(pace.words_per_minute, 220);
        assert_eq!(
            pace.chapter_words[1] as usize,
            statistics::words(&library.chapter(card.id.clone(), 1).unwrap().text)
        );

        // The information dialog: a series set by hand groups the shelf.
        let edited = library
            .edit_book(
                card.id.clone(),
                BookEdit {
                    title: String::new(),
                    author: "Orbit Tests".into(),
                    series: "Цикл".into(),
                    series_index: "2,5".into(),
                    tags: "тест, проверка".into(),
                    favorite: true,
                    category: String::new(),
                    rating: 4,
                },
            )
            .unwrap();
        assert_eq!((edited.title.as_str(), edited.series.as_deref(), edited.series_index), ("Golden EPUB", Some("Цикл"), Some(2.5)));
        assert_eq!(edited.tags, ["тест", "проверка"]);
        let view = |group| ShelfView { group, sort: ShelfSort::Title, unread: true, reading: true, finished: true, query: String::new() };
        let series = library.arrange_shelf(view(ShelfGroup::Series));
        assert_eq!((series.len(), series[0].title.as_str(), series[0].books.len()), (1, "Цикл", 1));
        assert_eq!(library.arrange_shelf(view(ShelfGroup::Rating))[0].title, "★★★★");
        assert_eq!(library.shelf_names().series, ["Цикл"]);
        assert!(library.edit_book(card.id.clone(), BookEdit { title: String::new(), author: String::new(), series: "Цикл".into(), series_index: "два".into(), tags: String::new(), favorite: false, category: String::new(), rating: 0 }).is_err());
        let hits = library.search(card.id.clone(), "ГЛАВА".into()).unwrap();
        assert!(!hits.is_empty());
        let first = &hits[0];
        let marked: String = first.snippet.chars().skip(first.mark_start as usize).take(first.mark_length as usize).collect();
        assert_eq!(marked.to_lowercase(), "глава");
        library.add_reading(card.id.clone(), 700., 1400, 2026122220).unwrap();
        let summary = library.reading_summary(false);
        assert_eq!((summary.words, summary.started, summary.words_per_minute, summary.measured), (1400, 1, 120, true));
        let info = library.book_info(card.id.clone()).unwrap();
        assert_eq!((info.file_title.as_str(), info.card.rating), ("Golden EPUB", 4));

        // A restart of the app sees the same state.
        let library = OrbitLibrary::open(dir, "mark".into(), 0).unwrap();
        assert_eq!(library.last_book(), Some(card.id.clone()));
        let reopened = library.open_book(card.id.clone()).unwrap();
        assert_eq!((reopened.chapter, reopened.offset, reopened.bookmarks.len()), (1, 40, 1));
        assert!(library.books()[0].started);
        assert!(library.add_book("sample.pdf".into(), vec![1, 2, 3]).is_err());
        library.remove_book(card.id).unwrap();
        assert!(library.books().is_empty());
    }

    #[test]
    fn reports_count_books_that_are_not_on_the_shelf() {
        const TODAY: u32 = 20261222;
        let library = OrbitLibrary::open(folder("reports"), "mark".into(), 0).unwrap();
        let id = library.add_book("sample.epub".into(), sample_book()).unwrap().id;
        library.set_position(id.clone(), 1, 40).unwrap();
        library.add_reading(id.clone(), 660., 1320, 2026122220).unwrap();
        let edit = |series: &str, series_index: &str| BookEdit {
            title: String::new(),
            author: String::new(),
            series: series.into(),
            series_index: series_index.into(),
            tags: String::new(),
            favorite: false,
            category: String::new(),
            rating: 0,
        };
        library.edit_book(id.clone(), edit("Цикл", "2,5")).unwrap();

        // Another device: this book, one it has a position for, and one of
        // which only the counters are known.
        let mut remote = library.shelf().snapshot();
        let series = |name: &str| catalog::Edits { series: Some(name.into()), series_index: Some(3.), updated_at: 5, ..Default::default() };
        remote.edits = [("far".to_string(), series("Дальний цикл")), ("dark".to_string(), series(""))].into();
        remote.progress[0].book_id = "far".into();
        remote.progress[0].title = "Далёкая книга".into();
        remote.progress[0].percent = 0.4;
        remote.statistics.clear();
        remote.history.clear();
        for (book, seconds, hour) in [(id.as_str(), 60., 2026122110), ("far", 1200., 2026121510), ("dark", 30., 2026122109)] {
            remote.statistics.entry(book.into()).or_default().insert("pc".into(), Counters { seconds: seconds + 100., words: 200 });
            history::add(&mut remote.history, book, "pc", hour, seconds, 100);
        }
        library.shelf().merge(remote).unwrap();

        let query = |span, book_id| ReportQuery { span, date: TODAY, today: TODAY, book_id, sample: false };
        let week = library.reading_report(query(ReportSpan::Week, None));
        assert_eq!((week.seconds, week.words, week.previous_seconds), (750., 1520, 1200.));
        assert_eq!((week.bars.len(), week.bars[1].devices.as_slice()), (7, [660., 0.].as_slice()));
        // Books in the order of the list: this one, then the one of the other device.
        assert_eq!((week.bars[0].books.as_slice(), week.bars[0].book_words.as_slice()), ([60., 30.].as_slice(), [100, 100].as_slice()));
        assert_eq!((week.bars[1].books.as_slice(), week.bars[1].book_words.as_slice()), ([660., 0.].as_slice(), [1320, 0].as_slice()));
        let days: Vec<_> = week.by_day.iter().map(|day| (day.date, day.seconds, day.words)).collect();
        assert_eq!(days, [(20261221, 90., 200), (TODAY, 660., 1320)]);
        assert_eq!((week.books[0].series.as_str(), week.books[0].number.as_str()), ("Цикл", "2.5"));
        assert_eq!((week.devices[0].own, week.devices[1].device.as_str()), (true, "pc"));
        assert_eq!(week.books[1].title, "Книга с другого устройства");
        let all = library.reading_report(query(ReportSpan::All, None));
        assert_eq!((all.seconds, all.undated_seconds, all.books.len()), (2250., 300., 3));
        let far = &all.books[0];
        assert_eq!((far.title.as_str(), far.author.as_str(), far.on_shelf, far.percent), ("Далёкая книга", "", false, 0.4));
        // Only what was set by hand is known of its series; a number needs one.
        assert_eq!((far.series.as_str(), far.number.as_str()), ("Дальний цикл", "3"));
        let dark = all.books.iter().find(|book| book.id == "dark").unwrap();
        assert_eq!((dark.series.as_str(), dark.number.as_str()), ("", ""));
        let one = library.reading_report(query(ReportSpan::Week, Some("dark".into())));
        assert_eq!((one.seconds, one.words_per_minute, one.books.len()), (30., 0, 1));

        // The summary and the average speed count the same books.
        let summary = library.reading_summary(false);
        assert_eq!((summary.seconds, summary.started, summary.finished), (2250., 2, 0));
        let streak = library.reading_streak(TODAY, false);
        assert_eq!((streak.current, streak.best, streak.today_seconds, streak.days.len()), (2, 2, 660., 366));

        let book = library.book_report(id.clone(), TODAY, false).unwrap();
        let words = library.reading_pace(id.clone()).unwrap().chapter_words;
        let text = library.chapter(id.clone(), 1).unwrap().text;
        let after: String = text.chars().skip(40).collect();
        assert_eq!(book.total_words, words.iter().map(|w| u64::from(*w)).sum::<u64>());
        assert_eq!(book.words_left, statistics::words(&after) as u64 + u64::from(words[2]) + u64::from(words[3]));
        assert_eq!((book.first_day, book.last_day, book.days.len()), (Some(20261221), Some(TODAY), 2));
        assert_eq!((book.seconds, book.undated_seconds, book.devices.len()), (820., 100., 2));
        assert!(book.on_shelf && book.minutes_left.is_some() && book.finish_date >= Some(TODAY));
        assert_eq!((book.series.as_str(), book.number.as_str()), ("Цикл", "2.5"));
        let far = library.book_report("far".into(), TODAY, false).unwrap();
        assert_eq!((far.total_words, far.minutes_left, far.finish_date, far.on_shelf), (0, None, None, false));
        assert!(library.book_report("nobody".into(), TODAY, false).is_err());

        // Taken off the shelf, then deleted: the reading stays counted.
        library.hide_book(id.clone()).unwrap();
        let hidden = library.book_report(id.clone(), TODAY, false).unwrap();
        assert!(!hidden.on_shelf && hidden.total_words > 0 && hidden.title == "Golden EPUB");
        library.remove_book(id.clone()).unwrap();
        assert_eq!(library.reading_summary(false).seconds, 2250.);
        let removed = library.book_report(id, TODAY, false).unwrap();
        assert_eq!((removed.title.as_str(), removed.seconds, removed.total_words), ("Golden EPUB", 820., 0));
        // The last page has no time left.
        let id = library.add_book("sample.epub".into(), sample_book()).unwrap().id;
        library.set_position(id.clone(), 99, 1_000_000).unwrap();
        let done = library.book_report(id, TODAY, false).unwrap();
        assert_eq!((done.words_left, done.minutes_left, done.finish_date), (0, None, None));
    }

    #[test]
    fn the_map_of_a_book_has_its_chapters_and_the_place() {
        let library = OrbitLibrary::open(folder("map"), "mark".into(), 0).unwrap();
        let id = library.add_book("sample.epub".into(), sample_book()).unwrap().id;
        let map = || library.book_map(id.clone(), false).unwrap();
        assert_eq!((map().chapter, map().within, map().words_per_minute), (0, 0., 220));
        let outline = library.outline(id.clone()).unwrap();
        let half = outline.chapters[1].length / 2;
        library.set_position(id.clone(), 1, half).unwrap();
        for (chapter, offset) in [(1, 40), (1, 60), (3, 0)] {
            library.toggle_bookmark(id.clone(), chapter, offset).unwrap();
        }
        library.add_reading(id.clone(), 700., 1400, 2026122220).unwrap();
        let there = map();
        assert_eq!((there.chapter, there.words_per_minute), (1, 120));
        assert!((there.within - 0.5).abs() < 0.02, "{}", there.within);
        assert_eq!(there.chapters.iter().map(|chapter| chapter.bookmarks).collect::<Vec<_>>(), [0, 2, 0, 1]);
        let words = library.reading_pace(id.clone()).unwrap().chapter_words;
        assert_eq!(there.chapters.iter().map(|chapter| chapter.words).collect::<Vec<_>>(), words);
        assert!(there.chapters.iter().zip(&outline.chapters).all(|(one, other)| one.title == other.title));
        library.set_position(id.clone(), 99, 1_000_000).unwrap();
        assert_eq!((map().chapter, map().within), (3, 1.));
        // Taken off the shelf the text is still here, deleted it is not.
        library.hide_book(id.clone()).unwrap();
        assert_eq!(map().chapters.len(), 4);
        library.remove_book(id.clone()).unwrap();
        assert!(library.book_map(id.clone(), false).is_none() && library.book_map("nobody".into(), false).is_none());
    }

    #[test]
    fn the_example_needs_no_book_on_the_shelf() {
        const TODAY: u32 = 20261223;
        let library = OrbitLibrary::open(folder("example"), "mark".into(), 0).unwrap();
        let ask = |span, book_id: Option<&str>| {
            let query = ReportQuery { span, date: TODAY, today: TODAY, book_id: book_id.map(str::to_owned), sample: true };
            library.reading_report(query)
        };
        let same = |one: f64, other: f64| (one - other).abs() < 1e-3;
        let all = ask(ReportSpan::All, None);
        let summary = library.reading_summary(true);
        assert_eq!((summary.started, summary.finished, summary.measured), (8, 5, true));
        assert!(same(all.seconds, summary.seconds) && all.words == summary.words);
        assert_eq!((all.books.len(), all.undated_seconds, all.undated_words), (8, 0., 0));
        // This device is one of three.
        let own: Vec<_> = all.devices.iter().filter(|device| device.own).map(|device| device.device.clone()).collect();
        assert_eq!((all.devices.len(), own), (3, vec![library.device()]));

        for book in &all.books {
            let report = library.book_report(book.id.clone(), TODAY, true).unwrap();
            assert!(same(report.seconds, book.seconds) && report.words == book.words && report.percent == book.percent);
            assert_eq!((&report.title, &report.series, &report.number), (&book.title, &book.series, &book.number));
            assert_eq!(report.cover_path, Some(format!("sample:{}", book.id)));
            // The pages of a book agree with each other and with its map.
            assert_eq!(report.words + report.words_left, report.total_words);
            assert_eq!(report.minutes_left.is_none(), book.percent == 1.);
            let map = library.book_map(book.id.clone(), true).unwrap();
            let words = |chapters: &[MapChapter]| chapters.iter().map(|chapter| u64::from(chapter.words)).sum::<u64>();
            assert_eq!(words(&map.chapters), report.total_words);
            let (before, now) = (words(&map.chapters[..map.chapter as usize]), &map.chapters[map.chapter as usize]);
            assert!((before as f32 + map.within * now.words as f32 - book.words as f32).abs() < 1., "{}", book.title);
            assert!((map.words_per_minute - report.words_per_minute).abs() <= 1, "{}", book.title);
        }
        let mayak = library.book_report("mayak".into(), TODAY, true).unwrap();
        assert_eq!((mayak.series.as_str(), mayak.number.as_str(), mayak.on_shelf), ("Хроники побережья", "1", true));
        assert!(mayak.finish_date > Some(TODAY), "the book read now has a day it will end");
        let map = library.book_map("mayak".into(), true).unwrap();
        assert_eq!((map.chapter, map.chapters[11].title.as_str()), (11, "Глава 12. Сто двенадцать ступеней"));
        let sol = library.book_report("sol".into(), TODAY, true).unwrap();
        assert_eq!((sol.seconds, sol.first_day, sol.finish_date, sol.words_left), (0., None, None, sol.total_words));

        // The days fit the row and the day of today, which is seen in the evening.
        let streak = library.reading_streak(TODAY, true);
        assert!((9..=14).contains(&streak.current) && (25..=40).contains(&streak.best));
        let day = ask(ReportSpan::Day, None);
        assert!(day.seconds > 1_200. && same(day.seconds, streak.today_seconds) && day.by_day.len() == 1);
        assert_eq!(ask(ReportSpan::Month, Some("mayak")).books.len(), 1);
        assert!(library.book_report("nobody".into(), TODAY, true).is_err() && library.book_map("nobody".into(), true).is_none());

        // Nothing of it is kept or sent.
        assert!(library.books().is_empty() && !library.sync_pending());
        assert_eq!((library.reading_summary(false).seconds, library.reading_streak(TODAY, false).best), (0., 0));
        assert!(library.shelf().snapshot().history.is_empty());
    }

    /// `cargo test --release -p orbit-ffi -- --ignored --nocapture quick`
    #[test]
    #[ignore = "measures time; run it in release"]
    fn the_map_of_a_long_book_is_quick() {
        let library = OrbitLibrary::open(folder("long"), "mark".into(), 0).unwrap();
        let text = "Утром шторм ушёл на восток, оставив после себя чистое небо. ".repeat(130);
        let chapters: String = (1..=260).map(|n| format!("<section><title><p>Глава {n}</p></title><p>{text}</p></section>")).collect();
        let book = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?><FictionBook xmlns=\"http://www.gribuser.ru/xml/fictionbook/2.0\"><description><title-info>\
             <book-title>Долгая книга</book-title></title-info></description><body>{chapters}</body></FictionBook>"
        );
        let id = library.add_book("long.fb2".into(), book.into_bytes()).unwrap().id;
        library.set_position(id.clone(), 130, 40).unwrap();
        for what in ["first", "second"] {
            let start = std::time::Instant::now();
            let map = library.book_map(id.clone(), false).unwrap();
            let words: u32 = map.chapters.iter().map(|chapter| chapter.words).sum();
            println!("{what} map of {} chapters, {words} words: {:?}", map.chapters.len(), start.elapsed());
        }
        let start = std::time::Instant::now();
        library.book_report("mayak".into(), 20261223, true).unwrap();
        println!("a page of the example: {:?}", start.elapsed());
    }

    /// A new folder. The name keeps apart tests that start at the same tick of the clock.
    fn folder(name: &str) -> String {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
        format!("target/test-fixtures/ffi-{name}-{:x}", now.as_nanos())
    }
}

/// A newer release of Orbit Reader on GitHub.
#[derive(uniffi::Record)]
pub struct UpdateInfo {
    pub version: String,
    /// Page of the release, to open in the browser.
    pub url: String,
    pub notes: String,
}

/// The latest release on GitHub when it is newer than `current` (the version
/// of the app), or None. Reads only the public release list.
#[uniffi::export]
pub fn check_update(current: String) -> Outcome<Option<UpdateInfo>> {
    Ok(orbit_core::updates::check(&current)?.map(|release| UpdateInfo {
        version: release.version,
        url: release.url,
        notes: release.notes,
    }))
}

/// The page with all releases of the app.
#[uniffi::export]
pub fn releases_page() -> String {
    orbit_core::updates::releases_page()
}
