//! The library of one device on disk, for apps that cannot keep every book
//! in memory. Each book has its own folder:
//!
//! ```text
//! reading.json            positions, bookmarks, statistics, hours, device id
//! books/<id>/book.json    description of the book without its text
//! books/<id>/source       the original file, for re-reading by a newer parser; a book of the
//!                         old Windows library may be without it, see `legacy`
//! books/<id>/c<n>.json    one chapter: text, illustrations, anchors, emphasis, links, tables and lists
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
    partner::{Contents, File as RemoteFile, Kind},
    progress::{self, Local, Progress, Snapshot},
    statistics::{ByBook, Counters},
    trouble::{Code, Line, Trouble},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Mutex, OnceLock,
    },
    time::{SystemTime, UNIX_EPOCH},
};

mod files;
pub use files::{move_patiently, read_patiently, FileFacts};
pub(crate) use files::{plain_path, read_file, safe_name};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChapterEntry {
    pub title: String,
    /// Length of the text in characters.
    pub length: usize,
    /// The title is not that of the file, see `books::Chapter`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unnamed: bool,
}

/// A book on the shelf: everything except the chapter texts.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    /// File digests in installation order. The first file gave the book its permanent id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub editions: Vec<String>,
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
    /// How many chapters of the file cannot be read, beside those in `chapters`.
    #[serde(default, skip_serializing_if = "is_none")]
    pub missing: usize,
}

fn is_none(count: &usize) -> bool {
    *count == 0
}

impl Entry {
    pub fn file_id(&self) -> &str {
        self.editions.last().unwrap_or(&self.id)
    }

    /// By which every cloud knows the file of this book.
    pub fn contents(&self) -> Contents {
        Contents { sha256: Some(self.file_id().to_owned()), dropbox: self.dropbox_hash.clone() }
    }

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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StoredChapter {
    pub title: String,
    pub text: String,
    #[serde(default)]
    pub images: Vec<StoredImage>,
    #[serde(default)]
    pub anchors: BTreeMap<String, usize>,
    /// Words that are set in another way than the rest, and words that lead somewhere in the
    /// book, both by characters of `text`: see `books::Chapter`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<books::Run>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<books::Link>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub typed: bool,
    /// Cells of tables, items of lists, lines of programs, headings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<books::Form>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unnamed: bool,
}

/// `reading.json`.
#[derive(Clone, Serialize, Deserialize, Default)]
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
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    stat_links: BTreeMap<String, String>,
    #[serde(skip)]
    grouped_history: OnceLock<History>,
    /// Bookmarks of every device, with the time each was set or taken away.
    #[serde(deserialize_with = "marks::lenient")]
    pub marks: Marks,
    pub archive: Vec<Progress>,
    pub last_book: Option<String>,
    /// When a book was opened here last, by the clock of this device. Pages have times of their own.
    #[serde(skip_serializing_if = "is_never")]
    last_opened_at: u64,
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
    /// Retained when a book is removed, just like its edits and places.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    aliases: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    dropbox_files: BTreeMap<String, (String, String, String)>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    deferred: BTreeMap<String, String>,
    /// Places in the new text of books that are just being read anew, see `read_anew`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    moving: BTreeMap<String, Progress>,
    /// Pages that were turned here and that the other devices were not asked about since, by
    /// book: when each was read. Until then its place says an earlier time, see `move_position`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    unsure: BTreeMap<String, u64>,
    /// The place each of these pages was turned from, and its text: the reader has seen that one,
    /// see `give_way`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    turned_from: BTreeMap<String, (String, usize, usize)>,
    /// What this shelf remembers of each cloud, by `Kind::key`: a name that a later version has
    /// written must not make the whole file unreadable.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    clouds: BTreeMap<String, Known>,
}

/// What a shelf remembers of a cloud.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    /// SHA-256 of what it was told last.
    #[serde(skip_serializing_if = "String::is_empty")]
    told: String,
    /// Since when it has been asked in vain while another cloud answered; 0 when it answers.
    #[serde(skip_serializing_if = "is_never")]
    silent_since: u64,
    /// The progress files there whose contents are in here already, by their SHA-256. They are
    /// written down together with what they have brought, and are not heard again: the file of a
    /// phone in a drawer lies there for ever, and would hold back a page for ever.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    taken: BTreeSet<String>,
}

/// A cloud that has been silent for longer than this is not waited for, see `Shelf::waits_for`.
pub const SILENT: u64 = 24 * 3600;

/// The progress files of one cloud, for `Shelf::take`.
pub(crate) struct Files<'a> {
    pub cloud: Kind,
    /// All that lie there, and those that were heard now, by their SHA-256.
    pub listed: &'a BTreeSet<String>,
    pub heard: BTreeSet<String>,
}

fn is_never(time: &u64) -> bool {
    *time == 0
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

    /// There is another text on the shelf: a place that did not fit before may fit now, so every file is heard once more.
    fn hear_anew(&mut self) -> bool {
        let taken = self.clouds.values_mut().map(|cloud| std::mem::take(&mut cloud.taken));
        taken.filter(|taken| !taken.is_empty()).count() > 0
    }

    /// The page of this book has got its answer, or is another one now.
    fn waits_no_more(&mut self, book: &str) {
        self.unsure.remove(book);
        self.turned_from.remove(book);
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
    /// Progress files that cannot be read, as they were told of last.
    broken: BTreeMap<Kind, BTreeSet<String>>,
    /// For checks: there is no disk, see `in_memory`.
    in_memory: bool,
}

/// How many seconds the clock of the shelves runs ahead: only checks move it.
static AHEAD: AtomicU64 = AtomicU64::new(0);

/// For checks: from now on it is so much later for every shelf of this process. So reading at
/// different times can be tried without waiting for it.
#[doc(hidden)]
pub fn later(seconds: u64) {
    AHEAD.fetch_add(seconds, Ordering::Relaxed);
}

/// Seconds since 1970: the clock by which places, bookmarks and names are noted.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        + AHEAD.load(Ordering::Relaxed)
}

/// Writes a file so that a crash or a power cut leaves the old one or the new one, never half of
/// it: the new one is on the disk before it takes the place of the old one.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Trouble> {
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
    result.map_err(|e| Trouble::new(Code::Save).because(e))
}

pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), Trouble> {
    write_atomic(path, &serde_json::to_vec(value).map_err(|e| e.to_string())?)
}

pub(crate) fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<T, String> {
    serde_json::from_slice(&read_patiently(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Book ids are SHA-256 digests; anything else must not reach the file system.
pub(crate) fn checked_id(id: &str) -> Result<&str, Trouble> {
    if id.is_empty() || id.len() > 80 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(Code::UnknownBook.into());
    }
    Ok(id)
}

/// Does the work for every number below `count` on a few threads: a book is hundreds of small
/// files, and waiting for the disk after each of them takes most of the time.
fn side_by_side(count: usize, work: impl Fn(usize) -> Result<(), Trouble> + Sync) -> Result<(), Trouble> {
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
        threads.into_iter().map(|thread| thread.join().unwrap_or_else(|_| Err(Code::SaveBook.into()))).fold(own, Result::and)
    })
}

