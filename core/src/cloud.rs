//! Books and progress in Dropbox, for apps that keep their library in a
//! `Shelf` (Android) and, for the covers, for the Windows app too.
//!
//! - `peek`: title, author, series and cover of a book in Dropbox without
//!   downloading it. An EPUB is a zip file; only its directory, package file
//!   and cover image are fetched with ranged requests. A small FB2 is read
//!   whole (its cover is usually at the end of the file).
//! - `peek_file`: the same of a book file on this device that is not on the shelf.
//! - `Covers`: a folder that keeps what `peek` found, by the content hash of
//!   the file, so the list of books shows covers at once next time.
//! - `sync`: one exchange round with the other devices (`orbit-progress-v1.json`)
//!   and with Moon+ Reader (`.po` files), the same rules as the Windows app.
use crate::{
    books::{self, packed},
    dropbox::{content_hash, Dropbox, File, SnapshotWrite},
    moon,
    shelf::{Entry, Shelf},
    progress::{Progress, Snapshot},
};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

/// Supported book files in a folder, also of Dropbox: EPUB, FB2, TXT, Markdown, and zip files, in which such a book may lie.
/// Whether one really does, `Covers` finds out.
pub fn is_book(name: &str) -> bool {
    crate::dropbox::filename(name) && books::is_book(name)
}

/// What a book in Dropbox looks like on the shelf before it is downloaded.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Peek {
    pub title: String,
    pub author: String,
    pub series: Option<String>,
    pub series_index: Option<f32>,
    /// A zip file without a book in it, or with several: nothing for a shelf.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub other: bool,
    /// The cover image file, when `Covers` keeps one.
    #[serde(skip)]
    pub cover: Option<PathBuf>,
}

const BLOCK: u64 = 64 * 1024;
/// More than this is not fetched for one cover, whatever the archive says.
const PEEK_BUDGET: u64 = 6 * 1024 * 1024;
/// FB2 books up to this size are read whole for their cover.
const FB2_WHOLE: u64 = 4 * 1024 * 1024;

/// A book file in Dropbox read piece by piece, with the pieces kept.
struct Ranged<'a> {
    client: &'a Dropbox,
    file: &'a File,
    position: u64,
    blocks: BTreeMap<u64, Vec<u8>>,
    fetched: u64,
    /// Why Dropbox did not give a piece, if so. The parsers above only see a
    /// file that cannot be read.
    failure: &'a RefCell<Option<String>>,
}

impl Ranged<'_> {
    fn block(&mut self, index: u64) -> std::io::Result<&[u8]> {
        if !self.blocks.contains_key(&index) {
            if self.fetched >= PEEK_BUDGET {
                return Err(std::io::Error::other("слишком много данных для обложки"));
            }
            let bytes = self
                .client
                .read_range(self.file, index * BLOCK, BLOCK)
                .map_err(|error| {
                    *self.failure.borrow_mut() = Some(error.clone());
                    std::io::Error::other(error)
                })?;
            self.fetched += bytes.len() as u64;
            self.blocks.insert(index, bytes);
        }
        Ok(&self.blocks[&index])
    }
}

impl Read for Ranged<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.position >= self.file.size || buf.is_empty() {
            return Ok(0);
        }
        let index = self.position / BLOCK;
        let within = (self.position % BLOCK) as usize;
        let block = self.block(index)?;
        if within >= block.len() {
            return Ok(0);
        }
        let count = buf.len().min(block.len() - within);
        buf[..count].copy_from_slice(&block[within..within + count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for Ranged<'_> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let target = match to {
            SeekFrom::Start(at) => at as i128,
            SeekFrom::End(delta) => self.file.size as i128 + delta as i128,
            SeekFrom::Current(delta) => self.position as i128 + delta as i128,
        };
        if target < 0 {
            return Err(std::io::Error::other("seek before the start"));
        }
        self.position = target as u64;
        Ok(self.position)
    }
}

/// Why a book in Dropbox shows no title and cover.
enum PeekError {
    /// Dropbox did not give the data: no network, no sign-in, a changed file.
    /// Another time it may.
    Fetch(String),
    /// The file itself cannot be read, now or later.
    Book(String),
}

/// Reads what the shelf shows of a book in Dropbox, with its cover bytes.
pub fn peek(client: &Dropbox, file: &File) -> Result<(Peek, Option<Vec<u8>>), String> {
    try_peek(client, file).map_err(|error| match error {
        PeekError::Fetch(message) | PeekError::Book(message) => message,
    })
}

fn try_peek(client: &Dropbox, file: &File) -> Result<(Peek, Option<Vec<u8>>), PeekError> {
    let failure = RefCell::new(None);
    let result = read_peek(client, file, &failure);
    // Also when only the cover is missing because of it.
    match failure.into_inner() {
        Some(message) => Err(PeekError::Fetch(message)),
        None => result.map_err(PeekError::Book),
    }
}

fn read_peek(
    client: &Dropbox,
    file: &File,
    failure: &RefCell<Option<String>>,
) -> Result<(Peek, Option<Vec<u8>>), String> {
    let lower = file.name.to_lowercase();
    if lower.ends_with(".epub") {
        let ranged = Ranged { client, file, position: 0, blocks: BTreeMap::new(), fetched: 0, failure };
        // Another picture than the named cover would cost more requests.
        return epub_peek(ranged, &file.name, false);
    }
    if lower.ends_with(".fb2") && file.size <= FB2_WHOLE {
        let bytes = client
            .read_range(file, 0, file.size)
            .inspect_err(|error| *failure.borrow_mut() = Some(error.clone()))?;
        return whole_peek(&bytes, &file.name);
    }
    if lower.ends_with(".zip") {
        let ranged = Ranged { client, file, position: 0, blocks: BTreeMap::new(), fetched: 0, failure };
        return packed_peek(ranged, &file.name);
    }
    Ok((unread(&file.name), None))
}

/// What a zip file holds is told by its directory; the book in it has to be read whole. A large one
/// shows only its name.
fn packed_peek(source: impl Read + Seek, name: &str) -> Result<(Peek, Option<Vec<u8>>), String> {
    // Nobody expects a book in every zip file; in `a.fb2.zip` somebody does.
    let none = || Ok((Peek { other: !books::is_open(name), ..unread(name) }, None));
    let Ok(mut archive) = zip::ZipArchive::new(source) else { return none() };
    let Ok(found) = packed::find(&archive) else { return none() };
    let Some(place) = found.place else {
        let source = archive.into_inner();
        return epub_peek(source, name, false);
    };
    let small = archive.by_index(place).is_ok_and(|file| file.compressed_size() <= FB2_WHOLE && file.size() <= books::MAX_BYTES);
    if matches!(found.kind, "txt" | "md") || !small {
        return Ok((unread(name), None));
    }
    let bytes = packed::take(&mut archive, place)?;
    opened_peek(&packed::Opened { kind: found.kind, bytes: bytes.into() }, name)
}

/// What is shown of a book that was not read.
fn unread(name: &str) -> Peek {
    Peek { title: books::stem(name), ..Peek::default() }
}

/// Reads the directory of an EPUB, its package file and the cover, and nothing else. `any` takes
/// the first picture of the book when it names no cover, as the shelf does.
fn epub_peek(source: impl Read + Seek, name: &str, any: bool) -> Result<(Peek, Option<Vec<u8>>), String> {
    let mut archive = zip::ZipArchive::new(source).map_err(|e| format!("EPUB не читается: {e}"))?;
    let (root, opf) = books::epub_package(&mut archive)?;
    let d = books::xml(&opf).map_err(|e| e.to_string())?;
    let (title, author) = books::epub_names(&d);
    let meta = books::epub_meta(&d);
    let peek = Peek {
        title: title.unwrap_or_else(|| books::stem(name)),
        author: author.unwrap_or_default(),
        series: meta.series,
        series_index: meta.series_index,
        ..Peek::default()
    };
    let named = books::epub_cover_href(&d).map(|href| books::resolve(&root, href));
    let picture = named.or_else(|| books::epub_first_picture(&mut archive, &d, &root).filter(|_| any));
    let cover = picture.and_then(|name| {
        let entry = archive.by_name(&name).ok()?;
        if entry.size() > 3_000_000 {
            return None;
        }
        let mut bytes = Vec::new();
        entry.take(3_000_001).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    });
    Ok((peek, cover))
}

/// The same of a book that has to be read whole for it.
fn whole_peek(bytes: &[u8], name: &str) -> Result<(Peek, Option<Vec<u8>>), String> {
    use base64::Engine;
    let book = books::import_bytes(Path::new(name), name, bytes)?;
    let meta = book.meta.unwrap_or_default();
    let peek = Peek { title: book.title, author: book.author, series: meta.series, series_index: meta.series_index, ..Peek::default() };
    Ok((peek, book.cover.and_then(|data| base64::engine::general_purpose::STANDARD.decode(data).ok())))
}

