//! Files that somebody else has for himself just now: a virus scanner, a backup, OneDrive. A moment
//! of that is waited for; nothing that cannot be read is taken for something that is not there.
#![cfg(windows)]
use orbit_core::{books, cloud::Covers, shelf::{read_patiently, Shelf}};
use std::{
    fs::{self, File, OpenOptions},
    io::ErrorKind,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::Duration,
};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let dir = PathBuf::from(format!("target/test-fixtures/held-{:x}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Nobody else can open it.
fn hold(file: &Path) -> File {
    OpenOptions::new().read(true).share_mode(0).open(file).unwrap()
}

fn for_a_moment(file: File) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        drop(file);
    });
}

#[test]
fn a_file_that_is_held_is_waited_for_and_is_not_missing() {
    let folder = Folder::new();
    let file = folder.0.join("a.json");
    assert_eq!(read_patiently(&file).unwrap_err().kind(), ErrorKind::NotFound);
    fs::write(&file, "[1]").unwrap();
    for_a_moment(hold(&file));
    assert_eq!(read_patiently(&file).unwrap(), b"[1]");
    let held = hold(&file);
    assert_ne!(read_patiently(&file).unwrap_err().kind(), ErrorKind::NotFound);
    drop(held);
}

#[test]
fn a_library_whose_places_cannot_be_read_does_not_begin_anew() {
    let folder = Folder::new();
    let mut shelf = Shelf::open(&folder.0, "desktop").unwrap();
    let id = shelf.add("golden.epub", &books::golden::epub()).unwrap().id;
    shelf.set_position(&id, 1, 5).unwrap();
    let (reading, book) = (folder.0.join("reading.json"), folder.0.join("books").join(&id).join("book.json"));
    let held = hold(&reading);
    assert!(Shelf::open(&folder.0, "desktop").is_err());
    drop(held);
    // For a moment, that is nothing anybody would notice: neither the places nor a book are missing.
    for file in [&reading, &book] {
        for_a_moment(hold(file));
        assert_eq!(Shelf::open(&folder.0, "desktop").unwrap().progress(&id).unwrap().offset, 5);
    }
    // Something else stands in its place: that is no library without places either.
    fs::remove_file(&reading).unwrap();
    fs::create_dir(&reading).unwrap();
    assert!(Shelf::open(&folder.0, "desktop").is_err());
}

#[test]
fn a_book_is_deleted_or_it_is_there() {
    let folder = Folder::new();
    let mut shelf = Shelf::open(&folder.0, "desktop").unwrap();
    let id = shelf.add("golden.epub", &books::golden::epub()).unwrap().id;
    let home = folder.0.join("books").join(&id);
    // The file that makes a book of the folder: it stays, here and on the disk, with everything read in it.
    let held = hold(&home.join("book.json"));
    assert!(shelf.remove(&id).is_err());
    drop(held);
    shelf.set_position(&id, 2, 3).unwrap();
    assert_eq!(Shelf::open(&folder.0, "desktop").unwrap().progress(&id).map(|place| place.chapter), Some(2));
    // Any other one is no reason to keep it. What is left goes at the next start.
    let held = hold(&home.join("c1.json"));
    shelf.remove(&id).unwrap();
    assert!(shelf.book(&id).is_err() && fs::read_dir(folder.0.join("books")).unwrap().count() == 1);
    drop(held);
    let mut shelf = Shelf::open(&folder.0, "desktop").unwrap();
    assert!(shelf.books().is_empty());
    // The same file once more: a new book, at the place where it was.
    let bytes = books::golden::epub();
    assert_eq!(shelf.add("golden.epub", &bytes).unwrap().id, id);
    assert_eq!(shelf.progress(&id).map(|place| place.chapter), Some(2));
}

#[test]
fn a_book_in_the_folder_that_is_held_is_looked_at_again() {
    let folder = Folder::new();
    let (file, covers) = (folder.0.join("golden.epub"), Covers::new(&folder.0.join("cloud")));
    fs::write(&file, books::golden::epub()).unwrap();
    let held = hold(&file);
    assert!(covers.local(&file).is_err());
    drop(held);
    assert_eq!(covers.local(&file).unwrap().peek.title, "Golden EPUB");
    // One that is no book is kept as that.
    let broken = folder.0.join("broken.epub");
    fs::write(&broken, "no book").unwrap();
    assert!(covers.local(&broken).is_err());
    let known = fs::read_dir(folder.0.join("cloud")).unwrap().count();
    assert!(covers.local(&broken).is_err() && fs::read_dir(folder.0.join("cloud")).unwrap().count() == known);
}
