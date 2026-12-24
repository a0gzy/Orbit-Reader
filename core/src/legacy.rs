//! Takes over the library of the old Windows program (versions up to 0.6, `src/` of the
//! repository): `state.json` with the whole text of every book in it, and `reading.json` with
//! what changes at every page.
//!
//! The old folder is only read, so the old program can go on beside the new one. To the other
//! devices the two are different ones: the new library gets an id of its own, and what was read
//! on this computer before stays with the old id. Hours are combined by maximum within one id
//! and added up over all of them, so nothing is counted twice and nothing eats up the other.
//!
//! The new library is made beside its place and moved there at the end. When the program ends
//! before that, nothing is there, and the next start takes over from the beginning. The settings
//! lie in it as well (`carried`), until the program has written them into its own and says so
//! (`forget`): an end in between loses nothing either.
//!
//! ```no_run
//! # use orbit_core::{legacy, shelf::Shelf}; use std::path::Path;
//! # fn start(old: &Path, new: &Path) -> Result<Shelf, String> {
//! if legacy::waits(old, new) {
//!     legacy::take_over(old, new, &mut |done, all| println!("{done} of {all}"))?;
//! }
//! if let Some(carried) = legacy::carried(new) {
//!     // Into the settings of the program, and these to the disk. Only then:
//!     legacy::forget(new);
//! }
//! Shelf::open(new, "desktop")
//! # }
//! ```
use crate::{
    books::{self, Book},
    catalog::{Edits, FileMeta, View},
    dropbox::{self, Config},
    history::{self, History},
    marks::{self, Marks},
    moon,
    progress::Progress,
    shelf::{self, Entry, Reading},
    statistics::ByBook,
};
use serde::{
    de::{DeserializeSeed, Error, IgnoredAny, MapAccess, SeqAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// How pages turn in the old program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Turn {
    #[default]
    Turn,
    Slide,
    Fade,
    Off,
}

/// What came along besides the library itself: the settings the new program begins with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Carried {
    /// The state of the old program was damaged, and this is the one it kept from the change
    /// before: what was done last may be missing.
    pub from_backup: bool,
    /// How many books are on the shelf now.
    pub books: usize,
    /// Those of them whose file was not found, by id. They can be read like the others;
    /// `Shelf::add` with the same file completes them.
    pub without_file: Vec<String>,
    /// The id of the old program in the exchange: "this computer, before".
    pub device: String,
    /// `enabled` tells whether it was signed in.
    pub dropbox: Config,
    /// The folder for downloaded books, when another one than the usual was chosen.
    pub books_folder: Option<PathBuf>,
    /// The exchange goes on by itself.
    pub auto: bool,
    /// When everything was sent to the other devices last, 0 for never.
    pub exchanged_at: u64,
    /// Size of the letters.
    pub font: f32,
    pub dark: bool,
    /// Two pages side by side.
    pub spread: bool,
    pub turn: Turn,
    /// Grouping, order and filter of the shelf.
    pub view: View,
    /// Look for new versions by itself.
    pub updates: bool,
    pub skipped_version: String,
    /// When it was looked for a new version last, 0 for never.
    pub update_checked_at: u64,
}

const STATE: &str = "state.json";
/// The state before the last change of the library, which the old program keeps beside it.
const BACKUP: &str = "state.backup.json";
const READING: &str = "reading.json";
const CARRIED: &str = "carried.json";
/// Lies among books that were moved to their place while their places were not yet: see `move_in`.
const UNFINISHED: &str = "taking-over";
/// Lies in a library that has everything of the old one, its settings too: see `forget`.
const DONE: &str = "came-over";
/// The old program did not exist before (2026-11-25): no book was added earlier.
const FIRST_DAY: u64 = 1_795_564_800;

