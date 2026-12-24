//! This program and a phone read the same two books and exchange through the stand-in for Dropbox, in any order: pages, answers, failures of
//! the network and of the disk, ends of the program, books that go and come and get another text. What must hold is told at `World::round`
//! and `World::check`: **no page of this computer takes the place of chapters that were read on the phone before somebody here has seen
//! them, and Dropbox never hears of another time than that at which a page was read.**
//!
//! The phone does what `ReaderController.kt` does, with the exchange as the versions 0.4 to 0.6 have it: `Phone::round`.
use super::{
    desk::{self, Desk, News, import},
    fresh::Fresh,
    keeper,
    ledger::Device,
    shelf::State,
    store::Loaded,
};
use crate::{book::Place, cloud::mock, model::clock::Moment};
use orbit_core::{
    books::{golden, text_revision},
    cloud::sync,
    dropbox::{Config, Dropbox, SnapshotWrite},
    progress::{Progress, decode_snapshot},
    shelf::{Shelf, later},
    statistics::Counters,
};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

const EVENING: Moment = Moment { date: 20261222, seconds: 20 * 3600 };
const FILES: [&str; 2] = ["golden.epub", "golden.fb2"];

type At = (usize, usize);

fn bytes(book: usize) -> Vec<u8> {
    if book == 0 { golden::epub() } else { golden::fb2() }
}

/// A folder that is gone when the test is over.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("orbit-exchange-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("there/Apps/Books")).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            crate::samples::clear(&self.0);
        }
    }
}

/// The folder as it lies there in this moment. The program is still writing: a file beside the one it will replace may be gone already.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for file in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(file.file_name());
        if file.path().is_dir() {
            copy(&file.path(), &target);
        } else if let Err(error) = fs::copy(file.path(), target) {
            assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{}", file.path().display());
        }
    }
}

/// Always the same numbers for one seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, most: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % most
    }

    fn coin(&mut self) -> bool {
        self.roll(2) == 0
    }
}

fn pair(place: Place) -> At {
    (place.chapter, place.offset)
}

fn at(record: &Progress) -> At {
    (record.chapter, record.offset)
}

/// A book in the reader of the phone, as in `ReaderController.kt`.
struct Reading {
    id: String,
    here: At,
    kept: At,
    unsure: bool,
    offered: Option<At>,
}

struct Phone {
    shelf: Mutex<Shelf>,
    books: Vec<Reading>,
    asking: bool,
}

impl Phone {
    fn new(folder: &Path) -> Self {
        let mut shelf = Shelf::open(folder, "android").unwrap();
        let mut book = |n: usize| {
            let id = shelf.add(FILES[n], &bytes(n)).unwrap().id;
            shelf.opened(&id).unwrap();
            Reading { id, here: (0, 0), kept: (0, 0), unsure: false, offered: None }
        };
        let books = vec![book(0), book(1)];
        Self { shelf: Mutex::new(shelf), books, asking: false }
    }

    fn saved(&self, book: usize) -> At {
        keeper::with(&self.shelf, |shelf| shelf.opened(&self.books[book].id).map(|place| at(&place)).unwrap())
    }

    fn save(&mut self, book: usize) {
        let asking = self.asking;
        let reading = &mut self.books[book];
        let from = std::mem::replace(&mut reading.kept, reading.here);
        if from != reading.here {
            reading.unsure = asking;
        }
        let written = keeper::with(&self.shelf, |shelf| shelf.move_position(&reading.id, from, reading.here, !asking).unwrap());
        if written.is_none() {
            self.heed(book);
        }
    }

    /// Another place than this reader's is on the disk: it was read elsewhere, and he is asked.
    fn heed(&mut self, book: usize) {
        let saved = self.saved(book);
        let reading = &mut self.books[book];
        if saved != reading.kept {
            (reading.kept, reading.unsure) = (saved, false);
            reading.offered = (saved != reading.here).then_some(saved);
        }
    }

    fn turn(&mut self, book: usize, to: At) {
        // The question of the phone is a dialog: no page is turned behind it.
        if self.books[book].offered.is_none() {
            self.books[book].here = to;
            self.save(book);
        }
    }

    fn answer(&mut self, book: usize, go: bool) {
        let Some(there) = self.books[book].offered.take() else { return };
        if go {
            self.books[book].here = there;
        }
        self.save(book);
    }

    /// A round as the phones make it that are out there, without Moon+ Reader: they merge and write, and pages that wait for an answer are
    /// counted by the reader afterwards, also when nobody has answered.
    fn round(&mut self, client: &Dropbox) -> bool {
        let complete = self.exchange(client);
        (0..self.books.len()).for_each(|book| self.heed(book));
        self.asking = false;
        for reading in &mut self.books {
            if std::mem::take(&mut reading.unsure) {
                keeper::with(&self.shelf, |shelf| shelf.confirm_position(&reading.id, reading.kept).unwrap());
            }
        }
        complete
    }

    fn exchange(&self, client: &Dropbox) -> bool {
        let Ok((theirs, revision)) = client.read_snapshot() else { return false };
        let mine = self.merged(theirs);
        let saved = matches!(client.try_write_snapshot(&mine, revision), Ok(SnapshotWrite::Saved));
        if saved {
            keeper::with(&self.shelf, |shelf| shelf.published(&mine).unwrap());
        }
        saved
    }

    fn merged(&self, theirs: Option<orbit_core::Snapshot>) -> orbit_core::Snapshot {
        keeper::with(&self.shelf, |shelf| {
            theirs.into_iter().for_each(|theirs| drop(shelf.merge(theirs).unwrap()));
            shelf.snapshot()
        })
    }
}

/// A page that somebody was on at this computer.
#[derive(Clone, Debug, PartialEq)]
struct Page {
    book: usize,
    place: At,
    read_at: u64,
    /// Nobody could be asked then: it wins by the clock alone.
    alone: bool,
}

