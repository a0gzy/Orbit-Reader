//! The library of one device on disk, for apps that cannot keep every book
//! in memory. Each book has its own folder:
//!
//! ```text
//! reading.json            positions, bookmarks, statistics, hours, device id
//! books/<id>/book.json    description of the book without its text
//! books/<id>/source       the original file, for re-reading by a newer parser; a book of the
//!                         old Windows library may be without it, see `legacy`
//! books/<id>/c<n>.json    one chapter: text, illustrations, anchors
//! books/<id>/img/<hash>   illustrations and the cover as files
//! ```
//!
//! Positions are "chapter + character offset" exactly as in the Windows app,
//! so `reading.json` content can be exchanged through the progress snapshot.
use crate::{
    books::{self, Book, TocEntry},
    catalog::{Card, Edits, FileMeta},
    dropbox::MoonPosition,
    history::{self, History, Hour},
    marks::{self, Marks},
    moon,
    progress::{self, Local, Progress, Snapshot},
    statistics::{ByBook, Counters},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

mod files;
pub use files::FileFacts;
pub(crate) use files::{move_patiently, plain_path, read_file};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChapterEntry {
    pub title: String,
    /// Length of the text in characters.
    pub length: usize,
}

/// A book on the shelf: everything except the chapter texts.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub author: String,
    pub format: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub size: u64,
    pub parser: u32,
    pub text_revision: String,
    pub chapters: Vec<ChapterEntry>,
    #[serde(default)]
    pub toc: Vec<TocEntry>,
    #[serde(default)]
    pub moon_chapters: Vec<usize>,
    #[serde(default)]
    pub dropbox_hash: Option<String>,
    /// File name of the cover inside the `img` folder of the book.
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub added_at: u64,
    /// Series and tags from the file; `None` until read (older imports).
    #[serde(default)]
    pub meta: Option<FileMeta>,
    /// What the reader changed in the description of the book.
    #[serde(default)]
    pub edits: Edits,
    /// Taken off the shelf but kept on the device: adding the same file again
    /// (or downloading it) brings it back at once.
    #[serde(default)]
    pub hidden: bool,
    /// The reader's own file of this book, outside of the library: where it was added
    /// from, or where a download was laid. It may be gone or changed since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
}

impl Entry {
    /// Offset of every chapter from the start of the book, plus the total.
    pub fn starts(&self) -> Vec<usize> {
        let mut starts = Vec::with_capacity(self.chapters.len() + 1);
        starts.push(0);
        for chapter in &self.chapters {
            starts.push(starts.last().unwrap() + chapter.length);
        }
        starts
    }

    /// Share of the book that lies before the position, from 0 to 1.
    pub fn fraction(&self, chapter: usize, offset: usize) -> f32 {
        let starts = self.starts();
        let total = starts.last().copied().unwrap_or(0);
        let before = starts.get(chapter).copied().unwrap_or(total);
        ((before + offset) as f32 / total.max(1) as f32).clamp(0., 1.)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StoredImage {
    /// Offset of the U+FFFC placeholder in the chapter text, in characters.
    pub offset: usize,
    /// File name inside the `img` folder of the book.
    pub file: String,
    pub alt: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StoredChapter {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub images: Vec<StoredImage>,
    #[serde(default)]
    pub anchors: BTreeMap<String, usize>,
}

/// `reading.json`.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct Reading {
    pub device: String,
    /// The installation of the app this file belongs to, see `settle`.
    installation: String,
    pub progress: BTreeMap<String, Progress>,
    seconds: BTreeMap<String, f64>,
    words: BTreeMap<String, usize>,
    pub peers: ByBook,
    /// Hours of reading of every device, this one included.
    #[serde(deserialize_with = "history::lenient")]
    pub history: History,
    /// Bookmarks of every device, with the time each was set or taken away.
    #[serde(deserialize_with = "marks::lenient")]
    pub marks: Marks,
    pub archive: Vec<Progress>,
    pub last_book: Option<String>,
    /// Something changed here that the other devices have not received yet.
    pub dirty: bool,
    /// What this device and Moon+ Reader last agreed on, by book id.
    pub moon_links: BTreeMap<String, moon::Link>,
    /// `.po` files that could not be read: revision and time, by book id.
    #[serde(skip)]
    moon_unreadable: BTreeMap<String, (String, u64)>,
    /// Edits of books that are not on this shelf, kept to be passed on.
    pub foreign_edits: BTreeMap<String, Edits>,
    /// Name of the book file in Dropbox, by book id, when it differs from
    /// the name it was added under.
    pub dropbox_names: BTreeMap<String, String>,
    /// Places in the new text of books that are just being read anew, see `read_anew`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    moving: BTreeMap<String, Progress>,
}

impl Reading {
    pub fn new(device: String) -> Self {
        Self { device, ..Self::default() }
    }

    /// Puts what was read here under another id among the reports of the other devices.
    pub fn leave_to(&mut self, device: &str, seconds: &BTreeMap<String, f64>, words: &BTreeMap<String, usize>) {
        for (book, devices) in progress::all_statistics(device, seconds, words, &ByBook::new()) {
            for (device, counters) in devices {
                self.peers.entry(book.clone()).or_default().entry(device).or_default().merge(counters);
            }
        }
    }

    /// Whether nothing was read, marked or changed yet, here or elsewhere.
    pub fn is_blank(&self) -> bool {
        self.progress.is_empty()
            && self.seconds.is_empty()
            && self.words.is_empty()
            && self.peers.is_empty()
            && self.history.is_empty()
            && self.marks.is_empty()
            && self.foreign_edits.is_empty()
    }
}

pub struct Shelf {
    dir: PathBuf,
    books: BTreeMap<String, Entry>,
    reading: Reading,
    /// Places Moon+ Reader cannot take, by book: not offered again from there.
    moon_refused: BTreeMap<String, (usize, usize)>,
    /// Books whose page was turned before the other devices had answered, see
    /// `move_position`.
    unsure: BTreeSet<String>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let temp = path.with_extension(format!("{:x}.tmp", rand::random::<u64>()));
    let result = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        move_patiently(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|e| format!("Не удалось сохранить данные: {e}"))
}

pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    write_atomic(path, &serde_json::to_vec(value).map_err(|e| e.to_string())?)
}

pub(crate) fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<T, String> {
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Book ids are SHA-256 digests; anything else must not reach the file system.
pub(crate) fn checked_id(id: &str) -> Result<&str, String> {
    if id.is_empty() || id.len() > 80 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Неизвестная книга".into());
    }
    Ok(id)
}

/// Does the work for every number below `count` on a few threads: a book is hundreds of small
/// files, and waiting for the disk after each of them takes most of the time.
fn side_by_side(count: usize, work: impl Fn(usize) -> Result<(), String> + Sync) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    let run = || {
        std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).filter(|n| *n < count)).try_for_each(&work).inspect_err(|_| {
            // The others need not go on.
            next.store(count, Ordering::Relaxed);
        })
    };
    let threads = std::thread::available_parallelism().map_or(2, usize::from).min(8).min(count);
    std::thread::scope(|scope| {
        let threads: Vec<_> = (1..threads).map(|_| scope.spawn(run)).collect();
        let own = run();
        threads.into_iter().map(|thread| thread.join().unwrap_or_else(|_| Err("Не удалось сохранить книгу".into()))).fold(own, Result::and)
    })
}

