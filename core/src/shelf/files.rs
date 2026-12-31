//! The files of the books: where they are, deleting them, laying them into a folder of the
//! reader's, and reading a book anew from its file.
use super::{checked_id, unpack, write_json, Entry, Reading, Shelf, StoredChapter};
use crate::{
    books::{self, Book},
    catalog::FileMeta,
    dropbox::filename,
    marks::{self, Mark, Marks, Place},
    progress::Progress,
    trouble::{Code, Trouble},
};
use std::{
    cell::OnceCell,
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

mod adoption;
pub(super) use adoption::finish_adoption;

/// What there is to say about the file of a book.
#[derive(Clone, Debug, PartialEq)]
pub struct FileFacts {
    /// The name it was added under.
    pub name: Option<String>,
    pub format: String,
    /// In bytes.
    pub size: u64,
    pub added_at: u64,
    /// The reader's own file, when it still lies where it was.
    pub original: Option<PathBuf>,
    /// The copy in the library. A book taken over without its file has none: it can be
    /// read, but neither sent to Dropbox nor read anew until the file is added again.
    pub kept: Option<PathBuf>,
}

/// More characters than this are no heading.
const HEADING: usize = 200;
/// Unfinished folders are left alone for so long: another program may just be filling them.
const UNFINISHED: Duration = Duration::from_secs(24 * 3600);

/// Clears up after an end in the middle of something: a book that was put aside for its new
/// version and never got it comes back, and what is left of old interrupted imports goes.
pub(super) fn tidy(root: &Path) {
    for folder in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = folder.file_name().to_string_lossy().into_owned();
        let Some((id, rest)) = name.split_once('.') else { continue };
        let (path, home) = (folder.path(), root.join(id));
        let age = || folder.metadata().and_then(|data| data.modified()).ok()?.elapsed().ok();
        if rest.ends_with("old") && !home.exists() && path.join("book.json").is_file() {
            let _ = fs::rename(&path, &home);
        } else if rest.ends_with("old") || (rest.ends_with("tmp") && age().is_some_and(|age| age > UNFINISHED)) {
            let _ = fs::remove_dir_all(&path);
        }
    }
    // Files that were being written when the program ended, and nothing else that lies there.
    for file in root.parent().and_then(|home| fs::read_dir(home).ok()).into_iter().flatten().flatten() {
        let old = file.metadata().and_then(|data| data.modified()).is_ok_and(|time| time.elapsed().is_ok_and(|age| age > UNFINISHED));
        if old && is_unwritten(&file.file_name().to_string_lossy()) && file.path().is_file() {
            let _ = fs::remove_file(file.path());
        }
    }
}

/// A name that `write_atomic` gives a file before it is whole: `reading.1f0c2b7d9a3e4f56.tmp`.
fn is_unwritten(name: &str) -> bool {
    let number = name.strip_suffix(".tmp").and_then(|rest| rest.rsplit_once('.')).map_or("", |(_, number)| number);
    number.len() >= 8 && number.chars().all(|c| c.is_ascii_hexdigit())
}

/// Brings the places of `read_anew` to an end that were written down before the new text was
/// in its place. A place whose text never came is dropped: the old one still holds.
pub(super) fn finish_moving(reading: &mut Reading, books: &BTreeMap<String, Entry>) {
    for (id, place) in std::mem::take(&mut reading.moving) {
        let arrived = books.get(&id).is_some_and(|entry| entry.text_revision == place.text());
        let waits = reading.progress.get(&id).is_none_or(|known| known.text() != place.text());
        if arrived && waits {
            reading.progress.insert(id.clone(), place);
            reading.moon_links.remove(&id);
            reading.dirty = true;
        }
    }
}

/// A path as people write it: `canonicalize` puts `\\?\` before it on Windows.
pub(crate) fn plain_path(path: &str) -> String {
    match path.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{rest}"),
        None => path.strip_prefix(r"\\?\").unwrap_or(path).to_owned(),
    }
}

/// A name every file system takes; Dropbox allows more than Windows does, and Google Drive everything.
pub(crate) fn safe_name(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    let name = name.trim().trim_end_matches(['.', ' ']);
    let stem = name.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    let numbered = |kind: &str| stem.strip_prefix(kind).is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()));
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT");
    if name.is_empty() || device { format!("_{name}") } else { name.to_owned() }
}

/// Does something with a file that somebody else may just have for himself: a virus scanner, a
/// backup, OneDrive. That is over in a moment and worth a second of patience.
fn patiently<T>(mut work: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    // Windows: the file is open elsewhere, or a part of it is locked.
    let held = |e: &std::io::Error| cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33));
    for _ in 0..20 {
        match work() {
            Err(e) if held(&e) => std::thread::sleep(Duration::from_millis(50)),
            done => return done,
        }
    }
    work()
}

/// The contents of a file, with `patiently`. An error that is not `NotFound` never means that
/// there is none: whoever takes it for that writes over what is there.
pub fn read_patiently(path: &Path) -> std::io::Result<Vec<u8>> {
    patiently(|| fs::read(path))
}