/// The same of a book that is here, out of its archive if it had one.
fn opened_peek(book: &packed::Opened, name: &str) -> Result<(Peek, Option<Vec<u8>>), String> {
    match book.kind {
        "epub" => epub_peek(std::io::Cursor::new(&book.bytes), name, true),
        "fb2" => whole_peek(&book.bytes, &format!("{}.fb2", books::stem(name))),
        _ => Ok((unread(name), None)),
    }
}

/// A book file on this device that is not on the shelf.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalBook {
    /// The id it has on the shelf once it is added.
    pub id: String,
    /// By which Dropbox knows the same contents, see `File::content_hash`.
    pub content_hash: String,
    pub size: u64,
    pub peek: Peek,
}

/// Reads what the shelf shows of a book file on this device, with its cover bytes. Nothing is
/// stored; a file that is no book that can be read is an error.
pub fn peek_file(path: &Path) -> Result<(LocalBook, Option<Vec<u8>>), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    // Nothing else is worth reading.
    peek_bytes(&name, &if is_book(&name) { books::source_bytes(path)? } else { Vec::new() })
}

/// `peek_file` for a file that was read already.
fn peek_bytes(name: &str, bytes: &[u8]) -> Result<(LocalBook, Option<Vec<u8>>), String> {
    if !is_book(name) {
        return Err(packed::UNSUPPORTED.into());
    }
    let (peek, cover) = opened_peek(&packed::open(name, bytes)?, name)?;
    let book = LocalBook { id: books::digest(bytes), content_hash: content_hash(bytes), size: bytes.len() as u64, peek };
    Ok((book, cover))
}

/// Book files in a folder of this device, by name.
pub fn local_books(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let files = fs::read_dir(folder).map_err(|e| format!("Папка книг недоступна: {e}"))?;
    let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut files: Vec<PathBuf> = files.flatten().map(|file| file.path()).filter(|path| is_book(&name(path)) && path.is_file()).collect();
    files.sort_by(|a, b| crate::catalog::natural(&name(a), &name(b)));
    Ok(files)
}

/// What `peek` found, kept in a folder by the content hash of each file.
pub struct Covers {
    dir: PathBuf,
}

/// The file `Covers` keeps for a book.
#[derive(Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    peek: Peek,
    /// The book itself was read. Earlier versions also kept peeks that failed
    /// without a network or a sign-in, and did not mark them.
    #[serde(default)]
    checked: bool,
}

impl Covers {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf() }
    }

    fn key(file: &File) -> String {
        let source = file.content_hash.clone().unwrap_or_else(|| format!("{}:{}", file.name, file.rev));
        books::digest(source.as_bytes())[..32].to_owned()
    }

    fn kept(&self, file: &File) -> Option<Kept> {
        let key = Self::key(file);
        let mut kept: Kept = serde_json::from_slice(&fs::read(self.dir.join(format!("{key}.json"))).ok()?).ok()?;
        let image = self.dir.join(format!("{key}.img"));
        kept.peek.cover = image.is_file().then_some(image);
        Some(kept)
    }

    /// The kept result for this exact file, if any.
    pub fn known(&self, file: &File) -> Option<Peek> {
        let Kept { peek, checked } = self.kept(file)?;
        // Without a cover it may be one of the old failures: look again, once.
        (checked || peek.cover.is_some()).then_some(peek)
    }

    /// The kept result, or a fresh one; the file name alone when Dropbox does
    /// not answer.
    pub fn get(&self, client: &Dropbox, file: &File) -> Peek {
        self.fetch(client, file).unwrap_or_else(|_| unread(&file.name))
    }

    /// The kept result, or a fresh `peek` that is then kept. A book that cannot
    /// be read is kept as the file name alone, so it is not retried on every
    /// visit. A failure of the network or the sign-in is an error and leaves
    /// nothing behind.
    pub fn fetch(&self, client: &Dropbox, file: &File) -> Result<Peek, String> {
        if let Some(found) = self.known(file) {
            return Ok(found);
        }
        let key = Self::key(file);
        let (mut peek, cover) = match try_peek(client, file) {
            Ok(found) => found,
            Err(PeekError::Book(_)) => (unread(&file.name), None),
            // What an earlier version kept is better than nothing meanwhile.
            Err(PeekError::Fetch(message)) => return self.kept(file).map(|kept| kept.peek).ok_or(message),
        };
        peek.cover = self.keep_image(&key, cover);
        let kept = Kept { peek, checked: true };
        self.keep(&key, &kept);
        Ok(kept.peek)
    }

    /// What `peek_file` finds, kept by the name of the file, its size and its time: a file is
    /// read once and not again until it is another one. So is one that is no book. One that
    /// somebody else has for himself just now is an error of this moment, and nothing is kept.
    pub fn local(&self, path: &Path) -> Result<LocalBook, String> {
        let data = fs::metadata(path).map_err(|e| format!("Файл книги недоступен: {e}"))?;
        let time = data.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).unwrap_or_default();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let key = books::digest(format!("{name}:{}:{}", data.len(), time.as_nanos()).as_bytes())[..32].to_owned();
        let known = fs::read(self.dir.join(format!("{key}.json"))).ok();
        if let Some(kept) = known.and_then(|json| serde_json::from_slice::<Result<LocalBook, String>>(&json).ok()) {
            let image = self.dir.join(format!("{key}.img"));
            return kept.map(|mut book| {
                book.peek.cover = image.is_file().then_some(image);
                book
            });
        }
        let bytes = books::source_bytes(path)?;
        let found = peek_bytes(&name, &bytes).map(|(mut book, cover)| {
            book.peek.cover = self.keep_image(&key, cover);
            book
        });
        self.keep(&key, &found);
        found
    }

    fn keep_image(&self, key: &str, bytes: Option<Vec<u8>>) -> Option<PathBuf> {
        let _ = fs::create_dir_all(&self.dir);
        let image = self.dir.join(format!("{key}.img"));
        fs::write(&image, bytes?).is_ok().then_some(image)
    }

    fn keep(&self, key: &str, what: &impl Serialize) {
        let _ = fs::create_dir_all(&self.dir);
        if let Ok(json) = serde_json::to_vec(what) {
            let _ = fs::write(self.dir.join(format!("{key}.json")), json);
        }
    }
}

/// Book files in Dropbox, by name.
pub fn remote_books(client: &Dropbox) -> Result<Vec<File>, String> {
    let mut files: Vec<File> = client.books()?.into_iter().filter(|f| is_book(&f.name)).collect();
    files.sort_by(|a, b| crate::catalog::natural(&a.name, &b.name));
    Ok(files)
}

/// Notices files that were renamed in the Dropbox folder: Moon+ Reader keeps its
/// position under the name of the book file.
pub fn follow_names(shelf: &mut Shelf, files: &[File]) -> Result<(), String> {
    let listed: std::collections::BTreeSet<String> = files.iter().map(|file| file.name.to_lowercase()).collect();
    let books = shelf.by_dropbox_hash();
    for file in files {
        let Some(id) = file.content_hash.as_ref().and_then(|hash| books.get(hash)) else { continue };
        if shelf.dropbox_name(id).is_none_or(|name| !listed.contains(&name.to_lowercase())) {
            shelf.set_dropbox_name(id, &file.name)?;
        }
    }
    Ok(())
}

fn lock(shelf: &Mutex<Shelf>) -> MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Downloads a book from Dropbox onto the shelf and remembers its name there,
/// so its Moon+ Reader position is found.
pub fn download(shelf: &Mutex<Shelf>, client: &Dropbox, file: &File) -> Result<Entry, String> {
    download_with(shelf, client, file, &mut |_, _| true)
}