/// Writes the chapters and pictures of a book into a new folder, and its file when there is
/// one. `book.json` is left to the caller: it comes last, a folder without it is unfinished.
pub(crate) fn unpack(folder: &Path, book: &Book, bytes: Option<&[u8]>) -> Result<Entry, String> {
    use base64::Engine;
    let images = folder.join("img");
    fs::create_dir_all(&images).map_err(|e| format!("Не удалось сохранить книгу: {e}"))?;
    // The same picture is often used many times; store it once. One that is no picture is left
    // out, one that cannot be written (a full disk) is a failure of the whole book.
    let save_image = |data: &str| -> Result<Option<String>, String> {
        let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(data) else { return Ok(None) };
        let name = books::digest(&raw)[..24].to_owned();
        let path = images.join(&name);
        if !path.exists() {
            // Another thread may just have written the same picture.
            write_atomic(&path, &raw).or_else(|error| if path.exists() { Ok(()) } else { Err(error) })?;
        }
        Ok(Some(name))
    };
    let cover = book.cover.as_deref().map(save_image).transpose()?.flatten();
    side_by_side(book.chapters.len(), |index| {
        let chapter = &book.chapters[index];
        let mut stored = StoredChapter {
            title: chapter.title.clone(),
            text: chapter.text.clone(),
            images: Vec::with_capacity(chapter.images.len()),
            anchors: chapter.anchors.clone(),
        };
        for image in &chapter.images {
            if let Some(file) = save_image(&image.data)? {
                stored.images.push(StoredImage { offset: image.offset, file, alt: image.alt.clone() });
            }
        }
        write_json(&folder.join(format!("c{index}.json")), &stored)
    })?;
    if let Some(bytes) = bytes {
        write_atomic(&folder.join("source"), bytes)?;
    }
    Ok(Entry {
        id: book.id.clone(),
        title: book.title.clone(),
        author: book.author.clone(),
        format: book.format.clone(),
        description: book.description.clone(),
        filename: book.filename.clone(),
        size: book.size,
        parser: book.parser,
        text_revision: crate::text_revision(book),
        chapters: book
            .chapters
            .iter()
            .map(|c| ChapterEntry {
                title: c.title.clone(),
                length: c.text.chars().count(),
            })
            .collect(),
        toc: book.toc.clone(),
        moon_chapters: book.moon_chapters.clone(),
        dropbox_hash: book.dropbox_hash.clone(),
        cover,
        added_at: now(),
        meta: book.meta.clone(),
        edits: Edits::default(),
        hidden: false,
        original: None,
    })
}

impl Shelf {
    /// Opens the library in `dir`, creating it on the first start. The device
    /// identifier used in the statistics is created once and kept.
    pub fn open(dir: &Path, device_prefix: &str) -> Result<Self, String> {
        let root = dir.join("books");
        fs::create_dir_all(&root).map_err(|e| format!("Папка библиотеки недоступна: {e}"))?;
        let reading_path = dir.join("reading.json");
        let mut reading: Reading = if reading_path.is_file() {
            // A damaged file must not be silently replaced by an empty one.
            read_json(&reading_path)
                .map_err(|e| format!("Файл прогресса повреждён, чтение остановлено: {e}"))?
        } else {
            Reading::default()
        };
        // Up to version 0.4.0 bookmarks were only listed in the positions.
        for record in reading.progress.values() {
            marks::learn(&mut reading.marks, &record.book_id, record.text(), &record.bookmarks);
        }
        files::tidy(&root);
        let mut books = BTreeMap::new();
        for folder in fs::read_dir(&root).map_err(|e| e.to_string())?.flatten() {
            // Folders of interrupted imports have no book.json and are skipped.
            if let Ok(entry) = read_json::<Entry>(&folder.path().join("book.json")) {
                if folder.file_name().to_str() == Some(entry.id.as_str()) {
                    books.insert(entry.id.clone(), entry);
                }
            }
        }
        let mut shelf = Self {
            dir: dir.to_path_buf(),
            books,
            reading: Reading::default(),
            moon_refused: BTreeMap::new(),
            unsure: BTreeSet::new(),
        };
        files::finish_moving(&mut reading, &shelf.books);
        if reading.device.is_empty() {
            reading.device = format!("{device_prefix}-{:x}", rand::random::<u64>());
            shelf.reading = reading;
            shelf.save()?;
        } else {
            shelf.reading = reading;
        }
        Ok(shelf)
    }

    pub fn device(&self) -> &str {
        &self.reading.device
    }

    /// Whether a book was added or read by this device before that moment.
    fn older_than(&self, moment: u64) -> bool {
        let added = self.books.values().map(|entry| entry.added_at);
        let read = self.reading.progress.values().filter(|p| p.device == self.reading.device).map(|p| p.updated_at);
        added.chain(read).any(|time| time > 0 && time < moment)
    }

    /// Tells a library that was copied to another device (a phone set up from
    /// another one, a restored backup) from the original. `mark` belongs to this
    /// installation of the app and is never part of a copy. Two devices with one
    /// id would take each other's reading for their own and keep only the larger
    /// part, so the copy goes on under a new id; what was read before the copy
    /// stays with the old one. `installed_at` is when the app was first installed
    /// here (0 when nobody knows): a library of a version without marks that
    /// holds something older was copied as well.
    pub fn settle(&mut self, mark: &str, installed_at: u64) -> Result<(), String> {
        if mark.is_empty() || self.reading.installation == mark {
            return Ok(());
        }
        let known = std::mem::replace(&mut self.reading.installation, mark.to_owned());
        let copied = if known.is_empty() { self.older_than(installed_at) } else { true };
        if copied {
            let old = self.reading.device.clone();
            let prefix = old.split('-').next().unwrap_or("device");
            self.reading.device = format!("{prefix}-{:x}", rand::random::<u64>());
            let (seconds, words) = (std::mem::take(&mut self.reading.seconds), std::mem::take(&mut self.reading.words));
            self.reading.leave_to(&old, &seconds, &words);
            self.reading.dirty = true;
        }
        self.save()
    }

    fn book_dir(&self, id: &str) -> PathBuf {
        self.dir.join("books").join(id)
    }

    fn save(&self) -> Result<(), String> {
        write_json(&self.dir.join("reading.json"), &self.reading)
    }

    /// Books, the most recently read first, then the most recently added.
    pub fn books(&self) -> Vec<&Entry> {
        let mut list: Vec<&Entry> = self.books.values().filter(|e| !e.hidden).collect();
        list.sort_by_key(|entry| {
            let read = self.reading.progress.get(&entry.id).map_or(0, |p| p.updated_at);
            (std::cmp::Reverse(read.max(entry.added_at)), entry.title.clone())
        });
        list
    }

    /// Reads series and tags from the stored original of books imported
    /// before they were extracted. Returns how many books were updated.
    pub fn fill_meta(&mut self) -> usize {
        let missing: Vec<String> = self
            .books
            .values()
            .filter(|e| e.meta.is_none())
            .map(|e| e.id.clone())
            .collect();
        let mut updated = 0;
        for id in missing {
            let filename = self.books[&id]
                .filename
                .clone()
                .unwrap_or_else(|| format!("book.{}", self.books[&id].format.to_lowercase()));
            let meta = fs::read(self.source_path(&id))
                .ok()
                .and_then(|bytes| books::read_meta(&filename, &bytes).ok())
                .unwrap_or_default();
            let entry = self.books.get_mut(&id).expect("listed above");
            entry.meta = Some(meta);
            if write_json(&self.dir.join("books").join(&id).join("book.json"), &*entry).is_ok() {
                updated += 1;
            }
        }
        updated
    }