struct World {
    folder: Folder,
    server: mock::Shared,
    client: Dropbox,
    desk: Desk,
    library: PathBuf,
    phone: Phone,
    ids: Vec<String>,
    /// Places that somebody at this computer has seen, by book: only these may be written over.
    seen: Vec<BTreeSet<At>>,
    pages: Vec<Page>,
    /// The latest page of this computer that Dropbox has had, by book.
    told: [u64; 2],
    /// Signed in to Dropbox.
    signed: bool,
    /// The first book had another text here at the beginning. As long as that is so no place can go from one device to the other, and each
    /// writes its own over the other one in Dropbox.
    older: bool,
    /// Something stands in the way of the file with the places.
    held: bool,
    /// Seconds that were read here and there.
    read: (f64, f64),
    ends: usize,
    /// The book that the last round tells the window to go on with.
    newer: Option<usize>,
}

impl World {
    fn new(name: &str) -> Self {
        Self::with(name, |_| ())
    }

    /// `before`: what is done to the library of this computer before the program opens it.
    fn with(name: &str, before: impl FnOnce(&Path)) -> Self {
        let folder = Folder::new(name);
        let (server, listener) = (mock::Shared::default(), std::net::TcpListener::bind("127.0.0.1:0").unwrap());
        let config =
            Config { app_key: "mock".into(), test_server: Some(format!("http://{}", listener.local_addr().unwrap())), ..Config::default() };
        let (root, state) = (folder.0.join("there"), server.clone());
        std::thread::spawn(move || mock::serve(root, listener, state));
        let client = Dropbox::connect(&config, "refresh").unwrap();
        let library = folder.0.join("here");
        let mut shelf = Shelf::open(&library, "desktop").unwrap();
        let ids = (0..2).map(|book| shelf.add(FILES[book], &bytes(book)).unwrap().id).collect();
        drop(shelf);
        before(&library);
        let desk = Desk::new(Loaded::open(&library).unwrap(), EVENING);
        let phone = Phone::new(&folder.0.join("phone"));
        let seen = vec![BTreeSet::from([(0, 0)]); 2];
        let mut world = Self {
            folder,
            server,
            client,
            desk,
            library,
            phone,
            ids,
            seen,
            pages: Vec::new(),
            told: [0; 2],
            signed: true,
            older: false,
            held: false,
            read: (0., 0.),
            ends: 0,
            newer: None,
        };
        world.arrive();
        world
    }

    /// The window opens.
    fn arrive(&mut self) {
        self.desk.others(self.signed);
        self.desk.opened(self.index(0));
        self.desk.present(true);
    }

    /// Its index in the window; somewhere behind the others when the window knows nothing of it, because it was deleted.
    fn index(&self, book: usize) -> usize {
        self.desk.shelf().books.iter().position(|known| known.id == self.ids[book]).unwrap_or(usize::MAX)
    }

    fn here(&self, book: usize) -> At {
        self.desk.shelf().books.get(self.index(book)).map_or((0, 0), |book| pair(book.place))
    }

    fn is_here(&self, book: usize) -> bool {
        self.desk.shelf().books.get(self.index(book)).is_some_and(|book| book.here())
    }

    fn left(&self, book: usize) -> Option<At> {
        self.desk.left(self.index(book)).map(pair)
    }

    fn asked(&self, book: usize) -> Option<At> {
        self.desk.elsewhere(self.index(book)).map(|there| pair(there.place))
    }

    fn go(&mut self, book: usize, to: At) {
        self.desk.go(self.index(book), to.into());
        let here = self.here(book);
        self.seen[book].insert(here);
    }

    /// What the disk of this computer says; what the shelf has in its memory, when it cannot be written.
    fn disk(&self, book: usize) -> Option<Progress> {
        self.desk.keeper().flusher().read(|shelf, _| shelf.last_record(&self.ids[book]).cloned())
    }

    /// What Dropbox has.
    fn there(&self, book: usize) -> Option<Progress> {
        let file = fs::read(self.folder.0.join("there/Apps/Books/orbit-progress-v1.json")).ok()?;
        decode_snapshot(&file).unwrap().progress.into_iter().find(|place| place.book_id == self.ids[book])
    }

    fn refresh(&mut self) -> News {
        loop {
            let library = &self.library;
            let fresh = self.desk.keeper().flusher().read(|shelf, written| Fresh::of(library, shelf, written));
            if let Some(news) = self.desk.refresh(fresh) {
                return news;
            }
        }
    }

    /// Brings the changes of the window to the disk. A place that goes away by that must have been seen here.
    fn flush(&mut self) {
        let shelf = self.desk.keeper().shelf();
        let of = |id: &String| keeper::with(&shelf, |shelf| shelf.last_record(id).map(at));
        let before: Vec<Option<At>> = self.ids.iter().map(of).collect();
        self.desk.keeper().flush();
        for (book, before) in before.into_iter().enumerate() {
            let after = of(&self.ids[book]);
            if let Some(before) = before.filter(|before| Some(*before) != after) {
                assert!(
                    self.seen[book].contains(&before),
                    "book {book}: {before:?} is written over with {after:?}, and nobody has seen it"
                );
            }
        }
        let pages = keeper::with(&shelf, |shelf| {
            let own = shelf.device().to_owned();
            let kept = shelf.snapshot_to_keep().progress.into_iter().filter(move |place| place.device == own && place.updated_at > 0);
            kept.map(|place| (place.book_id.clone(), at(&place), place.updated_at)).collect::<Vec<_>>()
        });
        for (id, place, read_at) in pages {
            let book = self.ids.iter().position(|known| *known == id).unwrap();
            if !self.pages.iter().any(|page| (page.book, page.place, page.read_at) == (book, place, read_at)) {
                self.pages.push(Page { book, place, read_at, alone: !self.signed });
            }
        }
    }