/// The library part of `state.json`, without the books.
#[derive(Deserialize)]
#[serde(default)]
struct About {
    books: Vec<Known>,
    #[serde(deserialize_with = "or_default")]
    settings: Settings,
    font: f32,
    dark: bool,
    dropbox_names: BTreeMap<String, String>,
    edits: BTreeMap<String, Edits>,
    #[serde(deserialize_with = "or_default")]
    shelf: View,
    updates_off: bool,
    skipped_version: String,
    last_update_check: u64,
}

#[derive(Deserialize)]
struct Known {
    id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Settings {
    books_dir: String,
    auto: bool,
    dropbox: Config,
}

impl Default for About {
    fn default() -> Self {
        Self {
            books: Vec::new(),
            settings: Settings::default(),
            font: 21.,
            dark: false,
            dropbox_names: BTreeMap::new(),
            edits: BTreeMap::new(),
            shelf: View::default(),
            updates_off: false,
            skipped_version: String::new(),
            last_update_check: 0,
        }
    }
}

/// What both files hold: `state.json` as it was when the library changed last, `reading.json`
/// as it was at the last page.
#[derive(Deserialize)]
#[serde(default)]
struct Read {
    device: String,
    generation: u64,
    progress: BTreeMap<String, Progress>,
    reading_seconds: BTreeMap<String, f64>,
    reading_words: BTreeMap<String, usize>,
    peer_statistics: ByBook,
    #[serde(deserialize_with = "history::lenient")]
    reading_history: History,
    #[serde(deserialize_with = "marks::lenient")]
    reading_marks: Marks,
    conflict_archive: Vec<Progress>,
    moon_links: BTreeMap<String, moon::Link>,
    last_book: Option<String>,
    dirty: bool,
    last_published_at: u64,
    log: Vec<String>,
    spread: bool,
    #[serde(deserialize_with = "or_default")]
    turn_style: Turn,
}

impl Default for Read {
    fn default() -> Self {
        Self {
            device: String::new(),
            generation: 0,
            progress: BTreeMap::new(),
            reading_seconds: BTreeMap::new(),
            reading_words: BTreeMap::new(),
            peer_statistics: ByBook::new(),
            reading_history: History::new(),
            reading_marks: Marks::new(),
            conflict_archive: Vec::new(),
            moon_links: BTreeMap::new(),
            last_book: None,
            dirty: false,
            last_published_at: 0,
            log: Vec::new(),
            spread: true,
            turn_style: Turn::default(),
        }
    }
}

/// A setting that cannot be read must not keep the books from coming.
fn or_default<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned + Default>(source: D) -> Result<T, D::Error> {
    Ok(serde_json::from_value(serde_json::Value::deserialize(source)?).unwrap_or_default())
}

impl Read {
    /// `reading.json`, when it belongs to this state: written after it, by the same program.
    /// The old program does not use the file when one of these fields is missing, nor do we.
    fn newer(&self, bytes: &[u8]) -> Option<Read> {
        const NEEDED: [&str; 13] = [
            "device", "generation", "progress", "reading_seconds", "reading_words", "peer_statistics", "conflict_archive",
            "dirty", "last_published", "last_published_at", "log", "spread", "turn_style",
        ];
        let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        if NEEDED.iter().any(|name| value.get(name).is_none()) {
            return None;
        }
        let read: Read = serde_json::from_value(value).ok()?;
        (read.generation == self.generation && read.device == self.device).then_some(read)
    }

    /// Whether the reader ever did something with a book.
    fn knows(&self, id: &str) -> bool {
        self.progress.get(id).is_some_and(|place| (place.chapter, place.offset) != (0, 0) || !place.bookmarks.is_empty())
            || self.reading_seconds.get(id).is_some_and(|seconds| *seconds > 0.)
    }
}

/// Hands on the books of `state.json` one after the other: most of the file are their texts and
/// pictures, and only one of them is in memory at a time. False ends it.
struct Books<'a>(&'a mut dyn FnMut(Book) -> bool);

struct List<'a, 'b>(&'a mut Books<'b>);