    /// Every book as the shelf arranges it: edits applied, progress known.
    pub fn cards(&self) -> Vec<Card> {
        self.books
            .values()
            .filter(|e| !e.hidden)
            .map(|entry| {
                let mut card = Card::new(
                    &entry.id,
                    &entry.title,
                    &entry.author,
                    &entry.format,
                    entry.meta.as_ref().unwrap_or(&FileMeta::default()),
                    &entry.edits,
                );
                card.added = entry.added_at;
                if let Some(p) = self.progress(&entry.id) {
                    // Opened and not read yet: as new as on the day it was added.
                    card.read_at = if p.updated_at > 0 { p.updated_at } else { entry.added_at };
                    card.percent = p.percent;
                    card.started = p.chapter != 0 || p.offset != 0;
                }
                card
            })
            .collect()
    }

    /// Saves what the reader changed in the description of a book. Only the
    /// differences from the file are kept.
    pub fn set_edits(&mut self, id: &str, edits: Edits) -> Result<Card, String> {
        let id = checked_id(id)?;
        let path = self.book_dir(id).join("book.json");
        let entry = self.books.get_mut(id).ok_or("Неизвестная книга")?;
        let meta = entry.meta.clone().unwrap_or_default();
        entry.edits = Edits {
            updated_at: now(),
            ..edits.normalized(&entry.title, &entry.author, &meta, &entry.description)
        };
        write_json(&path, &*entry)?;
        // The other devices get the change with the next exchange.
        self.reading.dirty = true;
        self.save()?;
        let id = id.to_owned();
        Ok(self.cards().into_iter().find(|c| c.id == id).expect("the book is on the shelf"))
    }

    pub fn book(&self, id: &str) -> Result<&Entry, String> {
        self.books.get(id).ok_or_else(|| "Неизвестная книга".into())
    }

    /// Full path of an illustration or cover file of a book.
    pub fn image_path(&self, id: &str, file: &str) -> PathBuf {
        self.book_dir(id).join("img").join(file)
    }

    /// Path of the stored original file of a book.
    pub fn source_path(&self, id: &str) -> PathBuf {
        self.book_dir(id).join("source")
    }

