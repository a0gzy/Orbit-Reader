use super::*;
use crate::{
    books::golden,
    history::Slot,
    marks::Mark,
    shelf::Shelf,
    statistics::Counters,
};
use serde_json::{json, Value};

const OLD: &str = "desktop-0ld";

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let dir = PathBuf::from(format!("target/test-fixtures/legacy-{:x}", rand::random::<u64>()));
        fs::create_dir_all(dir.join("Data")).unwrap();
        Self(fs::canonicalize(dir).unwrap())
    }

    fn old(&self) -> PathBuf {
        self.0.join("Data")
    }

    fn new_library(&self) -> PathBuf {
        self.0.join("Library")
    }

    fn write(&self, name: &str, value: &Value) {
        fs::write(self.old().join(name), serde_json::to_vec_pretty(value).unwrap()).unwrap();
    }

    fn take(&self) -> Result<Carried, Trouble> {
        take_over(&self.old(), &self.new_library(), &mut |_, _| {})
    }

    fn open(&self) -> Shelf {
        Shelf::open(&self.new_library(), "desktop").unwrap()
    }

    /// Everything that lies in the old folder, with the times of the files.
    fn traces(&self) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
        let read = |file: fs::DirEntry| (file.path(), fs::read(file.path()).unwrap(), file.metadata().unwrap().modified().unwrap());
        let mut files: Vec<_> = fs::read_dir(self.old()).unwrap().flatten().map(read).collect();
        files.sort();
        files
    }

    /// Nothing but the old library and its files.
    fn untouched(&self) -> bool {
        let known = ["Data", "Books"];
        fs::read_dir(&self.0).unwrap().flatten().all(|file| known.contains(&file.file_name().to_str().unwrap()))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A book as the old program has it in its state; its file lies among the downloads.
fn book(folder: &Folder, name: &str, bytes: &[u8]) -> Book {
    let path = folder.0.join("Books").join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    books::import_bytes(&path, name, bytes).unwrap()
}

fn place(book: &str, chapter: usize, offset: usize, updated_at: u64, device: &str) -> Value {
    json!({"book_id": book, "title": "T", "chapter": chapter, "offset": offset, "percent": 0.25, "updated_at": updated_at, "device": device})
}

/// A library of the last version: two books with their files and one whose file is gone.
fn library(folder: &Folder) -> (Vec<Book>, Value) {
    let mut list = vec![
        book(folder, "golden.epub", &golden::epub()),
        book(folder, "golden.fb2", &golden::fb2()),
        book(folder, "golden.txt", &golden::txt()),
    ];
    fs::remove_file(folder.0.join("Books/golden.txt")).unwrap();
    // The text the old program has is the one that counts, whatever the file says today.
    list[1].chapters[0].text.push_str(" И ещё одно слово.");
    let id = |n: usize| list[n].id.clone();
    let revision = |n: usize| crate::text_revision(&list[n]);
    let mut first = place(&id(0), 2, 7, 1_797_000_000, "android-1");
    (first["text_revision"], first["timed"], first["bookmarks"]) = (revision(0).into(), true.into(), json!([[1, 5]]));
    let mut gone = place("gone", 4, 1, 1_796_000_000, OLD);
    gone["text_revision"] = "another".into();
    let state = json!({
        "books": list, "device": OLD, "generation": 7,
        // The second place is of a version that did not name its text yet.
        "progress": {id(0): first, id(1): place(&id(1), 1, 3, 1_796_500_000, OLD), "gone": gone},
        "settings": {
            "folder": "", "books_dir": "", "auto": true,
            "dropbox": {"app_key": "key", "root": "/Apps/Мои книги", "enabled": true, "moon": false},
        },
        "font": 24.5, "dark": true, "spread": false, "turn_style": "Fade", "dirty": true,
        "log": ["1796900000 · Добавлена: Golden FB2", "1796100000 · Добавлена: Golden EPUB", "1795900000 · Добавлена: Golden FB2"],
        "last_published": "x", "last_published_at": 1_796_900_100,
        "conflict_archive": [place("gone", 1, 1, 5, "android-1")],
        "last_book": id(1),
        "reading_seconds": {id(0): 600.5, "gone": 30.}, "reading_words": {id(0): 2000, "gone": 90},
        "peer_statistics": {id(0): {"android-1": {"seconds": 1200., "words": 4000}, OLD: {"seconds": 500., "words": 2100}}},
        "reading_history": {id(0): {OLD: {"2026122020": [600.5, 2000]}, "android-1": {"2026122021": [1200, 4000], "yesterday": [1, 1]}}},
        "reading_marks": {id(0): {revision(0): [[1, 5, 1_796_000_001, true], [2, 1, 1_796_000_002, false]]}},
        "moon_links": {id(0): {"revision": "r1", "chapter": 2, "offset": 7}},
        "dropbox_names": {id(1): "Другое имя.fb2"},
        "edits": {
            id(0): {"title": "Своё название", "favorite": true, "rating": 4, "updated_at": 1_796_000_100},
            "gone": {"series": "Цикл", "updated_at": 1_796_000_200}, "never": {"rating": 2},
        },
        "shelf": {"group": "Series", "sort": "Title", "finished": false},
        "updates_off": true, "skipped_version": "0.5.0", "last_update_check": 1_796_900_200,
    });
    (list, state)
}

fn texts(shelf: &Shelf, id: &str) -> Vec<String> {
    (0..shelf.book(id).unwrap().chapters.len()).map(|n| shelf.chapter(id, n).unwrap().text).collect()
}

#[test]
fn everything_the_old_program_knows_comes_along() {
    let folder = Folder::new();
    let (list, state) = library(&folder);
    folder.write(STATE, &state);
    let before = folder.traces();
    let mut steps = Vec::new();
    assert!(waits(&folder.old(), &folder.new_library()));
    let carried = take_over(&folder.old(), &folder.new_library(), &mut |done, all| steps.push((done, all))).unwrap();
    assert_eq!(steps, [(0, 3), (1, 3), (2, 3), (3, 3)]);
    assert!(!waits(&folder.old(), &folder.new_library()));
    assert_eq!(folder.traces(), before);

    let shelf = folder.open();
    // Books letter for letter, with pictures, contents, anchors and what Moon+ Reader needs.
    for book in &list {
        let entry = shelf.book(&book.id).unwrap();
        assert_eq!(texts(&shelf, &book.id), book.chapters.iter().map(|c| c.text.clone()).collect::<Vec<_>>());
        assert_eq!(entry.text_revision, crate::text_revision(book));
        assert_eq!((&entry.title, &entry.author, &entry.format, &entry.description), (&book.title, &book.author, &book.format, &book.description));
        assert_eq!((&entry.toc, &entry.moon_chapters, &entry.dropbox_hash, entry.parser), (&book.toc, &book.moon_chapters, &book.dropbox_hash, book.parser));
        for (n, chapter) in book.chapters.iter().enumerate() {
            let stored = shelf.chapter(&book.id, n).unwrap();
            assert_eq!((&stored.title, &stored.anchors, stored.images.len()), (&chapter.title, &chapter.anchors, chapter.images.len()));
        }
        assert_eq!(entry.cover.is_some(), book.cover.is_some());
    }
    assert_eq!(fs::read(shelf.image_path(&list[1].id, shelf.book(&list[1].id).unwrap().cover.as_ref().unwrap())).unwrap(), b"cover");
    // Files: two are here, one book has none and says so.
    assert_eq!((carried.books, carried.without_file.as_slice()), (3, [list[2].id.clone()].as_slice()));
    let facts = shelf.file(&list[0].id).unwrap();
    assert_eq!(fs::read(facts.kept.unwrap()).unwrap(), golden::epub());
    let original = facts.original.unwrap();
    assert!(original.is_file() && !original.to_str().unwrap().starts_with(r"\\?\"), "{}", original.display());
    assert_eq!((shelf.file(&list[2].id).unwrap().kept, shelf.file(&list[2].id).unwrap().original), (None, None));

    // Places, also of a book that is not here any more, and the one that did not name its text.
    let at = |id: &str| shelf.last_record(id).map(|p| (p.chapter, p.offset, p.updated_at, p.device.clone(), p.timed)).unwrap();
    assert_eq!(at(&list[0].id), (2, 7, 1_797_000_000, "android-1".into(), true));
    assert_eq!(at(&list[1].id), (1, 3, 1_796_500_000, OLD.into(), false));
    assert_eq!(at("gone"), (4, 1, 1_796_000_000, OLD.into(), false));
    assert!(shelf.progress(&list[0].id).is_some() && shelf.progress(&list[1].id).is_some());
    assert_eq!(shelf.progress(&list[0].id).unwrap().bookmarks, [(1, 5)]);
    assert_eq!(shelf.last_book(), Some(list[1].id.as_str()));
    let sent = shelf.snapshot();
    // Bookmarks with their times, also the one that was taken away.
    let marks = &sent.marks[&list[0].id][&crate::text_revision(&list[0])];
    assert_eq!(marks, &[Mark(1, 5, 1_796_000_001, true), Mark(2, 1, 1_796_000_002, false)]);
    // Hours and totals stay with the old id, the larger number of each, and nothing is ours yet.
    assert!(shelf.device().starts_with("desktop-") && shelf.device() != OLD);
    assert_eq!(carried.device, OLD);
    let totals = &sent.statistics;
    assert_eq!(totals[&list[0].id][OLD], Counters { seconds: 600.5, words: 2100 });
    assert_eq!(totals[&list[0].id]["android-1"], Counters { seconds: 1200., words: 4000 });
    assert_eq!(totals["gone"][OLD], Counters { seconds: 30., words: 90 });
    assert!(totals.values().all(|devices| !devices.contains_key(shelf.device())));
    assert_eq!(sent.history[&list[0].id][OLD][&2026122020], Slot(600.5, 2000));
    assert_eq!(sent.history[&list[0].id]["android-1"].len(), 1);
    // What was written about the books; edits without a time stay where they are.
    let card = shelf.cards().into_iter().find(|card| card.id == list[0].id).unwrap();
    assert_eq!((card.title.as_str(), card.favorite, card.rating), ("Своё название", true, 4));
    assert_eq!(shelf.foreign_edits("gone").unwrap().series.as_deref(), Some("Цикл"));
    assert!(shelf.foreign_edits("never").is_none());
    // Dropbox: names, the link to Moon+ Reader, and that something is still to be sent.
    assert_eq!(shelf.dropbox_name(&list[1].id).as_deref(), Some("Другое имя.fb2"));
    assert_eq!(shelf.moon_links()[&list[0].id].revision, "r1");
    assert!(shelf.dirty());
    // The order of adding: by the journal where it knows, the last one counts.
    let added = |n: usize| shelf.book(&list[n].id).unwrap().added_at;
    assert_eq!((added(0), added(1)), (1_796_100_000, 1_796_900_000));
    assert!(added(2) > added(1));

    // And the settings.
    assert_eq!((carried.dropbox.app_key.as_str(), carried.dropbox.root.as_str()), ("key", "/Apps/Мои книги"));
    assert!(carried.dropbox.enabled && !carried.dropbox.moon && carried.auto && carried.dark && !carried.spread);
    assert_eq!((carried.font, carried.turn, carried.books_folder), (24.5, Turn::Fade, None));
    assert_eq!((carried.view.group, carried.view.sort, carried.view.finished), (crate::catalog::Group::Series, crate::catalog::Sort::Title, false));
    assert_eq!((carried.updates, carried.skipped_version.as_str(), carried.update_checked_at), (false, "0.5.0", 1_796_900_200));
    assert_eq!(carried.exchanged_at, 1_796_900_100);
}

#[test]
fn the_oldest_libraries_open_too() {
    let folder = Folder::new();
    let bytes = golden::epub();
    let parsed = book(&folder, "golden.epub", &bytes);
    // What the first versions wrote: no pictures, no contents, no names of files.
    let old = json!({"id": parsed.id, "title": "Старая", "author": "А", "format": "EPUB",
        "chapters": [{"title": "Глава 1", "text": "Первый текст"}, {"title": "Глава 2", "text": "Второй"}],
        "source": format!(r"\\?\{}", folder.0.join("Books/golden.epub").display()).replace(r"\\?\\\?\", r"\\?\")});
    folder.write(STATE, &json!({"books": [old], "progress": {&parsed.id: place(&parsed.id, 1, 2, 9, "desktop-1")}, "turn_style": "Somersault"}));
    let carried = folder.take().unwrap();
    assert_eq!((carried.books, carried.without_file.len(), carried.font, carried.spread, carried.turn), (1, 0, 21., true, Turn::Turn));
    assert_eq!(carried.dropbox, Config::default());
    assert!(carried.updates && !carried.auto && carried.device.starts_with("desktop-"));
    let mut shelf = folder.open();
    let entry = shelf.book(&parsed.id).unwrap().clone();
    assert_eq!((entry.parser, entry.chapters.len(), entry.filename.as_deref()), (0, 2, Some("golden.epub")));
    assert_eq!((entry.dropbox_hash, entry.size), (parsed.dropbox_hash.clone(), bytes.len() as u64));
    assert_eq!(shelf.progress(&parsed.id).map(|p| (p.chapter, p.offset)), Some((1, 2)));
    assert!(entry.added_at >= FIRST_DAY);
    // The present parser gets more out of the file, and the program may ask for it.
    assert_eq!(shelf.outdated(), std::slice::from_ref(&parsed.id));
    assert!(shelf.read_anew(&parsed.id).unwrap());
    assert_eq!(shelf.book(&parsed.id).unwrap().text_revision, crate::text_revision(&parsed));
    assert!(shelf.outdated().is_empty() && shelf.progress(&parsed.id).is_some());

    // Nothing at all is a library too, and the page of the old program is no book.
    let folder = Folder::new();
    folder.write(STATE, &json!({"books": [books::sample()], "device": "desktop-1"}));
    assert_eq!(folder.take().unwrap().books, 0);
    assert!(folder.open().books().is_empty());
    // Unless somebody has read it.
    let folder = Folder::new();
    let id = books::sample().id;
    folder.write(STATE, &json!({"books": [books::sample()], "device": "desktop-1", "progress": {&id: place(&id, 0, 9, 9, "desktop-1")}}));
    assert_eq!(folder.take().unwrap().books, 1);
    assert_eq!(folder.open().progress(&id).unwrap().offset, 9);
}

#[test]
fn the_places_of_the_last_page_count_only_with_the_same_state() {
    let folder = Folder::new();
    let (list, state) = library(&folder);
    folder.write(STATE, &state);
    let id = &list[0].id;
    let names = [
        "device", "generation", "progress", "reading_seconds", "reading_words", "peer_statistics", "reading_history", "reading_marks",
        "conflict_archive", "moon_links", "last_book", "dirty", "last_published", "last_published_at", "log", "spread", "turn_style",
    ];
    let mut reading = Value::Object(names.iter().map(|name| (name.to_string(), state[name].clone())).collect());
    reading["progress"][id]["offset"] = 9.into();
    reading["turn_style"] = "Slide".into();
    let found = |reading: &[u8]| {
        let _ = fs::remove_dir_all(folder.new_library());
        fs::write(folder.old().join(READING), reading).unwrap();
        let turn = folder.take().unwrap().turn;
        (folder.open().progress(id).unwrap().offset, turn)
    };
    let text = |value: &Value| value.to_string().into_bytes();
    assert_eq!(found(&text(&reading)), (9, Turn::Slide));
    // Of the state before, of another library, damaged, or without something the old program asks for.
    for (name, value) in [("generation", json!(6)), ("device", json!("desktop-2")), ("progress", json!(3)), ("log", Value::Null)] {
        let mut other = reading.clone();
        if value.is_null() { other.as_object_mut().unwrap().remove(name) } else { other.as_object_mut().unwrap().insert(name.into(), value) };
        assert_eq!(found(&text(&other)), (7, Turn::Fade), "{name}");
    }
    assert_eq!(found(b"{\"device\":"), (7, Turn::Fade));
    // The hours of the newer file are optional for the old program, but not lost.
    reading.as_object_mut().unwrap().remove("reading_marks");
    assert_eq!(found(&text(&reading)), (9, Turn::Slide));
}

#[test]
fn an_end_in_the_middle_leaves_nothing_and_is_repeated() {
    let folder = Folder::new();
    let (list, state) = library(&folder);
    folder.write(STATE, &state);
    let new = folder.new_library();
    // The program ended while the books were written, beside the place and inside of it.
    for left in [folder.0.join("Library.taking-over/books/half"), new.join("taking-over/books/half")] {
        fs::create_dir_all(&left).unwrap();
        fs::write(left.join("book.json"), "{").unwrap();
    }
    // It keeps files of its own there already.
    fs::write(new.join("program.json"), "{}").unwrap();
    assert!(waits(&folder.old(), &new));
    folder.take().unwrap();
    assert_eq!(folder.open().books().len(), 3);
    let names = |dir: &Path| {
        let mut names: Vec<String> = fs::read_dir(dir).unwrap().flatten().map(|f| f.file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    assert_eq!(names(&folder.0), ["Books", "Data", "Library"]);
    assert_eq!(names(&new), ["books", CARRIED, "program.json", READING]);
    assert_eq!(names(&new.join("books")).len(), 3);

    // It ended between the books and their places: the books alone are not the library.
    fs::remove_file(new.join(READING)).unwrap();
    fs::write(new.join("books").join(UNFINISHED), "").unwrap();
    fs::remove_dir_all(new.join("books").join(&list[0].id)).unwrap();
    assert!(waits(&folder.old(), &new));
    folder.take().unwrap();
    assert_eq!((folder.open().books().len(), names(&new.join("books")).len()), (3, 3));

    // A shelf that was opened meanwhile and never used does not stand in the way.
    fs::remove_dir_all(&new).unwrap();
    folder.open();
    assert!(waits(&folder.old(), &new) && carried(&new).is_none());
    let settings = folder.take().unwrap();
    assert_eq!(folder.open().books().len(), 3);

    // It ended before its own settings were written: they are still there, until it has them.
    assert!(!waits(&folder.old(), &new));
    assert_eq!(carried(&new), Some(settings));
    forget(&new);
    assert!(carried(&new).is_none());
    assert_eq!(names(&new), ["books", DONE, READING]);
}

#[test]
fn a_library_somebody_uses_is_never_replaced() {
    let folder = Folder::new();
    let (_, state) = library(&folder);
    folder.write(STATE, &state);
    let refused = |folder: &Folder| !waits(&folder.old(), &folder.new_library()) && folder.take().is_err();
    let id = folder.open().add("golden.epub", &golden::epub()).unwrap().id;
    assert!(refused(&folder));
    // Also when only the reading is left of it, or when it cannot be read.
    let mut shelf = folder.open();
    shelf.set_position(&id, 1, 4).unwrap();
    shelf.remove(&id).unwrap();
    assert!(refused(&folder));
    fs::write(folder.new_library().join(READING), "{\"device\":").unwrap();
    assert!(refused(&folder));
    assert_eq!(fs::read(folder.new_library().join(READING)).unwrap(), b"{\"device\":");
}

/// An old program that was installed and never got a book: its settings come along once, and not again at every start.
#[test]
fn an_old_library_without_books_comes_once() {
    let folder = Folder::new();
    folder.write(STATE, &json!({"books": [books::sample()], "device": "desktop-1", "font": 24.0}));
    let (old, new) = (folder.old(), folder.new_library());
    assert_eq!(folder.take().unwrap().font, 24.);
    // The program ended before it had them: they are still there, and the library is taken over once more.
    assert!(waits(&old, &new) && carried(&new).is_some());
    assert_eq!(folder.take().unwrap().books, 0);
    forget(&new);
    assert!(!waits(&old, &new) && carried(&new).is_none());
    assert_eq!(folder.take().unwrap_err().code, Code::OldAlready);
    // The file could not be deleted: it is worth nothing any more.
    fs::write(new.join(CARRIED), "{}").unwrap();
    assert!(carried(&new).is_none());
}

/// A backup, OneDrive or the old program itself has one of the two files for itself.
#[cfg(windows)]
#[test]
fn a_file_that_is_held_is_waited_for_and_never_left_out() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new();
    let (list, state) = library(&folder);
    folder.write(STATE, &state);
    let mut backup = state.clone();
    backup["books"].as_array_mut().unwrap().pop();
    folder.write(BACKUP, &backup);
    let mut reading = state.clone();
    reading["progress"][&list[0].id]["offset"] = 9.into();
    folder.write(READING, &reading);
    let hold = |name: &str| fs::OpenOptions::new().read(true).share_mode(0).open(folder.old().join(name)).unwrap();
    for name in [STATE, READING] {
        let held = hold(name);
        assert_eq!(folder.take().unwrap_err().code, Code::OldHeld, "{name}");
        drop(held);
        assert!(folder.untouched() && waits(&folder.old(), &folder.new_library()), "{name}");
    }
    // For a moment: that is waited for.
    let held = hold(READING);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(held);
    });
    let carried = folder.take().unwrap();
    assert!(!carried.from_backup && carried.books == 3);
    assert_eq!(folder.open().progress(&list[0].id).unwrap().offset, 9);
}

#[test]
fn a_damaged_library_is_left_alone_with_a_word_about_it() {
    let folder = Folder::new();
    assert!(!waits(&folder.old(), &folder.new_library()));
    assert_eq!(folder.take().unwrap_err().code, Code::OldUnreadable);
    let (_, mut state) = library(&folder);
    let whole = serde_json::to_vec(&state).unwrap();
    // Cut off in the middle of a book, at the end, and a book without its text.
    for damaged in [&whole[..whole.len() / 3], &whole[..whole.len() - 1]] {
        fs::write(folder.old().join(STATE), damaged).unwrap();
        assert_eq!(folder.take().unwrap_err().code, Code::OldUnreadable);
        assert!(folder.untouched());
    }
    state["books"][2].as_object_mut().unwrap().remove("chapters");
    folder.write(STATE, &state);
    let before = folder.traces();
    assert!(folder.take().is_err());
    assert!(folder.untouched() && folder.traces() == before);
    // The old program keeps the state before the last change: better than nothing, and it says so.
    state["books"].as_array_mut().unwrap().pop();
    folder.write(BACKUP, &state);
    let before = folder.traces();
    let carried = folder.take().unwrap();
    assert!(carried.from_backup && carried.books == 2 && folder.traces() == before);
    assert_eq!(folder.open().books().len(), 2);
    // But the state itself is not to blame when the books cannot be written: a file lies where
    // the folder has to be. The older state must not come in its place.
    let folder = Folder::new();
    folder.write(STATE, &library(&folder).1);
    folder.write(BACKUP, &json!({"books": []}));
    fs::write(folder.0.join("Library.taking-over"), "in the way").unwrap();
    assert!(folder.take().is_err());
    assert!(!folder.new_library().exists());
    fs::remove_file(folder.0.join("Library.taking-over")).unwrap();
    let carried = folder.take().unwrap();
    assert!(!carried.from_backup && carried.books == 3);
}

#[test]
fn both_programs_go_on_without_eating_each_others_hours() {
    let folder = Folder::new();
    let (list, state) = library(&folder);
    let id = &list[0].id;
    folder.write(STATE, &state);
    folder.take().unwrap();
    let mut new = folder.open();
    // Half an hour in the new program, and then twenty minutes in the old one, in the same hour.
    new.add_reading(id, 1800., 5000, 2026122320).unwrap();
    let mut old = new.snapshot();
    let own = new.device().to_owned();
    for devices in old.statistics.values_mut() {
        devices.remove(&own);
    }
    old.history.get_mut(id).unwrap().remove(&own);
    let devices = old.statistics.get_mut(id).unwrap();
    devices.insert(OLD.into(), Counters { seconds: 600.5 + 1200., words: 2100 + 3000 });
    old.history.get_mut(id).unwrap().get_mut(OLD).unwrap().insert(2026122320, Slot(1200., 3000));
    for _ in 0..2 {
        new.merge(old.clone()).unwrap();
    }
    let mut total = Counters::default();
    new.statistics(id).into_values().for_each(|device| total.add(device));
    assert_eq!(total, Counters { seconds: 1200. + 600.5 + 1200. + 1800., words: 4000 + 2100 + 3000 + 5000 });
    let hour: f64 = new.history()[id].values().filter_map(|hours| hours.get(&2026122320)).map(|slot| slot.0).sum();
    assert_eq!(hour, 3000.);
}

#[test]
fn books_keep_their_order_whatever_is_known_about_the_time() {
    use Added::*;
    let day = FIRST_DAY + 86_400;
    assert_eq!(in_order(&[], 9), Vec::<u64>::new());
    assert_eq!(in_order(&[Noted(day), Noted(day + 50)], u64::MAX), [day, day + 50]);
    // A file that came long before the book, or was copied long after it.
    assert_eq!(in_order(&[Noted(day), Guess(5), Guess(day + 900), Noted(day + 50)], u64::MAX), [day, day + 1, day + 49, day + 50]);
    // Nothing is known: between the neighbours, not before the program itself, not after today.
    assert_eq!(in_order(&[Unknown, Unknown], day), [FIRST_DAY, FIRST_DAY + 1]);
    assert_eq!(in_order(&[Unknown, Noted(day), Unknown], u64::MAX), [day - 1, day, day + 1]);
    assert_eq!(in_order(&[Guess(day + 99), Guess(day + 99)], day), [day - 1, day]);
    // Two of the same second in the journal still go one after the other.
    assert_eq!(in_order(&[Noted(day), Noted(day)], u64::MAX), [day, day + 1]);
}

/// Takes over a real library and compares it one by one with the files themselves, which are read
/// here without the types of this module. `ORBIT_OLD_DATA` is a copy of the folder with
/// `state.json`, `ORBIT_NEW_DATA` a folder for the result. Prints numbers only: the books are
/// somebody's own.
///
///     cargo test --release -- --ignored --nocapture a_real_library
#[test]
#[ignore = "needs a copy of an old library in ORBIT_OLD_DATA"]
fn a_real_library_comes_along_whole() {
    let old = PathBuf::from(std::env::var_os("ORBIT_OLD_DATA").expect("ORBIT_OLD_DATA: folder with state.json"));
    let new = std::env::var_os("ORBIT_NEW_DATA").map_or_else(|| old.with_file_name("Library"), PathBuf::from);
    let _ = fs::remove_dir_all(&new);
    let started = std::time::Instant::now();
    let mut steps = Vec::new();
    let carried = take_over(&old, &new, &mut |done, all| steps.push((done, all, started.elapsed().as_millis()))).unwrap();
    println!("taken over in {} ms, books, all, at ms: {steps:?}", started.elapsed().as_millis());
    println!("{} books, {} without their file", carried.books, carried.without_file.len());

    let read = |name: &str| -> Value { serde_json::from_slice(&fs::read(old.join(name)).unwrap()).unwrap() };
    let (state, last) = (read(STATE), read(READING));
    let same = state["generation"] == last["generation"] && state["device"] == last["device"];
    println!("reading.json {}", if same { "counts" } else { "is of another state and does not count" });
    let reading = if same { &last } else { &state };
    let opened = std::time::Instant::now();
    let shelf = Shelf::open(&new, "desktop").unwrap();
    println!("opened in {} ms", opened.elapsed().as_millis());
    let sent = shelf.snapshot();
    let before = state["device"].as_str().unwrap();
    assert!(shelf.device() != before && carried.device == before);

    // Books: every text, title, picture and contents, in the same order.
    let list = state["books"].as_array().unwrap();
    assert_eq!(shelf.cards().len(), list.len());
    let mut added = 0;
    let (mut chapters, mut pictures, mut letters) = (0, 0, 0);
    for (n, book) in list.iter().enumerate() {
        let id = book["id"].as_str().unwrap();
        let entry = shelf.book(id).unwrap();
        assert!(entry.added_at > added, "order of book {n}");
        added = entry.added_at;
        assert!(["title", "author", "format"].iter().zip([&entry.title, &entry.author, &entry.format]).all(|(name, text)| book[name] == **text), "book {n}");
        assert!(book["toc"] == serde_json::to_value(&entry.toc).unwrap(), "contents of book {n}");
        assert!(book["moon_chapters"] == serde_json::to_value(&entry.moon_chapters).unwrap(), "Moon+ chapters of book {n}");
        assert_eq!(book["dropbox_hash"].as_str(), entry.dropbox_hash.as_deref(), "book {n}");
        let theirs = book["chapters"].as_array().unwrap();
        assert_eq!(theirs.len(), entry.chapters.len(), "book {n}");
        let mut texts = Vec::new();
        for (index, chapter) in theirs.iter().enumerate() {
            let ours = shelf.chapter(id, index).unwrap();
            assert!(chapter["text"] == *ours.text && chapter["title"] == *ours.title, "book {n}, chapter {index}");
            assert!(chapter["anchors"] == serde_json::to_value(&ours.anchors).unwrap(), "book {n}, chapter {index}");
            let images = chapter["images"].as_array().unwrap();
            assert_eq!(images.len(), ours.images.len(), "book {n}, chapter {index}");
            for (image, stored) in images.iter().zip(&ours.images) {
                use base64::Engine;
                let bytes = fs::read(shelf.image_path(id, &stored.file)).unwrap();
                assert!(image["offset"] == stored.offset && image["data"] == base64::engine::general_purpose::STANDARD.encode(bytes));
                pictures += 1;
            }
            letters += ours.text.chars().count();
            texts.push(ours.text);
        }
        chapters += texts.len();
        let revision = books::text_revision(texts.iter().map(String::as_str));
        assert_eq!(revision, entry.text_revision, "book {n}");
        let facts = shelf.file(id).unwrap();
        println!("book {n}: {} chapters, {} bytes, added at {}, file kept: {}, own file: {}", texts.len(), entry.size, entry.added_at, facts.kept.is_some(), facts.original.is_some());
        if let Some(kept) = facts.kept {
            assert_eq!(books::digest(&fs::read(kept).unwrap()), id);
        }
        // The place fits the text, to the letter.
        if let Some(place) = reading["progress"].get(id) {
            let ours = shelf.progress(id).unwrap_or_else(|| panic!("the place of book {n} does not fit"));
            assert!(place["chapter"] == ours.chapter && place["offset"] == ours.offset && place["updated_at"] == ours.updated_at, "book {n}");
            assert!(place["device"] == *ours.device && place["text_revision"] == *revision);
            assert!((place["percent"].as_f64().unwrap() - f64::from(ours.percent)).abs() < 1e-6);
        }
    }
    println!("{chapters} chapters, {letters} letters, {pictures} pictures");

    // Everything about reading, record by record.
    let map = |value: &Value| value.as_object().cloned().unwrap_or_default();
    assert_eq!(sent.progress.len(), map(&reading["progress"]).len());
    for record in &sent.progress {
        let theirs = &reading["progress"][&record.book_id];
        assert!(theirs["chapter"] == record.chapter && theirs["offset"] == record.offset && theirs["updated_at"] == record.updated_at);
        let listed: BTreeSet<(usize, usize)> = serde_json::from_value(theirs["bookmarks"].clone()).unwrap();
        assert!(listed.iter().all(|place| record.bookmarks.contains(place)));
    }
    let (mut totals, mut seconds) = (0, 0.);
    for (id, value) in map(&reading["reading_seconds"]) {
        let ours = sent.statistics[&id][before];
        let peer = &reading["peer_statistics"][&id][before];
        assert_eq!(ours.seconds, value.as_f64().unwrap().max(peer["seconds"].as_f64().unwrap_or(0.)));
        assert_eq!(ours.words as u64, reading["reading_words"][&id].as_u64().unwrap_or(0).max(peer["words"].as_u64().unwrap_or(0)));
        (totals, seconds) = (totals + 1, seconds + ours.seconds);
    }
    for (id, devices) in map(&reading["peer_statistics"]) {
        for (device, value) in map(&devices).iter().filter(|(device, _)| *device != before) {
            let ours = sent.statistics[&id][device];
            assert!(value["seconds"] == ours.seconds && value["words"] == ours.words);
            (totals, seconds) = (totals + 1, seconds + ours.seconds);
        }
    }
    assert_eq!(sent.statistics.values().map(BTreeMap::len).sum::<usize>(), totals);
    let hours = |value: &Value| map(value).values().flat_map(|d| map(d).into_iter().map(|(_, h)| map(&h).len())).sum::<usize>();
    let ours: usize = sent.history.values().flat_map(BTreeMap::values).map(BTreeMap::len).sum();
    assert_eq!(ours, hours(&reading["reading_history"]));
    println!("{} places, {totals} totals with {:.1} hours, {ours} dated hours", sent.progress.len(), seconds / 3600.);
    assert_eq!(serde_json::to_value(shelf.moon_links()).unwrap().as_object().unwrap().len(), map(&reading["moon_links"]).len());
    for (id, name) in map(&state["dropbox_names"]) {
        assert_eq!(shelf.dropbox_name(&id).as_deref(), name.as_str());
    }
    for (id, edits) in map(&state["edits"]) {
        let theirs: Edits = serde_json::from_value(edits).unwrap();
        let ours = shelf.book(&id).map(|entry| &entry.edits).ok().or(shelf.foreign_edits(&id));
        assert!(ours == Some(&theirs) || (ours.is_none() && theirs.updated_at == 0));
    }
    assert_eq!(shelf.dirty(), reading["dirty"].as_bool().unwrap());
    assert!(state["last_book"].as_str().is_none_or(|id| shelf.last_book() == Some(id) || shelf.book(id).is_err()));
    println!("all the same");
}