impl<'de> Visitor<'de> for Books<'_> {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("the state of the old program")
    }

    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            if key == "books" {
                map.next_value_seed(List(&mut self))?;
            } else {
                map.next_value::<IgnoredAny>()?;
            }
        }
        Ok(())
    }
}

impl<'de> DeserializeSeed<'de> for List<'_, '_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, source: D) -> Result<(), D::Error> {
        source.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for List<'_, '_> {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("a list of books")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<(), A::Error> {
        while let Some(book) = list.next_element::<Book>()? {
            if !(self.0 .0)(book) {
                return Err(A::Error::custom("stopped"));
            }
        }
        Ok(())
    }
}

/// The id of a Windows computer, as `Shelf::open` makes it.
fn new_id() -> String {
    format!("desktop-{:x}", rand::random::<u64>())
}

const UNREADABLE: &str = "Библиотека прежней версии не читается, она осталась как была";

/// Why a library did not come along.
enum Trouble {
    /// It is damaged itself.
    Old(String),
    /// The new one cannot be written.
    New(String),
}

impl From<String> for Trouble {
    fn from(message: String) -> Self {
        Trouble::New(message)
    }
}

/// A file of the old library, None when there is none. The old program, a backup or OneDrive may
/// have it for itself: that is waited for. When it does not end, everything waits for the next
/// start: nothing older is taken for it, and nothing is left out without a word.
fn read(path: &Path) -> Result<Option<Vec<u8>>, Trouble> {
    match shelf::read_patiently(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Trouble::New(format!("Файл прежней программы занят: {error}"))),
    }
}

/// It was read, and it is not what it should be.
fn unreadable(error: impl std::fmt::Display) -> Trouble {
    Trouble::Old(format!("{UNREADABLE}: {error}"))
}

/// Whether there is an old library and the new one is still empty: the first start, or one
/// whose taking over did not come to its end.
pub fn waits(old: &Path, new: &Path) -> bool {
    old.join(STATE).is_file() && is_empty(new)
}

/// Whether nobody has used the new library yet. One that cannot be read is not empty: it must
/// not be written over. Neither is one that has taken over everything already, though an old
/// library without a single book left it as blank as it was.
fn is_empty(new: &Path) -> bool {
    if new.join(DONE).exists() {
        return false;
    }
    // Asked at every start: usually the first book answers.
    let books = new.join("books");
    let mut folders = fs::read_dir(&books).into_iter().flatten().flatten();
    if !books.join(UNFINISHED).exists() && folders.any(|folder| folder.path().join("book.json").exists()) {
        return false;
    }
    let file = new.join(READING);
    matches!(file.try_exists(), Ok(false)) || shelf::read_json::<Reading>(&file).is_ok_and(|reading| reading.is_blank())
}

/// The settings that came along with the library, as long as the program has not taken them.
pub fn carried(new: &Path) -> Option<Carried> {
    shelf::read_json(&new.join(CARRIED)).ok().filter(|_| !new.join(DONE).exists())
}

/// The program has written the settings into its own. They are never taken a second time: what
/// somebody has changed since would be lost.
pub fn forget(new: &Path) {
    // First the mark: with it the file is worth nothing, also when it cannot be deleted now.
    let _ = fs::write(new.join(DONE), "");
    let _ = fs::remove_file(new.join(CARRIED));
}