    /// Parses a book file and puts it on the shelf. Adding a book that is
    /// already there returns the existing entry.
    pub fn add(&mut self, filename: &str, bytes: &[u8]) -> Result<Entry, String> {
        let id = books::digest(bytes);
        if self.books.contains_key(&id) {
            self.complete(&id, filename, bytes)?;
        }
        if self.books.get(&id).is_some_and(|e| e.hidden) {
            return self.unhide(&id);
        }
        if let Some(found) = self.books.get(&id) {
            return Ok(found.clone());
        }
        let folder = self.book_dir(&id);
        let staging = self.staging(&id);
        let book = books::import_bytes(&folder.join("source"), filename, bytes)?;
        let result = unpack(&staging, &book, Some(bytes)).and_then(|mut entry| {
            // What a reader wrote about it, here before or on another device.
            entry.edits = self.reading.foreign_edits.get(&id).cloned().unwrap_or_default();
            // Written last: a folder without book.json is an unfinished import.
            write_json(&staging.join("book.json"), &entry).map(|()| entry)
        });
        let entry = match result {
            Ok(entry) => entry,
            Err(error) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
        };
        // Leftovers of an interrupted import of the same book.
        let _ = fs::remove_dir_all(&folder);
        if let Err(error) = move_patiently(&staging, &folder) {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!("Не удалось сохранить книгу: {error}"));
        }
        self.books.insert(id, entry.clone());
        Ok(entry)
    }

    fn write_entry(&self, id: &str) -> Result<(), String> {
        let entry = self.books.get(id).ok_or("Неизвестная книга")?;
        write_json(&self.book_dir(id).join("book.json"), entry)
    }

    /// Takes a book off the shelf but keeps it on the device: its files,
    /// position and bookmarks stay; adding or downloading it brings it back.
    pub fn hide(&mut self, id: &str) -> Result<(), String> {
        let id = checked_id(id)?;
        self.books.get_mut(id).ok_or("Неизвестная книга")?.hidden = true;
        self.write_entry(id)?;
        if self.reading.last_book.as_deref() == Some(id) {
            self.reading.last_book = None;
            self.save()?;
        }
        Ok(())
    }

    /// Puts a hidden book back on the shelf.
    pub fn unhide(&mut self, id: &str) -> Result<Entry, String> {
        let id = checked_id(id)?;
        let entry = self.books.get_mut(id).ok_or("Неизвестная книга")?;
        entry.hidden = false;
        let entry = entry.clone();
        self.write_entry(id)?;
        Ok(entry)
    }

    /// A book kept on the device but hidden from the shelf, by the Dropbox
    /// content hash of its file.
    pub fn hidden_by_dropbox_hash(&self, hash: &str) -> Option<String> {
        self.books
            .values()
            .find(|e| e.hidden && e.dropbox_hash.as_deref() == Some(hash))
            .map(|e| e.id.clone())
    }

    /// Deletes a book from the device. Its position, its bookmarks and what the reader
    /// wrote about it stay in `reading.json`, so adding the same file again continues
    /// where the reader stopped.
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let id = checked_id(id)?;
        let entry = self.books.remove(id).ok_or("Неизвестная книга")?;
        let (last, edited) = (self.reading.last_book.as_deref() == Some(id), entry.edits.updated_at > 0);
        if last {
            self.reading.last_book = None;
        }
        if edited {
            self.reading.foreign_edits.insert(id.to_owned(), entry.edits);
        }
        if last || edited {
            self.save()?;
        }
        // Without it the rest is no book any more, wherever the deleting may stop.
        let _ = fs::remove_file(self.book_dir(id).join("book.json"));
        fs::remove_dir_all(self.book_dir(id)).map_err(|e| format!("Не удалось удалить книгу: {e}"))
    }

    pub fn chapter(&self, id: &str, index: usize) -> Result<StoredChapter, String> {
        let entry = self.book(checked_id(id)?)?;
        if index >= entry.chapters.len() {
            return Err("В книге нет такой главы".into());
        }
        read_json(&self.book_dir(id).join(format!("c{index}.json")))
            .map_err(|e| format!("Глава не читается: {e}"))
    }

    /// The saved position of a book, if it fits the text on this shelf.
    pub fn progress(&self, id: &str) -> Option<&Progress> {
        let entry = self.books.get(id)?;
        self.reading
            .progress
            .get(id)
            .filter(|p| p.text_revision.as_deref() == Some(entry.text_revision.as_str()))
    }

    /// The position record of any book this device has heard of, also one that
    /// is not on the shelf; it may belong to another text of the book.
    pub fn last_record(&self, id: &str) -> Option<&Progress> {
        self.reading.progress.get(id)
    }

    /// What a reader changed in the description of a book not on this device.
    pub fn foreign_edits(&self, id: &str) -> Option<&Edits> {
        self.reading.foreign_edits.get(id)
    }

    pub fn last_book(&self) -> Option<&str> {
        self.reading
            .last_book
            .as_deref()
            .filter(|id| self.books.get(*id).is_some_and(|e| !e.hidden))
    }

    /// The position record of a book, created at its start when missing. A
    /// record made for another text of the book is archived first.
    fn record(&mut self, id: &str) -> Result<&mut Progress, String> {
        let entry = self.books.get(id).ok_or("Неизвестная книга")?;
        let fits = self
            .reading
            .progress
            .get(id)
            .is_none_or(|p| p.text_revision.as_deref() == Some(entry.text_revision.as_str()));
        if !fits {
            if let Some(old) = self.reading.progress.remove(id) {
                progress::archive(&mut self.reading.archive, old);
            }
        }
        let device = self.reading.device.clone();
        Ok(self
            .reading
            .progress
            .entry(id.to_owned())
            .or_insert_with(|| Progress {
                book_id: entry.id.clone(),
                title: entry.title.clone(),
                chapter: 0,
                offset: 0,
                percent: 0.,
                // Merely opening a book is not reading it: whatever another device
                // knows about it is newer. The first page turned sets the time.
                updated_at: 0,
                device,
                bookmarks: vec![],
                moon_raw: None,
                text_revision: Some(entry.text_revision.clone()),
                timed: true,
            }))
    }

    /// Marks the record of a book as changed on this device just now.
    fn touch(&mut self, id: &str) -> Result<(), String> {
        let entry = self.books.get(id).ok_or("Неизвестная книга")?.clone();
        let device = self.reading.device.clone();
        let record = self.record(id)?;
        record.percent = entry.fraction(record.chapter, record.offset);
        // Later than the place it replaces, also when that comes from a device whose
        // clock runs ahead: an equal time would not win there.
        record.updated_at = now().max(record.updated_at + 1);
        record.timed = true;
        record.device = device;
        record.moon_raw = None;
        record.text_revision = Some(entry.text_revision);
        self.unsure.remove(id);
        self.reading.dirty = true;
        self.save()
    }

    /// Remembers that the book is being read, without changing its position.
    pub fn opened(&mut self, id: &str) -> Result<Progress, String> {
        let found = self.record(checked_id(id)?)?.clone();
        self.reading.last_book = Some(id.to_owned());
        self.save()?;
        Ok(found)
    }

    /// The place as far as the book reaches.
    fn within(&self, id: &str, (chapter, offset): (usize, usize)) -> Result<(usize, usize), String> {
        let entry = self.book(checked_id(id)?)?;
        let chapter = chapter.min(entry.chapters.len().saturating_sub(1));
        Ok((chapter, offset.min(entry.chapters.get(chapter).map_or(0, |c| c.length))))
    }

    /// Whether the place kept here is still the one the reader knows of.
    fn stands_at(&mut self, id: &str, place: (usize, usize)) -> Result<bool, String> {
        let record = self.record(checked_id(id)?)?;
        let kept = (record.chapter, record.offset);
        Ok(self.within(id, kept)? == self.within(id, place)?)
    }

    /// Saves the page the reader is on, turned from `from`. When another place is kept
    /// here, one that came from another device since the reader last looked, nothing is
    /// written and None returned: the reader has not seen it yet.
    ///
    /// `sure` is false while the other devices are still being asked. The page then gets a
    /// time right after the place before it, not that of now: chapters read elsewhere since
    /// that place are later, and are not lost to a page turned a second too early.
    pub fn move_position(
        &mut self, id: &str, from: (usize, usize), to: (usize, usize), sure: bool,
    ) -> Result<Option<Progress>, String> {
        if !self.stands_at(id, from)? {
            return Ok(None);
        }
        // The next such page keeps the time of the first: it must not creep up to the
        // reading of somebody else.
        let (before, again) = (self.record(id)?.updated_at, self.unsure.contains(id));
        let moved = self.set_position(id, to.0, to.1)?;
        if sure || moved.updated_at == before {
            return Ok(Some(moved));
        }
        let record = self.record(id)?;
        record.updated_at = before + u64::from(!again);
        let moved = record.clone();
        self.unsure.insert(id.to_owned());
        self.save()?;
        Ok(Some(moved))
    }

    /// Nobody has read on elsewhere: the page the reader is on is read now. None when
    /// another place is kept here after all.
    pub fn confirm_position(&mut self, id: &str, place: (usize, usize)) -> Result<Option<Progress>, String> {
        if !self.stands_at(id, place)? {
            return Ok(None);
        }
        self.touch(id)?;
        Ok(self.reading.progress.get(id).cloned())
    }

    /// Saves the page the reader is on.
    pub fn set_position(&mut self, id: &str, chapter: usize, offset: usize) -> Result<Progress, String> {
        let (chapter, offset) = self.within(id, (chapter, offset))?;
        let record = self.record(id)?;
        if (record.chapter, record.offset) == (chapter, offset) {
            return Ok(record.clone());
        }
        (record.chapter, record.offset) = (chapter, offset);
        self.reading.last_book = Some(id.to_owned());
        self.touch(id)?;
        Ok(self.reading.progress[id].clone())
    }

    /// Adds a bookmark at the position, or removes the one that is there.
    /// Returns whether the position is bookmarked now.
    pub fn toggle_bookmark(&mut self, id: &str, chapter: usize, offset: usize) -> Result<bool, String> {
        let place = (chapter, offset);
        let record = self.record(checked_id(id)?)?;
        let (text, added) = (record.text().to_owned(), !record.bookmarks.contains(&place));
        // The bookmark tells its own time. It is no reading: a place that was read
        // elsewhere since must not lose to it.
        marks::set(&mut self.reading.marks, id, &text, place, added, now());
        let list = marks::list(&self.reading.marks, id, &text);
        self.record(id)?.bookmarks = list;
        self.reading.dirty = true;
        self.save()?;
        Ok(added)
    }

    /// Adds time and words read on this device to the counters of a book and
    /// to the hour they were read in (local, yyyymmddhh).
    pub fn add_reading(&mut self, id: &str, seconds: f64, words: usize, hour: Hour) -> Result<(), String> {
        self.book(checked_id(id)?)?;
        if !seconds.is_finite() || seconds < 0. {
            return Ok(());
        }
        // The totals take the same rounded time as the hours, so that the two
        // do not drift apart.
        let seconds = history::tenths(seconds);
        history::add(&mut self.reading.history, id, &self.reading.device, hour, seconds, words);
        *self.reading.seconds.entry(id.to_owned()).or_default() += seconds;
        let total = self.reading.words.entry(id.to_owned()).or_default();
        *total = total.saturating_add(words);
        self.reading.dirty = true;
        self.save()
    }

    /// Counters of a book on this device and on every other one.
    pub fn statistics(&self, id: &str) -> BTreeMap<String, Counters> {
        let mut devices = self.reading.peers.get(id).cloned().unwrap_or_default();
        let own = Counters {
            seconds: self.reading.seconds.get(id).copied().unwrap_or_default(),
            words: self.reading.words.get(id).copied().unwrap_or_default(),
        };
        if own != Counters::default() {
            devices.insert(self.reading.device.clone(), own);
        }
        devices
    }

    /// Counters of every book on every device, also of books that are not on
    /// this shelf.
    pub fn all_statistics(&self) -> ByBook {
        progress::all_statistics(
            &self.reading.device,
            &self.reading.seconds,
            &self.reading.words,
            &self.reading.peers,
        )
    }

    /// Hours of reading of every book on every device.
    pub fn history(&self) -> &History {
        &self.reading.history
    }

    pub fn dirty(&self) -> bool {
        self.reading.dirty
    }

    /// Call after the snapshot that was current at `sent` reached the cloud.
    pub fn published(&mut self, sent: &Snapshot) -> Result<(), String> {
        let same = serde_json::to_vec(sent).ok() == serde_json::to_vec(&self.snapshot()).ok();
        if same && self.reading.dirty {
            self.reading.dirty = false;
            self.save()?;
        }
        Ok(())
    }

    fn local(&mut self) -> Local<'_> {
        Local {
            device: &self.reading.device,
            progress: &mut self.reading.progress,
            seconds: &mut self.reading.seconds,
            words: &mut self.reading.words,
            peers: &mut self.reading.peers,
            history: &mut self.reading.history,
            marks: &mut self.reading.marks,
            archive: &mut self.reading.archive,
        }
    }

    /// What this device sends to the others.
    pub fn snapshot(&self) -> Snapshot {
        let mut snapshot = progress::snapshot(
            &self.reading.device,
            &self.reading.progress,
            &self.reading.seconds,
            &self.reading.words,
            &self.reading.peers,
            &self.reading.history,
            &self.reading.marks,
        );
        snapshot.edits = self.reading.foreign_edits.clone();
        for entry in self.books.values().filter(|e| e.edits.updated_at > 0) {
            snapshot.edits.insert(entry.id.clone(), entry.edits.clone());
        }
        snapshot
    }

    /// Takes over what the other devices reported. Returns the positions that
    /// were replaced, so the reader can be offered the way back.
    pub fn merge(&mut self, snapshot: Snapshot) -> Result<Vec<Progress>, String> {
        let revisions: BTreeMap<String, String> = self
            .books
            .values()
            .map(|entry| (entry.id.clone(), entry.text_revision.clone()))
            .collect();
        let before = self.reading.progress.clone();
        let mut snapshot = snapshot;
        let edits = std::mem::take(&mut snapshot.edits);
        let replaced = self.local().merge(&revisions, snapshot);
        self.unsure.retain(|id| !replaced.contains(id));
        self.merge_edits(&edits)?;
        self.save()?;
        // A book that was only opened has no place one could want to go back to.
        Ok(replaced.into_iter().filter_map(|id| before.get(&id)).filter(|old| old.read_at() > 0).cloned().collect())
    }
}

