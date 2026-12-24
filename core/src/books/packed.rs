//! Books in a zip file: `book.fb2.zip`, as libraries give them away, or any archive with one book in it. The shelf keeps such a
//! file as it is and knows it by its own digest; only what is read comes out of the archive.
use super::MAX_BYTES;
use std::{
    borrow::Cow,
    io::{Cursor, Read, Seek},
    path::Path,
};
use zip::ZipArchive;

/// Files with a text, by their ending.
const KINDS: [&str; 4] = ["epub", "fb2", "txt", "md"];
/// How a zip file begins.
const ZIP: &[u8] = b"PK\x03\x04";

pub(crate) const UNSUPPORTED: &str = "Поддерживаются EPUB, FB2, TXT и Markdown без DRM, также в архиве ZIP с одной книгой";
const EMPTY: &str = "В архиве нет книги в формате EPUB, FB2, TXT или Markdown";
const SEVERAL: &str = "В архиве несколько книг. Распакуйте его и добавьте их по одной.";

fn ending(name: &str) -> String {
    Path::new(name).extension().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// Whether a file is a book, by its name. A zip file may hold something else as well; see `is_open`.
pub fn is_book(name: &str) -> bool {
    kind(name).is_some() || ending(name) == "zip"
}

/// Whether the name alone says what is in the file: `a.fb2`, `a.fb2.zip`, and not `a.zip`.
pub fn is_open(name: &str) -> bool {
    kind(name).is_some() || ending(name) == "zip" && kind(&name[..name.len() - 4]).is_some()
}

/// The kind of a file with a text, by the ending of its name.
pub(crate) fn kind(name: &str) -> Option<&'static str> {
    let ending = ending(name);
    KINDS.into_iter().find(|kind| *kind == ending)
}

/// The name of a file without its ending, for a book that has no title of its own: `Sea.txt`, `Sea.txt.zip` and `Sea.zip` are "Sea".
/// Where names may have no spaces people write `The_quiet_sea.txt`: as a title that is three words.
pub fn stem(name: &str) -> String {
    let short = |name: &str| Path::new(name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let stem = short(name);
    let stem = if ending(name) == "zip" && kind(&stem).is_some() { short(&stem) } else { stem };
    let words: Vec<&str> = stem.split('_').map(str::trim).filter(|word| !word.is_empty()).collect();
    if stem.contains('_') && !words.is_empty() { words.join(" ") } else { stem }
}

/// A file ready to be read: what it is, and its bytes without the archive around them.
pub(crate) struct Opened<'a> {
    pub kind: &'static str,
    pub bytes: Cow<'a, [u8]>,
}

/// Takes the book out of its archive, if it lies in one. A file is believed rather than its name: `book.fb2` may be a zip file too.
pub(crate) fn open<'a>(name: &str, bytes: &'a [u8]) -> Result<Opened<'a>, String> {
    match kind(name) {
        Some(kind) if kind == "epub" || !bytes.starts_with(ZIP) => return Ok(Opened { kind, bytes: bytes.into() }),
        None if ending(name) != "zip" => return Err(UNSUPPORTED.into()),
        _ => {}
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Архив не читается: {e}"))?;
    let found = find(&archive)?;
    let bytes = match found.place {
        Some(place) => take(&mut archive, place)?.into(),
        None => bytes.into(),
    };
    Ok(Opened { kind: found.kind, bytes })
}

/// The one book of an archive.
pub(crate) struct Found {
    pub kind: &'static str,
    /// Which file of the archive it is. None for an archive that is an EPUB itself, with another ending.
    pub place: Option<usize>,
}

