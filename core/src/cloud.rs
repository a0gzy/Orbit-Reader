//! Books and progress in Dropbox, for apps that keep their library in a
//! `Shelf` (Android) and, for the covers, for the Windows app too.
//!
//! - `peek`: title, author, series and cover of a book in Dropbox without
//!   downloading it. An EPUB is a zip file; only its directory, package file
//!   and cover image are fetched with ranged requests. A small FB2 is read
//!   whole (its cover is usually at the end of the file).
//! - `Covers`: a folder that keeps what `peek` found, by the content hash of
//!   the file, so the list of books shows covers at once next time.
//! - `sync`: one exchange round with the other devices (`orbit-progress-v1.json`)
//!   and with Moon+ Reader (`.po` files), the same rules as the Windows app.
use crate::{
    books,
    dropbox::{Dropbox, File},
    shelf::{Entry, Shelf},
    progress::Progress,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

/// Supported book files in a Dropbox folder.
pub fn is_book(name: &str) -> bool {
    crate::dropbox::filename(name)
        && matches!(
            Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("epub" | "fb2" | "txt" | "md")
        )
}

/// What a book in Dropbox looks like on the shelf before it is downloaded.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Peek {
    pub title: String,
    pub author: String,
    pub series: Option<String>,
    pub series_index: Option<f32>,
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
                .map_err(std::io::Error::other)?;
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

fn stem(name: &str) -> String {
    Path::new(name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| name.to_owned())
}

/// Reads what the shelf shows of a book in Dropbox, with its cover bytes.
pub fn peek(client: &Dropbox, file: &File) -> Result<(Peek, Option<Vec<u8>>), String> {
    let lower = file.name.to_lowercase();
    let mut peek = Peek {
        title: stem(&file.name),
        ..Peek::default()
    };
    if lower.ends_with(".epub") {
        let mut archive = zip::ZipArchive::new(Ranged {
            client,
            file,
            position: 0,
            blocks: BTreeMap::new(),
            fetched: 0,
        })
        .map_err(|e| format!("EPUB не читается: {e}"))?;
        let (root, opf) = books::epub_package(&mut archive)?;
        let d = books::xml(&opf).map_err(|e| e.to_string())?;
        let (title, author) = books::epub_names(&d);
        peek.title = title.unwrap_or(peek.title);
        peek.author = author.unwrap_or_default();
        let meta = books::epub_meta(&d);
        peek.series = meta.series;
        peek.series_index = meta.series_index;
        let cover = books::epub_cover_href(&d).and_then(|href| {
            let entry = archive.by_name(&books::resolve(&root, href)).ok()?;
            if entry.size() > 3_000_000 {
                return None;
            }
            let mut bytes = Vec::new();
            entry.take(3_000_001).read_to_end(&mut bytes).ok()?;
            Some(bytes)
        });
        return Ok((peek, cover));
    }
    if lower.ends_with(".fb2") && file.size <= FB2_WHOLE {
        let bytes = client.read_range(file, 0, file.size)?;
        let book = books::import_bytes(Path::new(&file.name), &file.name, &bytes)?;
        peek.title = book.title;
        peek.author = book.author;
        if let Some(meta) = book.meta {
            peek.series = meta.series;
            peek.series_index = meta.series_index;
        }
        use base64::Engine;
        let cover = book
            .cover
            .and_then(|data| base64::engine::general_purpose::STANDARD.decode(data).ok());
        return Ok((peek, cover));
    }
    Ok((peek, None))
}

/// What `peek` found, kept in a folder by the content hash of each file.
pub struct Covers {
    dir: PathBuf,
}

impl Covers {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf() }
    }

    fn key(file: &File) -> String {
        let source = file.content_hash.clone().unwrap_or_else(|| format!("{}:{}", file.name, file.rev));
        books::digest(source.as_bytes())[..32].to_owned()
    }

    /// The kept result for this exact file, if any.
    pub fn known(&self, file: &File) -> Option<Peek> {
        let key = Self::key(file);
        let mut peek: Peek = serde_json::from_slice(&fs::read(self.dir.join(format!("{key}.json"))).ok()?).ok()?;
        let image = self.dir.join(format!("{key}.img"));
        peek.cover = image.is_file().then_some(image);
        Some(peek)
    }

    /// The kept result, or a fresh `peek` that is then kept. A failed peek is
    /// kept as the file name alone, so it is not retried on every visit.
    pub fn get(&self, client: &Dropbox, file: &File) -> Peek {
        if let Some(found) = self.known(file) {
            return found;
        }
        let key = Self::key(file);
        let (mut peek, cover) = peek(client, file).unwrap_or_else(|_| {
            (
                Peek {
                    title: stem(&file.name),
                    ..Peek::default()
                },
                None,
            )
        });
        let _ = fs::create_dir_all(&self.dir);
        if let Some(bytes) = cover {
            let image = self.dir.join(format!("{key}.img"));
            if fs::write(&image, bytes).is_ok() {
                peek.cover = Some(image);
            }
        }
        if let Ok(json) = serde_json::to_vec(&peek) {
            let _ = fs::write(self.dir.join(format!("{key}.json")), json);
        }
        peek
    }
}

/// Book files in Dropbox, by name.
pub fn remote_books(client: &Dropbox) -> Result<Vec<File>, String> {
    let mut files: Vec<File> = client.books()?.into_iter().filter(|f| is_book(&f.name)).collect();
    files.sort_by(|a, b| crate::catalog::natural(&a.name, &b.name));
    Ok(files)
}