impl Shelf {
    /// Takes over newer edits of the other devices: for books on this shelf
    /// into their description, for the rest kept to be passed on.
    fn merge_edits(&mut self, remote: &BTreeMap<String, Edits>) -> Result<(), String> {
        let mut own: BTreeMap<String, Edits> = remote
            .keys()
            .filter_map(|id| Some((id.clone(), self.books.get(id)?.edits.clone())))
            .collect();
        let mut foreign = self.reading.foreign_edits.clone();
        for id in crate::catalog::merge_edits(&mut own, remote) {
            if let Some(entry) = self.books.get_mut(&id) {
                entry.edits = own[&id].clone();
                self.write_entry(&id)?;
            }
        }
        let elsewhere: BTreeMap<String, Edits> = remote
            .iter()
            .filter(|(id, _)| !self.books.contains_key(*id))
            .map(|(id, edits)| (id.clone(), edits.clone()))
            .collect();
        crate::catalog::merge_edits(&mut foreign, &elsewhere);
        self.reading.foreign_edits = foreign;
        Ok(())
    }
}

/// Exchange with Moon+ Reader through its `.po` files in Dropbox; the same
/// rules as the Windows app (`cloud_ui.rs`), kept with this shelf.
impl Shelf {
    /// Name of the book file in Dropbox: the name it was downloaded under,
    /// else the name it was added under.
    pub fn dropbox_name(&self, id: &str) -> Option<String> {
        self.reading
            .dropbox_names
            .get(id)
            .cloned()
            .or_else(|| self.books.get(id)?.filename.clone())
    }

    pub fn set_dropbox_name(&mut self, id: &str, name: &str) -> Result<(), String> {
        self.reading.dropbox_names.insert(id.to_owned(), name.to_owned());
        // The file is there now, perhaps for the first time: Moon+ Reader may know the
        // book, and a `.po` file that could not be used without it is read again.
        self.moon_refused.remove(id);
        self.reading.moon_unreadable.remove(id);
        self.save()
    }

    /// Chapter and offset of every book that has a position here.
    pub fn positions(&self) -> BTreeMap<String, (usize, usize)> {
        self.books
            .keys()
            .filter_map(|id| Some((id.clone(), self.progress(id).map(|p| (p.chapter, p.offset))?)))
            .collect()
    }

    /// Book id by the Dropbox content hash of its file.
    pub fn by_dropbox_hash(&self) -> BTreeMap<String, String> {
        self.books
            .values()
            .filter(|e| !e.hidden)
            .filter_map(|e| Some((e.dropbox_hash.clone()?, e.id.clone())))
            .collect()
    }

    fn moon_version(&self, entry: &Entry) -> moon::BookVersion {
        moon::BookVersion {
            id: entry.id.clone(),
            source: self.file_places(entry).iter().find(|path| path.is_file()).map(|path| path.to_string_lossy().into_owned()),
            chapter_map: entry.moon_chapters.clone(),
            dropbox_hash: entry.dropbox_hash.clone(),
            text_revision: entry.text_revision.clone(),
            spacing: self.reading.moon_links.get(&entry.id).map(|link| link.spacing),
        }
    }

    /// EPUB books on the shelf by the lower-case name of their file in Dropbox.
    /// Of two editions with one name the one added last is meant; its contents
    /// are compared with the file before anything is read or written.
    fn moon_holders(&self) -> BTreeMap<String, &Entry> {
        let mut holders = BTreeMap::new();
        for entry in self.books.values().filter(|e| e.format == "EPUB" && !e.hidden) {
            let Some(name) = self.dropbox_name(&entry.id) else { continue };
            let holder = holders.entry(name.to_lowercase()).or_insert(entry);
            if entry.added_at > holder.added_at {
                *holder = entry;
            }
        }
        holders
    }

    /// The books Moon+ Reader may know, by the name of their file.
    pub fn moon_names(&self) -> BTreeMap<String, moon::BookVersion> {
        self.moon_holders()
            .into_iter()
            .map(|(name, entry)| (name, self.moon_version(entry)))
            .collect()
    }

    /// Revisions of `.po` files that need no second look.
    pub fn moon_seen(&self) -> BTreeMap<String, String> {
        let mut seen: BTreeMap<String, String> = self
            .reading
            .moon_links
            .iter()
            // Links of older versions do not know when their file was written: looked at once more.
            .filter(|(_, link)| link.modified > 0)
            .map(|(id, link)| (id.clone(), link.revision.clone()))
            .collect();
        for (id, (revision, _)) in &self.reading.moon_unreadable {
            seen.insert(id.clone(), revision.clone());
        }
        seen
    }

    /// Books Moon+ Reader shares, with what their `.po` files last said.
    pub fn moon_links(&self) -> &BTreeMap<String, moon::Link> {
        &self.reading.moon_links
    }

    /// Judges what the progress file says, see `moon::Link::sift`.
    pub fn moon_sift(&self, records: &mut [Progress], told: &BTreeMap<String, moon::Link>) {
        moon::Link::sift(records, told, &self.reading.moon_links, &self.reading.progress);
    }

    /// Books whose place Moon+ Reader has not heard of: the open one first, then
    /// those it shares that were read on without a network and closed since.
    pub fn moon_due(&self, current: Option<&str>) -> Vec<String> {
        let shared = self.reading.moon_links.keys().map(String::as_str).filter(|id| Some(*id) != current);
        current
            .into_iter()
            .chain(shared)
            .filter(|id| self.moon_write_request(id).is_some())
            .map(str::to_owned)
            .collect()
    }