/// Makes the library `new` out of the one the old program keeps in `old`. `told` hears how many
/// of how many books are done. On an error nothing is left behind; `old` is never changed.
pub fn take_over(old: &Path, new: &Path, told: &mut dyn FnMut(usize, usize)) -> Result<Carried, String> {
    if !is_empty(new) {
        return Err("Новая библиотека уже есть, прежняя осталась как была".into());
    }
    let name = new.file_name().unwrap_or_default().to_string_lossy();
    let (inside, beside) = (new.join(UNFINISHED), new.with_file_name(format!("{name}.{UNFINISHED}")));
    for left in [&inside, &beside] {
        let _ = fs::remove_dir_all(left);
    }
    // Inside of a folder that is there: it may lead to another disk.
    let staging = if new.is_dir() { inside } else { beside };
    let mut made = fill(old, STATE, &staging, told);
    if matches!(made, Err(Trouble::Old(_))) && old.join(BACKUP).is_file() {
        let _ = fs::remove_dir_all(&staging);
        if let Ok(carried) = fill(old, BACKUP, &staging, told) {
            made = Ok(Carried { from_backup: true, ..carried });
        }
    }
    let made = made.map_err(|(Trouble::Old(message) | Trouble::New(message))| message);
    let made = made.and_then(|carried| {
        shelf::write_json(&staging.join(CARRIED), &carried)?;
        move_in(&staging, new).map(|()| carried)
    });
    let _ = fs::remove_dir_all(&staging);
    made
}

/// Moves the finished library to its place. Where nothing is yet, that is one step. A folder that
/// is there already (the program keeps other files in it) gets the books first and their places
/// last: only with these it is a library. In between a mark tells that the books are half of it.
fn move_in(staging: &Path, new: &Path) -> Result<(), String> {
    if !new.exists() && shelf::move_patiently(staging, new).is_ok() {
        return Ok(());
    }
    let (from, books) = (staging.join("books"), new.join("books"));
    let steps = || -> std::io::Result<()> {
        if books.exists() {
            // Empty, or half of an earlier attempt.
            fs::remove_dir_all(&books)?;
        }
        fs::create_dir_all(new)?;
        fs::write(from.join(UNFINISHED), "")?;
        shelf::move_patiently(&from, &books)?;
        [CARRIED, READING].iter().try_for_each(|name| shelf::move_patiently(&staging.join(name), &new.join(name))).inspect_err(|_| {
            let _ = fs::remove_file(new.join(CARRIED));
            let _ = fs::remove_dir_all(&books);
        })
    };
    steps().map_err(|e| format!("Не удалось сохранить библиотеку: {e}"))?;
    let _ = fs::remove_file(books.join(UNFINISHED));
    Ok(())
}