/// The file is gone, also when it was not there.
pub(super) fn remove_patiently(path: &Path) -> std::io::Result<()> {
    match patiently(|| fs::remove_file(path)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Moves a folder or a file that was just written. Virus scanners and backups look into new
/// files, and Windows moves neither an open file nor a folder in which one is open: worth some
/// patience, a second for a file and five for a folder, before it is a failure.
pub fn move_patiently(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut pause = Duration::from_millis(10);
    let longest = Duration::from_millis(if from.is_dir() { 3000 } else { 500 });
    loop {
        match fs::rename(from, to) {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && !to.is_dir() && pause < longest => {
                std::thread::sleep(pause);
                pause *= 2;
            }
            done => return done,
        }
    }
}

/// The first of the files that is this book, whole and unchanged.
pub(crate) fn read_file(id: &str, places: &[PathBuf]) -> Result<Vec<u8>, Trouble> {
    places
        .iter()
        .find_map(|path| {
            let _ = patiently(|| fs::File::open(path));
            books::source_bytes(path).ok().filter(|bytes| books::digest(bytes) == id)
        })
        .ok_or(Code::NoFile.into())
}

/// Finds places of a book again in another extraction of its text.
struct Moved {
    old: Vec<String>,
    new: Vec<String>,
}

impl Moved {
    /// All chapters in one text, and where each of them begins in it.
    fn whole(chapters: &[String]) -> (String, Vec<usize>) {
        let mut starts = vec![0];
        for text in chapters {
            // One character stands between two chapters.
            starts.push(starts.last().unwrap() + text.chars().count() + 1);
        }
        (chapters.join("\n"), starts)
    }

    /// The same words in the same chapter, or in the whole book when the chapters are cut
    /// another way now; then the first of them alone; and at last the same share of the text.
    fn places(&self, places: &[Place]) -> Vec<Place> {
        // Appending chapters preserves every existing coordinate, even when
        // the same paragraph occurs more than once in the book.
        if self.new.len() > self.old.len() && self.new.starts_with(&self.old) {
            return places.iter().map(|&(chapter, offset)| {
                self.old.get(chapter).map_or((0, 0), |text| (chapter, offset.min(text.chars().count())))
            }).collect();
        }
        let whole = OnceCell::new();
        let whole = || whole.get_or_init(|| (Self::whole(&self.old), Self::whole(&self.new)));
        let split = |at: usize| {
            let starts = &whole().1.1;
            let chapter = starts.partition_point(|start| *start <= at).clamp(1, self.new.len()) - 1;
            (chapter, (at - starts[chapter]).min(starts[chapter + 1] - starts[chapter] - 1))
        };
        let find = |&(chapter, offset): &Place| {
            if (chapter, offset) == (0, 0) || chapter >= self.old.len() {
                return (0, 0);
            }
            let same = (self.old.len() == self.new.len()).then(|| (&self.old[chapter], &self.new[chapter]));
            if let Some((old, _)) = same.filter(|(old, new)| old == new) {
                return (chapter, offset.min(old.chars().count()));
            }
            let here = |loosely| {
                let found = same.and_then(|(old, new)| books::find_again(old, offset, new, loosely))?;
                // The beginning of a chapter stays one when there is only a heading above it now.
                Some((chapter, if offset == 0 && found <= HEADING { 0 } else { found }))
            };
            let anywhere = |loosely| {
                let ((old, starts), (new, _)) = whole();
                books::find_again(old, starts[chapter] + offset, new, loosely).map(split)
            };
            let found = here(false).or_else(|| anywhere(false)).or_else(|| here(true)).or_else(|| anywhere(true));
            found.unwrap_or_else(|| match same {
                Some((old, new)) => (chapter, books::share(old, offset, new)),
                None => {
                    let ((old, starts), (new, _)) = whole();
                    split(books::share(old, starts[chapter] + offset, new))
                }
            })
        };
        places.iter().map(find).collect()
    }
}

impl Shelf {
    /// A new folder beside the one of a book, for what is not finished yet.
    pub(super) fn staging(&self, id: &str) -> PathBuf {
        self.beside(id, "tmp")
    }

    pub(super) fn beside(&self, id: &str, what: &str) -> PathBuf {
        self.dir.join("books").join(format!("{id}.{:x}.{what}", rand::random::<u64>()))
    }

    /// Where the file of a book can be: in the library, or where the reader keeps it.
    pub(crate) fn file_places(&self, entry: &Entry) -> Vec<PathBuf> {
        std::iter::once(self.source_path(&entry.id)).chain(entry.original.as_ref().map(PathBuf::from)).collect()
    }

    /// Gives a book its file that was taken over without it, and what only the file knows.
    pub(super) fn complete(&mut self, id: &str, filename: &str, bytes: &[u8]) -> Result<(), Trouble> {
        let source = self.source_path(id);
        if source.is_file() {
            return Ok(());
        }
        super::write_atomic(&source, bytes)?;
        let entry = self.books.get_mut(id).ok_or(Code::UnknownBook)?;
        entry.size = bytes.len() as u64;
        entry.dropbox_hash.get_or_insert_with(|| crate::dropbox::content_hash(bytes));
        entry.filename.get_or_insert_with(|| filename.to_owned());
        if entry.meta.as_ref().is_none_or(|meta| *meta == FileMeta::default()) {
            entry.meta = books::read_meta(filename, bytes).ok().or(entry.meta.take());
        }
        self.write_entry(id)
    }

    /// Where the file of a book is, and what is known about it.
    pub fn file(&self, id: &str) -> Result<FileFacts, Trouble> {
        let entry = self.book(checked_id(id)?)?;
        let there = |path: PathBuf| path.is_file().then_some(path);
        Ok(FileFacts {
            name: entry.filename.clone(),
            format: entry.format.clone(),
            size: entry.size,
            added_at: entry.added_at,
            original: entry.original.as_ref().map(PathBuf::from).and_then(there),
            kept: there(self.source_path(id)),
        })
    }

    /// Remembers where the reader himself keeps the file of a book. It is only looked at,
    /// and deleted only by `delete`.
    pub fn set_original(&mut self, id: &str, path: Option<&Path>) -> Result<(), Trouble> {
        let id = checked_id(id)?;
        let path = path.map(|path| plain_path(&path.to_string_lossy()));
        let entry = self.books.get_mut(id).ok_or(Code::UnknownBook)?;
        if entry.original == path {
            return Ok(());
        }
        entry.original = path;
        self.write_entry(id)
    }

    /// Lays the file of a book into a folder of the reader's under its own name, and
    /// remembers it there. The same book lying there already is taken as it is; another
    /// file of this name is left alone, and this one gets a number: `Name (2).epub`.
    pub fn lay_out(&mut self, id: &str, folder: &Path) -> Result<PathBuf, Trouble> {
        let entry = self.book(checked_id(id)?)?.clone();
        let bytes = read_file(entry.file_id(), &self.file_places(&entry))?;
        fs::create_dir_all(folder).map_err(|e| Trouble::new(Code::Folder).because(e))?;
        let name = entry.filename.unwrap_or_else(|| format!("{}.{}", entry.title, entry.format.to_lowercase()));
        let name = PathBuf::from(safe_name(&name));
        let part = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
        let (stem, kind) = (part(name.file_stem()), part(name.extension()));
        for number in 1..1000 {
            let path = folder.join(if number == 1 { format!("{stem}.{kind}") } else { format!("{stem} ({number}).{kind}") });
            if path.exists() {
                let same = fs::metadata(&path).is_ok_and(|data| data.len() == bytes.len() as u64)
                    && fs::read(&path).is_ok_and(|other| other == bytes);
                if !same {
                    continue;
                }
            } else {
                super::write_atomic(&path, &bytes)?;
            }
            self.set_original(id, Some(&path))?;
            return Ok(path);
        }
        Err(Code::NoNameLeft.into())
    }

    /// Deletes a book from the device, as `remove` does, and when asked the reader's own
    /// file with it. That one has to be this very book still. When it is another one by now,
    /// or cannot be deleted, nothing is deleted at all and the error says why.
    pub fn delete(&mut self, id: &str, with_original: bool) -> Result<(), Trouble> {
        self.delete_by(id, with_original, |path| fs::remove_file(path).map_err(|e| Trouble::new(Code::DeleteFile).because(e)))
    }

    /// `delete` for an app that has another way to get rid of a file, such as the recycle bin.
    pub fn delete_by(&mut self, id: &str, with_original: bool, away: impl FnOnce(&Path) -> Result<(), Trouble>) -> Result<(), Trouble> {
        if with_original {
            if let Some(path) = self.deletable(id)? {
                away(&path)?;
            }
        }
        self.remove(id)
    }

    /// The reader's own file of a book, when it may be deleted together with it, None when there
    /// is none any more. For an app that cannot hold the shelf while the file goes: Windows may
    /// ask somebody about it.
    pub fn deletable(&self, id: &str) -> Result<Option<PathBuf>, Trouble> {
        let Some(path) = self.file(id)?.original else { return Ok(None) };
        if !crate::cloud::is_book(&path.file_name().unwrap_or_default().to_string_lossy()) {
            return Err(Code::NotOurs.into());
        }
        if books::digest(&books::source_bytes(&path)?) != self.book(id)?.file_id() {
            return Err(Code::ChangedSince.into());
        }
        Ok(Some(path))
    }

    /// Books whose text was read out of the file by an older version of the parser: other
    /// devices may have a better one by now, and places are only exchanged within one text.
    /// `read_anew` helps, when the file is there.
    pub fn outdated(&self) -> Vec<String> {
        let old = self.books.values().filter(|entry| entry.parser < books::PARSER);
        old.filter(|entry| self.file_places(entry).iter().any(|path| path.is_file())).map(|entry| entry.id.clone()).collect()
    }

    /// Reads a book once more from its file with the present parser. The place and the
    /// bookmarks go over to the same words of the new text and keep their times; what the
    /// reader wrote about the book stays. Tells whether the text is another one now.
    pub fn read_anew(&mut self, id: &str) -> Result<bool, Trouble> {
        let old = self.book(checked_id(id)?)?.clone();
        let bytes = read_file(old.file_id(), &self.file_places(&old))?;
        let name = old.filename.clone().filter(|name| filename(name));
        let name = name.unwrap_or_else(|| format!("book.{}", old.format.to_lowercase()));
        let book = books::import_bytes(&self.source_path(id), &name, &bytes)?;
        self.install(&old, &book, &bytes)
    }

    pub(crate) fn check_edition(&self, id: &str, expected: &str, book: &Book) -> Result<(), Trouble> {
        let old = self.book(id)?;
        if old.file_id() != expected {
            return Err(Code::ChangedSince.into());
        }
        if self.identity(&book.id).is_some_and(|owner| owner != id) {
            return Err(Code::EditionConflict.into());
        }
        if book.missing != 0 || book.chapters.is_empty() || book.format != old.format {
            return Err(Code::Unreadable.into());
        }
        Ok(())
    }

    pub(crate) fn install(&mut self, old: &Entry, book: &Book, bytes: &[u8]) -> Result<bool, Trouble> {
        let staging = self.staging(&old.id);
        let done = self.renew(old, book, bytes, &staging);
        if done.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        done
    }

    fn renew(&mut self, old: &Entry, book: &Book, bytes: &[u8], staging: &Path) -> Result<bool, Trouble> {
        let id = &old.id;
        let replaced = old.file_id() != book.id;
        let mut entry = Entry {
            id: id.clone(),
            editions: old.editions.clone(),
            added_at: old.added_at,
            filename: old.filename.clone(),
            edits: old.edits.clone(),
            hidden: old.hidden,
            original: old.original.clone(),
            ..unpack(staging, book, Some(bytes))?
        };
        if replaced {
            entry.editions.retain(|version| version != &book.id);
            entry.editions.push(book.id.clone());
            entry.original = None;
            entry.filename.clone_from(&book.filename);
            if let Some(meta) = &old.meta {
                entry.meta = Some(meta.clone());
            }
        } else if old.filename.is_none() {
            // Without a title in the file the parser takes the name of the file, and has none.
            entry.title.clone_from(&old.title);
        }
        write_json(&staging.join("book.json"), &entry)?;
        let changed = entry.text_revision != old.text_revision;
        if changed {
            // Written down before the texts change places: whenever the program ends, the
            // place fits either the old text or the new one, see `finish_moving`.
            self.move_places(old, &entry, book)?;
        }
        let (folder, aside) = (self.book_dir(id), self.beside(id, "old"));
        let failed = |e: std::io::Error| Trouble::new(Code::SaveBook).because(e);
        let swapped = move_patiently(&folder, &aside).map_err(failed).and_then(|()| {
            move_patiently(staging, &folder).map_err(|e| {
                let _ = move_patiently(&aside, &folder);
                failed(e)
            })
        });
        if let Err(error) = swapped {
            self.reading.moving.remove(id);
            let _ = self.save();
            return Err(error);
        }
        self.books.insert(id.clone(), entry);
        if changed || replaced {
            finish_moving(&mut self.reading, &self.books);
            self.reading.moon_links.remove(id);
            self.reading.moon_unreadable.remove(id);
            self.moon_refused.remove(id);
            self.reading.hear_anew();
            self.reading.dirty = true;
            self.save()?;
        }
        // What cannot be deleted now is cleared up at the next start, and is no book till then.
        let _ = fs::remove_file(aside.join("book.json"));
        let _ = fs::remove_dir_all(&aside);
        Ok(changed)
    }

    /// Looks for the place and the bookmarks of a book in its new text.
    fn move_places(&mut self, old: &Entry, new: &Entry, book: &Book) -> Result<(), Trouble> {
        let id = &old.id;
        let known: Vec<Mark> = self.reading.marks.get(id).and_then(|texts| texts.get(&old.text_revision)).cloned().unwrap_or_default();
        let record = self.progress(id).cloned();
        if known.is_empty() && record.is_none() {
            return Ok(());
        }
        let texts: Result<Vec<String>, Trouble> =
            (0..old.chapters.len()).map(|n| self.chapter(id, n).map(|chapter: StoredChapter| chapter.text)).collect();
        let moved = Moved { old: texts?, new: book.chapters.iter().map(|chapter| chapter.text.clone()).collect() };
        Self::transfer_places(&mut self.reading, new, &moved, &known, record);
        self.save()
    }

    fn transfer_places(reading: &mut Reading, new: &Entry, moved: &Moved, known: &[Mark], record: Option<Progress>) {
        let id = &new.id;
        // Those that were taken away go along: an older device must not bring them back.
        let there = moved.places(&known.iter().map(|mark| (mark.0, mark.1)).collect::<Vec<_>>());
        let list = known.iter().zip(there).map(|(mark, (chapter, offset))| Mark(chapter, offset, mark.2, mark.3)).collect();
        marks::merge(&mut reading.marks, Marks::from([(id.clone(), BTreeMap::from([(new.text_revision.clone(), list)]))]));
        if let Some(record) = record {
            let (chapter, offset) = moved.places(&[(record.chapter, record.offset)])[0];
            let place = Progress {
                book_id: id.clone(),
                chapter,
                offset,
                percent: new.fraction(chapter, offset),
                bookmarks: marks::list(&reading.marks, id, &new.text_revision),
                text_revision: Some(new.text_revision.clone()),
                moon_raw: None,
                ..record
            };
            reading.moving.insert(id.clone(), place);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{books::golden, catalog::Edits, progress::Snapshot};

    fn folder(name: &str) -> PathBuf {
        let dir = PathBuf::from(format!("target/test-fixtures/files-{name}-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A shelf with a book whose text comes from an older version of the parser: every paragraph
    /// had a number before it, and with `joined` the chapters were one.
    fn aged(dir: &Path, joined: bool) -> (Shelf, Book) {
        let mut shelf = Shelf::open(dir, "desktop").unwrap();
        let id = shelf.add("golden.epub", &golden::epub()).unwrap().id;
        let book = books::import_bytes(Path::new("golden.epub"), "golden.epub", &golden::epub()).unwrap();
        let mut old = book.clone();
        for chapter in &mut old.chapters {
            let numbered = |(n, line): (usize, &str)| if line.is_empty() { String::new() } else { format!("[{n}] {line}") };
            chapter.text = chapter.text.lines().enumerate().map(numbered).collect::<Vec<_>>().join("\n");
        }
        if joined {
            let mut chapters = std::mem::take(&mut old.chapters).into_iter();
            let mut first = chapters.next().unwrap();
            for chapter in chapters {
                first.text = format!("{}\n\n{}", first.text, chapter.text);
            }
            old.chapters.push(first);
        }
        let home = shelf.book_dir(&id);
        for chapter in 0..book.chapters.len() {
            fs::remove_file(home.join(format!("c{chapter}.json"))).unwrap();
        }
        old.parser = 1;
        let entry = Entry { added_at: 1_796_000_000, ..unpack(&home, &old, None).unwrap() };
        write_json(&home.join("book.json"), &entry).unwrap();
        (Shelf::open(dir, "desktop").unwrap(), old)
    }

    /// The first letters that stand at a place, without what separates them.
    fn words_at(shelf: &Shelf, id: &str, (chapter, offset): Place) -> String {
        let text = shelf.chapter(id, chapter).unwrap().text;
        text.chars().skip(offset).filter(|c| c.is_alphanumeric()).take(8).collect()
    }

    fn find(shelf: &Shelf, id: &str, words: &str) -> Place {
        (0..shelf.book(id).unwrap().chapters.len())
            .find_map(|n| {
                let text = shelf.chapter(id, n).unwrap().text;
                Some((n, text[..text.find(words)?].chars().count()))
            })
            .unwrap()
    }

    #[test]
    fn a_book_read_anew_keeps_its_place_and_its_bookmarks_at_the_same_words() {
        for joined in [false, true] {
            let dir = folder("anew");
            let (mut shelf, old) = aged(&dir, joined);
            let id = old.id.clone();
            assert_eq!(shelf.outdated(), std::slice::from_ref(&id));
            let (first, second, third) = (find(&shelf, &id, "Дорогой друг"), find(&shelf, &id, "Описание"), find(&shelf, &id, "Конец главы"));
            for place in [first, second, third] {
                shelf.toggle_bookmark(&id, place.0, place.1).unwrap();
            }
            shelf.toggle_bookmark(&id, third.0, third.1).unwrap();
            let here = find(&shelf, &id, "Пишу тебе");
            let before = shelf.set_position(&id, here.0, here.1).unwrap();
            shelf.set_edits(&id, Edits { rating: 5, ..Edits::default() }).unwrap();
            shelf.set_original(&id, Some(Path::new("C:/Books/a.epub"))).unwrap();
            shelf.add_reading(&id, 60., 200, 2026122220).unwrap();
            shelf.published(&shelf.snapshot()).unwrap();
            let words = [first, second, here].map(|place| words_at(&shelf, &id, place));

            assert!(shelf.read_anew(&id).unwrap());
            // The same on the disk as in the memory.
            for shelf in [&shelf, &Shelf::open(&dir, "desktop").unwrap()] {
                let entry = shelf.book(&id).unwrap();
                let fresh = books::import_bytes(Path::new("golden.epub"), "golden.epub", &golden::epub()).unwrap();
                assert_eq!((entry.parser, &entry.text_revision, entry.chapters.len()), (books::PARSER, &crate::text_revision(&fresh), 4));
                assert_eq!((entry.added_at, entry.edits.rating, entry.original.as_deref()), (1_796_000_000, 5, Some("C:/Books/a.epub")));
                let place = shelf.progress(&id).unwrap();
                assert_eq!(place.bookmarks.len(), 2, "one was taken away before");
                let there = [place.bookmarks[0], place.bookmarks[1], (place.chapter, place.offset)].map(|place| words_at(shelf, &id, place));
                assert_eq!(there, words, "joined: {joined}");
                // It was read when it was read, by whoever did.
                assert_eq!((place.updated_at, &place.device), (before.updated_at, &before.device));
                assert_eq!(place.percent, entry.fraction(place.chapter, place.offset));
                assert_eq!(shelf.all_statistics()[&id][shelf.device()].seconds, 60.);
                assert!(shelf.dirty() && shelf.outdated().is_empty());
            }
            // Nothing is left beside the book, and once more changes nothing.
            assert_eq!(fs::read_dir(dir.join("books")).unwrap().count(), 1);
            let place = shelf.progress(&id).cloned();
            assert!(!shelf.read_anew(&id).unwrap());
            assert_eq!(shelf.progress(&id), place.as_ref());
        }
    }

    /// A book as parser 3 put it on the shelf: the same text, and nothing beside it.
    fn of_parser_3(dir: &Path, name: &str, bytes: &[u8]) -> String {
        use serde_json::Value;
        let id = Shelf::open(dir, "desktop").unwrap().add(name, bytes).unwrap().id;
        let home = dir.join("books").join(&id);
        let mut entry: Value = crate::shelf::read_json(&home.join("book.json")).unwrap();
        for chapter in 0..entry["chapters"].as_array().unwrap().len() {
            let file = home.join(format!("c{chapter}.json"));
            let mut stored: Value = crate::shelf::read_json(&file).unwrap();
            let known = stored.as_object_mut().unwrap();
            known.retain(|key, _| !matches!(key.as_str(), "runs" | "links" | "typed" | "forms"));
            write_json(&file, &stored).unwrap();
        }
        entry["parser"] = 3.into();
        write_json(&home.join("book.json"), &entry).unwrap();
        id
    }

    #[test]
    fn emphasis_comes_to_the_books_of_a_shelf_and_nothing_else_changes() {
        let dir = folder("emphasis");
        let ids = [("golden.epub", golden::epub()), ("golden.fb2", golden::fb2()), ("Повесть.txt", "Глава 1\n\nЛодка пришла.".into())]
            .map(|(name, bytes)| of_parser_3(&dir, name, &bytes));
        let gone = of_parser_3(&dir, "gone.fb2", "<FictionBook><body><section><p>Ветер <strong>был</strong>.</p></section></body></FictionBook>".as_bytes());
        let mut shelf = Shelf::open(&dir, "desktop").unwrap();
        for id in ids.iter().chain([&gone]) {
            let chapter = shelf.book(id).unwrap().chapters.len() - 1;
            shelf.set_position(id, chapter, 5).unwrap();
            shelf.toggle_bookmark(id, 0, 3).unwrap();
            shelf.add_reading(id, 60., 200, 2026122220).unwrap();
        }
        shelf.set_edits(&ids[0], Edits { rating: 4, ..Edits::default() }).unwrap();
        // The other devices know everything, and need not hear anything of this.
        shelf.published(&shelf.snapshot()).unwrap();
        fs::remove_file(shelf.source_path(&gone)).unwrap();
        let read = |name: &str| fs::read(dir.join(name)).unwrap();
        let (reading, lost) = (read("reading.json"), read(&format!("books/{gone}/c0.json")));
        let before = [&ids[0], &ids[1], &ids[2], &gone].map(|id| shelf.book(id).unwrap().clone());

        let mut waiting = shelf.outdated();
        waiting.sort();
        let mut there = ids.to_vec();
        there.sort();
        assert_eq!(waiting, there, "without its file nothing can be read anew");
        for id in waiting {
            assert!(!shelf.read_anew(&id).unwrap(), "the text is another one");
        }
        assert_eq!(shelf.read_anew(&gone).unwrap_err().code, Code::NoFile);
        // Not a byte of what was read is another one: places, bookmarks, hours, and nothing is to be sent.
        assert_eq!(read("reading.json"), reading);
        assert_eq!(read(&format!("books/{gone}/c0.json")), lost);
        for shelf in [&shelf, &Shelf::open(&dir, "desktop").unwrap()] {
            assert!(!shelf.dirty() && shelf.outdated().is_empty());
            for old in &before {
                let new = shelf.book(&old.id).unwrap();
                assert_eq!((&new.text_revision, &new.chapters, new.added_at, &new.edits), (&old.text_revision, &old.chapters, old.added_at, &old.edits));
                assert_eq!(new.parser, if old.id == gone { 3 } else { books::PARSER });
                assert_eq!(shelf.progress(&old.id).unwrap().bookmarks, [(0, 3)]);
            }
            let runs = |id: &str| shelf.chapter(id, shelf.book(id).unwrap().chapters.len() - 2).unwrap().runs.len();
            assert!(runs(&ids[0]) > 0 && runs(&ids[1]) > 0 && shelf.chapter(&gone, 0).unwrap().runs.is_empty());
            assert_eq!((shelf.book(&ids[2]).unwrap().toc[0].title.as_str(), shelf.chapter(&ids[2], 0).unwrap().typed), ("Глава 1", true));
        }
    }

    #[test]
    fn places_find_their_words_however_the_text_is_cut_into_chapters() {
        use rand::{Rng, SeedableRng};
        let mut dice = rand::rngs::StdRng::seed_from_u64(7);
        for round in 0..60 {
            // Every word occurs once, so there is one right place for each.
            let words: Vec<String> = (0..dice.gen_range(30..150)).map(|n| format!("слово{n}конец")).collect();
            let mut cut = |space: &str| {
                let mut chapters = vec![String::new()];
                for (n, word) in words.iter().enumerate() {
                    if n > 0 && dice.gen_ratio(1, 25) {
                        chapters.push(String::new());
                    }
                    let last = chapters.last_mut().unwrap();
                    last.push_str(if last.is_empty() { "" } else { space });
                    last.push_str(word);
                }
                chapters
            };
            let moved = Moved { old: cut(" "), new: cut("\n\n") };
            let mut places = Vec::new();
            for (chapter, text) in moved.old.iter().enumerate() {
                let starts = text.char_indices().enumerate().filter(|(_, (byte, _))| text[*byte..].starts_with("слово"));
                places.extend(starts.map(|(offset, _)| (chapter, offset)));
            }
            let end = (moved.old.len() - 1, moved.old.last().unwrap().chars().count());
            let word = |chapters: &[String], (chapter, offset): Place| chapters[chapter].chars().skip(offset).take_while(|c| !c.is_whitespace()).collect::<String>();
            let found = moved.places(&places);
            for (n, (&from, &to)) in places.iter().zip(&found).enumerate() {
                // At the very end there is too little text to look for.
                if n + 3 < places.len() && !(from.1 == 0 && to == from) {
                    assert_eq!(word(&moved.new, to), word(&moved.old, from), "round {round}, {from:?} to {to:?}");
                }
                assert!(to.0 < moved.new.len() && to.1 <= moved.new[to.0].chars().count(), "round {round}");
            }
            let last = moved.places(&[end])[0];
            assert_eq!(last, (moved.new.len() - 1, moved.new.last().unwrap().chars().count()), "the end stays the end");
            assert_eq!(moved.places(&[(0, 0)]), [(0, 0)]);
        }
    }

    #[test]
    fn reading_anew_may_end_at_any_moment() {
        let dir = folder("ends");
        let (mut shelf, old) = aged(&dir, false);
        let id = old.id.clone();
        let here = find(&shelf, &id, "Пишу тебе");
        shelf.set_position(&id, here.0, here.1).unwrap();
        let (words, home) = (words_at(&shelf, &id, here), shelf.book_dir(&id));
        let before = fs::read(dir.join("reading.json")).unwrap();
        // What `renew` does step by step: the new book lies beside the old one, its place is noted.
        let bytes = golden::epub();
        let book = books::import_bytes(Path::new("golden.epub"), "golden.epub", &bytes).unwrap();
        let staging = shelf.staging(&id);
        let entry = unpack(&staging, &book, Some(&bytes)).unwrap();
        write_json(&staging.join("book.json"), &entry).unwrap();
        let known = shelf.book(&id).unwrap().clone();
        shelf.move_places(&known, &entry, &book).unwrap();
        let check = |revision: &str, what: &str| {
            let shelf = Shelf::open(&dir, "desktop").unwrap();
            assert_eq!(shelf.book(&id).unwrap().text_revision, revision, "{what}");
            let place = shelf.progress(&id).unwrap_or_else(|| panic!("{what}: no place"));
            assert_eq!(words_at(&shelf, &id, (place.chapter, place.offset)), words, "{what}");
            shelf
        };
        check(&known.text_revision, "noted");
        // The old one is put aside; then the end. The start brings it back.
        let aside = shelf.beside(&id, "old");
        fs::rename(&home, &aside).unwrap();
        check(&known.text_revision, "put aside");
        assert!(home.is_dir() && !aside.exists());
        // The new one is in its place, the end comes before the place is written.
        fs::rename(&home, &aside).unwrap();
        fs::rename(&staging, &home).unwrap();
        let mut later = check(&entry.text_revision, "changed places");
        assert!(!aside.exists());
        // And reading goes on in it.
        later.set_position(&id, 0, 3).unwrap();
        assert_eq!(Shelf::open(&dir, "desktop").unwrap().progress(&id).unwrap().offset, 3);
        assert!(!String::from_utf8(fs::read(dir.join("reading.json")).unwrap()).unwrap().contains("moving"));
        // A note whose book never came does no harm: the old place still holds.
        fs::write(dir.join("reading.json"), before).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_file_somebody_looks_into_for_a_moment_does_not_stop_the_saving() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = folder("busy");
        let mut shelf = Shelf::open(&dir, "desktop").unwrap();
        let id = shelf.add("golden.epub", &golden::epub()).unwrap().id;
        // Open for reading only, and nobody may move or delete it meanwhile.
        let hold = |path: PathBuf| {
            let file = fs::OpenOptions::new().read(true).share_mode(1).open(path).unwrap();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(150));
                drop(file);
            })
        };
        let holder = hold(dir.join("reading.json"));
        shelf.set_position(&id, 1, 5).unwrap();
        holder.join().unwrap();
        assert_eq!(Shelf::open(&dir, "desktop").unwrap().progress(&id).unwrap().offset, 5);
        let holder = hold(shelf.book_dir(&id).join("c0.json"));
        shelf.read_anew(&id).unwrap();
        holder.join().unwrap();
        assert_eq!(fs::read_dir(dir.join("books")).unwrap().count(), 1);
    }

    #[test]
    fn a_picture_used_in_many_chapters_is_stored_once() {
        use base64::Engine;
        let dir = folder("pictures");
        let mut book = books::import_bytes(Path::new("golden.epub"), "golden.epub", &golden::epub()).unwrap();
        let picture = |bytes: &[u8]| books::Illustration { offset: 0, data: base64::engine::general_purpose::STANDARD.encode(bytes), alt: String::new() };
        let mut chapter = book.chapters[0].clone();
        chapter.images = vec![picture(&[7; 5000]), picture(&[8; 5000]), books::Illustration { data: "no base64!".into(), ..picture(&[]) }];
        book.chapters = vec![chapter; 60];
        let entry = unpack(&dir.join("book"), &book, None).unwrap();
        assert_eq!((entry.chapters.len(), fs::read_dir(dir.join("book/img")).unwrap().count()), (60, 2));
        for n in 0..60 {
            let stored: StoredChapter = crate::shelf::read_json(&dir.join(format!("book/c{n}.json"))).unwrap();
            assert_eq!(stored.images.len(), 2);
            assert_eq!(fs::read(dir.join("book/img").join(&stored.images[1].file)).unwrap(), [8; 5000]);
        }
    }

    #[test]
    fn a_book_without_its_file_says_so_until_the_file_comes() {
        let dir = folder("nofile");
        let mut shelf = Shelf::open(&dir, "desktop").unwrap();
        let id = shelf.add("golden.epub", &golden::epub()).unwrap().id;
        let facts = shelf.file(&id).unwrap();
        assert_eq!((facts.name.as_deref(), facts.format.as_str(), facts.size), (Some("golden.epub"), "EPUB", golden::epub().len() as u64));
        assert_eq!((facts.kept.as_deref(), facts.original), (Some(shelf.source_path(&id).as_path()), None));
        fs::remove_file(shelf.source_path(&id)).unwrap();
        assert_eq!(shelf.file(&id).unwrap().kept, None);
        assert_eq!(shelf.read_anew(&id).unwrap_err().code, Code::NoFile);
        assert!(shelf.outdated().is_empty());
        // Another file in its place is not taken for it.
        fs::write(shelf.source_path(&id), "another").unwrap();
        assert!(shelf.read_anew(&id).is_err() && shelf.lay_out(&id, &dir.join("Out")).is_err());
        fs::remove_file(shelf.source_path(&id)).unwrap();
        // The reader's own file is as good, and the same book added again gives it back.
        let own = dir.join("golden.epub");
        fs::write(&own, golden::epub()).unwrap();
        shelf.set_original(&id, Some(&own)).unwrap();
        assert!(!shelf.read_anew(&id).unwrap());
        assert_eq!(fs::read(shelf.source_path(&id)).unwrap(), golden::epub());
        fs::remove_file(shelf.source_path(&id)).unwrap();
        shelf.add("again.epub", &golden::epub()).unwrap();
        assert!(shelf.file(&id).unwrap().kept.is_some());
        assert!(shelf.file("../../etc").is_err() && shelf.file("unknown").is_err());
    }

    #[test]
    fn only_the_file_of_the_book_is_deleted_with_it() {
        let dir = folder("delete");
        let own = dir.join("Моя книга.epub");
        let start = |own: &Path| {
            let mut shelf = Shelf::open(&dir.join("Library"), "desktop").unwrap();
            fs::write(own, golden::epub()).unwrap();
            let id = shelf.add("Моя книга.epub", &golden::epub()).unwrap().id;
            shelf.set_original(&id, Some(own)).unwrap();
            shelf.set_position(&id, 1, 5).unwrap();
            (shelf, id)
        };
        let (mut shelf, id) = start(&own);
        // The file is another one by now: nothing is deleted.
        fs::write(&own, "Другая книга").unwrap();
        assert_eq!(shelf.delete(&id, true).unwrap_err().code, Code::ChangedSince);
        assert!(own.is_file() && shelf.book(&id).is_ok() && shelf.chapter(&id, 0).is_ok());
        // Only the book in the library.
        shelf.delete(&id, false).unwrap();
        assert!(own.is_file() && shelf.book(&id).is_err());
        let (mut shelf, id) = start(&own);
        shelf.delete(&id, true).unwrap();
        assert!(!own.exists() && shelf.book(&id).is_err());
        assert_eq!(fs::read_dir(dir.join("Library/books")).unwrap().count(), 0);
        // Its place waits for the book to come back; a file that is gone already is no trouble.
        let (mut shelf, id) = start(&own);
        assert_eq!(shelf.progress(&id).unwrap().offset, 5);
        fs::remove_file(&own).unwrap();
        shelf.delete(&id, true).unwrap();
        // A file of another kind was never a book of ours.
        let other = dir.join("notes.docx");
        let (mut shelf, id) = start(&other);
        assert!(shelf.delete(&id, true).is_err());
        assert!(other.is_file() && shelf.book(&id).is_ok());
    }

    #[test]
    fn what_was_written_about_a_book_waits_for_it() {
        let mut shelf = Shelf::open(&folder("waits"), "desktop").unwrap();
        let id = shelf.add("golden.epub", &golden::epub()).unwrap().id;
        shelf.set_edits(&id, Edits { rating: 4, series: Some("Цикл".into()), ..Edits::default() }).unwrap();
        let sent = shelf.snapshot();
        shelf.remove(&id).unwrap();
        // The other devices are told the same as before, and the book has it all when it is back.
        assert_eq!(shelf.snapshot().edits, sent.edits);
        shelf.add("golden.epub", &golden::epub()).unwrap();
        assert_eq!(shelf.book(&id).unwrap().edits, sent.edits[&id]);
        // What was changed on another device meanwhile is there from the first moment, too.
        let mut other = Shelf::open(&folder("waits-other"), "desktop").unwrap();
        other.merge(sent.clone()).unwrap();
        assert_eq!(other.add("golden.epub", &golden::epub()).unwrap().edits.rating, 4);
        // The later change still wins, whoever made it.
        shelf.set_edits(&id, Edits { rating: 1, ..Edits::default() }).unwrap();
        let mut later = shelf.snapshot();
        later.edits.get_mut(&id).unwrap().updated_at += 60;
        other.merge(later.clone()).unwrap();
        assert_eq!((other.book(&id).unwrap().edits.rating, other.snapshot().edits), (1, later.edits));
    }

    #[test]
    fn a_file_is_laid_into_the_folder_of_the_reader_once() {
        let dir = folder("lay");
        let mut shelf = Shelf::open(&dir.join("Library"), "desktop").unwrap();
        let id = shelf.add("Что: дальше?.epub", &golden::epub()).unwrap().id;
        let books = dir.join("Книги");
        let path = shelf.lay_out(&id, &books).unwrap();
        assert_eq!(path.file_name().unwrap(), "Что_ дальше_.epub");
        assert_eq!(fs::read(&path).unwrap(), golden::epub());
        assert_eq!(shelf.lay_out(&id, &books).unwrap(), path);
        assert_eq!(shelf.file(&id).unwrap().original, Some(path.clone()));
        // Another file with this name stays as it is.
        fs::write(&path, "чужое").unwrap();
        let second = shelf.lay_out(&id, &books).unwrap();
        assert_eq!(second.file_name().unwrap(), "Что_ дальше_ (2).epub");
        assert_eq!(shelf.lay_out(&id, &books).unwrap(), second);
        assert_eq!((fs::read(&path).unwrap(), fs::read_dir(&books).unwrap().count()), ("чужое".as_bytes().to_vec(), 2));
        for (name, safe) in [("CON.epub", "_CON.epub"), ("com1.txt", "_com1.txt"), ("Comet.fb2", "Comet.fb2"), ("Конец. ", "Конец"), ("", "_"), ("a<b>|c", "a_b__c")] {
            assert_eq!(safe_name(name), safe);
        }
        for (path, plain) in [(r"\\?\C:\Книги\а.epub", r"C:\Книги\а.epub"), (r"\\?\UNC\nas\b.epub", r"\\nas\b.epub"), ("/sdcard/c.epub", "/sdcard/c.epub")] {
            assert_eq!(plain_path(path), plain);
        }
    }

    #[test]
    fn other_devices_with_the_old_text_are_understood_and_not_followed() {
        let dir = folder("others");
        let (mut shelf, old) = aged(&dir, false);
        let id = old.id.clone();
        shelf.set_position(&id, 1, 40).unwrap();
        shelf.toggle_bookmark(&id, 1, 40).unwrap();
        let theirs: Snapshot = shelf.snapshot();
        shelf.read_anew(&id).unwrap();
        let place = shelf.progress(&id).cloned().unwrap();
        // The phone still has the text of the older version and has read on in it.
        let mut later = theirs;
        later.progress[0].updated_at += 100;
        later.progress[0].offset += 9;
        assert!(shelf.merge(later).unwrap().is_empty());
        assert_eq!(shelf.progress(&id), Some(&place));
        // Its bookmarks for the old text are kept for it.
        assert_eq!(shelf.snapshot().marks[&id].len(), 2);
    }
}