/// Writes the chapters and pictures of a book into a new folder, and its file when there is
/// one. `book.json` is left to the caller: it comes last, a folder without it is unfinished.
pub(crate) fn unpack(folder: &Path, book: &Book, bytes: Option<&[u8]>) -> Result<Entry, Trouble> {
    use base64::Engine;
    let images = folder.join("img");
    fs::create_dir_all(&images).map_err(|e| Trouble::new(Code::SaveBook).because(e))?;
    // The same picture is often used many times; store it once. One that is no picture is left
    // out, one that cannot be written (a full disk) is a failure of the whole book.
    let save_image = |data: &str| -> Result<Option<String>, Trouble> {
        if book.format == "PDF" && books::pages::dimensions(data).is_some() {
            return Ok(Some(data.to_owned()));
        }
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
            runs: chapter.runs.clone(),
            links: chapter.links.clone(),
            typed: chapter.typed,
            forms: chapter.forms.clone(),
            unnamed: chapter.unnamed,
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
        editions: Vec::new(),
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
                unnamed: c.unnamed,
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
        missing: book.missing,
    })
}

/// Every book there is, by its id. A shelf may have a thousand of them, each with a file of its own.
fn entries(root: &Path) -> Result<BTreeMap<String, Entry>, Trouble> {
    let folders: Vec<_> = fs::read_dir(root).map_err(|e| Trouble::new(Code::Library).because(e))?.flatten().collect();
    let books = Mutex::new(BTreeMap::new());
    side_by_side(folders.len(), |n| {
        // Folders of interrupted imports have no book.json and are skipped.
        if let Ok(entry) = read_json::<Entry>(&folders[n].path().join("book.json")) {
            if folders[n].file_name().to_str() == Some(entry.id.as_str()) {
                books.lock().unwrap_or_else(|broken| broken.into_inner()).insert(entry.id.clone(), entry);
            }
        }
        Ok(())
    })?;
    Ok(books.into_inner().unwrap_or_else(|broken| broken.into_inner()))
}

impl Shelf {
    /// Opens the library in `dir`, creating it on the first start. The device
    /// identifier used in the statistics is created once and kept.
    pub fn open(dir: &Path, device_prefix: &str) -> Result<Self, Trouble> {
        let root = dir.join("books");
        fs::create_dir_all(&root).map_err(|e| Trouble::new(Code::Library).because(e))?;
        let reading_path = dir.join("reading.json");
        // Neither a damaged file nor one that cannot be read now may be silently replaced by an
        // empty one: only where there is none a library begins.
        let mut reading: Reading = match read_patiently(&reading_path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| Trouble::new(Code::PlacesDamaged).because(e))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Reading::default(),
            Err(e) => return Err(Trouble::new(Code::PlacesHeld).because(e)),
        };
        // Up to version 0.4.0 bookmarks were only listed in the positions.
        for record in reading.progress.values() {
            marks::learn(&mut reading.marks, &record.book_id, record.text(), &record.bookmarks);
        }
        files::tidy(&root);
        let mut books = entries(&root)?;
        files::finish_adoption(dir, &reading, &mut books)?;
        let mut shelf = Self {
            dir: dir.to_path_buf(),
            books,
            reading: Reading::default(),
            moon_refused: BTreeMap::new(),
            broken: BTreeMap::new(),
            in_memory: false,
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

    /// A mark for an installation that has none yet, see `settle`: no two are alike.
    pub fn new_mark() -> String {
        format!("{:032x}", rand::random::<u128>())
    }

    /// Tells a library that was copied to another device (a phone set up from
    /// another one, a restored backup) from the original. `mark` belongs to this
    /// installation of the app and is never part of a copy. Two devices with one
    /// id would take each other's reading for their own and keep only the larger
    /// part, so the copy goes on under a new id; what was read before the copy
    /// stays with the old one. `installed_at` is when the app was first installed
    /// here (0 when nobody knows): a library of a version without marks that
    /// holds something older was copied as well.
    pub fn settle(&mut self, mark: &str, installed_at: u64) -> Result<(), Trouble> {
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
            // Pages that wait for an answer were turned in this library, and it is the one to tell of them.
            for id in self.reading.unsure.keys() {
                if let Some(place) = self.reading.progress.get_mut(id) {
                    place.device.clone_from(&self.reading.device);
                }
            }
            self.reading.dirty = true;
        }
        self.save()
    }

    fn book_dir(&self, id: &str) -> PathBuf {
        self.dir.join("books").join(id)
    }

    /// For checks: a shelf of these books that never touches a disk, so that thousands of rounds can be tried in a moment.
    #[doc(hidden)]
    pub fn in_memory(device: &str, books: &[Entry]) -> Self {
        let books = books.iter().map(|entry| (entry.id.clone(), entry.clone())).collect();
        Self { dir: PathBuf::new(), books, reading: Reading::new(device.to_owned()), moon_refused: BTreeMap::new(), broken: BTreeMap::new(), in_memory: true }
    }

    /// For checks: what such a shelf is after the program was started anew.
    #[doc(hidden)]
    pub fn started_anew(&self) -> Self {
        let written = serde_json::to_vec(&self.reading).expect("a file that can be written");
        let reading = serde_json::from_slice(&written).expect("a file that can be read");
        Self { reading, ..Self::in_memory(self.device(), &self.books.values().cloned().collect::<Vec<_>>()) }
    }

    fn save(&self) -> Result<(), Trouble> {
        if self.in_memory { Ok(()) } else { write_json(&self.dir.join("reading.json"), &self.reading) }
    }

    /// Writes down once more what is known about the reading: after a change that could not be
    /// saved (a full disk) it is only in the memory, and the next change may come much later.
    pub fn keep(&self) -> Result<(), Trouble> {
        self.save()
    }