/// Writes the new library into a new folder, from one of the two states the old program keeps.
fn fill(old: &Path, name: &str, folder: &Path, told: &mut dyn FnMut(usize, usize)) -> Result<Carried, Trouble> {
    fs::create_dir_all(folder.join("books")).map_err(|e| format!("Папка библиотеки недоступна: {e}"))?;
    // The old program may be running. It writes whole files, but the two belong together: one
    // `reading.json` from before the state is read and one from after it are enough to tell.
    let before = read(&old.join(READING))?;
    // Gone since `waits` has seen it: that is no reason to take an older one either.
    let missing = || Trouble::New(format!("{UNREADABLE}: файла {name} нет"));
    let state = read(&old.join(name))?.ok_or_else(missing)?;
    let after = read(&old.join(READING))?;
    let about: About = serde_json::from_slice(&state).map_err(unreadable)?;
    let mut read: Read = serde_json::from_slice(&state).map_err(unreadable)?;
    if let Some(newer) = [after, before].into_iter().flatten().find_map(|bytes| read.newer(&bytes)) {
        read = newer;
    }

    // The old program puts a page of its own on an empty shelf. It is no book of the reader's,
    // unless something was done with it.
    let sample = books::sample().id;
    let untouched = !read.knows(&sample) && !about.edits.contains_key(&sample);
    let left_out = |id: &str| untouched && id == sample;
    let wanted: BTreeSet<&str> = about.books.iter().map(|book| book.id.as_str()).filter(|id| !left_out(id)).collect();
    let all = wanted.len();
    told(0, all);

    let mut taken: Vec<(Entry, Added)> = Vec::new();
    let mut trouble = None;
    let shelves = Shelves { old, folder, books_dir: about.settings.books_dir.trim() };
    let walked = serde::Deserializer::deserialize_map(
        &mut serde_json::Deserializer::from_slice(&state),
        Books(&mut |book| {
            if !wanted.contains(book.id.as_str()) || taken.iter().any(|(entry, _)| entry.id == book.id) {
                return true;
            }
            match shelves.take(book) {
                Ok((entry, file_from)) => {
                    let told_in_journal = in_journal(&read.log, &entry.title);
                    taken.push((entry, told_in_journal.map(Added::Noted).or(file_from.map(Added::Guess)).unwrap_or(Added::Unknown)));
                    told(taken.len(), all);
                    true
                }
                Err(error) => {
                    trouble = Some(error);
                    false
                }
            }
        }),
    );
    if let Some(error) = trouble {
        return Err(Trouble::New(error));
    }
    walked.map_err(unreadable)?;
    drop(state);

    let written = fs::metadata(old.join(name)).and_then(|data| data.modified()).ok();
    let written = written.and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(u64::MAX, |time| time.as_secs());
    let times = in_order(&taken.iter().map(|(_, added)| *added).collect::<Vec<_>>(), written);
    let mut reading = Reading::new(new_id());
    let mut edits = about.edits;
    let mut without_file = Vec::new();
    for ((mut entry, _), added_at) in taken.into_iter().zip(times) {
        entry.added_at = added_at;
        entry.edits = edits.remove(&entry.id).unwrap_or_default();
        if let Some(place) = read.progress.get_mut(&entry.id) {
            // The oldest places do not name their text: they belong to the one that is here.
            place.text_revision.get_or_insert_with(|| entry.text_revision.clone());
        }
        let home = folder.join("books").join(&entry.id);
        if !home.join("source").is_file() {
            without_file.push(entry.id.clone());
        }
        // Last of all: without it the folder is no book.
        shelf::write_json(&home.join("book.json"), &entry)?;
    }

    let device = if read.device.is_empty() { new_id() } else { read.device };
    reading.peers = read.peer_statistics;
    reading.leave_to(&device, &read.reading_seconds, &read.reading_words);
    reading.progress = read.progress;
    reading.history = read.reading_history;
    reading.marks = read.reading_marks;
    reading.archive = read.conflict_archive;
    reading.last_book = read.last_book;
    reading.dirty = read.dirty;
    reading.moon_links = read.moon_links;
    reading.dropbox_names = about.dropbox_names;
    // Books that are not here any more. Edits without a time were never meant to leave this computer.
    reading.foreign_edits = edits.into_iter().filter(|(_, edits)| edits.updated_at > 0).collect();
    shelf::write_json(&folder.join(READING), &reading)?;

    let chosen = shelf::plain_path(about.settings.books_dir.trim());
    let usual = old.parent().map(|parent| PathBuf::from(shelf::plain_path(&parent.join("Books").to_string_lossy())));
    Ok(Carried {
        from_backup: false,
        books: all,
        without_file,
        device,
        dropbox: about.settings.dropbox,
        books_folder: Some(PathBuf::from(chosen)).filter(|path| !path.as_os_str().is_empty() && Some(path) != usual.as_ref()),
        auto: about.settings.auto,
        exchanged_at: read.last_published_at,
        font: about.font,
        dark: about.dark,
        spread: read.spread,
        turn: read.turn_style,
        view: about.shelf,
        updates: !about.updates_off,
        skipped_version: about.skipped_version,
        update_checked_at: about.last_update_check,
    })
}

/// The folders a book is moved between.
struct Shelves<'a> {
    old: &'a Path,
    folder: &'a Path,
    books_dir: &'a str,
}