/// Looks for the book by the names in the archive. Beside a book there may be a text about it: that is not a second one.
pub(crate) fn find<R: Read + Seek>(archive: &ZipArchive<R>) -> Result<Found, String> {
    if archive.index_for_name("META-INF/container.xml").is_some() {
        return Ok(Found { kind: "epub", place: None });
    }
    let own = |name: &str| !name.contains("__MACOSX") && !name.rsplit(['/', '\\']).next().unwrap_or("").starts_with('.');
    let files = (0..archive.len()).filter_map(|n| archive.name_for_index(n).map(|name| (n, name)));
    let books: Vec<(usize, &'static str)> = files.filter(|(_, name)| own(name)).filter_map(|(n, name)| Some((n, kind(name)?))).collect();
    let made = books.iter().filter(|(_, kind)| matches!(*kind, "epub" | "fb2")).count();
    let mut books = books.into_iter().filter(|(_, kind)| made == 0 || matches!(*kind, "epub" | "fb2"));
    match (books.next(), books.next()) {
        (Some((place, kind)), None) => Ok(Found { kind, place: Some(place) }),
        (None, _) => Err(EMPTY.into()),
        _ => Err(SEVERAL.into()),
    }
}

pub(crate) fn take<R: Read + Seek>(archive: &mut ZipArchive<R>, place: usize) -> Result<Vec<u8>, String> {
    let file = archive.by_index(place).map_err(|e| format!("Архив не читается: {e}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(|e| format!("Архив не читается: {e}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Книга больше 80 МБ".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{super::golden, *};
    use crate::books::{digest, import_bytes, read_meta};
    use std::io::Write;

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn a_book_in_an_archive_is_the_same_book() {
        let (epub, fb2, txt) = (golden::epub(), golden::fb2(), golden::txt());
        for (name, inner, bytes, format, title) in [
            ("golden.fb2.zip", "golden.fb2", &fb2, "FB2", "Golden FB2"),
            ("что угодно.zip", "книги/Golden.FB2", &fb2, "FB2", "Golden FB2"),
            ("golden.zip", "golden.epub", &epub, "EPUB", "Golden EPUB"),
            // A plain text is called as its file: the names inside of old archives often cannot be read.
            ("Морская повесть.TXT.ZIP", "\u{2580}.txt", &txt, "TXT", "Морская повесть"),
            ("Морская повесть.zip", "1.md", &txt, "MD", "Морская повесть"),
            ("renamed.fb2", "golden.fb2", &fb2, "FB2", "Golden FB2"),
        ] {
            let packed = archive(&[("__MACOSX/._golden.fb2", b"x"), (inner, bytes), ("книги/.hidden.txt", b"x"), ("cover.jpg", b"x")]);
            let book = import_bytes(Path::new(name), name, &packed).unwrap();
            let plain = import_bytes(Path::new(inner), inner, bytes).unwrap();
            assert_eq!((book.format.as_str(), book.title.as_str(), &book.author), (format, title, &plain.author), "{name}");
            // The file is what lies there, the text is that of the book.
            assert_eq!((book.id, book.size, book.filename.as_deref()), (digest(&packed), packed.len() as u64, Some(name)));
            assert_eq!(book.dropbox_hash, Some(crate::dropbox::content_hash(&packed)));
            assert_eq!(golden::revision(&import_bytes(Path::new(name), name, &packed).unwrap()), golden::revision(&plain));
            assert_eq!((read_meta(name, &packed).unwrap(), book.moon_chapters), (plain.meta.unwrap(), plain.moon_chapters));
        }
        // An EPUB is a zip file itself.
        assert_eq!(import_bytes(Path::new("a.zip"), "a.zip", &epub).unwrap().title, "Golden EPUB");
    }

    #[test]
    fn an_archive_with_another_number_of_books_is_refused() {
        let import = |files: &[(&str, &[u8])]| import_bytes(Path::new("a.zip"), "a.zip", &archive(files)).map(|book| book.format);
        let fb2 = golden::fb2();
        assert_eq!(import(&[("a.fb2", &fb2), ("b.fb2", &fb2)]).unwrap_err(), SEVERAL);
        assert_eq!(import(&[("a.txt", b"One"), ("b.md", b"Two")]).unwrap_err(), SEVERAL);
        assert_eq!(import(&[("photo.jpg", b"x"), ("folder.txt/a.png", b"x")]).unwrap_err(), EMPTY);
        // A text about the book beside it.
        assert_eq!(import(&[("readme.txt", b"From a library"), ("a.fb2", &fb2)]).unwrap(), "FB2");
        assert!(import_bytes(Path::new("a.zip"), "a.zip", b"no archive").is_err());
        assert_eq!(import_bytes(Path::new("a.pdf"), "a.pdf", b"x").map(drop).unwrap_err(), UNSUPPORTED);
    }

    #[test]
    fn names_tell_what_a_file_is() {
        for (name, book, open, stem_of) in [
            ("a.epub", true, true, "a"),
            ("Море. Том 2.FB2.zip", true, true, "Море. Том 2"),
            ("a.v2.txt", true, true, "a.v2"),
            ("a.zip", true, false, "a"),
            ("photos.jpg.zip", true, false, "photos.jpg"),
            ("a.pdf", false, false, "a"),
            ("zip", false, false, "zip"),
            ("The_quiet__sea_.txt.zip", true, true, "The quiet sea"),
            ("What now_ Part 2.fb2", true, true, "What now Part 2"),
            ("__.txt", true, true, "__"),
            (".zip", false, false, ".zip"),
        ] {
            assert_eq!((is_book(name), is_open(name), stem(name).as_str()), (book, open, stem_of), "{name}");
        }
    }
}