    fn round(&mut self) -> bool {
        if !self.signed {
            return false;
        }
        self.flush();
        let own = keeper::with(&self.desk.keeper().shelf(), |shelf| shelf.device().to_owned());
        let records = |world: &Self| (0..2).map(|book| (world.there(book), world.disk(book), world.here(book))).collect::<Vec<_>>();
        let before = records(self);
        let (rival, current) = (!self.server.lock().rivals.is_empty(), self.ids[self.current()].clone());
        let complete = sync(&self.desk.keeper().shelf(), &self.client, Some(&current), false).complete;
        let after: Vec<_> = (0..2).map(|book| self.there(book)).collect();
        for (book, ((old, ..), new)) in before.iter().zip(&after).enumerate() {
            // A book that was only opened was not read, and a page in another text than that of the phone waits until both have the same.
            let (told, same) = (new.as_ref() != old.as_ref(), !(self.older && book == 0));
            let Some(new) = new.as_ref().filter(|new| told && same && new.device == own && new.updated_at > 0) else { continue };
            // What Dropbox hears from here was read here, and then.
            let page = Page { book, place: at(new), read_at: new.updated_at, alone: false };
            let is_known = self.pages.iter().any(|known| (known.book, known.place, known.read_at) == (book, page.place, page.read_at));
            assert!(is_known, "nobody has read {page:?}: {:?}", self.pages);
            // And whatever it takes the place of was seen here, however long ago it was read there.
            if let Some(old) = old.as_ref().filter(|old| old.device != own && at(old) != page.place) {
                // Without Dropbox a page wins by the clock, and what is turned after it goes on from there.
                let later = |known: &&Page| known.book == book && known.alone && known.read_at >= old.updated_at;
                // Read before a page of this computer that everybody could know of, or in the same second: the phone gives way itself, or would
                // have if its clock were finer.
                let earlier = self.told[book] >= old.updated_at;
                let fair = self.seen[book].contains(&at(old)) || earlier || self.pages.iter().any(|known| later(&known));
                assert!(fair, "book {book}: the phone has read up to {:?}, and {page:?} takes its place without a word", at(old));
            }
            self.told[book] = page.read_at;
        }
        let news = self.refresh();
        // The book to go on with is another one than the present, and came with this round.
        self.newer = news.newer.and_then(|newer| (0..2).find(|&book| self.index(book) == newer));
        assert!(self.newer.is_none_or(|book| book != self.current() && news.goes.iter().any(|(goes, _)| *goes == self.index(book))));
        for (book, there) in &news.places {
            // Nobody else reads here.
            assert_eq!(there.from, Device::Android, "{book}");
        }
        for (book, (_, disk, was)) in before.into_iter().enumerate() {
            let moved = news.goes.iter().any(|(moved, _)| *moved == self.index(book));
            // Before somebody's eyes nothing moves by itself.
            assert!(moved || self.here(book) == was, "book {book}: the page went away");
            // A page of this computer that gives way can be found again, unless it is the same one.
            let lost = disk.filter(|disk| disk.device == own && at(disk) != (0, 0)).map(|disk| at(&disk));
            if let (Some(lost), Some(now)) = (lost, self.disk(book).map(|disk| at(&disk)))
                && lost != now
                && self.is_here(book)
            {
                let leads = self.left(book) == Some(lost) || self.left(book).is_some() && self.desk.has_jumped(self.index(book));
                let way = self.asked(book).is_some() || leads || self.here(book) == lost || self.here(book) == now;
                assert!(way, "book {book}: no way back to {lost:?}");
                assert!(!moved || self.left(book).is_some() || was == (0, 0) || was == now, "book {book}: no way back to {was:?}");
            }
            if self.asked(book).is_none() {
                let here = self.here(book);
                self.seen[book].insert(here);
            }
        }
        if rival {
            self.server.lock().rivals.clear();
        }
        complete
    }

    fn answer(&mut self, book: usize, go: bool) {
        let Some(there) = self.asked(book) else { return };
        let (was, way) = (self.here(book), self.looked_up_from(book));
        assert!(self.desk.answer(self.index(book), go) && self.asked(book).is_none());
        self.seen[book].insert(there);
        assert_eq!(self.here(book), if go { there } else { was });
        assert_eq!(self.left(book), if go { Some(was) } else { way });
    }

    /// The page somebody has left himself, to look something up.
    fn looked_up_from(&self, book: usize) -> Option<(usize, usize)> {
        self.left(book).filter(|_| self.desk.has_jumped(self.index(book)))
    }

    /// The program ends and starts again: as somebody closes it, or in the middle of everything, when only the disk is left.
    fn restart(&mut self, killed: bool) {
        self.hold(false);
        // The page of this computer: where he is, or where he was reading before he went to look something up.
        let before: Vec<_> = (0..2).map(|book| (self.asked(book), self.looked_up_from(book).unwrap_or(self.here(book)))).collect();
        if killed {
            // What was not written yet is lost, nothing else.
            self.ends += 1;
            let library = self.folder.0.join(format!("here-{}", self.ends));
            copy(&self.library, &library);
            self.library = library;
        } else {
            self.flush();
            self.desk.flush();
        }
        self.desk = Desk::new(Loaded::open(&self.library).unwrap(), EVENING);
        for (book, (asked, page)) in before.into_iter().enumerate() {
            let disk = keeper::with(&self.desk.keeper().shelf(), |shelf| shelf.progress(&self.ids[book]).map(at));
            if self.is_here(book) {
                // A page that was read here later than the place it is asked about: the window begins there, and asks again.
                let waits = self.asked(book).is_some();
                let begins = if waits && !killed {
                    page
                } else if waits {
                    self.here(book)
                } else {
                    disk.unwrap_or_default()
                };
                assert_eq!(self.here(book), begins);
                if !killed && !waits && asked.is_some_and(|there| there != page) {
                    // The question was open: the book is there now, and the page of this computer is one press away.
                    assert_eq!(self.left(book), Some(page));
                }
            }
            let here = self.here(book);
            self.seen[book].insert(here);
        }
        if killed {
            let own = self.desk.report(orbit_core::history::Span::All, 0, None, EVENING);
            let own = own.devices.iter().filter(|share| share.device == Device::Computer).map(|share| share.read.seconds).sum();
            assert!(own <= self.read.0 + 0.01, "hours out of nothing: {own} of {}", self.read.0);
            self.read.0 = own;
        }
        self.arrive();
    }

