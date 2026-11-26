//! The library of one device on disk, for apps that cannot keep every book
//! in memory. Each book has its own folder:
//!
//! ```text
//! reading.json            positions, bookmarks, statistics, device id
//! books/<id>/book.json    description of the book without its text
//! books/<id>/source       the original file, for re-reading by a newer parser
//! books/<id>/c<n>.json    one chapter: text, illustrations, anchors
//! books/<id>/img/<hash>   illustrations and the cover as files
//! ```
//!
//! Positions are "chapter + character offset" exactly as in the Windows app,
//! so `reading.json` content can be exchanged through the progress snapshot.
use crate::{
    books::{self, Book, TocEntry},
    progress::{self, Local, Progress, Snapshot},
    statistics::{ByBook, Counters},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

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

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Reading {
    device: String,
    progress: BTreeMap<String, Progress>,
    seconds: BTreeMap<String, f64>,
    words: BTreeMap<String, usize>,
    peers: ByBook,
    archive: Vec<Progress>,
    last_book: Option<String>,
    /// Something changed here that the other devices have not received yet.
    dirty: bool,
}

pub struct Shelf {
    dir: PathBuf,
    books: BTreeMap<String, Entry>,
    reading: Reading,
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
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(|e| format!("Не удалось сохранить данные: {e}"))
}

fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    write_atomic(path, &serde_json::to_vec(value).map_err(|e| e.to_string())?)
}

fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<T, String> {
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Book ids are SHA-256 digests; anything else must not reach the file system.
fn checked_id(id: &str) -> Result<&str, String> {
    if id.is_empty() || id.len() > 80 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("Неизвестная книга".into());
    }
    Ok(id)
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
        };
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

    fn book_dir(&self, id: &str) -> PathBuf {
        self.dir.join("books").join(id)
    }

    fn save(&self) -> Result<(), String> {
        write_json(&self.dir.join("reading.json"), &self.reading)
    }

    /// Books, the most recently read first, then the most recently added.
    pub fn books(&self) -> Vec<&Entry> {
        let mut list: Vec<&Entry> = self.books.values().collect();
        list.sort_by_key(|entry| {
            let read = self.reading.progress.get(&entry.id).map_or(0, |p| p.updated_at);
            (std::cmp::Reverse(read.max(entry.added_at)), entry.title.clone())
        });
        list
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
        if let Some(found) = self.books.get(&id) {
            return Ok(found.clone());
        }
        let folder = self.book_dir(&id);
        let staging = self
            .dir
            .join("books")
            .join(format!("{id}.{:x}.tmp", rand::random::<u64>()));
        let book = books::import_bytes(&folder.join("source"), filename, bytes)?;
        let result = self.store(&staging, &book, bytes);
        let entry = match result {
            Ok(entry) => entry,
            Err(error) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
        };
        // Leftovers of an interrupted import of the same book.
        let _ = fs::remove_dir_all(&folder);
        if let Err(error) = fs::rename(&staging, &folder) {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!("Не удалось сохранить книгу: {error}"));
        }
        self.books.insert(id, entry.clone());
        Ok(entry)
    }

    fn store(&self, folder: &Path, book: &Book, bytes: &[u8]) -> Result<Entry, String> {
        use base64::Engine;
        let images = folder.join("img");
        fs::create_dir_all(&images).map_err(|e| format!("Не удалось сохранить книгу: {e}"))?;
        // The same picture is often used many times; store it once.
        let mut save_image = |data: &str| -> Option<String> {
            let raw = base64::engine::general_purpose::STANDARD.decode(data).ok()?;
            let name = books::digest(&raw)[..24].to_owned();
            let path = images.join(&name);
            if !path.exists() {
                write_atomic(&path, &raw).ok()?;
            }
            Some(name)
        };
        let cover = book.cover.as_deref().and_then(&mut save_image);
        for (index, chapter) in book.chapters.iter().enumerate() {
            let stored = StoredChapter {
                title: chapter.title.clone(),
                text: chapter.text.clone(),
                images: chapter
                    .images
                    .iter()
                    .filter_map(|image| {
                        Some(StoredImage {
                            offset: image.offset,
                            file: save_image(&image.data)?,
                            alt: image.alt.clone(),
                        })
                    })
                    .collect(),
                anchors: chapter.anchors.clone(),
            };
            write_json(&folder.join(format!("c{index}.json")), &stored)?;
        }
        write_atomic(&folder.join("source"), bytes)?;
        let entry = Entry {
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
        };
        // Written last: a folder without book.json is an unfinished import.
        write_json(&folder.join("book.json"), &entry)?;
        Ok(entry)
    }

    /// Takes a book off the shelf. Its position stays in `reading.json`, so
    /// adding the same file again continues where the reader stopped.
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        let id = checked_id(id)?;
        if self.books.remove(id).is_none() {
            return Err("Неизвестная книга".into());
        }
        if self.reading.last_book.as_deref() == Some(id) {
            self.reading.last_book = None;
            self.save()?;
        }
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

    pub fn last_book(&self) -> Option<&str> {
        self.reading
            .last_book
            .as_deref()
            .filter(|id| self.books.contains_key(*id))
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
                updated_at: now(),
                device,
                bookmarks: vec![],
                moon_raw: None,
                text_revision: Some(entry.text_revision.clone()),
            }))
    }

    /// Marks the record of a book as changed on this device just now.
    fn touch(&mut self, id: &str) -> Result<(), String> {
        let entry = self.books.get(id).ok_or("Неизвестная книга")?.clone();
        let device = self.reading.device.clone();
        let record = self.record(id)?;
        record.percent = entry.fraction(record.chapter, record.offset);
        record.updated_at = now().max(record.updated_at);
        record.device = device;
        record.moon_raw = None;
        record.text_revision = Some(entry.text_revision);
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

    /// Saves the page the reader is on.
    pub fn set_position(&mut self, id: &str, chapter: usize, offset: usize) -> Result<Progress, String> {
        let entry = self.book(checked_id(id)?)?;
        let chapter = chapter.min(entry.chapters.len().saturating_sub(1));
        let offset = offset.min(entry.chapters.get(chapter).map_or(0, |c| c.length));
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
        let record = self.record(checked_id(id)?)?;
        let mark = (chapter, offset);
        let added = match record.bookmarks.iter().position(|found| *found == mark) {
            Some(index) => {
                record.bookmarks.remove(index);
                false
            }
            None => {
                record.bookmarks.push(mark);
                record.bookmarks.sort_unstable();
                true
            }
        };
        self.touch(id)?;
        Ok(added)
    }

    /// Adds time and words read on this device to the counters of a book.
    pub fn add_reading(&mut self, id: &str, seconds: f64, words: usize) -> Result<(), String> {
        self.book(checked_id(id)?)?;
        if !seconds.is_finite() || seconds < 0. {
            return Ok(());
        }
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
            archive: &mut self.reading.archive,
        }
    }

    /// What this device sends to the others.
    pub fn snapshot(&self) -> Snapshot {
        progress::snapshot(
            &self.reading.device,
            &self.reading.progress,
            &self.reading.seconds,
            &self.reading.words,
            &self.reading.peers,
        )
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
        let replaced = self.local().merge(&revisions, snapshot);
        self.save()?;
        Ok(replaced
            .into_iter()
            .filter_map(|id| before.get(&id).cloned())
            .collect())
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
        shelf.add_reading(&id, 90., 300).unwrap();
        shelf.add_reading(&id, 30., 100).unwrap();
        assert!(shelf.dirty());

        let mut shelf = Shelf::open(&dir, "android").unwrap();
        let found = shelf.progress(&id).unwrap();
        assert_eq!((found.chapter, found.offset), (2, 10));
        assert_eq!(found.bookmarks, [(0, 7)]);
        assert_eq!(shelf.last_book(), Some(id.as_str()));
        let own = shelf.statistics(&id)[shelf.device()];
        assert_eq!((own.seconds, own.words), (120., 400));
        // Publishing the current state clears the flag; a later change sets it.
        let sent = shelf.snapshot();
        assert_eq!(sent.progress.len(), 1);
        shelf.published(&sent).unwrap();
        assert!(!shelf.dirty());
        shelf.set_position(&id, 2, 11).unwrap();
        shelf.published(&sent).unwrap();
        assert!(shelf.dirty());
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
        let snapshot = Snapshot { version: 1, progress: vec![remote.clone()], statistics };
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
        let foreign = Snapshot { version: 1, progress: vec![remote], statistics: ByBook::new() };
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
