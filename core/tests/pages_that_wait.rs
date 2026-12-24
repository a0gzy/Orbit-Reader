//! A page that is turned while nobody knows whether somebody has read on elsewhere: it is on the
//! disk at once, but it wins over nobody before the others were asked. This device is a computer
//! whose window stands open for days; the other one is a phone of the versions 0.4 to 0.6, with the
//! exchange as they have it.
use orbit_core::{
    books,
    cloud::sync,
    dropbox::{Config, Dropbox, SnapshotWrite},
    shelf::{later, Shelf},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

#[path = "../examples/mock_dropbox.rs"]
mod mock;

struct World {
    root: PathBuf,
    server: mock::Shared,
    client: Dropbox,
    here: Mutex<Shelf>,
    phone: Mutex<Shelf>,
    id: String,
}

fn shelf(dir: &Path, device: &str) -> Shelf {
    let mut shelf = Shelf::open(dir, device).unwrap();
    let id = shelf.add("golden.epub", &books::golden::epub()).unwrap().id;
    shelf.opened(&id).unwrap();
    shelf
}

impl World {
    /// Both devices have read up to (1, 2) and know it.
    fn new(name: &str) -> Self {
        let root = PathBuf::from(format!("target/test-fixtures/waits-{name}-{:x}", rand::random::<u64>()));
        fs::create_dir_all(root.join("there/Apps/Books")).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let test_server = Some(format!("http://{}", listener.local_addr().unwrap()));
        let config = Config { app_key: "mock".into(), enabled: true, test_server, ..Config::default() };
        let (there, server) = (root.join("there"), mock::Shared::default());
        let state = server.clone();
        std::thread::spawn(move || mock::serve(there, listener, state));
        let client = Dropbox::connect(&config, "refresh").unwrap();
        let (here, phone) = (Mutex::new(shelf(&root.join("here"), "desktop")), Mutex::new(shelf(&root.join("phone"), "android")));
        let id = here.lock().unwrap().books()[0].id.clone();
        let world = Self { root, server, client, here, phone, id };
        world.turn((0, 0), (1, 2));
        assert!(world.exchange());
        world.phone_round();
        assert_eq!(world.place(&world.phone), (1, 2));
        later(60);
        world
    }

    fn here(&self) -> MutexGuard<'_, Shelf> {
        self.here.lock().unwrap()
    }

    /// As the window of the computer writes every page: nobody was asked after it.
    fn turn(&self, from: (usize, usize), to: (usize, usize)) {
        assert!(self.here().move_position(&self.id, from, to, false).unwrap().is_some());
    }

    fn exchange(&self) -> bool {
        sync(&self.here, &self.client, Some(&self.id), false).complete
    }

    /// A round as the phones make it that are out there: the pages of this device are none of its affair.
    fn phone_round(&self) {
        let (theirs, revision) = self.client.read_snapshot().unwrap();
        let mut phone = self.phone.lock().unwrap();
        theirs.into_iter().for_each(|theirs| drop(phone.merge(theirs).unwrap()));
        assert!(matches!(self.client.try_write_snapshot(&phone.snapshot(), revision), Ok(SnapshotWrite::Saved)));
    }

    fn place(&self, shelf: &Mutex<Shelf>) -> (usize, usize) {
        shelf.lock().unwrap().progress(&self.id).map(|place| (place.chapter, place.offset)).unwrap()
    }

    /// Place and time as Dropbox has them.
    fn there(&self) -> ((usize, usize), u64) {
        let place = self.client.read_snapshot().unwrap().0.unwrap().progress.remove(0);
        ((place.chapter, place.offset), place.updated_at)
    }

    fn time(&self) -> u64 {
        self.here().progress(&self.id).unwrap().updated_at
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn the_evening_on_the_phone_is_not_lost_to_one_page_in_the_morning() {
    let world = World::new("evening");
    // He reads on in bed, for an hour. The window stands open all the time and asks nobody.
    later(3600);
    world.phone.lock().unwrap().set_position(&world.id, 2, 9).unwrap();
    world.phone_round();
    let ((place, read_at), before) = (world.there(), world.time());
    assert_eq!(place, (2, 9));
    // In the morning he turns pages here, first without a network.
    later(8 * 3600);
    world.turn((1, 2), (1, 3));
    world.server.lock().trouble = Some("orbit-progress".into());
    assert!(!world.exchange());
    world.turn((1, 3), (1, 4));
    // They are on the disk, a moment later than the page before them, and no later.
    assert_eq!((world.place(&world.here), world.time()), ((1, 4), before + 1));
    world.server.lock().trouble = None;
    assert!(world.exchange());
    assert_eq!((world.place(&world.here), world.there()), ((2, 9), ((2, 9), read_at)));
    // "No, I stay here": that is later than what he has seen, and not later than what he has not.
    world.turn((2, 9), (1, 4));
    later(5);
    world.phone.lock().unwrap().set_position(&world.id, 3, 1).unwrap();
    world.phone_round();
    assert!(world.exchange());
    assert_eq!(world.place(&world.here), (3, 1));
}

#[test]
fn a_page_that_nobody_has_read_past_counts_when_it_was_read() {
    let world = World::new("counts");
    let began = world.time();
    world.turn((1, 2), (1, 9));
    later(1800);
    world.turn((1, 9), (2, 3));
    let read_at = world.here().unsure_pages()[&world.id];
    assert!(read_at >= began + 1860 && world.time() == began + 1, "{read_at} {began}");
    // The shelf knows when it was read, and so does a file that somebody keeps.
    let (card, kept) = {
        let shelf = world.here();
        (shelf.cards()[0].read_at, shelf.snapshot_to_keep().progress[0].updated_at)
    };
    assert_eq!((card, kept), (read_at, read_at));
    // The program ends before anybody was asked, and the network comes back an hour later.
    *world.here() = Shelf::open(&world.root.join("here"), "desktop").unwrap();
    later(3600);
    assert_eq!((world.time(), world.here().unsure_pages().len()), (began + 1, 1));
    // What the phone has read before that page, and sent only now, was read before it.
    {
        let mut phone = world.phone.lock().unwrap();
        phone.set_position(&world.id, 0, 7).unwrap();
        let mut early = phone.snapshot();
        early.progress[0].updated_at = began;
        early.progress[0].chapter = 1;
        early.progress[0].offset = 1;
        let (_, revision) = world.client.read_snapshot().unwrap();
        assert!(matches!(world.client.try_write_snapshot(&early, revision), Ok(SnapshotWrite::Saved)));
    }
    assert!(world.exchange());
    // One round is enough, and Dropbox never hears of another time than the real one.
    assert_eq!(world.there(), ((2, 3), read_at));
    assert!(world.here().unsure_pages().is_empty() && !world.here().dirty());
    assert_eq!(world.time(), read_at);
}

#[test]
fn in_doubt_he_is_asked() {
    let world = World::new("doubt");
    // On both devices a page is turned before anybody has answered, here further on in the book. The
    // phone was put away at once: its page keeps the early time for ever.
    let before = world.time();
    assert!(world.phone.lock().unwrap().move_position(&world.id, (1, 2), (0, 9), false).unwrap().is_some());
    world.phone_round();
    assert_eq!(world.there(), ((0, 9), before + 1));
    later(60);
    world.turn((1, 2), (2, 5));
    assert!(world.exchange());
    assert_eq!((world.place(&world.here), world.there()), ((0, 9), ((0, 9), before + 1)));
}

#[test]
fn a_page_does_not_count_while_the_phone_reads_another_text() {
    let world = World::new("texts");
    // The phone has a text that an older version has made of the same file, and reads on in it.
    later(600);
    let (_, revision) = world.client.read_snapshot().unwrap();
    let mut theirs = {
        let mut phone = world.phone.lock().unwrap();
        phone.set_position(&world.id, 2, 9).unwrap();
        phone.snapshot()
    };
    theirs.progress[0].text_revision = Some("another".into());
    let read_at = theirs.progress[0].updated_at;
    assert!(matches!(world.client.try_write_snapshot(&theirs, revision), Ok(SnapshotWrite::Saved)));
    later(600);
    world.turn((1, 2), (1, 3));
    assert!(world.exchange());
    assert_eq!((world.place(&world.here), world.here().unsure_pages().len()), ((1, 3), 1));
    // Now the texts are the same, and it is what he has read later than the page that nobody was asked about.
    world.phone_round();
    assert!(world.exchange());
    assert_eq!((world.place(&world.here), world.time()), ((2, 9), read_at));
}

#[test]
fn a_page_turned_during_the_round_waits_for_the_next_one() {
    let world = World::new("during");
    world.turn((1, 2), (1, 5));
    let asked = world.here().unsure_pages();
    later(3);
    world.turn((1, 5), (1, 6));
    // The answer of a question that was asked before this page says nothing about it.
    let before = world.time();
    world.here().count_pages(&asked).unwrap();
    assert_eq!((world.time(), world.here().unsure_pages().len()), (before, 1));
    // Another device has written between the two halves of a round: its reading is asked for too.
    let theirs = {
        let mut phone = world.phone.lock().unwrap();
        later(20);
        phone.set_position(&world.id, 3, 2).unwrap();
        serde_json::to_vec(&phone.snapshot()).unwrap()
    };
    world.server.lock().rivals.push_back(theirs);
    later(20);
    world.turn((1, 6), (1, 7));
    assert!(world.exchange());
    // The page was read later and its time was known when the file changed: the later one wins.
    assert_eq!(world.place(&world.here), (1, 7));
    // Nobody can be asked: without Dropbox a page counts at once.
    world.turn((1, 7), (1, 8));
    let read_at = world.here().unsure_pages()[&world.id];
    world.here().count_all_pages().unwrap();
    assert_eq!((world.time(), world.here().unsure_pages().len()), (read_at, 0));
}