    /// The disk cannot be written for a while: something stands in the way of the file.
    fn hold(&mut self, held: bool) {
        let (file, aside) = (self.library.join("reading.json"), self.library.join("reading.aside"));
        if held && !self.held {
            self.flush();
            fs::rename(&file, &aside).unwrap();
            fs::create_dir_all(file.join("x")).unwrap();
        } else if !held && self.held {
            fs::remove_dir_all(&file).and_then(|()| fs::rename(&aside, &file)).unwrap();
            // The keeper tries again by itself; nobody waits for that here.
            self.desk.keeper().flush();
            keeper::with(&self.desk.keeper().shelf(), |shelf| shelf.keep()).unwrap();
        }
        self.held = held;
    }

    /// The same as `Model::renew`.
    fn read_anew(&mut self, book: usize) {
        if !self.is_here(book) || self.held {
            return;
        }
        self.flush();
        let (shelf, id, way) = (self.desk.keeper().shelf(), self.ids[book].clone(), self.left(book).or(self.asked(book)));
        keeper::with(&shelf, |shelf| shelf.read_anew(&id)).unwrap();
        self.desk.renew(desk::arrived(&shelf, &self.library, &id).unwrap()).unwrap();
        let here = self.here(book);
        // With the same text an open question stays open.
        let is_kept = way.is_none() || self.left(book).or(self.asked(book)).is_some() || here == (0, 0) || way == Some(here);
        assert!(is_kept, "the way back went with the old text");
        self.seen[book].insert(here);
        self.pages_moved(book);
    }

    /// Another text has other places: what was read there keeps its time.
    fn pages_moved(&mut self, book: usize) {
        let read = self.desk.keeper().flusher().read(|shelf, _| shelf.snapshot_to_keep().progress.into_iter().collect::<Vec<_>>());
        for place in read.iter().filter(|place| place.book_id == self.ids[book] && place.updated_at > 0) {
            self.pages.push(Page { book, place: at(place), read_at: place.updated_at, alone: !self.signed });
        }
    }

    /// Off the shelf, or away with its file, and back at once or after a while.
    fn come_or_go(&mut self, book: usize, deleted: bool) -> String {
        let (index, file) = (self.index(book), self.folder.0.join(FILES[book]));
        self.flush();
        if !self.is_here(book) {
            fs::write(&file, bytes(book)).unwrap();
            let found = import(&self.desk.keeper().shelf(), &self.library, &file).unwrap();
            let added = self.desk.add(found, None);
            assert!(index == usize::MAX || added == index, "{added} instead of {index}");
            let here = self.here(book);
            self.seen[book].insert(here);
            return format!("book {book} comes back at {here:?}");
        }
        if self.held {
            return "nothing".into();
        }
        // Nobody will answer the question about it any more: what was read here after that place is its place now.
        let last = self.desk.is_ahead(index).then(|| (self.asked(book), self.here(book)));
        if deleted {
            self.desk.keep_page(index);
            self.desk.keeper().flush();
            keeper::with(&self.desk.keeper().shelf(), |shelf| shelf.delete(&self.ids[book], false)).unwrap();
            assert!(self.desk.gone(index));
        } else {
            assert!(self.desk.take_off(index));
            self.desk.keeper().flush();
        }
        if let Some((there, here)) = last {
            self.seen[book].extend(there);
            assert_eq!(self.disk(book).map(|disk| at(&disk)), Some(here));
        }
        format!("book {book} goes, deleted {deleted}")
    }

    /// The book somebody has before his eyes here.
    fn current(&self) -> usize {
        let current = self.desk.shelf().open_book().map(|book| book.id.clone());
        self.ids.iter().position(|id| Some(id) == current.as_ref()).unwrap_or(0)
    }