    /// Books, the most recently read first, then the most recently added.
    pub fn books(&self) -> Vec<&Entry> {
        let mut list: Vec<&Entry> = self.books.values().filter(|e| !e.hidden).collect();
        list.sort_by_key(|entry| {
            let read = self.reading.progress.get(&entry.id).map_or(0, |p| self.time_of(p));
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
        self.books.values().filter(|e| !e.hidden).map(|entry| self.card(entry)).collect()
    }

    fn card(&self, entry: &Entry) -> Card {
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
            card.read_at = if p.updated_at > 0 { self.time_of(p) } else { entry.added_at };
            card.percent = p.percent;
            card.started = p.chapter != 0 || p.offset != 0;
        }
        card
    }

    /// Saves what the reader changed in the description of a book. Only the
    /// differences from the file are kept.
    pub fn set_edits(&mut self, id: &str, edits: Edits) -> Result<Card, Trouble> {
        let id = checked_id(id)?;
        let entry = self.books.get_mut(id).ok_or(Code::UnknownBook)?;
        let meta = entry.meta.clone().unwrap_or_default();
        entry.edits = Edits {
            // Later than what it replaces, also when that comes from a device whose clock runs ahead.
            updated_at: now().max(entry.edits.updated_at + 1),
            ..edits.normalized(&entry.title, &entry.author, &meta, &entry.description)
        };
        self.write_entry(id)?;
        // The other devices get the change with the next exchange.
        self.reading.dirty = true;
        self.save()?;
        // Also of a book that was taken off the shelf meanwhile.
        Ok(self.card(self.book(id)?))
    }

    pub fn book(&self, id: &str) -> Result<&Entry, Trouble> {
        self.books.get(id).ok_or(Code::UnknownBook.into())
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
    pub fn add(&mut self, filename: &str, bytes: &[u8]) -> Result<Entry, Trouble> {
        self.add_parsed(filename, bytes, None)
    }

    /// The same for somebody who has parsed the file before he took the shelf: that takes
    /// seconds, and nobody else gets to the shelf meanwhile.
    pub fn add_parsed(&mut self, filename: &str, bytes: &[u8], parsed: Option<Book>) -> Result<Entry, Trouble> {
        self.add_edition(filename, bytes, parsed, None)
    }

    fn identity(&self, digest: &str) -> Option<&str> {
        self.books.values().find(|e| e.id == digest || e.editions.iter().any(|v| v == digest))
            .map(|e| e.id.as_str()).or_else(|| self.reading.aliases.get(digest).map(String::as_str))
    }

    pub(crate) fn add_edition(&mut self, filename: &str, bytes: &[u8], parsed: Option<Book>, linked: Option<&str>) -> Result<Entry, Trouble> {
        let digest = books::digest(bytes);
        let known = self.identity(&digest);
        if linked.is_some_and(|id| known.is_some_and(|found| id != found)
            || self.books.get(id).is_some_and(|e| e.file_id() != digest)) {
            // Only a confirmed update may change the installed file.
            return Err(Code::ChangedSince.into());
        }
        let id = checked_id(known.or(linked).unwrap_or(&digest))?.to_owned();
        if self.books.get(&id).is_some_and(|e| e.file_id() == digest) {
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
        let book = match parsed.filter(|book| book.id == digest) {
            Some(book) => book,
            None => books::import_bytes(&folder.join("source"), filename, bytes)?,
        };
        let result = unpack(&staging, &book, Some(bytes)).and_then(|mut entry| {
            if digest != id {
                entry.editions.push(digest);
                entry.id.clone_from(&id);
            }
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
            return Err(Trouble::new(Code::SaveBook).because(error));
        }
        self.books.insert(id, entry.clone());
        self.reading.grouped_history.take();
        if self.reading.hear_anew() {
            // The book is there also when this cannot be written now.
            let _ = self.save();
        }
        Ok(entry)
    }

    /// Adds a file to a shelf that others need meanwhile: it is parsed before the shelf is
    /// taken, which takes seconds for a large one.
    pub fn add_beside(shelf: &Mutex<Self>, filename: &str, bytes: &[u8]) -> Result<Entry, Trouble> {
        let lock = || shelf.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let known = lock().identity(&books::digest(bytes)).is_some();
        let parsed = if known { None } else { Some(books::import_bytes(Path::new(filename), filename, bytes)?) };
        lock().add_parsed(filename, bytes, parsed)
    }

    fn write_entry(&self, id: &str) -> Result<(), Trouble> {
        let entry = self.books.get(id).ok_or(Code::UnknownBook)?;
        if self.in_memory { Ok(()) } else { write_json(&self.book_dir(id).join("book.json"), entry) }
    }

    /// Takes a book off the shelf but keeps it on the device: its files,
    /// position and bookmarks stay; adding or downloading it brings it back.
    pub fn hide(&mut self, id: &str) -> Result<(), Trouble> {
        let id = checked_id(id)?;
        self.books.get_mut(id).ok_or(Code::UnknownBook)?.hidden = true;
        self.write_entry(id)?;
        if self.reading.last_book.as_deref() == Some(id) {
            self.reading.last_book = None;
            self.save()?;
        }
        Ok(())
    }

    /// Puts a hidden book back on the shelf.
    pub fn unhide(&mut self, id: &str) -> Result<Entry, Trouble> {
        let id = checked_id(id)?;
        let entry = self.books.get_mut(id).ok_or(Code::UnknownBook)?;
        entry.hidden = false;
        let entry = entry.clone();
        self.write_entry(id)?;
        Ok(entry)
    }

    /// A book kept on the device but hidden from the shelf, by the contents of its file.
    pub fn hidden_by(&self, contents: &Contents) -> Option<String> {
        self.books.values().find(|entry| entry.hidden && entry.contents().is(contents)).map(|entry| entry.id.clone())
    }

    /// Deletes a book from the device. Its position, its bookmarks and what the reader
    /// wrote about it stay in `reading.json`, so adding the same file again continues
    /// where the reader stopped.
    pub fn remove(&mut self, id: &str) -> Result<(), Trouble> {
        let id = checked_id(id)?;
        let entry = self.books.get(id).ok_or(Code::UnknownBook)?;
        let (last, edits) = (self.reading.last_book.as_deref() == Some(id), entry.edits.clone());
        let edited = edits.updated_at > 0;
        if last {
            self.reading.last_book = None;
        }
        if edited {
            self.reading.foreign_edits.insert(id.to_owned(), edits);
        }
        for digest in &entry.editions {
            self.reading.aliases.insert(digest.clone(), id.to_owned());
        }
        if last || edited || !entry.editions.is_empty() {
            self.save()?;
        }
        // Without this file the rest is no book any more, wherever the deleting may stop. As long as
        // it is there the book is there, here and on the disk.
        let folder = self.book_dir(id);
        files::remove_patiently(&folder.join("book.json")).map_err(|e| Trouble::new(Code::DeleteBook).because(e))?;
        self.books.remove(id);
        self.reading.grouped_history.take();
        // A picture or a chapter that somebody just looks into (a virus scanner) is no reason to
        // keep the book: what cannot be deleted now is cleared up at the next start, see `tidy`.
        let aside = self.beside(id, "old");
        let _ = fs::remove_dir_all(if fs::rename(&folder, &aside).is_ok() { aside } else { folder });
        Ok(())
    }

    pub fn chapter(&self, id: &str, index: usize) -> Result<StoredChapter, Trouble> {
        let entry = self.book(checked_id(id)?)?;
        if index >= entry.chapters.len() {
            return Err(Code::NoChapter.into());
        }
        read_json(&self.book_dir(id).join(format!("c{index}.json")))
            .map_err(|e| Trouble::new(Code::ChapterUnreadable).because(e))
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

    /// When a book was opened here last: 0 when nobody has noted it.
    pub fn last_opened_at(&self) -> u64 {
        self.reading.last_opened_at
    }

    /// The position record of a book, created at its start when missing. A
    /// record made for another text of the book is archived first.
    fn record(&mut self, id: &str) -> Result<&mut Progress, Trouble> {
        let entry = self.books.get(id).ok_or(Code::UnknownBook)?;
        let fits = self
            .reading
            .progress
            .get(id)
            .is_none_or(|p| p.text_revision.as_deref() == Some(entry.text_revision.as_str()));
        if !fits {
            self.reading.waits_no_more(id);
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

    /// When a place was read, whatever its record says yet, see `move_position`.
    fn time_of(&self, place: &Progress) -> u64 {
        self.reading.unsure.get(&place.book_id).map_or(place.updated_at, |read_at| place.updated_at.max(*read_at))
    }

    /// Marks the record of a book as changed on this device just now.
    fn touch(&mut self, id: &str) -> Result<(), Trouble> {
        self.touch_only(id)?;
        self.save()
    }

    /// `touch` in the memory alone.
    fn touch_only(&mut self, id: &str) -> Result<(), Trouble> {
        let entry = self.books.get(id).ok_or(Code::UnknownBook)?.clone();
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
        self.reading.waits_no_more(id);
        self.reading.dirty = true;
        Ok(())
    }

    /// Remembers that the book is being read, without changing its position.
    pub fn opened(&mut self, id: &str) -> Result<Progress, Trouble> {
        let found = self.record(checked_id(id)?)?.clone();
        self.reading.last_book = Some(id.to_owned());
        self.reading.last_opened_at = now();
        self.save()?;
        Ok(found)
    }

    /// The place as far as the book reaches.
    fn within(&self, id: &str, (chapter, offset): (usize, usize)) -> Result<(usize, usize), Trouble> {
        let entry = self.book(checked_id(id)?)?;
        let chapter = chapter.min(entry.chapters.len().saturating_sub(1));
        Ok((chapter, offset.min(entry.chapters.get(chapter).map_or(0, |c| c.length))))
    }

    /// Whether the place kept here is still the one the reader knows of.
    fn stands_at(&mut self, id: &str, place: (usize, usize)) -> Result<bool, Trouble> {
        let record = self.record(checked_id(id)?)?;
        let kept = (record.chapter, record.offset);
        Ok(self.within(id, kept)? == self.within(id, place)?)
    }

    /// Saves the page the reader is on, turned from `from`. When another place is kept
    /// here, one that came from another device since the reader last looked, nothing is
    /// written and None returned: the reader has not seen it yet.
    ///
    /// `sure` is false as long as the other devices were not asked since. The page then gets a
    /// time right after the place before it, not that of now: chapters read elsewhere since
    /// that place are later, and are not lost to a page turned a second too early. When it was
    /// read is kept beside it, also over the end of the program: `count_pages` gives it back.
    pub fn move_position(
        &mut self, id: &str, from: (usize, usize), to: (usize, usize), sure: bool,
    ) -> Result<Option<Progress>, Trouble> {
        if !self.stands_at(id, from)? {
            return Ok(None);
        }
        // The next such page keeps the time of the first: it must not creep up to the
        // reading of somebody else.
        let record = self.record(id)?;
        let (before, left) = (record.updated_at, (record.text().to_owned(), record.chapter, record.offset));
        let (again, first) = (self.reading.unsure.contains_key(id), self.reading.turned_from.get(id).cloned());
        if self.turn_to(id, to)? {
            let record = self.record(id)?;
            let read_at = record.updated_at;
            if !sure {
                record.updated_at = before + u64::from(!again);
                self.reading.unsure.insert(id.to_owned(), read_at);
                self.reading.turned_from.insert(id.to_owned(), first.filter(|_| again).unwrap_or(left));
            }
            // Once: between two writings the page would lie there as one that is sure.
            self.save()?;
        }
        Ok(self.reading.progress.get(id).cloned())
    }

    /// Pages that were turned here and that nobody was asked about yet, by book, with the time
    /// each was read at.
    pub fn unsure_pages(&self) -> BTreeMap<String, u64> {
        self.reading.unsure.clone()
    }

    /// The other devices were asked after these pages were turned, and what they have read since
    /// is merged. The pages that are still there were read last, and count from now on with the
    /// time they were read at. One that was turned since then waits for the next answer.
    pub fn count_pages(&mut self, asked: &BTreeMap<String, u64>) -> Result<(), Trouble> {
        let device = self.reading.device.clone();
        let mut counted = false;
        for (id, read_at) in asked.iter().filter(|(id, read_at)| self.reading.unsure.get(*id) == Some(read_at)).collect::<Vec<_>>() {
            self.reading.waits_no_more(id);
            counted = true;
            // The same place may have been read elsewhere later still: then that is its time.
            if let Some(record) = self.reading.progress.get_mut(id).filter(|record| record.updated_at < *read_at) {
                (record.updated_at, record.device, record.timed) = (*read_at, device.clone(), true);
                self.reading.dirty = true;
            }
        }
        if counted { self.save() } else { Ok(()) }
    }

    /// Books that another device has read on in another text than the one here, as an older version
    /// makes it of the same file: nobody can go to such a place, and nobody knows whether it lies
    /// behind the page here. That page waits until both have the same text.
    pub(crate) fn read_in_another_text(&self, places: &[Progress]) -> Vec<String> {
        let unlike = |theirs: &&Progress| {
            let ours = self.reading.progress.get(&theirs.book_id);
            let text = self.books.get(&theirs.book_id).map(|entry| entry.text_revision.as_str());
            theirs.device != self.reading.device
                && text.is_some_and(|text| text != theirs.text())
                && ours.is_some_and(|ours| theirs.read_at() >= ours.updated_at)
        };
        places.iter().filter(unlike).map(|theirs| theirs.book_id.clone()).collect()
    }

    /// Pages that nobody was asked about go before everything that was read elsewhere since the place
    /// before them, also before a page of the same second: another device gives its pages the same
    /// early time while it asks, and then nobody can tell which of the two is the later one. The
    /// reader is asked in doubt.
    ///
    /// The very place that the page here was turned from is no news: a phone tells it with an early
    /// time first and with its own a round later. As long as that is before the page here the reader
    /// has seen it, and is not asked again.
    pub(crate) fn give_way(&mut self, places: &[Progress]) {
        for theirs in places.iter().filter(|theirs| theirs.device != self.reading.device) {
            let Some(read_at) = self.reading.unsure.get(&theirs.book_id) else { continue };
            let Some(ours) = self.reading.progress.get_mut(&theirs.book_id) else { continue };
            let left = self.reading.turned_from.get(&theirs.book_id);
            let is_known = left.is_some_and(|(text, chapter, offset)| (text.as_str(), *chapter, *offset) == (theirs.text(), theirs.chapter, theirs.offset));
            if is_known && theirs.read_at() < *read_at {
                ours.updated_at = ours.updated_at.max(theirs.read_at() + 1);
            } else if ours.updated_at == theirs.read_at() && (ours.chapter, ours.offset) != (theirs.chapter, theirs.offset) {
                ours.updated_at = ours.updated_at.saturating_sub(1);
            }
        }
    }

    /// Leaves out what this device has said itself before. `merge` does not listen to it either, but when files are joined it would hide what
    /// somebody else has read in the same second, and a page that waits would not give way to that.
    pub(crate) fn without_echo(&self, places: &mut Vec<Progress>) {
        places.retain(|said| {
            let ours = self.reading.progress.get(&said.book_id).filter(|ours| ours.device == self.reading.device);
            said.device != self.reading.device || ours.is_none_or(|ours| said.updated_at > ours.updated_at)
        });
    }

    /// There is nobody to ask: every page counts as it was read.
    pub fn count_all_pages(&mut self) -> Result<(), Trouble> {
        self.count_pages(&self.unsure_pages())
    }

    /// Puts the place of a book there, in the memory alone. False when it is there already.
    fn turn_to(&mut self, id: &str, to: (usize, usize)) -> Result<bool, Trouble> {
        let to = self.within(id, to)?;
        let record = self.record(id)?;
        if (record.chapter, record.offset) == to {
            return Ok(false);
        }
        (record.chapter, record.offset) = to;
        self.reading.last_book = Some(id.to_owned());
        self.touch_only(id)?;
        Ok(true)
    }

    /// Nobody has read on elsewhere: the page the reader is on is read now. None when
    /// another place is kept here after all.
    pub fn confirm_position(&mut self, id: &str, place: (usize, usize)) -> Result<Option<Progress>, Trouble> {
        if !self.stands_at(id, place)? {
            return Ok(None);
        }
        self.touch(id)?;
        Ok(self.reading.progress.get(id).cloned())
    }

    /// Saves the page the reader is on.
    pub fn set_position(&mut self, id: &str, chapter: usize, offset: usize) -> Result<Progress, Trouble> {
        if self.turn_to(id, (chapter, offset))? {
            self.save()?;
        }
        Ok(self.record(id)?.clone())
    }

    /// Adds a bookmark at the position, or removes the one that is there.
    /// Returns whether the position is bookmarked now.
    pub fn toggle_bookmark(&mut self, id: &str, chapter: usize, offset: usize) -> Result<bool, Trouble> {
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
    pub fn add_reading(&mut self, id: &str, seconds: f64, words: usize, hour: Hour) -> Result<(), Trouble> {
        self.book(checked_id(id)?)?;
        if !seconds.is_finite() || seconds < 0. {
            return Ok(());
        }
        // The totals take the same rounded time as the hours, so that the two
        // do not drift apart.
        let seconds = history::tenths(seconds);
        self.reading.grouped_history.take();
        history::add(&mut self.reading.history, id, &self.reading.device, hour, seconds, words);
        *self.reading.seconds.entry(id.to_owned()).or_default() += seconds;
        let total = self.reading.words.entry(id.to_owned()).or_default();
        *total = total.saturating_add(words);
        self.reading.dirty = true;
        self.save()
    }

    /// Counters of a book on this device and on every other one.
    pub fn statistics(&self, id: &str) -> BTreeMap<String, Counters> {
        if self.reading.stat_links.contains_key(id) || self.reading.stat_links.values().any(|to| to == id) {
            return self.all_statistics().remove(id).unwrap_or_default();
        }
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
        let mut totals = progress::all_statistics(
            &self.reading.device,
            &self.reading.seconds,
            &self.reading.words,
            &self.reading.peers,
        );
        for (from, to) in self.stat_links() {
            for (device, read) in totals.remove(from).unwrap_or_default() {
                totals.entry(to.clone()).or_default().entry(device).or_default().add(read);
            }
        }
        totals
    }

    // Never let a report from elsewhere combine two cards on this device.
    fn stat_links(&self) -> impl Iterator<Item = (&String, &String)> {
        self.reading.stat_links.iter().filter(|(from, to)| {
            !self.books.contains_key(*from) && !self.reading.stat_links.contains_key(*to)
        })
    }

    /// Hours of reading of every book on every device.
    pub fn history(&self) -> &History {
        if self.reading.stat_links.is_empty() {
            return &self.reading.history;
        }
        self.reading.grouped_history.get_or_init(|| {
            let mut hours = self.reading.history.clone();
            for (from, to) in self.stat_links() {
                for (device, slots) in hours.remove(from).unwrap_or_default() {
                    let dest = hours.entry(to.clone()).or_default().entry(device).or_default();
                    for (hour, slot) in slots {
                        let at = dest.entry(hour).or_default();
                        at.0 = history::tenths(at.0 + slot.0);
                        at.1 = at.1.saturating_add(slot.1);
                    }
                }
            }
            hours
        })
    }

    /// Something was read or changed here that not everybody has got yet. `owes` tells it for one cloud.
    pub fn dirty(&self) -> bool {
        self.reading.dirty
    }

    fn known(&mut self, cloud: Kind) -> &mut Known {
        self.reading.clouds.entry(cloud.key().to_owned()).or_default()
    }

    /// SHA-256 of what this device would tell now.
    fn seal(&self) -> String {
        serde_json::to_vec(&self.snapshot()).map_or_else(|_| String::new(), |bytes| books::digest(&bytes))
    }

    /// Whether this cloud has not got everything that is here: what was read or changed here, what came
    /// from another cloud, and pages that still wait and have to be told with their own time. True for
    /// a cloud that was never told anything. A large library takes some milliseconds: nothing to be
    /// asked for every picture on the screen.
    pub fn owes(&self, cloud: Kind) -> bool {
        self.owes_any(&[cloud])
    }

    fn owes_any(&self, clouds: &[Kind]) -> bool {
        let seal = if self.reading.unsure.is_empty() { self.seal() } else { return true };
        clouds.iter().any(|cloud| self.reading.clouds.get(cloud.key()).is_none_or(|known| known.told.is_empty() || known.told != seal))
    }

    /// Whether a page turned now has to wait until this cloud has answered. Not once it has been silent
    /// for more than `SILENT`: it was asked in vain while another cloud did answer. A device that was
    /// without a network, or lay in a bag, cannot say that of anybody.
    pub fn waits_for(&self, cloud: Kind) -> bool {
        let since = self.reading.clouds.get(cloud.key()).map_or(0, |known| known.silent_since);
        since == 0 || now().saturating_sub(since) <= SILENT
    }

    /// Who of these has answered in a round, and who has not. Changes the memory alone: what comes with
    /// the answers is written down next.
    pub(crate) fn answered(&mut self, yes: &[Kind], no: &[Kind]) {
        yes.iter().for_each(|cloud| self.known(*cloud).silent_since = 0);
        for cloud in no.iter().filter(|_| !yes.is_empty()) {
            let now = now();
            let since = &mut self.known(*cloud).silent_since;
            // A clock that was set back would make a silence without an end.
            *since = if *since == 0 { now } else { now.min(*since) };
        }
    }

    /// Which of these progress files that cannot be read were not told of yet: one line for the journal each, not one in every round.
    pub(crate) fn newly_broken(&mut self, cloud: Kind, broken: Vec<Trouble>) -> Vec<Trouble> {
        let now = broken.iter().map(Trouble::to_string).collect();
        let told = self.broken.insert(cloud, now).unwrap_or_default();
        broken.into_iter().filter(|broken| !told.contains(&broken.to_string())).collect()
    }

    /// Somebody has signed out here: the shelf forgets when this cloud answered and what it was told. Nothing else changes.
    pub fn left(&mut self, cloud: Kind) -> Result<(), Trouble> {
        let known = self.known(cloud);
        (known.told, known.silent_since) = (String::new(), 0);
        self.save()
    }

    /// The progress files that need not be fetched: those that are in here already, and any that says just what this device would.
    pub(crate) fn known_files(&self) -> BTreeSet<String> {
        self.reading.clouds.values().flat_map(|known| known.taken.iter().cloned()).chain([self.seal()]).collect()
    }

    /// `merge` for a round: takes over what was heard, joined before, and writes down in one step what it was made of.
    pub(crate) fn take(&mut self, said: Option<Snapshot>, files: Vec<Files>) -> Result<Vec<Progress>, Trouble> {
        let replaced = match said {
            Some(said) => self.merge_only(said)?,
            None => Vec::new(),
        };
        for Files { cloud, listed, heard } in files {
            let taken = &mut self.known(cloud).taken;
            // What is gone from there, or has been written anew, never comes back.
            taken.retain(|file| listed.contains(file));
            taken.extend(heard);
        }
        self.save()?;
        Ok(replaced)
    }

    /// This cloud has got everything that was here a moment ago; its file has the SHA-256 `file` now. `all` are the clouds somebody is
    /// signed in to.
    pub(crate) fn told(&mut self, cloud: Kind, file: String, all: &[Kind]) -> Result<(), Trouble> {
        let known = self.known(cloud);
        let news = known.taken.insert(file.clone()) | (known.told != file);
        known.told = file;
        let paid = self.reading.dirty && !self.owes_any(all);
        self.reading.dirty &= !paid;
        if news || paid { self.save() } else { Ok(()) }
    }

    /// Call after the snapshot that was current at `sent` reached the cloud.
    pub fn published(&mut self, sent: &Snapshot) -> Result<(), Trouble> {
        let same = serde_json::to_vec(sent).ok() == serde_json::to_vec(&self.snapshot()).ok();
        // A page that nobody was asked about has still to be told with its own time.
        if same && self.reading.dirty && self.reading.unsure.is_empty() {
            self.reading.dirty = false;
            self.save()?;
        }
        Ok(())
    }

    /// Takes over what is newer in a file that somebody has kept, see `snapshot_to_keep`. It is no
    /// answer of the other devices: pages that wait for one go on waiting, and nothing in the file
    /// that is older than they are moves them. Tells for how many books it brought something, on
    /// this shelf or not.
    pub fn merge_kept(&mut self, mut snapshot: Snapshot) -> Result<usize, Trouble> {
        for place in &mut snapshot.progress {
            if self.reading.unsure.get(&place.book_id).is_some_and(|read_at| place.updated_at <= *read_at) {
                // No reading any more; its bookmarks still count.
                (place.updated_at, place.timed) = (0, false);
            }
        }
        let before = by_book(&self.snapshot_to_keep());
        self.merge(snapshot)?;
        Ok(by_book(&self.snapshot_to_keep()).iter().filter(|(id, said)| before.get(*id) != Some(said)).count())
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
        snapshot.stat_links = self.reading.stat_links.clone();
        for entry in self.books.values().filter(|e| e.edits.updated_at > 0) {
            snapshot.edits.insert(entry.id.clone(), entry.edits.clone());
        }
        snapshot
    }

    /// `snapshot` for a file that somebody keeps: every page has the time it was read at, also
    /// one that the other devices were not asked about yet.
    pub fn snapshot_to_keep(&self) -> Snapshot {
        let mut snapshot = self.snapshot();
        for place in &mut snapshot.progress {
            place.updated_at = self.time_of(place);
        }
        snapshot
    }

    /// Takes over what the other devices reported. Returns the positions that
    /// were replaced, so the reader can be offered the way back.
    pub fn merge(&mut self, snapshot: Snapshot) -> Result<Vec<Progress>, Trouble> {
        let replaced = self.merge_only(snapshot)?;
        self.save()?;
        Ok(replaced)
    }

    /// `merge` in the memory alone, but for edits of books on this shelf.
    fn merge_only(&mut self, snapshot: Snapshot) -> Result<Vec<Progress>, Trouble> {
        let revisions: BTreeMap<String, String> = self
            .books
            .values()
            .map(|entry| (entry.id.clone(), entry.text_revision.clone()))
            .collect();
        let before = self.reading.progress.clone();
        let waited = self.reading.unsure.clone();
        let mut snapshot = snapshot;
        let edits = std::mem::take(&mut snapshot.edits);
        self.reading.grouped_history.take();
        progress::merge_stat_links(&mut self.reading.stat_links, std::mem::take(&mut snapshot.stat_links));
        let replaced = self.local().merge(&revisions, snapshot);
        replaced.iter().for_each(|id| self.reading.waits_no_more(id));
        self.merge_edits(&edits)?;
        // A book that was only opened has no place one could want to go back to. A page that waits was read, whatever time it has yet.
        let was_read = |old: &&Progress| old.read_at() > 0 || waited.contains_key(&old.book_id);
        Ok(replaced.into_iter().filter_map(|id| before.get(&id)).filter(was_read).cloned().collect())
    }
}

/// Everything a snapshot says about each book, to be compared. The same place read there again is
/// nothing new to a reader.
fn by_book(snapshot: &Snapshot) -> BTreeMap<String, String> {
    let mut said: BTreeMap<String, String> = BTreeMap::new();
    let mut tell = |id: &str, what: serde_json::Result<String>| {
        let all = said.entry(id.to_owned()).or_default();
        all.push('\n');
        all.push_str(&what.unwrap_or_default());
    };
    for place in &snapshot.progress {
        tell(&place.book_id, serde_json::to_string(&(place.chapter, place.offset, &place.text_revision)));
    }
    snapshot.statistics.iter().for_each(|(id, what)| tell(id, serde_json::to_string(what)));
    snapshot.history.iter().for_each(|(id, what)| tell(id, serde_json::to_string(what)));
    snapshot.marks.iter().for_each(|(id, what)| tell(id, serde_json::to_string(what)));
    snapshot.edits.iter().for_each(|(id, what)| tell(id, serde_json::to_string(what)));
    said
}

impl Shelf {
    /// Takes over newer edits of the other devices: for books on this shelf
    /// into their description, for the rest kept to be passed on.
    fn merge_edits(&mut self, remote: &BTreeMap<String, Edits>) -> Result<(), Trouble> {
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

    pub fn set_dropbox_name(&mut self, id: &str, name: &str) -> Result<(), Trouble> {
        self.reading.dropbox_names.insert(id.to_owned(), name.to_owned());
        // The file is there now, perhaps for the first time: Moon+ Reader may know the
        // book, and a `.po` file that could not be used without it is read again.
        self.moon_refused.remove(id);
        self.reading.moon_unreadable.remove(id);
        self.save()
    }

    pub(crate) fn track_dropbox(&mut self, files: &[RemoteFile]) -> Result<(), Trouble> {
        let known = self.by_contents();
        let mut changed = false;
        for file in files.iter().filter(|f| f.cloud == Kind::Dropbox) {
            let Some(hash) = &file.contents.dropbox else { continue };
            let Some(id) = known.get(hash) else { continue };
            if self.dropbox_name(id).is_none_or(|name| name.to_lowercase() != file.name.to_lowercase()) {
                continue;
            }
            let state = (file.key.clone(), file.version.clone(), hash.clone());
            if self.reading.dropbox_files.get(id) != Some(&state) {
                self.reading.dropbox_files.insert(id.clone(), state);
                self.reading.deferred.remove(id);
                changed = true;
            }
        }
        if changed { self.save()?; }
        Ok(())
    }

    /// A known file may have moved. A different file at the same path can only
    /// be proposed to the reader; it is never installed or linked by name alone.
    pub(crate) fn dropbox_file<'a>(&self, id: &str, files: &'a [RemoteFile]) -> Option<&'a RemoteFile> {
        let name = self.dropbox_name(id)?.to_lowercase();
        let candidates = || files.iter().filter(|f| f.cloud == Kind::Dropbox);
        if let Some((key, ..)) = self.reading.dropbox_files.get(id) {
            if let Some(found) = candidates().find(|f| &f.key == key) {
                return Some(found);
            }
        }
        candidates().find(|f| f.name.to_lowercase() == name)
    }

    /// Local id, proposed Dropbox file and whether this device already deferred that revision.
    pub fn edition_offers(&self, files: &[RemoteFile]) -> Vec<(String, RemoteFile, bool)> {
        let candidates = || files.iter().filter(|f| f.cloud == Kind::Dropbox);
        let by_key: BTreeMap<_, _> = candidates().map(|f| (&f.key, f)).collect();
        if by_key.is_empty() { return Vec::new(); }
        let by_name: BTreeMap<_, _> = candidates().map(|f| (f.name.to_lowercase(), f)).collect();
        let known: BTreeSet<_> = self.books.values().filter_map(|e| e.dropbox_hash.as_ref()).collect();
        let mut names = BTreeMap::<String, usize>::new();
        for id in self.books.values().filter(|e| !e.hidden).map(|e| &e.id) {
            if let Some(name) = self.dropbox_name(id) {
                *names.entry(name.to_lowercase()).or_default() += 1;
            }
        }
        self.books().into_iter().filter_map(|entry| {
            let id = &entry.id;
            // Before 0.7.2 the name was not recorded separately when it matched
            // the local filename. Only offer a comparison for a unique card.
            let tracked = self.reading.dropbox_files.get(id).and_then(|(key, ..)| by_key.get(key));
            let file = *tracked.or_else(|| {
                let name = self.dropbox_name(id)?.to_lowercase();
                if names.get(&name) != Some(&1) { return None; }
                by_name.get(&name)
            })?;
            let hash = file.contents.dropbox.as_ref()?;
            if known.contains(hash) || file.version.is_empty() {
                return None;
            }
            Some((id.clone(), file.clone(), self.reading.deferred.get(id) == Some(&file.version)))
        }).collect()
    }

    pub fn defer_edition(&mut self, id: &str, version: &str) -> Result<(), Trouble> {
        self.book(id)?;
        self.defer_editions(&[(id.to_owned(), version.to_owned())])
    }

    /// Remember the whole choice with a single write, skipping books that have left the shelf.
    pub fn defer_editions(&mut self, versions: &[(String, String)]) -> Result<(), Trouble> {
        let mut changed = false;
        for (id, version) in versions {
            if self.books.contains_key(id) && self.reading.deferred.get(id) != Some(version) {
                self.reading.deferred.insert(id.clone(), version.clone());
                changed = true;
            }
        }
        if changed { self.save()?; }
        Ok(())
    }

    /// Chapter and offset of every book that has a position here.
    pub fn positions(&self) -> BTreeMap<String, (usize, usize)> {
        self.books
            .keys()
            .filter_map(|id| Some((id.clone(), self.progress(id).map(|p| (p.chapter, p.offset))?)))
            .collect()
    }

    /// Book id by either hash of its file, as a cloud tells them: see `Contents`.
    pub fn by_contents(&self) -> BTreeMap<String, String> {
        let shown = self.books.values().filter(|entry| !entry.hidden);
        shown.flat_map(|entry| [Some(entry.file_id().to_owned()), entry.dropbox_hash.clone()].into_iter().flatten().map(|hash| (hash, entry.id.clone()))).collect()
    }

    /// The contents of every book here, also of one that was taken off the shelf.
    pub(crate) fn contents(&self) -> impl Iterator<Item = Contents> + '_ {
        self.books.values().map(Entry::contents)
    }

    fn moon_version(&self, entry: &Entry) -> moon::BookVersion {
        moon::BookVersion {
            id: entry.id.clone(),
            file_id: entry.file_id().to_owned(),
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
    /// otherwise the side read most recently wins. Returns lines for the journal and
    /// the positions that were replaced (for the way back).
    pub fn apply_moon(&mut self, positions: Vec<MoonPosition>) -> Result<(Vec<Line>, Vec<Progress>), Trouble> {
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
                        log.push(error.clone().with("title", &entry.title).into());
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
            let percent = format!("{:.1}", self.reading.progress[&id].percent * 100.);
            log.push(Line::new(Code::MoonTaken).with("title", &entry.title).with("percent", percent));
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
    pub fn moon_written(&mut self, written: moon::Written) -> Result<bool, Trouble> {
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
    fn stars_given_last_stay_whatever_the_clock_of_the_other_device_says() {
        let mut here = Shelf::open(&folder(), "desktop").unwrap();
        let id = here.add("golden.epub", &books::golden::epub()).unwrap().id;
        here.set_edits(&id, Edits { rating: 3, ..Edits::default() }).unwrap();
        // The phone is four minutes ahead: its three stars come from there.
        let mut theirs = here.snapshot();
        theirs.edits.get_mut(&id).unwrap().updated_at += 240;
        here.merge(theirs.clone()).unwrap();
        later(60);
        here.set_edits(&id, Edits { rating: 5, ..Edits::default() }).unwrap();
        here.merge(theirs).unwrap();
        assert_eq!(here.book(&id).unwrap().edits.rating, 5);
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

    /// What a round of the exchange does with the places of the others.
    fn hear(shelf: &mut Shelf, snapshot: &Snapshot) -> usize {
        shelf.give_way(&snapshot.progress);
        shelf.merge(snapshot.clone()).unwrap().len()
    }

    #[test]
    fn a_page_that_tells_only_later_when_it_was_read_is_asked_about_once() {
        let (mut here, mut phone) = (Shelf::open(&folder(), "desktop").unwrap(), Shelf::open(&folder(), "android").unwrap());
        let id = here.add("golden.epub", &books::golden::epub()).unwrap().id;
        phone.add("golden.epub", &books::golden::epub()).unwrap();
        let place = |shelf: &Shelf| shelf.progress(&id).map(|p| (p.chapter, p.offset)).unwrap();
        here.set_position(&id, 1, 5).unwrap();
        hear(&mut phone, &here.snapshot());
        // The phone turns a page while it asks, tells it with an early time, and only then notes when it was read.
        later(600);
        phone.move_position(&id, (1, 5), (2, 7), false).unwrap();
        let early = phone.snapshot();
        phone.confirm_position(&id, (2, 7)).unwrap();
        let told = phone.snapshot();
        assert!(early.progress[0].updated_at < told.progress[0].updated_at);
        // Two pages here, the question, and he stays.
        later(60);
        here.move_position(&id, (1, 5), (1, 9), false).unwrap();
        assert_eq!((hear(&mut here, &early), place(&here)), (1, (2, 7)));
        here.move_position(&id, (2, 7), (1, 9), false).unwrap();
        here.move_position(&id, (1, 9), (1, 12), false).unwrap();
        // The same page with its own time is no news, also after the end of the program.
        let dir = here.dir.clone();
        here = Shelf::open(&dir, "desktop").unwrap();
        assert_eq!((hear(&mut here, &told), place(&here)), (0, (1, 12)));
        let waits = here.unsure_pages();
        assert!(here.progress(&id).unwrap().updated_at <= waits[&id]);
        here.count_pages(&waits).unwrap();
        assert_eq!((place(&here), here.progress(&id).unwrap().updated_at), ((1, 12), waits[&id]));
        assert!(here.reading.turned_from.is_empty());
        // Everything else is: another page read before that answer, and this one read again after it.
        for (chapter, wait) in [(3, 0), (2, 60)] {
            let mut here = Shelf::open(&folder(), "desktop").unwrap();
            here.add("golden.epub", &books::golden::epub()).unwrap();
            hear(&mut here, &early);
            later(60);
            let read_at = {
                here.move_position(&id, (2, 7), (1, 9), false).unwrap();
                here.unsure_pages()[&id]
            };
            let mut news = told.clone();
            (news.progress[0].chapter, news.progress[0].updated_at) = (chapter, read_at - 30 + wait);
            assert_eq!((hear(&mut here, &news), place(&here).0), (1, chapter));
        }
    }

    #[test]
    fn a_file_that_somebody_has_kept_brings_what_is_newer_and_moves_no_later_page() {
        let mut here = Shelf::open(&folder(), "desktop").unwrap();
        let mut there = Shelf::open(&folder(), "desktop").unwrap();
        let id = here.add("golden.epub", &books::golden::epub()).unwrap().id;
        there.add("golden.epub", &books::golden::epub()).unwrap();
        there.set_position(&id, 1, 5).unwrap();
        there.add_reading(&id, 60., 200, 2026122219).unwrap();
        let mut kept = there.snapshot_to_keep();
        kept.edits.insert("elsewhere".into(), Edits { rating: 4, updated_at: 5, ..Edits::default() });
        // A page was turned here later, and waits for the answer of the others: it goes on waiting, and stays.
        later(5);
        here.move_position(&id, (0, 0), (2, 7), false).unwrap();
        assert_eq!(here.merge_kept(kept.clone()).unwrap(), 2);
        assert_eq!((here.progress(&id).unwrap().chapter, here.unsure_pages().len()), (2, 1));
        assert_eq!((here.statistics(&id).len(), here.foreign_edits("elsewhere").unwrap().rating), (1, 4));
        // The same file once more has nothing new.
        assert_eq!(here.merge_kept(kept).unwrap(), 0);
        // Read later than that page.
        later(5);
        there.set_position(&id, 3, 1).unwrap();
        assert_eq!(here.merge_kept(there.snapshot_to_keep()).unwrap(), 1);
        assert_eq!((here.progress(&id).unwrap().chapter, here.unsure_pages().len()), (3, 0));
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
        shelf.opened(&id).unwrap();
        let opened_at = shelf.last_opened_at();
        assert!(opened_at > 0);

        let mut shelf = Shelf::open(&dir, "android").unwrap();
        let found = shelf.progress(&id).unwrap();
        assert_eq!((found.chapter, found.offset), (2, 10));
        assert_eq!(found.bookmarks, [(0, 7)]);
        assert_eq!((shelf.last_book(), shelf.last_opened_at()), (Some(id.as_str()), opened_at));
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
        // Other tests move the clock meanwhile.
        let before = now();
        ours.add("golden.fb2", &books::golden::fb2()).unwrap();
        ours.settle("same device, new version", before - 60).unwrap();
        assert_eq!(ours.device(), old);
        fs::write(third.join("reading.json"), kept.to_string()).unwrap();
        let mut copy = Shelf::open(&third, "android").unwrap();
        copy.settle("another device", now() + 60).unwrap();
        assert_ne!(copy.device(), old);
        assert_eq!(copy.statistics(&id)[&old], phone.statistics(&id)[&old]);
    }

    /// The system was installed anew and the library is the same one: nobody else goes on under its old id.
    #[test]
    fn a_library_whose_mark_was_lost_loses_nothing_and_counts_nothing_twice() {
        let (home, first) = (folder(), Shelf::new_mark());
        assert!(first != Shelf::new_mark() && first.len() == 32);
        let mut phone = Shelf::open(&folder(), "android").unwrap();
        let mut shelf = Shelf::open(&home, "desktop").unwrap();
        let id = shelf.add("golden.epub", &books::golden::epub()).unwrap().id;
        phone.add("golden.epub", &books::golden::epub()).unwrap();
        // The first start of all changes nothing but the mark.
        let old = shelf.device().to_owned();
        shelf.settle(&first, 0).unwrap();
        assert_eq!((shelf.device(), shelf.dirty()), (old.as_str(), false));
        shelf.set_position(&id, 1, 5).unwrap();
        shelf.toggle_bookmark(&id, 1, 3).unwrap();
        shelf.add_reading(&id, 600., 2000, 2026122219).unwrap();
        phone.merge(shelf.snapshot()).unwrap();
        // An evening that nobody has heard of yet, and a page that waits.
        later(60);
        shelf.add_reading(&id, 300., 1000, 2026122220).unwrap();
        shelf.move_position(&id, (1, 5), (1, 9), false).unwrap();
        let (place, waits) = (shelf.progress(&id).unwrap().clone(), shelf.unsure_pages());

        // A mark that cannot be read for once says nothing about the library.
        let mut shelf = Shelf::open(&home, "desktop").unwrap();
        shelf.settle("", 0).unwrap();
        assert_eq!(shelf.device(), old);
        shelf.settle(&Shelf::new_mark(), 0).unwrap();
        let new = shelf.device().to_owned();
        assert!(new != old && shelf.dirty() && shelf.last_book() == Some(id.as_str()));
        // The page here is still one of this computer: it asks and counts as before.
        assert_eq!((shelf.progress(&id).unwrap(), shelf.unsure_pages()), (&Progress { device: new.clone(), ..place }, waits.clone()));
        shelf.count_pages(&waits).unwrap();
        for _ in 0..2 {
            shelf.add_reading(&id, 30., 100, 2026122220).unwrap();
            phone.merge(shelf.snapshot()).unwrap();
            shelf.merge(phone.snapshot()).unwrap();
        }
        for shelf in [&shelf, &phone] {
            let counted = |seconds, words| Counters { seconds, words };
            let known = BTreeMap::from([(old.clone(), counted(900., 3000)), (new.clone(), counted(60., 200))]);
            assert_eq!(shelf.statistics(&id), known);
            let hours: f64 = shelf.history()[&id].values().flat_map(|hours| hours.values()).map(|slot| slot.0).sum();
            let place = shelf.progress(&id).unwrap();
            assert_eq!((hours, place.chapter, place.offset, place.updated_at), (960., 1, 9, waits[&id]));
            assert_eq!(place.bookmarks, [(1, 3)]);
        }
    }

    #[test]
    fn a_library_from_before_the_second_cloud_opens_and_so_does_one_with_a_third() {
        let dir = folder();
        fs::write(dir.join("reading.json"), r#"{"device":"android-1","seconds":{"b":90.5},"dirty":false}"#).unwrap();
        let mut shelf = Shelf::open(&dir, "android").unwrap();
        assert!(!shelf.dirty() && Kind::ALL.iter().all(|cloud| shelf.owes(*cloud) && shelf.waits_for(*cloud)));
        shelf.told(Kind::Dropbox, shelf.seal(), &[Kind::Dropbox]).unwrap();
        // Everything that was told and taken stands in the library.
        let shelf = Shelf::open(&dir, "android").unwrap();
        assert_eq!(Kind::ALL.map(|cloud| shelf.owes(cloud)), [false, true]);
        let mut later: serde_json::Value = read_json(&dir.join("reading.json")).unwrap();
        later["clouds"]["another"] = serde_json::json!({"told": "x", "more": 1});
        write_json(&dir.join("reading.json"), &later).unwrap();
        assert!(!Shelf::open(&dir, "android").unwrap().owes(Kind::Dropbox));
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
        let snapshot = Snapshot { version: 1, progress: vec![remote.clone()], statistics, edits: Default::default(), history: Default::default(), marks: Default::default(), stat_links: Default::default() };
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
        let foreign = Snapshot { version: 1, progress: vec![remote], statistics: ByBook::new(), edits: Default::default(), history: Default::default(), marks: Default::default(), stat_links: Default::default() };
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