/// `download` that tells how it goes on and can be stopped, see `Dropbox::download_book_with`.
/// The shelf is locked only when the whole file is here. A book that was stopped leaves nothing.
pub fn download_with(
    shelf: &Mutex<Shelf>, client: &Dropbox, file: &File, told: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<Entry, String> {
    // A book only taken off the shelf comes back without downloading it again.
    if let Some(hash) = file.content_hash.as_deref() {
        let mut kept = lock(shelf);
        if let Some(id) = kept.hidden_by_dropbox_hash(hash) {
            let entry = kept.unhide(&id)?;
            kept.set_dropbox_name(&id, &file.name)?;
            return Ok(entry);
        }
    }
    let bytes = client.download_book_with(file, told)?;
    let entry = Shelf::add_beside(shelf, &file.name, &bytes)?;
    lock(shelf).set_dropbox_name(&entry.id, &file.name)?;
    Ok(entry)
}

/// Uploads the original file of a book to the Dropbox folder.
pub fn upload(shelf: &Mutex<Shelf>, client: &Dropbox, id: &str) -> Result<String, String> {
    let (name, places) = {
        let shelf = lock(shelf);
        let name = shelf.dropbox_name(id).ok_or("У книги нет имени файла")?;
        (name, shelf.file_places(shelf.book(id)?))
    };
    client.upload_book(&name, crate::shelf::read_file(id, &places)?)?;
    lock(shelf).set_dropbox_name(id, &name)?;
    Ok(name)
}

/// The result of one exchange round.
#[derive(Default)]
pub struct Round {
    /// What the reader may want to know, one line each.
    pub log: Vec<String>,
    /// Positions replaced by ones from other devices or Moon+ Reader.
    pub replaced: Vec<Progress>,
    /// Books whose position changed in this round, replaced or new.
    pub moved: Vec<String>,
    /// Whether everything that had to reach the cloud got there.
    pub complete: bool,
    /// Books that were read elsewhere in another text, see `Shelf::read_in_another_text`.
    unlike: Vec<String>,
}

/// How many times the progress file is read and merged anew when another
/// device keeps writing it at the same moment.
const WRITE_REPEATS: usize = 3;

impl Round {
    /// Merges the progress file of the other devices into the shelf. `told` is what the
    /// `.po` files say that were read together with it.
    fn take_over(&mut self, shelf: &mut Shelf, mut snapshot: Snapshot, moon_on: bool, told: &BTreeMap<String, moon::Link>) {
        if moon_on {
            shelf.moon_sift(&mut snapshot.progress, told);
        }
        self.unlike.extend(shelf.read_in_another_text(&snapshot.progress));
        shelf.give_way(&snapshot.progress);
        match shelf.merge(snapshot) {
            Ok(replaced) => self.replaced.extend(replaced),
            Err(error) => self.log.push(error),
        }
    }

    /// Pages turned here before the others were asked count now, see `Shelf::count_pages`.
    fn count(&mut self, shelf: &mut Shelf, mut asked: BTreeMap<String, u64>) {
        asked.retain(|id, _| !self.unlike.contains(id));
        if let Err(error) = shelf.count_pages(&asked) {
            self.log.push(error);
        }
    }

    /// Notes the books whose position is not where it was before.
    fn note_moves(&mut self, shelf: &Shelf, before: &BTreeMap<String, (usize, usize)>) {
        for (id, place) in shelf.positions() {
            if before.get(&id) != Some(&place) && !self.moved.contains(&id) {
                self.moved.push(id);
            }
        }
    }
}

/// One exchange with the other devices and Moon+ Reader. The shelf is locked
/// only between network calls. `current` is the book being read: its
/// position is offered to Moon+ Reader when it moved.
///
/// The Orbit devices talk to each other through the progress file alone. The
/// `.po` files are for Moon+ Reader: an Orbit device writes them for it, and
/// reads what Moon+ Reader itself has written there.
///
/// Pages that were turned before the round count from its first good answer on, with the time
/// they were read at; until then they give way to what was read elsewhere, see
/// `Shelf::move_position`. A round without an answer says nothing about the others.
pub fn sync(shelf: &Mutex<Shelf>, client: &Dropbox, current: Option<&str>, moon_on: bool) -> Round {
    let mut round = Round::default();
    let (names, seen, asked) = {
        let shelf = lock(shelf);
        (shelf.moon_names(), shelf.moon_seen(), shelf.unsure_pages())
    };
    // With Moon+ off its .po files are neither read nor written.
    let moon = if moon_on { client.moon_positions(&names, &seen) } else { Ok(Vec::new()) };
    let remote = client.read_snapshot();
    let moon_readable = moon.is_ok();
    let revision = match &remote {
        Ok((_, revision)) => Ok(revision.clone()),
        Err(error) => Err(error.clone()),
    };
    let mut snapshot = {
        let mut shelf = lock(shelf);
        let before = shelf.positions();
        // First what the other devices say: then their own .po files tell nothing new.
        let told = moon.as_ref().map(|positions| moon::Link::told(positions)).unwrap_or_default();
        match remote {
            Ok((Some(snapshot), _)) => round.take_over(&mut shelf, snapshot, moon_on, &told),
            Ok((None, _)) => {}
            Err(error) => round.log.push(format!("Прогресс в Dropbox не прочитан: {error}")),
        }
        match moon {
            Ok(positions) => match shelf.apply_moon(positions) {
                Ok((log, replaced)) => {
                    round.log.extend(log);
                    round.replaced.extend(replaced);
                }
                Err(error) => round.log.push(error),
            },
            Err(error) => round.log.push(format!("Moon+ Reader · {error}")),
        }
        round.note_moves(&shelf, &before);
        // Everybody has answered who could have read on.
        if revision.is_ok() && moon_readable {
            round.count(&mut shelf, asked);
        }
        shelf.snapshot()
    };
    let mut complete = false;
    if let Ok(mut revision) = revision {
        for repeat in 0..=WRITE_REPEATS {
            match client.try_write_snapshot(&snapshot, revision) {
                Ok(SnapshotWrite::Saved) => {
                    complete = true;
                    if let Err(error) = lock(shelf).published(&snapshot) {
                        round.log.push(error);
                    }
                    break;
                }
                Ok(SnapshotWrite::Conflict(_)) if repeat < WRITE_REPEATS => {}
                Ok(SnapshotWrite::Conflict(error)) | Err(error) => {
                    round.log.push(error);
                    break;
                }
            }
            // Another device wrote after we had read: take that over as well.
            let asked = lock(shelf).unsure_pages();
            match client.read_snapshot() {
                Ok((theirs, now)) => {
                    let mut shelf = lock(shelf);
                    let before = shelf.positions();
                    if let Some(theirs) = theirs {
                        round.take_over(&mut shelf, theirs, moon_on, &BTreeMap::new());
                    }
                    round.note_moves(&shelf, &before);
                    if moon_readable {
                        round.count(&mut shelf, asked);
                    }
                    snapshot = shelf.snapshot();
                    revision = now;
                }
                Err(error) => {
                    round.log.push(format!("Прогресс в Dropbox не прочитан: {error}"));
                    break;
                }
            }
        }
    }
    // Asked last: a merge above may have moved the book once more. And only when the
    // progress file is written: the other devices leave what a .po file says to it.
    let due = if moon_on && complete { lock(shelf).moon_due(current) } else { Vec::new() };
    if !moon_readable {
        // Nothing is written over files that could not be read, so it still has to be sent.
        complete &= due.is_empty();
    } else {
        for id in due {
            let (request, title) = {
                let shelf = lock(shelf);
                let title = shelf.book(&id).map(|book| book.title.clone()).unwrap_or_default();
                (shelf.moon_write_request(&id), title)
            };
            let Some(request) = request else { continue };
            let written = request.run(client);
            let passing = written.result.is_err();
            match lock(shelf).moon_written(written) {
                Ok(true) => round.log.push(format!("Moon+ Reader · «{title}»: позиция отправлена")),
                Ok(false) => {}
                Err(error) => {
                    complete &= !passing;
                    round.log.push(format!("Moon+ Reader · «{title}»: {error}"));
                }
            }
            if passing {
                // Without a network the other books would only wait in vain too.
                break;
            }
        }
    }
    round.complete = complete;
    round
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dropbox::Config;
    use std::io::Write;

    #[path = "../../../examples/mock_dropbox.rs"]
    mod mock;

    fn folder(name: &str) -> PathBuf {
        let dir = PathBuf::from(format!("target/test-fixtures/{name}-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A mock Dropbox over a folder, with its state and a configuration for it.
    fn served(cloud: &Path) -> (mock::Shared, Config) {
        fs::create_dir_all(cloud.join("Apps").join("Books")).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let config = Config {
            app_key: "mock".into(),
            root: "/Apps/Books".into(),
            enabled: true,
            test_server: Some(format!("http://{}", listener.local_addr().unwrap())),
            moon: true,
        };
        let state = mock::Shared::default();
        let (root, shared) = (cloud.to_path_buf(), state.clone());
        std::thread::spawn(move || mock::serve(root, listener, shared));
        (state, config)
    }

    /// Access tokens given out and requests refused so far.
    fn counts(state: &mock::Shared) -> (usize, usize) {
        let state = state.lock();
        (state.issued(), state.refused)
    }

    /// What the journal says when Moon+ Reader got a place of the test book.
    const SENT: &str = "Moon+ Reader · «Лунная»: позиция отправлена";

    /// Two devices with the same book, a client for the exchange and its server.
    struct Pair {
        cloud: PathBuf,
        state: mock::Shared,
        client: Dropbox,
        phone: Mutex<Shelf>,
        tablet: Mutex<Shelf>,
        id: String,
    }

    fn pair(name: &str) -> Pair {
        let cloud = folder(&format!("mock-{name}"));
        let (state, config) = served(&cloud);
        let client = Dropbox::connect(&config, "refresh").unwrap();
        client.upload_book("moon.epub", moon_epub()).unwrap();
        let device = |who: &str| {
            let mut shelf = Shelf::open(&folder(&format!("{name}-{who}")), "android").unwrap();
            let id = shelf.add("moon.epub", &moon_epub()).unwrap().id;
            (Mutex::new(shelf), id)
        };
        let ((phone, id), (tablet, _)) = (device("phone"), device("tablet"));
        Pair { cloud, state, client, phone, tablet, id }
    }

    impl Pair {
        fn exchange(&self, shelf: &Mutex<Shelf>, moon_on: bool) -> Round {
            sync(shelf, &self.client, None, moon_on)
        }

        fn place(&self, shelf: &Mutex<Shelf>) -> (usize, usize) {
            lock(shelf).progress(&self.id).map(|p| (p.chapter, p.offset)).unwrap()
        }

        /// Turns to a page; places are compared by the second they were set in.
        fn read(&self, shelf: &Mutex<Shelf>, chapter: usize, offset: usize) {
            std::thread::sleep(std::time::Duration::from_millis(1100));
            lock(shelf).set_position(&self.id, chapter, offset).unwrap();
        }

        fn po(&self) -> PathBuf {
            self.cloud.join("Apps/Books/.Moon+/Cache/moon.epub.po")
        }

        /// Moon+ Reader on a third device leaves its place.
        fn moon_reads(&self, chapter: usize) {
            std::thread::sleep(std::time::Duration::from_millis(1100));
            fs::create_dir_all(self.po().parent().unwrap()).unwrap();
            fs::write(self.po(), format!("1761302579746*{chapter}@0#0:25.0%")).unwrap();
        }
    }

    #[test]
    fn a_book_that_was_only_opened_takes_the_place_read_elsewhere() {
        let two = pair("opened");
        two.read(&two.phone, 2, 40);
        assert!(two.exchange(&two.phone, true).complete);
        // Opened on the tablet before it has heard of that, and not read there.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        lock(&two.tablet).opened(&two.id).unwrap();
        let round = sync(&two.tablet, &two.client, Some(&two.id), true);
        assert_eq!((round.moved.as_slice(), two.place(&two.tablet)), (&[two.id.clone()][..], (2, 40)));
        assert!(two.exchange(&two.phone, true).moved.is_empty());
        assert_eq!(two.place(&two.phone), (2, 40));
        // The first page turned there counts, however far back it is.
        two.read(&two.tablet, 0, 30);
        two.exchange(&two.tablet, true);
        assert_eq!(two.exchange(&two.phone, true).moved, std::slice::from_ref(&two.id));
        assert_eq!(two.place(&two.phone), (0, 30));
    }

    #[test]
    fn a_book_shared_with_moon_reader_follows_whoever_read_last() {
        let two = pair("shared");
        two.moon_reads(1);
        for shelf in [&two.phone, &two.tablet] {
            assert!(two.exchange(shelf, true).complete);
            assert_eq!(two.place(shelf), (1, 0));
        }
        // Read on without a network and closed; the exchange comes later, from the shelf.
        two.read(&two.tablet, 2, 700);
        let round = two.exchange(&two.tablet, true);
        assert_eq!((round.complete, round.log), (true, vec![SENT.to_owned()]));
        assert_eq!(two.exchange(&two.phone, true).moved, std::slice::from_ref(&two.id));
        assert_eq!(two.place(&two.phone), (2, 700));
        // The place that came back is no news, on neither side.
        for shelf in [&two.tablet, &two.phone, &two.tablet, &two.phone] {
            let round = two.exchange(shelf, true);
            assert!(round.complete && round.moved.is_empty() && round.log.is_empty(), "{:?}", round.log);
        }
        assert_eq!(two.place(&two.tablet), (2, 700));

        // The exchange with Moon+ is off on the tablet: the phone hears of the
        // place all the same, and passes it on to Moon+ Reader.
        two.read(&two.tablet, 3, 40);
        assert!(two.exchange(&two.tablet, false).complete);
        assert_eq!(two.exchange(&two.phone, true).moved, std::slice::from_ref(&two.id));
        assert_eq!(two.place(&two.phone), (3, 40));
        let po = fs::read_to_string(two.po()).unwrap();
        assert!(po.starts_with(lock(&two.phone).device()), "{po}");

        // Moon+ Reader is given up and its folder deleted, the book as well.
        fs::remove_dir_all(two.cloud.join("Apps/Books/.Moon+")).unwrap();
        fs::remove_file(two.cloud.join("Apps/Books/moon.epub")).unwrap();
        two.read(&two.phone, 1, 20);
        let round = sync(&two.phone, &two.client, Some(&two.id), true);
        assert!(round.complete && round.log.is_empty(), "{:?}", round.log);
        assert!(lock(&two.phone).moon_links().is_empty());
        assert_eq!(two.exchange(&two.tablet, true).moved, std::slice::from_ref(&two.id));
        assert_eq!(two.place(&two.tablet), (1, 20));
    }

    #[test]
    fn a_place_sent_late_does_not_beat_later_reading() {
        let two = pair("late");
        two.moon_reads(1);
        for shelf in [&two.phone, &two.tablet] {
            two.exchange(shelf, true);
        }
        // Both are read without a network, the phone after the tablet, and the
        // tablet is the first to come back: its .po file is newer than the phone's page.
        two.read(&two.tablet, 2, 700);
        two.read(&two.phone, 3, 40);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert!(two.exchange(&two.tablet, true).complete);
        assert!(two.exchange(&two.phone, true).moved.is_empty());
        assert_eq!(two.place(&two.phone), (3, 40));
        two.exchange(&two.tablet, true);
        assert_eq!(two.place(&two.tablet), (3, 40));

        // The same when the phone passes an older place of the tablet on to Moon+
        // Reader, while the tablet, which does not exchange with it, is read on.
        two.read(&two.tablet, 1, 700);
        two.exchange(&two.tablet, false);
        two.read(&two.tablet, 2, 40);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert_eq!(two.exchange(&two.phone, true).log, [SENT]);
        assert_eq!(two.place(&two.phone), (1, 700));
        two.exchange(&two.tablet, false);
        two.exchange(&two.phone, true);
        assert_eq!(two.place(&two.phone), (2, 40));
    }

    #[test]
    fn a_place_is_not_lost_while_the_files_of_moon_reader_cannot_be_read() {
        let two = pair("unreadable");
        two.moon_reads(1);
        two.exchange(&two.phone, true);
        two.read(&two.tablet, 3, 40);
        two.exchange(&two.tablet, false);
        // The phone would write its own older place over that of the tablet.
        two.state.lock().trouble = Some("/Cache".into());
        assert!(!two.exchange(&two.phone, true).complete);
        two.state.lock().trouble = None;
        assert_eq!(two.place(&two.phone), (3, 40));
        two.exchange(&two.tablet, false);
        assert_eq!(two.place(&two.tablet), (3, 40));
    }

    #[test]
    fn bookmarks_of_a_shared_book_reach_the_other_device_and_move_nobody() {
        let two = pair("bookmarks");
        two.moon_reads(1);
        for shelf in [&two.phone, &two.tablet] {
            two.exchange(shelf, true);
        }
        std::thread::sleep(std::time::Duration::from_millis(1100));
        lock(&two.tablet).toggle_bookmark(&two.id, 0, 12).unwrap();
        two.exchange(&two.tablet, true);
        let round = two.exchange(&two.phone, true);
        assert_eq!(lock(&two.phone).progress(&two.id).unwrap().bookmarks, [(0, 12)]);
        assert!(round.moved.is_empty() && round.replaced.is_empty());
        assert_eq!(two.place(&two.phone), (1, 0));
    }

    #[test]
    fn bookmarks_set_without_a_network_on_both_devices_add_up() {
        let two = pair("marks");
        let marks = |shelf: &Mutex<Shelf>| lock(shelf).progress(&two.id).unwrap().bookmarks.clone();
        let toggle = |shelf: &Mutex<Shelf>, place: (usize, usize)| lock(shelf).toggle_bookmark(&two.id, place.0, place.1).unwrap();
        two.read(&two.tablet, 1, 20);
        assert!(toggle(&two.tablet, (1, 20)) && toggle(&two.tablet, (0, 30)));
        // The phone is read later, and has a bookmark of its own.
        two.read(&two.phone, 2, 40);
        assert!(toggle(&two.phone, (2, 40)));
        for shelf in [&two.phone, &two.tablet, &two.phone] {
            two.exchange(shelf, false);
        }
        for shelf in [&two.phone, &two.tablet] {
            assert_eq!((two.place(shelf), marks(shelf)), ((2, 40), vec![(0, 30), (1, 20), (2, 40)]));
        }
        // One is taken away on the tablet after the phone was read on: that is no reading.
        two.read(&two.phone, 3, 50);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert!(!toggle(&two.tablet, (1, 20)));
        for shelf in [&two.phone, &two.tablet, &two.phone] {
            two.exchange(shelf, false);
        }
        for shelf in [&two.phone, &two.tablet] {
            assert_eq!((two.place(shelf), marks(shelf)), ((3, 50), vec![(0, 30), (2, 40)]));
        }
    }

    #[test]
    fn what_a_version_without_times_wrote_takes_no_bookmark_and_no_later_place() {
        let two = pair("older");
        let file = two.cloud.join("Apps/Books/orbit-progress-v1.json");
        // The file as version 0.4.0 leaves it: its own record, and nothing it does not know.
        let old_pc = |place: (usize, usize), updated_at: u64, bookmarks: &[(usize, usize)]| {
            let bytes = fs::read(&file).unwrap();
            let mut json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let file_fields = json.as_object_mut().unwrap();
            file_fields.remove("marks");
            let record = file_fields["progress"][0].as_object_mut().unwrap();
            record.remove("timed");
            for (key, value) in [("chapter", place.0 as u64), ("offset", place.1 as u64), ("updated_at", updated_at)] {
                record.insert(key.into(), value.into());
            }
            record.insert("device".into(), "desktop-old".into());
            record.insert("bookmarks".into(), serde_json::json!(bookmarks));
            fs::write(&file, serde_json::to_vec(&json).unwrap()).unwrap();
        };
        two.moon_reads(1);
        two.read(&two.tablet, 2, 700);
        lock(&two.tablet).toggle_bookmark(&two.id, 2, 700).unwrap();
        for shelf in [&two.tablet, &two.phone] {
            assert!(two.exchange(shelf, true).complete);
        }
        let read = lock(&two.tablet).progress(&two.id).unwrap().updated_at;

        // It took the place over from the .po file, hours later as it says. The phone was
        // read in between.
        let hours_later = read + 7200;
        old_pc((2, 690), hours_later, &[]);
        two.read(&two.phone, 3, 40);
        assert!(two.exchange(&two.phone, true).moved.is_empty());
        assert_eq!(two.place(&two.phone), (3, 40));
        // A bookmark it has joins the others, whatever becomes of its place.
        old_pc((2, 690), hours_later, &[(0, 5)]);
        two.exchange(&two.tablet, true);
        assert_eq!(lock(&two.tablet).progress(&two.id).unwrap().bookmarks, [(0, 5), (2, 700)]);
        two.exchange(&two.phone, true);
        two.exchange(&two.tablet, true);
        assert_eq!((two.place(&two.tablet), two.place(&two.phone)), ((3, 40), (3, 40)));

        // A book it only opened is at the very start, and read on elsewhere it is news.
        old_pc((0, 0), hours_later, &[]);
        assert!(two.exchange(&two.tablet, true).moved.is_empty());
        old_pc((1, 900), hours_later, &[]);
        assert_eq!(two.exchange(&two.tablet, true).moved, std::slice::from_ref(&two.id));
        assert_eq!(two.place(&two.tablet), (1, 900));
        assert_eq!(lock(&two.tablet).progress(&two.id).unwrap().bookmarks, [(0, 5), (2, 700)]);
    }

    /// The progress file as version 0.4.0 leaves it: without the fields it does not know.
    fn as_the_old_version(two: &Pair, change: impl Fn(&mut serde_json::Map<String, serde_json::Value>)) {
        let file = two.cloud.join("Apps/Books/orbit-progress-v1.json");
        let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        let fields = json.as_object_mut().unwrap();
        fields.remove("marks");
        for record in fields["progress"].as_array_mut().unwrap() {
            let record = record.as_object_mut().unwrap();
            record.remove("timed");
            change(record);
        }
        fs::write(&file, serde_json::to_vec(&json).unwrap()).unwrap();
    }

    fn computer(name: &str) -> Mutex<Shelf> {
        let mut shelf = Shelf::open(&folder(name), "desktop").unwrap();
        shelf.add("moon.epub", &moon_epub()).unwrap();
        Mutex::new(shelf)
    }

    #[test]
    fn a_page_read_on_the_old_version_counts_also_when_its_po_file_came_first() {
        // The tablet cannot fetch the progress file once, or the computer writes it between
        // the reading and the writing of the tablet.
        for (name, between) in [("first-fails", false), ("first-between", true)] {
            let two = pair(name);
            let pc = computer(&format!("{name}-pc"));
            let file = two.cloud.join("Apps/Books/orbit-progress-v1.json");
            two.moon_reads(1);
            two.exchange(&two.tablet, true);
            two.read(&two.tablet, 2, 40);
            for shelf in [&two.tablet, &pc] {
                assert!(two.exchange(shelf, true).complete);
            }
            let before = fs::read(&file).unwrap();
            two.read(&pc, 3, 1500);
            assert!(two.exchange(&pc, true).complete);
            as_the_old_version(&two, |_| {});
            if between {
                let after = fs::read(&file).unwrap();
                fs::write(&file, before).unwrap();
                two.state.lock().rivals.push_back(after);
            } else {
                two.state.lock().trouble = Some("orbit-progress".into());
                assert!(!two.exchange(&two.tablet, true).complete);
                two.state.lock().trouble = None;
            }
            two.exchange(&two.tablet, true);
            assert_eq!(two.place(&two.tablet), (3, 1500), "{name}");
        }
    }

    #[test]
    fn a_place_the_old_version_took_over_is_no_news_when_both_files_come_together() {
        let two = pair("together");
        let pc = computer("together-pc");
        two.moon_reads(1);
        two.exchange(&two.tablet, true);
        // Moon+ Reader is read on, then the tablet without a network, and only then the old
        // version takes the place of Moon+ Reader over.
        two.moon_reads(2);
        two.read(&two.tablet, 3, 700);
        let read = lock(&two.tablet).progress(&two.id).unwrap().updated_at;
        two.exchange(&pc, true);
        as_the_old_version(&two, |record| {
            record.insert("updated_at".into(), (read + 7200).into());
        });
        two.exchange(&two.tablet, true);
        assert_eq!(two.place(&two.tablet), (3, 700));
    }

    #[test]
    fn a_page_the_old_version_repeats_reaches_the_third_device() {
        let two = pair("repeated");
        two.moon_reads(1);
        for shelf in [&two.phone, &two.tablet, &two.phone] {
            two.exchange(shelf, true);
        }
        // The phone reads on. A computer with the old version takes that over from the .po
        // file and writes it into the progress file as its own, before the tablet comes.
        let repeat = |two: &Pair| {
            let read = lock(&two.phone).progress(&two.id).unwrap().updated_at;
            as_the_old_version(two, |record| {
                record.insert("updated_at".into(), (read + 180).into());
                record.insert("device".into(), "desktop-old".into());
            });
        };
        two.read(&two.phone, 2, 700);
        assert!(two.exchange(&two.phone, true).complete);
        repeat(&two);
        assert_eq!(two.exchange(&two.tablet, true).moved, std::slice::from_ref(&two.id));
        assert_eq!(two.place(&two.tablet), (2, 700));
        // Everybody rests: nobody writes the older page back.
        for shelf in [&two.phone, &two.tablet, &two.phone] {
            repeat(&two);
            let round = two.exchange(shelf, true);
            assert!(round.moved.is_empty() && round.log.is_empty(), "{:?}", round.log);
        }
        // But a page read on the tablet that nobody has heard of yet is not given up for it.
        two.read(&two.phone, 3, 40);
        two.read(&two.tablet, 1, 900);
        two.exchange(&two.phone, true);
        repeat(&two);
        two.exchange(&two.tablet, true);
        assert_eq!(two.place(&two.tablet), (1, 900));
    }

    #[test]
    fn after_the_update_a_place_taken_over_gets_the_time_it_was_read_at() {
        let two = pair("updated");
        let dir = folder("updated-pc");
        two.moon_reads(2);
        two.read(&two.tablet, 3, 700);
        let read = lock(&two.tablet).progress(&two.id).unwrap().updated_at;
        let mut shelf = Shelf::open(&dir, "desktop").unwrap();
        shelf.add("moon.epub", &moon_epub()).unwrap();
        two.exchange(&Mutex::new(shelf), true);
        // Its state as version 0.4.0 left it, hours later.
        let path = dir.join("reading.json");
        let mut json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        json.as_object_mut().unwrap().remove("marks");
        for record in json["progress"].as_object_mut().unwrap().values_mut() {
            record.as_object_mut().unwrap().remove("timed");
            record["updated_at"] = (read + 7200).into();
        }
        for link in json["moon_links"].as_object_mut().unwrap().values_mut() {
            for key in ["modified", "by_orbit", "agreed", "writer"] {
                link.as_object_mut().unwrap().remove(key);
            }
        }
        let left = serde_json::to_vec(&json).unwrap();
        fs::write(&path, &left).unwrap();
        fs::remove_file(two.cloud.join("Apps/Books/orbit-progress-v1.json")).unwrap();
        let pc = Mutex::new(Shelf::open(&dir, "desktop").unwrap());
        for shelf in [&pc, &two.tablet, &pc] {
            two.exchange(shelf, true);
        }
        assert_eq!((two.place(&two.tablet), two.place(&pc)), ((3, 700), (3, 700)));

        // The same when the place came from the .po file of another Orbit device.
        for name in ["orbit-progress-v1.json", ".Moon+/Cache/moon.epub.po"] {
            fs::remove_file(two.cloud.join("Apps/Books").join(name)).unwrap();
        }
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(two.po(), "android-1234*2@0#0:50.0%").unwrap();
        two.read(&two.tablet, 3, 900);
        fs::write(&path, &left).unwrap();
        let pc = Mutex::new(Shelf::open(&dir, "desktop").unwrap());
        for shelf in [&pc, &two.tablet, &pc] {
            two.exchange(shelf, true);
        }
        assert_eq!((two.place(&two.tablet), two.place(&pc)), ((3, 900), (3, 900)));
    }

    #[test]
    fn what_another_device_wrote_for_moon_reader_is_a_hint_until_more_is_known() {
        let two = pair("hint");
        two.moon_reads(1);
        two.exchange(&two.tablet, true);
        two.read(&two.phone, 3, 40);
        two.read(&two.tablet, 2, 700);
        two.exchange(&two.tablet, true);
        // The progress file is gone; a third device knows the book from the .po file alone.
        fs::remove_file(two.cloud.join("Apps/Books/orbit-progress-v1.json")).unwrap();
        let mut shelf = Shelf::open(&folder("hint-third"), "android").unwrap();
        shelf.add("moon.epub", &moon_epub()).unwrap();
        let third = Mutex::new(shelf);
        assert_eq!(two.exchange(&third, true).moved, std::slice::from_ref(&two.id));
        assert_eq!((two.place(&third).0, lock(&third).progress(&two.id).unwrap().updated_at), (2, 0));
        // Whatever was really read is better, also when it was read before that file was written.
        two.exchange(&two.phone, false);
        two.exchange(&third, false);
        assert_eq!(two.place(&third), (3, 40));
        two.exchange(&two.tablet, false);
        two.exchange(&third, false);
        assert_eq!(two.place(&third), (2, 700));
    }

    #[test]
    fn moon_reader_read_on_after_our_place_wins_whatever_our_clock_says() {
        let two = pair("clock");
        two.moon_reads(1);
        two.exchange(&two.tablet, true);
        two.read(&two.tablet, 2, 40);
        // The tablet is an hour ahead.
        let mut ahead = lock(&two.tablet).snapshot();
        ahead.progress[0].updated_at += 3600;
        ahead.progress[0].offset = 41;
        lock(&two.tablet).merge(ahead).unwrap();
        for shelf in [&two.tablet, &two.phone] {
            two.exchange(shelf, true);
            assert_eq!(two.place(shelf), (2, 41));
        }
        two.moon_reads(3);
        // The tablet hears of it from the phone first, and then from the file itself.
        for (shelf, moon_on) in [(&two.phone, true), (&two.tablet, false), (&two.tablet, true), (&two.phone, true)] {
            two.exchange(shelf, moon_on);
            assert_eq!(two.place(shelf), (3, 0));
        }
        // But the same page read here once more was read later than that.
        two.moon_reads(1);
        two.read(&two.tablet, 2, 5);
        two.read(&two.tablet, 3, 0);
        for shelf in [&two.tablet, &two.phone] {
            two.exchange(shelf, true);
            assert_eq!(two.place(shelf), (3, 0));
        }
    }

    #[test]
    fn a_device_whose_clock_runs_ahead_still_hears_of_later_reading() {
        let two = pair("ahead");
        two.read(&two.tablet, 1, 10);
        // The tablet is an hour ahead.
        let mut ahead = lock(&two.tablet).snapshot();
        ahead.progress[0].updated_at += 3600;
        ahead.progress[0].offset = 11;
        lock(&two.phone).merge(ahead.clone()).unwrap();
        lock(&two.tablet).merge(ahead).unwrap();
        two.read(&two.phone, 2, 20);
        two.exchange(&two.phone, false);
        assert_eq!(two.exchange(&two.tablet, false).moved, std::slice::from_ref(&two.id));
        assert_eq!(two.place(&two.tablet), (2, 20));
    }

    #[test]
    fn files_that_change_in_dropbox_keep_their_place_in_moon_reader() {
        let two = pair("files");
        let shelf = &two.phone;
        let books_dir = two.cloud.join("Apps/Books");
        // Read in Moon+ Reader, but the book itself is not in Dropbox: nothing to compare with.
        fs::remove_file(books_dir.join("moon.epub")).unwrap();
        two.moon_reads(2);
        assert_eq!(two.exchange(shelf, true).log.len(), 1);
        assert!(lock(shelf).progress(&two.id).is_none());
        // Saved there from here: the same .po file is read now.
        upload(shelf, &two.client, &two.id).unwrap();
        two.exchange(shelf, true);
        assert_eq!(two.place(shelf), (2, 0));

        // The file gets another name, and Moon+ Reader a new .po file.
        fs::rename(books_dir.join("moon.epub"), books_dir.join("Автор - Лунная.epub")).unwrap();
        fs::remove_file(two.po()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(books_dir.join(".Moon+/Cache/Автор - Лунная.epub.po"), "1761302579746*3@0#0:75.0%").unwrap();
        follow_names(&mut lock(shelf), &remote_books(&two.client).unwrap()).unwrap();
        two.exchange(shelf, true);
        assert_eq!(two.place(shelf), (3, 0));

        // A new edition under the old name; the old one was taken off the shelf.
        let newer = {
            let mut zip = zip::ZipWriter::new_append(std::io::Cursor::new(moon_epub())).unwrap();
            zip.start_file("OPS/notes.txt", zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(b"second edition").unwrap();
            zip.finish().unwrap().into_inner()
        };
        lock(shelf).hide(&two.id).unwrap();
        fs::write(books_dir.join("Автор - Лунная.epub"), &newer).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let file = remote_books(&two.client).unwrap().remove(0);
        let id = download(shelf, &two.client, &file).unwrap().id;
        assert_ne!(id, two.id);
        assert_eq!(lock(shelf).moon_names().values().map(|book| book.id.clone()).collect::<Vec<_>>(), std::slice::from_ref(&id));
        two.exchange(shelf, true);
        assert_eq!(lock(shelf).progress(&id).map(|p| (p.chapter, p.offset)), Some((3, 0)));
        lock(shelf).set_position(&id, 1, 30).unwrap();
        let round = sync(shelf, &two.client, Some(&id), true);
        assert_eq!((round.complete, round.log), (true, vec![SENT.to_owned()]));
    }

    #[test]
    fn taking_a_place_over_is_not_reading() {
        let two = pair("taken");
        two.moon_reads(1);
        two.read(&two.tablet, 3, 40);
        // The phone only takes over the older place of Moon+ Reader, but later.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        assert!(two.exchange(&two.phone, true).complete);
        assert_eq!(two.place(&two.phone), (1, 0));
        // That must not send the tablet back, whether it asks Moon+ Reader or not.
        for moon_on in [false, true] {
            assert!(two.exchange(&two.tablet, moon_on).moved.is_empty());
            assert_eq!(two.place(&two.tablet), (3, 40));
        }
        two.exchange(&two.phone, true);
        assert_eq!(two.place(&two.phone).0, 3);
    }

    #[test]
    fn a_place_moon_reader_did_not_get_is_sent_again() {
        let two = pair("again");
        two.moon_reads(1);
        two.exchange(&two.tablet, true);
        two.read(&two.tablet, 2, 40);
        // First its folder cannot be listed, then the file cannot be written.
        for part in ["/Cache", ".po"] {
            two.state.lock().trouble = Some(part.into());
            let round = two.exchange(&two.tablet, true);
            assert!(!round.complete && round.log.iter().all(|line| line.contains("HTTP 503")), "{part}: {:?}", round.log);
        }
        two.state.lock().trouble = None;
        // From the same page.
        let round = two.exchange(&two.tablet, true);
        assert_eq!((round.complete, round.log), (true, vec![SENT.to_owned()]));
        assert!(fs::read_to_string(two.po()).unwrap().starts_with(lock(&two.tablet).device()));
    }

    #[test]
    fn a_book_moon_reader_does_not_know_is_no_trouble() {
        let cloud = folder("mock-unknown");
        let (_, config) = served(&cloud);
        let client = Dropbox::connect(&config, "refresh").unwrap();
        let shelf = Mutex::new(Shelf::open(&folder("unknown"), "android").unwrap());
        let id = lock(&shelf).add("moon.epub", &moon_epub()).unwrap().id;
        // First the book is not in Dropbox, then Moon+ Reader has never been there.
        for (offset, there) in [(5, false), (9, true)] {
            if there {
                client.upload_book("moon.epub", moon_epub()).unwrap();
            }
            lock(&shelf).set_position(&id, 1, offset).unwrap();
            assert!(lock(&shelf).moon_write_request(&id).is_some());
            let round = sync(&shelf, &client, Some(&id), true);
            assert!(round.complete && round.log.is_empty(), "{:?}", round.log);
            // Asked again only from another place.
            assert!(lock(&shelf).moon_write_request(&id).is_none());
        }
        // Moon+ Reader comes, and the next place goes to it.
        fs::create_dir_all(cloud.join("Apps/Books/.Moon+/Cache")).unwrap();
        lock(&shelf).set_position(&id, 2, 3).unwrap();
        let round = sync(&shelf, &client, Some(&id), true);
        assert!(round.complete, "{:?}", round.log);
        assert_eq!(round.log, [SENT]);
    }

    #[test]
    fn an_exchange_goes_on_after_the_access_token_expired() {
        let cloud = folder("mock-expired");
        let (state, config) = served(&cloud);
        let client = Dropbox::connect(&config, "refresh").unwrap();
        let shelf = Mutex::new(Shelf::open(&folder("expired"), "android").unwrap());
        let id = lock(&shelf).add("golden.fb2", &books::golden::fb2()).unwrap().id;
        assert!(sync(&shelf, &client, Some(&id), true).complete);
        assert_eq!(counts(&state), (1, 0));

        // Four hours later, as far as Dropbox is concerned.
        state.lock().expire_tokens();
        lock(&shelf).add_reading(&id, 90., 300, 2026122220).unwrap();
        let round = sync(&shelf, &client, Some(&id), true);
        assert!(round.complete && round.log.is_empty(), "{:?}", round.log);
        assert_eq!(counts(&state), (2, 1));
        let sent = fs::read(cloud.join("Apps/Books/orbit-progress-v1.json")).unwrap();
        let sent = crate::progress::decode_snapshot(&sent).unwrap();
        assert_eq!(&sent.history, lock(&shelf).history());

        // An upload is sent again whole.
        state.lock().expire_tokens();
        let big: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        client.upload_book("big.txt", big.clone()).unwrap();
        assert!(fs::read(cloud.join("Apps/Books/big.txt")).unwrap() == big);
        assert_eq!(counts(&state), (3, 2));

        // Threads refused together renew the token once.
        state.lock().expire_tokens();
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| client.books().unwrap());
            }
        });
        assert_eq!(state.lock().issued(), 4);

        // A token Dropbox never takes: one renewal, one repeat, then the error.
        let refused = state.lock().refused;
        state.lock().lifetime = std::time::Duration::ZERO;
        let error = client.books().unwrap_err();
        assert!(error.contains("HTTP 401"), "{error}");
        assert_eq!(counts(&state), (5, refused + 2));
    }

    #[test]
    fn a_token_is_renewed_by_the_clock_before_dropbox_refuses_it() {
        let (state, config) = served(&folder("mock-clock"));
        state.lock().promised = 1;
        let client = Dropbox::connect(&config, "refresh").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(600));
        client.books().unwrap();
        assert_eq!(counts(&state), (2, 0));
    }

    #[test]
    fn a_refused_sign_in_is_told_from_a_missing_network() {
        let cloud = folder("mock-signed-out");
        let (state, mut config) = served(&cloud);
        let (epub, _) = covered_epub();
        fs::write(cloud.join("Apps/Books/a.epub"), epub).unwrap();
        fs::write(cloud.join("Apps/Books/broken.epub"), b"not a zip file").unwrap();
        let client = Dropbox::connect(&config, "refresh").unwrap();
        let shelf = Mutex::new(Shelf::open(&folder("signed-out"), "android").unwrap());
        let files = remote_books(&client).unwrap();
        let covers = Covers::new(&folder("covers-signed-out"));

        state.lock().expire_tokens();
        state.lock().signed_out = true;
        let round = sync(&shelf, &client, None, true);
        assert!(!round.complete && round.log.iter().any(|l| l.contains(crate::dropbox::SIGNED_OUT)), "{:?}", round.log);
        assert_eq!(Dropbox::connect(&config, "refresh").err().as_deref(), Some(crate::dropbox::SIGNED_OUT));
        // A cover that could not be fetched is asked for again next time.
        assert_eq!(covers.get(&client, &files[0]).title, "a");
        assert_eq!(covers.fetch(&client, &files[0]).unwrap_err(), crate::dropbox::SIGNED_OUT);
        assert!(covers.known(&files[0]).is_none());

        // The reader signed in again; also a peek an earlier version kept
        // while it was signed out is looked at again.
        state.lock().signed_out = false;
        let old = covers.dir.join(format!("{}.json", Covers::key(&files[0])));
        fs::create_dir_all(&covers.dir).unwrap();
        fs::write(old, r#"{"title":"a","author":"","series":null,"series_index":null}"#).unwrap();
        assert!(covers.known(&files[0]).is_none());
        assert_eq!(covers.get(&client, &files[0]).title, "Северный маяк");
        assert!(covers.known(&files[0]).unwrap().cover.is_some());
        // A file that is no book is not fetched twice.
        assert_eq!(covers.get(&client, &files[1]).title, "broken");
        assert_eq!(covers.known(&files[1]).unwrap().title, "broken");

        // A port nobody listens on: no network, not a refused sign-in.
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        config.test_server = Some(format!("http://{closed}"));
        let error = Dropbox::connect(&config, "refresh").err().unwrap();
        assert!(error != crate::dropbox::SIGNED_OUT && !error.contains("401"), "{error}");
    }

    #[test]
    fn a_write_of_another_device_in_between_is_merged() {
        let cloud = folder("mock-conflict");
        let (state, config) = served(&cloud);
        let client = Dropbox::connect(&config, "refresh").unwrap();
        let shelf = Mutex::new(Shelf::open(&folder("conflict"), "android").unwrap());
        let id = lock(&shelf).add("golden.fb2", &books::golden::fb2()).unwrap().id;
        lock(&shelf).set_position(&id, 1, 3).unwrap();
        lock(&shelf).add_reading(&id, 60., 200, 2026122220).unwrap();
        assert!(sync(&shelf, &client, None, true).complete);

        // What the computer writes: further on in the book, with its own hours.
        let device = lock(&shelf).device().to_owned();
        let theirs = |step: u64| {
            let mut snapshot = lock(&shelf).snapshot();
            let place = &mut snapshot.progress[0];
            (place.chapter, place.offset, place.device) = (2, step as usize, "pc".into());
            place.updated_at += 60 + step;
            snapshot.history.clear();
            crate::history::add(&mut snapshot.history, &id, "pc", 2026122221, 10. * step as f64, 5);
            serde_json::to_vec(&snapshot).unwrap()
        };
        let rival = theirs(1);
        state.lock().rivals.push_back(rival);
        state.lock().progress_uploads = 0;
        lock(&shelf).add_reading(&id, 30., 100, 2026122221).unwrap();
        let round = sync(&shelf, &client, None, true);
        assert!(round.complete && round.log.is_empty(), "{:?}", round.log);
        assert_eq!(state.lock().progress_uploads, 2);
        assert_eq!((round.moved.as_slice(), round.replaced.len()), ([id.clone()].as_slice(), 1));
        assert!(!lock(&shelf).dirty());
        let there = client.read_snapshot().unwrap().0.unwrap();
        assert_eq!((there.progress[0].chapter, there.progress[0].offset), (2, 1));
        assert_eq!(there.history[&id][&device].len(), 2);
        assert_eq!(there.history[&id]["pc"][&2026122221], crate::history::Slot(10., 5));

        // Someone always comes first: three more tries, then it is reported.
        let rivals: Vec<_> = (2..=5).map(theirs).collect();
        state.lock().rivals.extend(rivals);
        state.lock().progress_uploads = 0;
        let round = sync(&shelf, &client, None, true);
        assert!(!round.complete);
        assert_eq!((round.log.len(), state.lock().progress_uploads), (1, 4), "{:?}", round.log);
        assert!(round.log[0].contains("HTTP 409"), "{:?}", round.log);
        // The next round finds nobody in the way.
        assert!(sync(&shelf, &client, None, true).complete);
        assert_eq!(lock(&shelf).progress(&id).unwrap().offset, 5);
    }

    /// An EPUB with a cover and a calibre series, padded so the cover is far
    /// from both ends of the file and has to be fetched by range.
    fn covered_epub() -> (Vec<u8>, Vec<u8>) {
        let cover: Vec<u8> = (0..20_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let padding: String = "Текст главы. ".repeat(30_000);
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let files: Vec<(&str, Vec<u8>)> = vec![
            ("META-INF/container.xml", b"<container><rootfiles><rootfile full-path=\"OPS/p.opf\"/></rootfiles></container>".to_vec()),
            ("OPS/a.xhtml", format!("<html><body><p>{padding}</p></body></html>").into_bytes()),
            ("OPS/img/cover.jpg", cover.clone()),
            ("OPS/b.xhtml", format!("<html><body><p>{padding}</p></body></html>").into_bytes()),
            ("OPS/p.opf", "<package><metadata><title>Северный маяк</title><creator>Лев Островский</creator><meta name=\"calibre:series\" content=\"Хроники побережья\"/><meta name=\"calibre:series_index\" content=\"1\"/><meta name=\"cover\" content=\"c\"/></metadata><manifest><item id=\"c\" href=\"img/cover.jpg\"/><item id=\"a\" href=\"a.xhtml\"/><item id=\"b\" href=\"b.xhtml\"/></manifest><spine><itemref idref=\"a\"/><itemref idref=\"b\"/></spine></package>".as_bytes().to_vec()),
        ];
        for (name, bytes) in files {
            zip.start_file(name, stored).unwrap();
            zip.write_all(&bytes).unwrap();
        }
        (zip.finish().unwrap().into_inner(), cover)
    }

    /// A plain EPUB with an NCX contents, the kind Moon+ Reader positions map onto.
    fn moon_epub() -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let mut files: Vec<(String, String)> = vec![
            ("META-INF/container.xml".into(), "<container><rootfiles><rootfile full-path=\"OPS/p.opf\"/></rootfiles></container>".into()),
            ("OPS/p.opf".into(), "<package><metadata><title>Лунная</title></metadata><manifest><item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/><item id=\"c0\" href=\"c0.xhtml\"/><item id=\"c1\" href=\"c1.xhtml\"/><item id=\"c2\" href=\"c2.xhtml\"/><item id=\"c3\" href=\"c3.xhtml\"/></manifest><spine toc=\"ncx\"><itemref idref=\"c0\"/><itemref idref=\"c1\"/><itemref idref=\"c2\"/><itemref idref=\"c3\"/></spine></package>".into()),
            ("OPS/toc.ncx".into(), "<ncx><navMap><navPoint><navLabel><text>Один</text></navLabel><content src=\"c0.xhtml\"/></navPoint><navPoint><navLabel><text>Два</text></navLabel><content src=\"c1.xhtml\"/></navPoint><navPoint><navLabel><text>Три</text></navLabel><content src=\"c2.xhtml\"/></navPoint><navPoint><navLabel><text>Четыре</text></navLabel><content src=\"c3.xhtml\"/></navPoint></navMap></ncx>".into()),
        ];
        for i in 0..4 {
            files.push((format!("OPS/c{i}.xhtml"), format!("<html><body><h1>Глава {i}</h1><p>{}</p></body></html>", "Слово за словом. ".repeat(200))));
        }
        for (name, text) in files {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn a_download_that_gets_no_further_ends() {
        let cloud = folder("mock-stuck");
        let (state, config) = served(&cloud);
        fs::write(cloud.join("Apps/Books/a.epub"), moon_epub()).unwrap();
        let client = Dropbox::connect(&config, "refresh").unwrap();
        let file = remote_books(&client).unwrap().remove(0);
        state.lock().cut = Some(500);
        let ended = client.download_book_with(&file, &mut |done, _| {
            // From the second piece on nothing comes any more.
            if done >= 500 {
                state.lock().cut = Some(0);
            }
            true
        });
        assert!(ended.is_err_and(|error| error != crate::dropbox::STOPPED));
        assert_eq!(state.lock().downloads, 7);
        // Nothing at all from the beginning: no second try.
        assert!(client.download_book(&file).is_err());
        assert_eq!(state.lock().downloads, 8);
    }

    #[test]
    fn covers_downloads_and_positions_go_through_dropbox() {
        let cloud = folder("mock-cloud");
        let (_, config) = served(&cloud);
        let books_dir = cloud.join("Apps").join("Books");
        fs::create_dir_all(books_dir.join(".Moon+").join("Cache")).unwrap();
        let (epub, cover) = covered_epub();
        assert!(epub.len() > 600_000);
        fs::write(books_dir.join("Северный маяк.epub"), &epub).unwrap();
        fs::write(books_dir.join("golden.epub"), moon_epub()).unwrap();
        fs::write(books_dir.join("notes.pdf"), b"not a book").unwrap();
        let client = Dropbox::connect(&config, "refresh").unwrap();

        // The list holds books only; the cover comes without the whole file.
        let files = remote_books(&client).unwrap();
        let names: Vec<_> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["golden.epub", "Северный маяк.epub"]);
        let (peeked, image) = peek(&client, &files[1]).unwrap();
        assert_eq!((peeked.title.as_str(), peeked.author.as_str()), ("Северный маяк", "Лев Островский"));
        assert_eq!((peeked.series.as_deref(), peeked.series_index), (Some("Хроники побережья"), Some(1.)));
        assert_eq!(image.as_deref(), Some(cover.as_slice()));
        let covers = Covers::new(&folder("covers"));
        assert!(covers.known(&files[1]).is_none());
        let kept = covers.get(&client, &files[1]);
        assert_eq!(fs::read(kept.cover.as_ref().unwrap()).unwrap(), cover);
        assert_eq!(covers.known(&files[1]).unwrap().title, "Северный маяк");

        // Two devices download the same book; a page read on one reaches the other.
        let phone = Mutex::new(Shelf::open(&folder("phone"), "android").unwrap());
        let tablet = Mutex::new(Shelf::open(&folder("tablet"), "android").unwrap());
        let golden = &files[0];
        let id = download(&phone, &client, golden).unwrap().id;
        assert_eq!(download(&tablet, &client, golden).unwrap().id, id);
        assert_eq!(lock(&phone).by_dropbox_hash().get(golden.content_hash.as_deref().unwrap()), Some(&id));
        lock(&phone).set_position(&id, 1, 40).unwrap();
        let first = sync(&phone, &client, Some(&id), true);
        assert!(first.complete, "{:?}", first.log);
        assert!(books_dir.join("orbit-progress-v1.json").is_file());
        // A book never opened on the tablet takes the phone position silently.
        let second = sync(&tablet, &client, None, true);
        assert!(second.complete, "{:?}", second.log);
        assert_eq!(second.moved, std::slice::from_ref(&id));
        let there = lock(&tablet).progress(&id).cloned().unwrap();
        assert_eq!((there.chapter, there.offset), (1, 40));

        // A series set on the tablet reaches the phone; an older edit there loses.
        lock(&phone)
            .set_edits(&id, crate::catalog::Edits { rating: 2, ..Default::default() })
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        lock(&tablet)
            .set_edits(
                &id,
                crate::catalog::Edits {
                    series: Some("Лунный цикл".into()),
                    series_index: Some(3.),
                    ..Default::default()
                },
            )
            .unwrap();
        assert!(sync(&tablet, &client, None, true).complete);
        assert!(sync(&phone, &client, None, true).complete);
        let card = lock(&phone).cards().into_iter().find(|c| c.id == id).unwrap();
        assert_eq!((card.series.as_deref(), card.series_index, card.rating), (Some("Лунный цикл"), Some(3.), 0));
        assert!(sync(&tablet, &client, None, true).complete);
        let card = lock(&tablet).cards().into_iter().find(|c| c.id == id).unwrap();
        assert_eq!(card.series.as_deref(), Some("Лунный цикл"));

        // Moon+ Reader on another tablet: its .po file moves both devices.
        let moon_chapter = lock(&phone).book(&id).unwrap().moon_chapters.clone();
        assert_eq!(moon_chapter.len(), 4, "{moon_chapter:?}");
        fs::write(
            books_dir.join(".Moon+").join("Cache").join("golden.epub.po"),
            b"1761302579746*2@0#0:60.0%",
        )
        .unwrap();
        let third = sync(&phone, &client, Some(&id), true);
        assert!(third.complete, "{:?}", third.log);
        let moved = lock(&phone).progress(&id).cloned().unwrap();
        assert_eq!((moved.chapter, moved.offset), (moon_chapter[2], 0));
        assert_eq!(third.replaced.len(), 1);
        assert_eq!(third.moved, std::slice::from_ref(&id));
        // Reading on: the new place goes back to Moon+ as a .po file.
        lock(&phone).set_position(&id, moon_chapter[3], 0).unwrap();
        let fourth = sync(&phone, &client, Some(&id), true);
        assert!(fourth.log.iter().any(|l| l.contains("отправлена")), "{:?}", fourth.log);
        let po = fs::read_to_string(books_dir.join(".Moon+").join("Cache").join("golden.epub.po")).unwrap();
        assert!(po.starts_with(&format!("{}*", lock(&phone).device())), "{po}");

        // Moon+ switched off: the .po file stays as it is, and the progress file
        // decides even for a book Moon+ shared (the tablet has a link to it).
        assert!(sync(&tablet, &client, None, true).complete);
        assert!(lock(&tablet).moon_links().contains_key(&id));
        // Positions are compared by the second they were set.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        lock(&phone).set_position(&id, 1, 10).unwrap();
        let quiet = sync(&phone, &client, Some(&id), false);
        assert!(quiet.complete, "{:?}", quiet.log);
        let after = fs::read_to_string(books_dir.join(".Moon+").join("Cache").join("golden.epub.po")).unwrap();
        assert_eq!(after, po);
        assert!(sync(&tablet, &client, None, false).complete);
        let there = lock(&tablet).progress(&id).cloned().unwrap();
        assert_eq!((there.chapter, there.offset), (1, 10));
    }
}