    fn step(&mut self, dice: &mut Dice) -> String {
        // The time of a page is that of its writing, some seconds later at most: the clock goes on when nothing waits.
        if dice.coin() {
            self.flush();
            later(dice.roll(180));
        }
        let lengths = |world: &Self, book: usize| -> Vec<usize> {
            let phone = &world.phone.shelf;
            keeper::with(phone, |shelf| shelf.book(&world.ids[book]).unwrap().chapters.iter().map(|chapter| chapter.length).collect())
        };
        let place = |world: &Self, book: usize, dice: &mut Dice| {
            let lengths = lengths(world, book);
            let chapter = dice.roll(lengths.len() as u64) as usize;
            (chapter, dice.roll(40).min(lengths[chapter] as u64) as usize)
        };
        let (book, other) = (self.current(), dice.roll(2) as usize);
        match dice.roll(120) {
            0..28 => {
                let to = place(self, book, dice);
                self.go(book, to);
                format!("page here {book} {:?}", self.here(book))
            }
            28..48 => {
                let to = place(self, other, dice);
                self.phone.turn(other, to);
                format!("page there {other} {to:?}")
            }
            48..61 => format!("round here {}", self.round()),
            61..73 => format!("round there {}", self.phone.round(&self.client)),
            73..79 => {
                let go = dice.coin();
                self.answer(book, go);
                format!("answer here {book} {go}")
            }
            79..85 => {
                let go = dice.coin();
                self.phone.answer(other, go);
                format!("answer there {other} {go}")
            }
            85..88 => {
                // Another screen, another program in front, or back: the rounds come and go with that, the rule does not.
                let shown = dice.coin();
                self.desk.present(shown);
                self.phone.asking = dice.coin();
                format!("shown here {shown}")
            }
            88..91 => {
                let opened = self.desk.opened(self.index(other));
                format!("book {other} is opened here {opened}")
            }
            91..94 => {
                // He looks something up.
                let (from, to) = (self.here(book), place(self, book, dice));
                self.go(book, to);
                self.desk.jumped(self.index(book), Some(from.into()));
                format!("jump here {book} from {from:?} to {:?}", self.here(book))
            }
            94..97 => {
                let killed = dice.coin();
                self.restart(killed);
                format!("restart, killed {killed}")
            }
            97..100 => {
                let trouble = dice.coin();
                self.server.lock().trouble = trouble.then(|| "orbit-progress".into());
                format!("no network {trouble}")
            }
            100..102 => {
                self.flush();
                self.signed = dice.coin();
                if !self.signed {
                    // Nobody will answer any more: what waited counts by the clock.
                    let waits = keeper::with(&self.desk.keeper().shelf(), |shelf| shelf.unsure_pages());
                    let waits = |page: &Page| waits.get(&self.ids[page.book]) == Some(&page.read_at);
                    self.pages.iter_mut().filter(|page| waits(page)).for_each(|page| page.alone = true);
                }
                self.desk.others(self.signed);
                format!("signed in {}", self.signed)
            }
            102..104 => {
                let held = dice.coin();
                self.hold(held);
                format!("the disk is held {held}")
            }
            104..106 => {
                self.read_anew(other);
                format!("book {other} is read anew")
            }
            106..109 => {
                let deleted = dice.coin();
                self.come_or_go(other, deleted)
            }
            109..111 if self.signed && self.server.lock().trouble.is_none() => {
                // The phone writes between the two halves of a round: it was a little quicker.
                self.flush();
                let theirs = self.phone.merged(self.client.read_snapshot().unwrap().0);
                (0..2).for_each(|book| self.phone.heed(book));
                self.server.lock().rivals.push_back(serde_json::to_vec(&theirs).unwrap());
                format!("both at once {}", self.round())
            }
            111..115 => {
                let (mark, on) = (place(self, book, dice), dice.roll(3) > 0);
                self.desk.mark(self.index(book), mark.into(), on, "".into());
                let there = place(self, other, dice);
                let lengths = lengths(self, other);
                let there = (there.0, there.1.min(9).min(lengths[there.0]));
                keeper::with(&self.phone.shelf, |shelf| shelf.toggle_bookmark(&self.ids[other], there.0, there.1).unwrap());
                format!("bookmark {there:?} {on}")
            }
            _ => {
                let seconds = 10. + dice.roll(400) as f64;
                if self.desk.count(self.index(book), seconds, seconds as usize * 3, EVENING) {
                    self.read.0 += seconds;
                }
                keeper::with(&self.phone.shelf, |shelf| shelf.add_reading(&self.ids[other], seconds, 5, 2026122219).unwrap());
                self.read.1 += seconds;
                format!("{seconds} seconds")
            }
        }
    }

    /// Everybody is asked, everybody has answered, and all exchanges went well. Then:
    /// - both are at the same place, and it is the page that one of the two was on, or one that somebody has said yes to;
    /// - the memory of this window says what its disk says, and no page waits any more;
    /// - both have the same bookmarks and the hours of both, each counted once.
    fn check(&mut self, dice: &mut Dice) {
        self.server.lock().trouble = None;
        self.hold(false);
        // What was read without Dropbox until now was read without it.
        self.flush();
        self.signed = true;
        self.desk.others(true);
        (0..2).filter(|book| !self.is_here(*book)).collect::<Vec<_>>().into_iter().for_each(|book| _ = self.come_or_go(book, false));
        (0..2).for_each(|book| self.read_anew(book));
        for book in 0..2 {
            self.desk.opened(self.index(book));
            self.desk.present(true);
            let mut pages = vec![self.here(book), self.phone.books[book].here];
            pages.extend(self.there(book).map(|there| at(&there)));
            // Two people who both say no go on asking each other; one of them gives in at some time.
            let mut calm = 0;
            for _ in 0..100 {
                later(3);
                assert!(self.round() && self.phone.round(&self.client));
                let asked = self.asked(book).is_some() || self.phone.books[book].offered.is_some();
                calm = if asked { 0 } else { calm + 1 };
                if calm == 3 {
                    break;
                }
                let (go, phone_goes) = (dice.coin(), dice.coin());
                pages.extend(self.asked(book).filter(|_| go));
                pages.extend(self.phone.books[book].offered.filter(|_| phone_goes));
                self.answer(book, go);
                self.phone.answer(book, phone_goes);
                self.flush();
            }
            assert_eq!(calm, 3, "book {book}: still asked");
            let (here, there) = (self.here(book), self.phone.books[book].here);
            assert_eq!((here, Some(here), here), (there, self.disk(book).map(|disk| at(&disk)).or(Some((0, 0))), self.phone.saved(book)));
            assert!(pages.contains(&here), "book {book}: {here:?} is neither of {pages:?}");
            let marks = |shelf: &Shelf| shelf.last_record(&self.ids[book]).map(|record| record.bookmarks.clone()).unwrap_or_default();
            let own: Vec<_> = self.desk.shelf().books[self.index(book)].marks.iter().map(|mark| pair(mark.place)).collect();
            assert_eq!(
                (&own, &own),
                (&keeper::with(&self.phone.shelf, |s| marks(s)), &keeper::with(&self.desk.keeper().shelf(), |s| marks(s)))
            );
        }
        assert!(keeper::with(&self.desk.keeper().shelf(), |shelf| shelf.unsure_pages()).is_empty(), "a page still waits");
        let all = self.desk.report(orbit_core::history::Span::All, 0, None, EVENING);
        assert!((all.total.seconds - self.read.0 - self.read.1).abs() < 0.2, "{} of {:?}", all.total.seconds, self.read);
        assert_eq!(all.bars.iter().map(|bar| bar.read.seconds).sum::<f64>().round(), all.total.seconds.round());
        let mut sum = Counters::default();
        for id in &self.ids {
            keeper::with(&self.phone.shelf, |shelf| shelf.statistics(id)).into_values().for_each(|read| sum.add(read));
        }
        assert!((sum.seconds - all.total.seconds).abs() < 0.2);
    }
}