    /// Takes over new tablet positions: an unmoved device follows the tablet,
    /// otherwise the side read most recently wins. Returns messages and the
    /// positions that were replaced (for the way back).
    pub fn apply_moon(&mut self, positions: Vec<MoonPosition>) -> Result<(Vec<String>, Vec<Progress>), String> {
        let mut log = Vec::new();
        let mut replaced = Vec::new();
        for incoming in positions {
            let Some(entry) = self.books.get(&incoming.book_id).cloned() else {
                continue;
            };
            let id = entry.id.clone();
            let found = match &incoming.target {
                Ok(found) => found.clone(),
                Err(error) => {
                    let known = (incoming.revision.clone(), incoming.modified);
                    if self.reading.moon_unreadable.insert(id, known.clone()) != Some(known) {
                        log.push(format!("Moon+ Reader · «{}»: {error}", entry.title));
                    }
                    continue;
                }
            };
            self.reading.moon_unreadable.remove(&id);
            let link = self.reading.moon_links.get(&id).cloned();
            let spacing = match &link {
                Some(link) if !found.decisive => link.spacing,
                _ => found.spacing,
            };
            let writer = incoming.writer();
            let by_orbit = writer == self.reading.device || moon::by_orbit(writer);
            let local = self.progress(&id).cloned();
            let read_at = local.as_ref().map_or(0, Progress::read_at);
            let decision = if !by_orbit {
                moon::incoming(&found, incoming.modified, local.as_ref(), link.as_ref())
            } else if read_at == 0 {
                // The progress file does not know the book: this is better than its beginning.
                moon::Incoming::Adopt
            } else {
                // The progress file has told more about it already.
                moon::Incoming::Keep
            };
            let (chapter, offset) = match (&decision, &local) {
                (moon::Incoming::Record, Some(local)) => (local.chapter, local.offset),
                _ => (found.chapter, found.offset),
            };
            let mut link = moon::Link {
                revision: incoming.revision.clone(),
                chapter,
                offset,
                spacing,
                modified: incoming.modified,
                by_orbit,
                agreed: Some(0),
                writer: writer.to_owned(),
            };
            if decision != moon::Incoming::Adopt {
                if let Some(local) = local.filter(|local| link.holds(local.chapter, local.offset)) {
                    // Opened there again in Moon+ Reader: that is later than what a third
                    // device read in between. Or version 0.4.0 took the place over here and
                    // noted the hour of that: the file knows better when it was read.
                    if !by_orbit && (incoming.modified > local.updated_at || (!local.timed && incoming.modified > 0)) {
                        let record = self.record(&id)?;
                        (record.updated_at, record.timed) = (incoming.modified, true);
                        self.reading.dirty = true;
                    } else if by_orbit && !local.timed && writer != self.reading.device && (1..local.updated_at).contains(&incoming.modified) {
                        // The same, taken over from another Orbit device: read there before
                        // the file was written.
                        self.record(&id)?.updated_at = incoming.modified;
                        self.reading.dirty = true;
                    }
                    link.agreed = Some(self.reading.progress[&id].updated_at);
                }
                self.reading.moon_links.insert(id, link);
                continue;
            }
            self.moon_refused.remove(&id);
            if let Some(old) = local.filter(|old| old.read_at() > 0) {
                replaced.push(old.clone());
                progress::archive(&mut self.reading.archive, old);
            }
            let record = self.record(&id)?;
            (record.chapter, record.offset) = (found.chapter, found.offset);
            self.touch(&id)?;
            // It was read when the tablet says, not now: a page read here or on a third
            // device since then must not lose to a mere exchange. What another Orbit
            // device wrote for Moon+ Reader is only a hint, until the progress file tells
            // more: any reading is better.
            let stamp = if by_orbit { 0 } else { incoming.modified.max(read_at + 1) };
            self.record(&id)?.updated_at = stamp;
            link.agreed = Some(stamp);
            self.reading.moon_links.insert(id.clone(), link);
            log.push(format!(
                "Moon+ Reader · «{}»: открыта позиция планшета, {:.1}%",
                entry.title,
                self.reading.progress[&id].percent * 100.
            ));
        }
        self.save()?;
        Ok((log, replaced))
    }

    /// The position of a book to send to Moon+ Reader, if it moved since the
    /// two last agreed and Moon+ did not refuse exactly this place before.
    pub fn moon_write_request(&self, id: &str) -> Option<moon::WriteRequest> {
        let entry = self.books.get(id)?;
        let progress = self.progress(id)?;
        if entry.format != "EPUB" || entry.moon_chapters.is_empty() {
            return None;
        }
        let here = (progress.chapter, progress.offset);
        let link = self.reading.moon_links.get(id);
        let mut expected = link.map(|link| link.revision.clone());
        if let Some((revision, modified)) = self.reading.moon_unreadable.get(id) {
            // A tablet file we could not read is replaced only by newer reading here.
            if *modified >= progress.updated_at {
                return None;
            }
            expected = Some(revision.clone());
        } else if link.map_or(here == (0, 0), |link| link.holds(here.0, here.1)) {
            return None;
        }
        if self.moon_refused.get(id) == Some(&here) {
            return None;
        }
        let name = self.dropbox_name(id)?;
        if self.moon_holders().get(&name.to_lowercase())?.id != id {
            return None;
        }
        Some(moon::WriteRequest {
            name,
            book: self.moon_version(entry),
            progress: progress.clone(),
            device: self.reading.device.clone(),
            expected_revision: expected,
        })
    }