fn lock(shelf: &Mutex<Shelf>) -> MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Downloads a book from Dropbox onto the shelf and remembers its name there,
/// so its Moon+ Reader position is found.
pub fn download(shelf: &Mutex<Shelf>, client: &Dropbox, file: &File) -> Result<Entry, String> {
    // A book only taken off the shelf comes back without downloading it again.
    if let Some(hash) = file.content_hash.as_deref() {
        let mut kept = lock(shelf);
        if let Some(id) = kept.hidden_by_dropbox_hash(hash) {
            return kept.unhide(&id);
        }
    }
    let bytes = client.download_book(file)?;
    let mut shelf = lock(shelf);
    let entry = shelf.add(&file.name, &bytes)?;
    shelf.set_dropbox_name(&entry.id, &file.name)?;
    Ok(entry)
}

/// Uploads the original file of a book to the Dropbox folder.
pub fn upload(shelf: &Mutex<Shelf>, client: &Dropbox, id: &str) -> Result<String, String> {
    let (name, path) = {
        let shelf = lock(shelf);
        let name = shelf.dropbox_name(id).ok_or("У книги нет имени файла")?;
        (name, shelf.source_path(id))
    };
    let bytes = fs::read(path).map_err(|e| format!("Исходный файл книги недоступен: {e}"))?;
    client.upload_book(&name, bytes)?;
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
}

/// One exchange with the other devices and Moon+ Reader. The shelf is locked
/// only between network calls. `current` is the book being read: its
/// position is offered to Moon+ Reader when it moved.
pub fn sync(shelf: &Mutex<Shelf>, client: &Dropbox, current: Option<&str>, moon_on: bool) -> Round {
    let mut round = Round::default();
    let (names, seen) = {
        let shelf = lock(shelf);
        (shelf.moon_names(), shelf.moon_seen())
    };
    // With Moon+ off its .po files are neither read nor written.
    let moon = if moon_on { client.moon_positions(&names, &seen) } else { Ok(Vec::new()) };
    let remote = client.read_snapshot();
    let moon_readable = moon.is_ok();
    let revision = match &remote {
        Ok((_, revision)) => Ok(revision.clone()),
        Err(error) => Err(error.clone()),
    };
    let (snapshot, request) = {
        let mut shelf = lock(shelf);
        let before = shelf.positions();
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
        match remote {
            Ok((Some(mut snapshot), _)) => {
                // The .po file is the position of record for books Moon+ shares
                // (only while the exchange with Moon+ is on).
                if moon_on {
                    let native = shelf.moon_native();
                    snapshot.progress.retain(|p| !native.contains(&p.book_id));
                }
                match shelf.merge(snapshot) {
                    Ok(replaced) => round.replaced.extend(replaced),
                    Err(error) => round.log.push(error),
                }
            }
            Ok((None, _)) => {}
            Err(error) => round.log.push(format!("Прогресс в Dropbox не прочитан: {error}")),
        }
        let request = current
            .filter(|_| moon_on && moon_readable)
            .and_then(|id| shelf.moon_write_request(id));
        let after = shelf.positions();
        round.moved = after
            .iter()
            .filter(|(id, place)| before.get(*id) != Some(*place))
            .map(|(id, _)| id.clone())
            .collect();
        (shelf.snapshot(), request)
    };
    let mut complete = true;
    match revision {
        Ok(revision) => match client.write_snapshot(&snapshot, revision) {
            Ok(()) => {
                if let Err(error) = lock(shelf).published(&snapshot) {
                    round.log.push(error);
                }
            }
            Err(error) => {
                complete = false;
                round.log.push(error);
            }
        },
        Err(_) => complete = false,
    }
    if let Some(request) = request {
        let written = request.run(client);
        match lock(shelf).moon_written(written) {
            Ok(None) => round.log.push("Позиция отправлена в Moon+ Reader".into()),
            Ok(Some(error)) => {
                complete = false;
                round.log.push(format!("Moon+ Reader · {error}"));
            }
            Err(error) => round.log.push(error),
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
    fn covers_downloads_and_positions_go_through_dropbox() {
        let cloud = folder("mock-cloud");
        let books_dir = cloud.join("Apps").join("Books");
        fs::create_dir_all(books_dir.join(".Moon+").join("Cache")).unwrap();
        let (epub, cover) = covered_epub();
        assert!(epub.len() > 600_000);
        fs::write(books_dir.join("Северный маяк.epub"), &epub).unwrap();
        fs::write(books_dir.join("golden.epub"), moon_epub()).unwrap();
        fs::write(books_dir.join("notes.pdf"), b"not a book").unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let config = Config {
            app_key: "mock".into(),
            root: "/Apps/Books".into(),
            enabled: true,
            test_server: Some(format!("http://{}", listener.local_addr().unwrap())),
            moon: true,
        };
        let root = cloud.clone();
        std::thread::spawn(move || mock::serve(root, listener));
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
        assert_eq!(second.moved, [id.clone()]);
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
        assert_eq!(third.moved, [id.clone()]);
        // Reading on: the new place goes back to Moon+ as a .po file.
        lock(&phone).set_position(&id, moon_chapter[3], 0).unwrap();
        let fourth = sync(&phone, &client, Some(&id), true);
        assert!(fourth.log.iter().any(|l| l.contains("отправлена")), "{:?}", fourth.log);
        let po = fs::read_to_string(books_dir.join(".Moon+").join("Cache").join("golden.epub.po")).unwrap();
        assert!(po.starts_with(&format!("{}*", lock(&phone).device())), "{po}");

        // Moon+ switched off: the .po file stays as it is, and the progress file
        // decides even for a book Moon+ shared (the tablet has a link to it).
        assert!(sync(&tablet, &client, None, true).complete);
        assert!(lock(&tablet).moon_native().contains(&id));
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