/// The first book as an older version of the program has read it: other words at the beginning of every chapter, and other places by that.
fn older_text(library: &Path) {
    let read = |file: &Path| -> serde_json::Value { serde_json::from_slice(&fs::read(file).unwrap()).unwrap() };
    for folder in fs::read_dir(library.join("books")).unwrap().flatten() {
        let mut entry = read(&folder.path().join("book.json"));
        if entry["format"] != "EPUB" {
            continue;
        }
        let mut texts = Vec::new();
        for n in 0..entry["chapters"].as_array().unwrap().len() {
            let file = folder.path().join(format!("c{n}.json"));
            let mut chapter = read(&file);
            let text = format!("* {}", chapter["text"].as_str().unwrap());
            entry["chapters"][n]["length"] = text.chars().count().into();
            chapter["text"] = text.clone().into();
            fs::write(file, chapter.to_string()).unwrap();
            texts.push(text);
        }
        entry["parser"] = 0.into();
        entry["text_revision"] = text_revision(texts.iter().map(String::as_str)).into();
        fs::write(folder.path().join("book.json"), entry.to_string()).unwrap();
    }
}

/// `ORBIT_SEEDS=2000 cargo test --release -- in_any_order` for a long run.
#[test]
fn places_marks_and_hours_agree_in_any_order() {
    let seeds: u64 = std::env::var("ORBIT_SEEDS").ok().and_then(|seeds| seeds.parse().ok()).unwrap_or(24);
    let first: u64 = std::env::var("ORBIT_SEED").ok().and_then(|seed| seed.parse().ok()).unwrap_or(0);
    for seed in first..first + seeds {
        let steps = std::cell::RefCell::new(Vec::new());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) + 1);
            // Every fourth library is one of an older version.
            let older = seed % 4 == 3;
            let mut world = World::with(&format!("any-{seed}"), |library| {
                if older {
                    older_text(library)
                }
            });
            world.older = older;
            for _ in 0..16 + dice.roll(60) {
                let step = world.step(&mut dice);
                let here: Vec<At> = (0..2).map(|book| world.here(book)).collect();
                let there: Vec<At> = world.phone.books.iter().map(|book| book.here).collect();
                steps.borrow_mut().push(format!("{step} -> here {here:?} there {there:?}"));
            }
            world.check(&mut dice);
        }));
        if let Err(error) = result {
            eprintln!("seed {seed}:\n  {}", steps.borrow().join("\n  "));
            std::panic::resume_unwind(error);
        }
    }
}

/// His evening: the window stands open with the page, he reads on in bed, in the morning he turns a page.
#[test]
fn a_page_gives_way_until_the_others_were_asked_after_it() {
    let mut world = World::new("evening");
    world.go(0, (1, 5));
    assert!(world.round() && world.phone.round(&world.client));
    // The phone goes there and reads on, an hour long.
    world.phone.answer(0, true);
    later(3600);
    world.phone.turn(0, (2, 7));
    assert!(world.phone.round(&world.client));
    later(8 * 3600);
    // The network comes later than the hand, and the program ends in between.
    world.server.lock().trouble = Some("orbit-progress".into());
    world.go(0, (1, 9));
    assert!(!world.round() && !world.round());
    world.restart(false);
    world.go(0, (1, 10));
    world.server.lock().trouble = None;
    assert!(world.round());
    let there = world.desk.elsewhere(world.index(0)).expect("nobody is asked");
    assert_eq!((pair(there.place), there.from, world.here(0)), ((2, 7), Device::Android, (1, 10)));
    // More pages while the question is open: the disk keeps the other place.
    world.go(0, (1, 12));
    assert_eq!(world.disk(0).map(|disk| at(&disk)), Some((2, 7)));
    world.answer(0, false);
    // He stays. That is no answer to what he has not seen: the phone has gone on meanwhile.
    later(60);
    world.phone.turn(0, (3, 1));
    assert!(world.phone.round(&world.client));
    later(60);
    assert!(world.round());
    assert_eq!(world.asked(0), Some((3, 1)));
    world.answer(0, false);
    assert!(world.round() && world.phone.round(&world.client));
    assert_eq!(world.phone.books[0].offered, Some((1, 12)));
}

#[test]
fn a_page_that_nobody_has_read_past_is_told_with_its_own_time_at_once() {
    let mut world = World::new("time");
    world.go(0, (1, 5));
    world.flush();
    let read_at = world.pages.last().unwrap().read_at;
    // Another book is opened meanwhile, another program comes to the front: that changes nothing.
    world.desk.opened(world.index(1));
    world.desk.present(false);
    later(600);
    assert!(world.round());
    assert_eq!(world.there(0).map(|there| (at(&there), there.updated_at)), Some(((1, 5), read_at)));
    // Without Dropbox a page counts at once, also one that waited.
    later(60);
    world.go(0, (1, 6));
    world.flush();
    let waits = |world: &World| keeper::with(&world.desk.keeper().shelf(), |shelf| shelf.unsure_pages().len());
    assert_eq!(waits(&world), 1);
    world.desk.others(false);
    world.flush();
    assert_eq!((waits(&world), world.disk(0).unwrap().updated_at), (0, world.pages.last().unwrap().read_at));
}