    /// Records the result of a `.po` write.
    pub fn moon_written(&mut self, written: moon::Written) -> Result<bool, String> {
        let place = (written.chapter, written.offset);
        match written.result? {
            moon::Offered::Saved { revision, modified } => {
                self.moon_refused.remove(&written.book_id);
                self.reading.moon_links.insert(
                    written.book_id,
                    moon::Link {
                        revision,
                        chapter: place.0,
                        offset: place.1,
                        spacing: written.spacing,
                        modified,
                        by_orbit: true,
                        agreed: Some(written.read_at),
                        writer: self.reading.device.clone(),
                    },
                );
                self.save()?;
                Ok(true)
            }
            moon::Offered::Nobody => {
                self.moon_refused.insert(written.book_id.clone(), place);
                // Without a `.po` file the progress file alone decides about the book.
                if self.reading.moon_links.remove(&written.book_id).is_some() {
                    self.save()?;
                }
                Ok(false)
            }
            moon::Offered::Refused(error) => {
                self.moon_refused.insert(written.book_id, place);
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        let dir = PathBuf::from(format!("target/test-fixtures/shelf-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_book_is_stored_as_files_and_read_back_identically() {
        let dir = folder();
        let bytes = books::golden::epub();
        let parsed = books::import_bytes(Path::new("golden.epub"), "golden.epub", &bytes).unwrap();
        let mut shelf = Shelf::open(&dir, "android").unwrap();
        let device = shelf.device().to_owned();
        assert!(device.starts_with("android-"));
        let entry = shelf.add("golden.epub", &bytes).unwrap();
        assert_eq!(entry.text_revision, crate::text_revision(&parsed));
        assert_eq!(entry.chapters.len(), parsed.chapters.len());
        // Adding the same file again changes nothing.
        assert_eq!(shelf.add("other-name.epub", &bytes).unwrap().added_at, entry.added_at);

        // A new process sees the same library and the same device.
        let shelf = Shelf::open(&dir, "android").unwrap();
        assert_eq!(shelf.device(), device);
        let entry = shelf.books()[0].clone();
        assert_eq!(entry.toc.len(), parsed.toc.len());
        let texts: Vec<String> = (0..entry.chapters.len())
            .map(|index| shelf.chapter(&entry.id, index).unwrap().text)
            .collect();
        assert_eq!(
            books::text_revision(texts.iter().map(String::as_str)),
            entry.text_revision
        );
        let chapter = shelf.chapter(&entry.id, 1).unwrap();
        assert_eq!(chapter.anchors, parsed.chapters[1].anchors);
        assert_eq!(chapter.images.len(), 1);
        let image = &chapter.images[0];
        assert_eq!(chapter.text.chars().nth(image.offset), Some('\u{fffc}'));
        assert_eq!(
            fs::read(shelf.image_path(&entry.id, &image.file)).unwrap(),
            b"not really a png"
        );
        assert_eq!(fs::read(shelf.source_path(&entry.id)).unwrap(), bytes);
        assert!(shelf.chapter(&entry.id, 99).is_err());
        assert!(shelf.chapter("../../etc", 0).is_err());
    }

    #[test]
    fn edits_are_kept_and_older_books_get_their_series_read() {
        let dir = folder();
        let bytes = books::golden::fb2();
        let mut shelf = Shelf::open(&dir, "android").unwrap();
        let entry = shelf.add("golden.fb2", &bytes).unwrap();
        assert_eq!(entry.meta, Some(FileMeta::default()));
        let card = shelf
            .set_edits(
                &entry.id,
                Edits {
                    series: Some("Мой цикл".into()),
                    series_index: Some(2.),
                    tags: Some(vec!["тест".into()]),
                    favorite: true,
                    ..Edits::default()
                },
            )
            .unwrap();
        assert_eq!((card.series.as_deref(), card.series_index, card.favorite), (Some("Мой цикл"), Some(2.), true));

        // A book stored before series were read gets them from its original.
        let path = dir.join("books").join(&entry.id).join("book.json");
        let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        old.as_object_mut().unwrap().remove("meta");
        fs::write(&path, serde_json::to_vec(&old).unwrap()).unwrap();
        let mut shelf = Shelf::open(&dir, "android").unwrap();
        assert!(shelf.book(&entry.id).unwrap().meta.is_none());
        assert_eq!(shelf.fill_meta(), 1);
        assert_eq!(shelf.fill_meta(), 0);
        let card = &shelf.cards()[0];
        assert_eq!((card.series.as_deref(), card.tags.as_slice()), (Some("Мой цикл"), ["тест".to_owned()].as_slice()));

        // Taken off the shelf but kept: gone from lists, back when added again.
        shelf.hide(&entry.id).unwrap();
        assert!(shelf.books().is_empty() && shelf.cards().is_empty());
        assert!(shelf.chapter(&entry.id, 0).is_ok());
        let shelf = &mut Shelf::open(&dir, "android").unwrap();
        assert!(shelf.books().is_empty());
        assert!(!shelf.add("golden.fb2", &bytes).unwrap().hidden);
        assert_eq!(shelf.books().len(), 1);
    }

    #[test]
    fn a_page_is_not_written_over_a_place_the_reader_has_not_seen() {
        let mut shelf = Shelf::open(&folder(), "android").unwrap();
        let id = shelf.add("golden.epub", &books::golden::epub()).unwrap().id;
        let place = |shelf: &Shelf| shelf.progress(&id).map(|p| (p.chapter, p.offset)).unwrap();
        assert_eq!(shelf.move_position(&id, (0, 0), (1, 5), true).unwrap().unwrap().offset, 5);
        // Another device has read on, and the page is turned here before anybody knew.
        let mut elsewhere = shelf.snapshot();
        elsewhere.progress[0].updated_at += 60;
        (elsewhere.progress[0].chapter, elsewhere.progress[0].offset) = (2, 7);
        shelf.merge(elsewhere).unwrap();
        assert!(shelf.move_position(&id, (1, 5), (1, 9), true).unwrap().is_none());
        assert!(shelf.confirm_position(&id, (1, 5)).unwrap().is_none());
        assert_eq!(place(&shelf), (2, 7));
        // Now it is known, and reading goes on from there. Beyond the end is the end.
        assert!(shelf.move_position(&id, (2, 7), (2, 1_000_000), true).unwrap().is_some());
        assert!(shelf.move_position(&id, (2, 1_000_000), (1, 9), true).unwrap().is_some());
        assert_eq!(place(&shelf), (1, 9));
    }

    #[test]
    fn a_page_turned_before_the_answer_of_the_others_gives_way_to_what_they_read() {
        let mut shelf = Shelf::open(&folder(), "android").unwrap();
        let id = shelf.add("golden.epub", &books::golden::epub()).unwrap().id;
        let place = |shelf: &Shelf| shelf.progress(&id).map(|p| (p.chapter, p.offset)).unwrap();
        // Read here a while ago, and later elsewhere.
        shelf.set_position(&id, 1, 5).unwrap();
        shelf.reading.progress.get_mut(&id).unwrap().updated_at -= 3600;
        let mut elsewhere = shelf.snapshot();
        elsewhere.progress[0].updated_at += 600;
        (elsewhere.progress[0].chapter, elsewhere.progress[0].offset) = (2, 7);
        // The book opens and two pages are turned before the answer.
        let read = shelf.progress(&id).unwrap().updated_at;
        for (from, to) in [((1, 5), (1, 7)), ((1, 7), (1, 9))] {
            assert!(shelf.move_position(&id, from, to, false).unwrap().is_some());
        }
        assert_eq!((place(&shelf), shelf.progress(&id).unwrap().updated_at), ((1, 9), read + 1));
        let early = shelf.snapshot();
        shelf.merge(elsewhere.clone()).unwrap();
        assert_eq!(place(&shelf), (2, 7));
        // "No, I stay here", still before the end of the exchange: later than that place.
        shelf.move_position(&id, (2, 7), (1, 9), false).unwrap();
        assert!(shelf.merge(elsewhere.clone()).unwrap().is_empty());
        assert_eq!((place(&shelf), shelf.progress(&id).unwrap().updated_at), ((1, 9), read + 601));
        // Had the answer been that nobody read on, the page would count from then on.
        let mut other = Shelf::open(&folder(), "android").unwrap();
        other.add("golden.epub", &books::golden::epub()).unwrap();
        other.merge(early).unwrap();
        assert!(other.confirm_position(&id, (1, 9)).unwrap().is_some());
        other.merge(elsewhere).unwrap();
        assert_eq!(place(&other), (1, 9));
    }

    #[test]
    fn position_bookmarks_and_statistics_survive_a_restart() {
        let dir = folder();
        let mut shelf = Shelf::open(&dir, "android").unwrap();
        let id = shelf.add("golden.fb2", &books::golden::fb2()).unwrap().id;
        assert!(shelf.progress(&id).is_none());
        assert_eq!(shelf.opened(&id).unwrap().offset, 0);
        assert!(!shelf.dirty());
        let saved = shelf.set_position(&id, 2, 10).unwrap();
        assert_eq!((saved.chapter, saved.offset), (2, 10));
        assert!(saved.percent > 0. && saved.percent < 1.);
        assert_eq!(saved.device, shelf.device());
        // Out of range values are clamped instead of corrupting the record.
        let end = shelf.set_position(&id, 99, 1_000_000).unwrap();
        assert_eq!(end.chapter, shelf.book(&id).unwrap().chapters.len() - 1);
        assert_eq!(end.percent, 1.);
        shelf.set_position(&id, 2, 10).unwrap();
        assert!(shelf.toggle_bookmark(&id, 1, 5).unwrap());
        assert!(shelf.toggle_bookmark(&id, 0, 7).unwrap());
        assert!(!shelf.toggle_bookmark(&id, 1, 5).unwrap());
        shelf.add_reading(&id, 90.04, 300, 2026122223).unwrap();
        shelf.add_reading(&id, 30., 100, 2026122300).unwrap();
        assert!(shelf.dirty());

        let mut shelf = Shelf::open(&dir, "android").unwrap();
        let found = shelf.progress(&id).unwrap();
        assert_eq!((found.chapter, found.offset), (2, 10));
        assert_eq!(found.bookmarks, [(0, 7)]);
        assert_eq!(shelf.last_book(), Some(id.as_str()));
        let own = shelf.statistics(&id)[shelf.device()];
        assert_eq!((own.seconds, own.words), (120., 400));
        let hours = &shelf.history()[&id][shelf.device()];
        assert_eq!(hours[&2026122223], history::Slot(90., 300));
        assert_eq!(hours[&2026122300], history::Slot(30., 100));
        // Publishing the current state clears the flag; a later change sets it.
        let sent = shelf.snapshot();
        assert_eq!(sent.progress.len(), 1);
        shelf.published(&sent).unwrap();
        assert!(!shelf.dirty());
        shelf.set_position(&id, 2, 11).unwrap();
        shelf.published(&sent).unwrap();
        assert!(shelf.dirty());
        // Reading on in the same place is a change the others have to get too.
        let sent = shelf.snapshot();
        shelf.add_reading(&id, 5., 0, 2026122300).unwrap();
        shelf.published(&sent).unwrap();
        assert!(shelf.dirty());
        shelf.published(&shelf.snapshot()).unwrap();
        assert!(!shelf.dirty());
        // A nonsensical hour is counted, only without a date.
        shelf.add_reading(&id, 5., 1, 0).unwrap();
        assert_eq!(shelf.all_statistics()[&id][shelf.device()].seconds, 130.);
        assert_eq!(shelf.history()[&id][shelf.device()].len(), 2);
    }

    #[test]
    fn a_library_copied_to_another_device_counts_on_its_own() {
        let (first, second) = (folder(), folder());
        let mut phone = Shelf::open(&first, "android").unwrap();
        let id = phone.add("golden.fb2", &books::golden::fb2()).unwrap().id;
        phone.add_reading(&id, 3600., 9000, 2026122020).unwrap();
        let old = phone.device().to_owned();
        // The first start with marks: the library is ours and stays as it is.
        phone.settle("phone", 1).unwrap();
        phone.settle("phone", 1).unwrap();
        assert_eq!(phone.device(), old);

        // A new tablet is set up from the phone, books and all.
        fs::copy(first.join("reading.json"), second.join("reading.json")).unwrap();
        let mut tablet = Shelf::open(&second, "android").unwrap();
        tablet.add("golden.fb2", &books::golden::fb2()).unwrap();
        tablet.settle("tablet", 1).unwrap();
        assert!(tablet.device() != old && tablet.device().starts_with("android-"));
        assert_eq!(tablet.statistics(&id)[&old], Counters { seconds: 3600., words: 9000 });

        // Both are read in the same hour: twenty minutes and half an hour.
        phone.add_reading(&id, 1200., 3000, 2026122220).unwrap();
        tablet.add_reading(&id, 1800., 4500, 2026122220).unwrap();
        for _ in 0..2 {
            let (from_phone, from_tablet) = (phone.snapshot(), tablet.snapshot());
            phone.merge(from_tablet).unwrap();
            tablet.merge(from_phone).unwrap();
        }
        for shelf in [&phone, &tablet] {
            let mut total = Counters::default();
            shelf.statistics(&id).into_values().for_each(|device| total.add(device));
            assert_eq!(total, Counters { seconds: 6600., words: 16_500 });
            let hour: f64 = shelf.history()[&id].values().filter_map(|h| h.get(&2026122220)).map(|slot| slot.0).sum();
            assert_eq!(hour, 3000.);
        }
        // The next start changes nothing any more.
        let mut again = Shelf::open(&second, "android").unwrap();
        again.settle("tablet", 1).unwrap();
        assert_eq!(again.device(), tablet.device());

        // The same with a version that did not leave marks: the app was installed
        // on the new device after the books had been added on the old one.
        let third = folder();
        let mut kept: serde_json::Value = serde_json::from_slice(&fs::read(first.join("reading.json")).unwrap()).unwrap();
        kept["installation"] = "".into();
        fs::write(third.join("reading.json"), kept.to_string()).unwrap();
        let mut ours = Shelf::open(&third, "android").unwrap();
        ours.add("golden.fb2", &books::golden::fb2()).unwrap();
        ours.settle("same device, new version", now() - 60).unwrap();
        assert_eq!(ours.device(), old);
        fs::write(third.join("reading.json"), kept.to_string()).unwrap();
        let mut copy = Shelf::open(&third, "android").unwrap();
        copy.settle("another device", now() + 60).unwrap();
        assert_ne!(copy.device(), old);
        assert_eq!(copy.statistics(&id)[&old], phone.statistics(&id)[&old]);
    }

    #[test]
    fn a_library_from_before_the_history_opens_as_it_was() {
        let dir = folder();
        fs::write(dir.join("reading.json"), r#"{"device":"android-1","seconds":{"b":90.5},"words":{"b":7}}"#).unwrap();
        let shelf = Shelf::open(&dir, "android").unwrap();
        assert!(shelf.history().is_empty());
        assert_eq!(shelf.all_statistics()["b"]["android-1"], Counters { seconds: 90.5, words: 7 });
    }

    #[test]
    fn a_newer_position_from_another_device_is_adopted_with_a_way_back() {
        let dir = folder();
        let mut shelf = Shelf::open(&dir, "android").unwrap();
        let entry = shelf.add("golden.fb2", &books::golden::fb2()).unwrap();
        let id = entry.id.clone();
        shelf.set_position(&id, 1, 3).unwrap();
        let mut remote = shelf.progress(&id).unwrap().clone();
        remote.device = "desktop-1".into();
        (remote.chapter, remote.offset) = (3, 4);
        remote.updated_at += 60;
        let mut statistics = ByBook::new();
        statistics.entry(id.clone()).or_default().insert(
            "desktop-1".into(),
            Counters { seconds: 600., words: 2200 },
        );
        let snapshot = Snapshot { version: 1, progress: vec![remote.clone()], statistics, edits: Default::default(), history: Default::default(), marks: Default::default() };
        let replaced = shelf.merge(snapshot.clone()).unwrap();
        assert_eq!(replaced.len(), 1);
        assert_eq!((replaced[0].chapter, replaced[0].offset), (1, 3));
        assert_eq!(shelf.progress(&id).unwrap().device, "desktop-1");
        assert_eq!(shelf.statistics(&id)["desktop-1"].words, 2200);
        // The same report again is not a move.
        assert!(shelf.merge(snapshot).unwrap().is_empty());
        // A position for another text of the book is not shown as ours.
        remote.text_revision = Some("another".into());
        remote.updated_at += 60;
        (remote.chapter, remote.offset) = (4, 0);
        let foreign = Snapshot { version: 1, progress: vec![remote], statistics: ByBook::new(), edits: Default::default(), history: Default::default(), marks: Default::default() };
        assert!(shelf.merge(foreign).unwrap().is_empty());
        assert_eq!(shelf.progress(&id).unwrap().chapter, 3);
        // Removing the book keeps its position for the next time.
        shelf.remove(&id).unwrap();
        assert!(shelf.books().is_empty());
        assert!(shelf.progress(&id).is_none());
        shelf.add("golden.fb2", &books::golden::fb2()).unwrap();
        assert_eq!(shelf.progress(&id).unwrap().chapter, 3);
    }
}
