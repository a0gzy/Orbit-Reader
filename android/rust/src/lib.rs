//! What the Android app sees of the core. Kotlin never parses books or merges
//! progress itself; it calls these functions through UniFFI.
//!
//! All offsets are in characters (Unicode scalar values) of the chapter text,
//! the unit shared with the Windows app. Kotlin strings count UTF-16 units, so
//! the app converts at the edge (`CharOffsets` in the reader).
use orbit_core::{
    books, catalog, cloud, dropbox,
    statistics,
    progress::Progress,
    shelf::{Entry, Shelf},
};
use std::{
    collections::HashMap,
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
    /// An open Dropbox session: who it is for, the session, when it was opened.
    dropbox: Mutex<Option<(String, Arc<dropbox::Dropbox>, std::time::Instant)>>,
}

impl OrbitLibrary {
    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        // A panic in another call must not make the library unusable.
        self.shelf.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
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
    #[uniffi::constructor]
    pub fn open(dir: String) -> Outcome<Arc<Self>> {
        Ok(Arc::new(Self {
            shelf: Mutex::new({
                let mut shelf = Shelf::open(Path::new(&dir), "android")?;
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

    /// Adds a bookmark at the position or removes the one that is there;
    /// returns whether the position is bookmarked now.
    pub fn toggle_bookmark(&self, id: String, chapter: u32, offset: u32) -> Outcome<bool> {
        Ok(self.shelf().toggle_bookmark(&id, chapter as usize, offset as usize)?)
    }

    /// Adds reading time and words to the statistics of this device.
    pub fn add_reading(&self, id: String, seconds: f64, words: u32) -> Outcome<()> {
        Ok(self.shelf().add_reading(&id, seconds, words as usize)?)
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
        let chapter_words = {
            let mut cache = self.words.lock().unwrap_or_else(|p| p.into_inner());
            match cache.get(&id) {
                Some((revision, counts)) if *revision == entry.text_revision => counts.clone(),
                _ => {
                    let counts = (0..entry.chapters.len())
                        .map(|index| {
                            shelf
                                .chapter(&id, index)
                                .map_or(0, |c| statistics::words(&c.text) as u32)
                        })
                        .collect::<Vec<_>>();
                    cache.insert(id.clone(), (entry.text_revision.clone(), counts.clone()));
                    counts
                }
            }
        };
        let sum = |counters: std::collections::BTreeMap<String, statistics::Counters>| {
            let mut total = statistics::Counters::default();
            for device in counters.into_values() {
                total.add(device);
            }
            total
        };
        let book = sum(shelf.statistics(&id));
        let mut all = statistics::Counters::default();
        for other in shelf.books() {
            all.add(sum(shelf.statistics(&other.id)));
        }
        let speed = statistics::reading_speed(book.seconds, book.words, all.seconds, all.words, false);
        Ok(ReadingPace {
            words_per_minute: speed.words_per_minute,
            chapter_words,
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
        let mut stats = statistics::Counters::default();
        for device in shelf.statistics(&id).into_values() {
            stats.add(device);
        }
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

/// Exchanges the code from the sign-in page for a refresh token.
#[uniffi::export]
pub fn dropbox_finish_login(config: CloudConfig, verifier: String, code: String) -> Outcome<String> {
    Ok(dropbox::finish_login_with(&config.core(), &verifier, &code)?)
}

impl OrbitLibrary {
    /// A Dropbox session for the configuration and token, kept for an hour.
    fn session(&self, config: &CloudConfig, token: &str) -> Outcome<Arc<dropbox::Dropbox>> {
        let core = config.core();
        let who = books::digest(
            format!("{}\n{}\n{:?}\n{token}", core.app_key, core.root, core.test_server).as_bytes(),
        );
        let mut slot = self.dropbox.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((key, session, opened)) = slot.as_ref() {
            if *key == who && opened.elapsed().as_secs() < 3600 {
                return Ok(session.clone());
            }
        }
        if token.trim().is_empty() {
            return Err("Сначала войдите в Dropbox в настройках".to_string().into());
        }
        let session = Arc::new(dropbox::Dropbox::connect(&core, token)?);
        *slot = Some((who, session.clone(), std::time::Instant::now()));
        Ok(session)
    }

    /// Forgets the session, e.g. after an error, so the next call signs in anew.
    fn drop_session(&self) {
        *self.dropbox.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }

    fn with_session<T>(
        &self,
        config: &CloudConfig,
        token: &str,
        call: impl Fn(&dropbox::Dropbox) -> Result<T, String>,
    ) -> Outcome<T> {
        let session = self.session(config, token)?;
        match call(&session) {
            Ok(value) => Ok(value),
            // An expired access token: one more try with a fresh session.
            Err(error) if error.contains("HTTP 401") => {
                self.drop_session();
                Ok(call(&*self.session(config, token)?)?)
            }
            Err(error) => Err(error.into()),
        }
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
        let shelf = self.shelf();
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
            .with_session(&config, &token, |client| Ok(covers.get(client, &file)))?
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
        self.with_session(&config, &token, |client| client.write_app_file(&name, bytes.clone()))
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

    /// Reading time and words of every book on the shelf, all devices together.
    pub fn reading_summary(&self) -> ReadingSummary {
        let shelf = self.shelf();
        let mut total = statistics::Counters::default();
        let mut books = Vec::new();
        for entry in shelf.books() {
            let mut counters = statistics::Counters::default();
            let devices = shelf.statistics(&entry.id);
            let device_count = devices.len() as u32;
            for device in devices.into_values() {
                counters.add(device);
            }
            total.add(counters);
            let progress = shelf.progress(&entry.id);
            let shown = card(&shelf, entry);
            books.push(BookStats {
                id: entry.id.clone(),
                title: shown.title,
                author: shown.author,
                seconds: counters.seconds,
                words: counters.words as u64,
                percent: progress.map_or(0., |p| p.percent),
                devices: device_count,
            });
        }
        books.sort_by(|a, b| b.seconds.partial_cmp(&a.seconds).unwrap_or(std::cmp::Ordering::Equal));
        let speed = statistics::reading_speed(0., 0, total.seconds, total.words, false);
        ReadingSummary {
            seconds: total.seconds,
            words: total.words as u64,
            words_per_minute: speed.words_per_minute,
            measured: speed.source != statistics::SpeedSource::Default,
            finished: books.iter().filter(|b| b.percent >= 0.995).count() as u32,
            started: books.iter().filter(|b| b.percent > 0.).count() as u32,
            books,
        }
    }
}

#[derive(uniffi::Record)]
pub struct BookStats {
    pub id: String,
    pub title: String,
    pub author: String,
    pub seconds: f64,
    pub words: u64,
    pub percent: f32,
    /// On how many devices the book was read.
    pub devices: u32,
}

#[derive(uniffi::Record)]
pub struct ReadingSummary {
    pub seconds: f64,
    pub words: u64,
    pub words_per_minute: i32,
    /// The speed is measured (more than ten minutes read), not the default.
    pub measured: bool,
    pub started: u32,
    pub finished: u32,
    /// The most read first.
    pub books: Vec<BookStats>,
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
        .filter(|t| t.chapter < chapter || (t.chapter == chapter && t.offset <= offset))
        .last()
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
        library.add_reading(card.id.clone(), 700., 1400).unwrap();
        let summary = library.reading_summary();
        assert_eq!((summary.words, summary.books.len(), summary.words_per_minute, summary.measured), (1400, 1, 120, true));
        let info = library.book_info(card.id.clone()).unwrap();
        assert_eq!((info.file_title.as_str(), info.card.rating), ("Golden EPUB", 4));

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