#[test]
fn a_book_that_nobody_sees_goes_to_the_newer_place_with_a_way_back() {
    let mut world = World::new("unseen");
    world.go(0, (1, 5));
    assert!(world.round() && world.phone.round(&world.client));
    world.phone.answer(0, true);
    later(60);
    world.phone.turn(0, (3, 1));
    assert!(world.phone.round(&world.client));
    world.desk.present(false);
    assert!(world.round());
    assert_eq!((world.here(0), world.left(0), world.asked(0)), ((3, 1), Some((1, 5)), None));
    // After a restart too, until somebody has read some pages there.
    world.restart(false);
    assert_eq!((world.here(0), world.left(0)), ((3, 1), Some((1, 5))));
    (2..12).for_each(|offset| world.go(0, (3, offset)));
    assert_eq!(world.left(0), None);
    world.restart(false);
    assert_eq!(world.left(0), None);
}

#[test]
fn the_page_before_a_jump_is_there_after_a_restart_and_after_another_book() {
    let mut world = World::new("jump");
    let index = world.index(0);
    world.go(0, (2, 7));
    // As the reader tells it: where he is now, and where he was.
    world.go(0, (1, 0));
    world.desk.jumped(index, Some((2, 7).into()));
    world.desk.opened(world.index(1));
    world.go(1, (1, 3));
    assert_eq!(world.left(0), Some((2, 7)));
    world.restart(false);
    assert_eq!((world.here(0), world.left(0), world.left(1)), ((1, 0), Some((2, 7)), None));
    assert!(world.desk.has_jumped(index));
    // Another text of the book: the way back goes with it.
    world.read_anew(0);
    assert_eq!(world.left(0), Some((2, 7)));
    // He is back, or he has settled where he is.
    world.desk.jumped(index, None);
    world.restart(true);
    assert_eq!(world.left(0), Some((2, 7)), "that was not written yet");
    world.desk.jumped(index, None);
    world.restart(false);
    assert_eq!(world.left(0), None);
}

#[test]
fn names_hours_and_books_from_elsewhere_keep_every_index() {
    let mut world = World::new("indices");
    // Another book that is only read on the phone, and names that are changed there.
    let id = world.ids[0].clone();
    let other = keeper::with(&world.phone.shelf, |shelf| {
        let other = shelf.add("golden.txt", &golden::txt()).unwrap().id;
        shelf.add_reading(&other, 600., 1000, 2026122210).unwrap();
        shelf.set_position(&other, 0, 2).unwrap();
        let edits = orbit_core::catalog::Edits { title: Some("Lamp".into()), rating: 4, ..Default::default() };
        shelf.set_edits(&id, edits).unwrap();
        shelf.toggle_bookmark(&id, 1, 3).unwrap();
        other
    });
    assert!(world.phone.round(&world.client));
    // This window changes another field of the same book meanwhile.
    later(2);
    let index = world.index(0);
    world.desk.favorite(index, true);
    assert!(world.round());
    let shelf = world.desk.shelf();
    assert_eq!(shelf.books.len(), 3);
    assert!(shelf.books[index].id == id && shelf.books[2].id == other && shelf.books[2].state == State::Gone);
    assert_eq!(shelf.books[2].title, "golden");
    assert_eq!(shelf.books[index].marks.iter().map(|mark| pair(mark.place)).collect::<Vec<_>>(), [(1, 3)]);
    assert_eq!(world.desk.report(orbit_core::history::Span::All, 0, Some(2), EVENING).minutes, 10);
    // The later change of a book wins as a whole: that is the rule of all devices.
    assert!(shelf.books[index].favorite);
    // The same once more is no news: nothing is drawn anew.
    assert!(world.round());
    assert!(!world.refresh().changed);
    // Its file comes here: the same index, and its hours are there already.
    let file = world.folder.0.join("golden.txt");
    fs::write(&file, golden::txt()).unwrap();
    let book = import(&world.desk.keeper().shelf(), &world.library, &file).unwrap();
    assert_eq!((world.desk.add(book, None), world.desk.shelf().books[2].state), (2, State::Reading));
}

/// He reads on here at a place from the phone, closes the program, and the phone reads on once more. The way back leads to the page he was on last.
#[test]
fn the_way_back_after_a_restart_leads_to_the_page_read_last() {
    let mut world = World::new("way");
    world.go(0, (1, 5));
    assert!(world.round() && world.phone.round(&world.client));
    world.phone.answer(0, true);
    later(600);
    world.phone.turn(0, (2, 1));
    assert!(world.phone.round(&world.client));
    // The library is shown here: the book goes there.
    world.desk.present(false);
    assert!(world.round());
    assert_eq!((world.here(0), world.left(0)), ((2, 1), Some((1, 5))));
    // Three pages here, then the program is closed.
    world.desk.present(true);
    later(600);
    (2..5).for_each(|offset| world.go(0, (2, offset)));
    assert!(world.round() && world.phone.round(&world.client));
    world.restart(false);
    world.phone.answer(0, true);
    later(600);
    world.phone.turn(0, (3, 1));
    assert!(world.phone.round(&world.client));
    world.desk.present(false);
    assert!(world.round());
    assert_eq!((world.here(0), world.left(0)), ((3, 1), Some((2, 4))), "the way back after a restart");
}