impl Shelves<'_> {
    /// Where the file of a book can be: where the old program saw it last; in its own folder, in
    /// case that was moved; and among the downloaded books.
    fn places(&self, book: &Book) -> Vec<PathBuf> {
        let noted = book.source.as_deref().map(|path| PathBuf::from(shelf::plain_path(path)));
        let name = noted.as_ref().and_then(|path| path.file_name()).map(PathBuf::from).or(book.filename.clone().map(PathBuf::from));
        let mut places: Vec<PathBuf> = noted.into_iter().collect();
        if let Some(name) = name {
            places.push(self.old.join("books").join(&book.id).join(&name));
            if !self.books_dir.is_empty() {
                places.push(Path::new(self.books_dir).join(&name));
            }
            places.extend(self.old.parent().map(|parent| parent.join("Books").join(&name)));
        }
        places
    }

    /// Puts a book into the new library letter for letter as the old one has it: places and
    /// bookmarks are offsets into exactly this text. Tells when its file came to this computer.
    fn take(&self, mut book: Book) -> Result<(Entry, Option<u64>), String> {
        let id = shelf::checked_id(&book.id)?.to_owned();
        let file = self.places(&book).into_iter().find_map(|path| {
            let bytes = shelf::read_file(&id, std::slice::from_ref(&path)).ok()?;
            Some((path, bytes))
        });
        if let Some((path, bytes)) = &file {
            // What the oldest imports did not note.
            let name = book.filename.get_or_insert_with(|| path.file_name().unwrap_or_default().to_string_lossy().into_owned());
            book.meta = book.meta.or_else(|| books::read_meta(name, bytes).ok());
            book.dropbox_hash.get_or_insert_with(|| dropbox::content_hash(bytes));
            book.size = bytes.len() as u64;
        } else {
            book.meta.get_or_insert_with(FileMeta::default);
        }
        let bytes = file.as_ref().map(|(_, bytes)| bytes.as_slice());
        let mut entry = shelf::unpack(&self.folder.join("books").join(&id), &book, bytes)?;
        let mut came = None;
        if let Some((path, _)) = file {
            let time = fs::metadata(&path).and_then(|data| data.created().or_else(|_| data.modified())).ok();
            came = time.and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map(|time| time.as_secs());
            // A file inside of the old library is not the reader's own.
            if !path.starts_with(self.old) {
                entry.original = Some(shelf::plain_path(&path.to_string_lossy()));
            }
        }
        Ok((entry, came))
    }
}

/// What is known about the time a book was added. The old program notes none, it only keeps the
/// books in that order.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Added {
    /// Its journal says so.
    Noted(u64),
    /// The file came to this computer then.
    Guess(u64),
    Unknown,
}

/// When the journal (`1795701402 · Добавлена: Title`) says that a book was added, the last time.
fn in_journal(log: &[String], title: &str) -> Option<u64> {
    let time = |line: &String| {
        let (time, what) = line.split_once(" · ")?;
        (what.strip_prefix("Добавлена: ")? == title).then(|| time.parse().ok())?
    };
    log.iter().filter_map(time).max()
}

/// Times that go up in the order of the list: the noted ones as they are, the others as near to
/// the guess as their neighbours allow. None is later than `latest`.
fn in_order(books: &[Added], latest: u64) -> Vec<u64> {
    let mut times = Vec::with_capacity(books.len());
    let mut earliest = FIRST_DAY;
    for (i, added) in books.iter().enumerate() {
        // The next noted time is the limit; the books up to there need a second each.
        let ahead = books[i + 1..].iter().zip(1..).find_map(|(added, steps)| match added {
            Added::Noted(time) => Some(time.saturating_sub(steps)),
            _ => None,
        });
        let limit = ahead.unwrap_or_else(|| latest.saturating_sub((books.len() - 1 - i) as u64));
        let time = match *added {
            Added::Noted(time) => time,
            Added::Guess(time) => time.min(limit),
            Added::Unknown => ahead.unwrap_or(earliest),
        };
        let time = time.max(earliest);
        times.push(time);
        earliest = time + 1;
    }
    times
}

#[cfg(test)]
mod tests;