/// The same without a network here, and he has read here last of all: this page is nowhere any more.
#[test]
fn the_page_read_last_is_not_lost_after_a_restart() {
    let mut world = World::new("read-last");
    world.go(0, (1, 5));
    assert!(world.round() && world.phone.round(&world.client));
    world.phone.answer(0, true);
    later(600);
    world.phone.turn(0, (2, 1));
    assert!(world.phone.round(&world.client));
    world.desk.present(false);
    assert!(world.round());
    // On the way he reads two pages on the phone, without a network.
    later(600);
    world.phone.turn(0, (2, 3));
    // Then an evening here, the network is away, too.
    world.server.lock().trouble = Some("orbit-progress".into());
    world.desk.present(true);
    later(3600);
    (20..25).for_each(|offset| world.go(0, (2, offset)));
    world.flush();
    let last = world.here(0);
    let archive = |world: &World| {
        world
            .desk
            .keeper()
            .flusher()
            .read(|shelf, _| shelf.snapshot_to_keep().progress.iter().filter(|p| p.book_id == world.ids[0]).map(at).collect::<Vec<_>>())
    };
    assert_eq!((last, archive(&world)), ((2, 24), vec![(2, 24)]));
    world.restart(false);
    world.server.lock().trouble = None;
    assert!(world.phone.round(&world.client));
    // The next morning the program begins with the library.
    world.desk.present(false);
    later(8 * 3600);
    assert!(world.round());
    assert!(
        world.here(0) == last || world.left(0) == Some(last),
        "read last here at {last:?}; now at {:?}, the way back leads to {:?}",
        world.here(0),
        world.left(0)
    );
}

/// One page on the phone, then a whole evening here without a network. The next morning the program begins with the library: he has read here last.
#[test]
fn an_evening_here_is_not_turned_back_to_an_earlier_page_without_a_question() {
    let mut world = World::new("an-evening");
    world.go(0, (1, 5));
    assert!(world.round() && world.phone.round(&world.client));
    world.phone.answer(0, true);
    later(600);
    world.phone.turn(0, (1, 7));
    assert!(world.phone.round(&world.client));
    later(7200);
    world.server.lock().trouble = Some("orbit-progress".into());
    (10..30).for_each(|offset| world.go(0, (2, offset)));
    world.restart(false);
    world.server.lock().trouble = None;
    world.desk.present(false);
    later(8 * 3600);
    assert!(world.round());
    assert_eq!((world.here(0), world.asked(0)), ((2, 29), Some((1, 7))), "the way back: {:?}", world.left(0));
    // He opens the book, and stays: now everybody hears of it.
    world.desk.present(true);
    world.answer(0, false);
    later(5);
    assert!(world.round() && world.phone.round(&world.client));
    assert_eq!(world.phone.books[0].offered, Some((2, 29)));
}

/// The same, but he closes the program without having opened the book: the question is there again the next time.
#[test]
fn a_question_about_an_earlier_page_outlives_the_program() {
    let mut world = World::new("a-question-waits");
    world.go(0, (1, 5));
    assert!(world.round() && world.phone.round(&world.client));
    world.phone.answer(0, true);
    later(600);
    world.phone.turn(0, (1, 7));
    assert!(world.phone.round(&world.client));
    later(7200);
    world.server.lock().trouble = Some("orbit-progress".into());
    (10..30).for_each(|offset| world.go(0, (2, offset)));
    world.desk.present(false);
    world.flush();
    world.desk = Desk::new(Loaded::open(&world.library).unwrap(), EVENING);
    world.desk.others(true);
    world.server.lock().trouble = None;
    assert!(world.round());
    assert_eq!((world.here(0), world.asked(0)), ((2, 29), Some((1, 7))));
    // The end of the program, and the next start without a look into the book.
    world.desk.flush();
    world.desk = Desk::new(Loaded::open(&world.library).unwrap(), EVENING);
    world.desk.others(true);
    assert_eq!((world.here(0), world.asked(0)), ((2, 29), Some((1, 7))));
    // Another book writes the file with these pages anew, and the program ends before the next exchange.
    world.desk.opened(world.index(1));
    world.go(1, (1, 1));
    world.desk.jumped(world.index(1), Some((0, 0).into()));
    world.desk.flush();
    world.desk = Desk::new(Loaded::open(&world.library).unwrap(), EVENING);
    world.desk.others(true);
    assert!(world.round());
    assert_eq!((world.here(0), world.asked(0)), ((2, 29), Some((1, 7))));
}

/// He has begun the next volume on the phone. The window shows the one that was open here: it goes on with the other one, now and at the next
/// start, until something is done here again.
#[test]
fn the_window_goes_on_with_the_book_that_was_read_last() {
    let mut world = World::new("read-last-of-all");
    world.go(0, (1, 5));
    assert!(world.round() && world.phone.round(&world.client));
    world.phone.answer(0, true);
    later(600);
    world.phone.turn(1, (2, 1));
    assert!(world.phone.round(&world.client));
    world.desk.present(false);
    assert!(world.round());
    // The window decides: somebody may be busy with the first book.
    assert_eq!((world.newer, world.current(), world.here(1)), (Some(1), 0, (2, 1)));
    // The end of the program, and the next start.
    let begins_with = |world: &mut World| {
        world.desk.flush();
        world.desk = Desk::new(Loaded::open(&world.library).unwrap(), EVENING);
        world.desk.others(true);
        world.current()
    };
    assert_eq!(begins_with(&mut world), 1);
    // The first book is opened here once more, and no page of it is turned.
    later(600);
    world.desk.opened(world.index(0));
    assert_eq!(begins_with(&mut world), 0);
    // On the phone he reads on in the second one, but a page here is turned after it.
    later(600);
    world.phone.turn(1, (2, 3));
    assert!(world.phone.round(&world.client));
    later(60);
    world.go(0, (1, 9));
    assert!(world.round());
    assert_eq!((world.newer, world.here(1)), (None, (2, 3)));
    assert_eq!(begins_with(&mut world), 0);
    // And what was read last of all is there at once when nobody is busy.
    later(600);
    world.phone.turn(1, (2, 6));
    assert!(world.phone.round(&world.client) && world.round());
    assert_eq!(world.newer, Some(1));
    assert!(world.desk.goes_on_with(world.index(1)));
    assert_eq!(world.current(), 1);
}
