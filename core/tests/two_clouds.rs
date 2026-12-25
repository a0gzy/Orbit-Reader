//! A reader with two clouds: what is read on one device reaches all others, whichever cloud they are in; no page counts before everybody was
//! asked who could have read on; and nothing is lost or counted twice when a cloud is dead, a file is damaged or somebody signs out. First with
//! the stand-ins for both, then some thousand times in random order with clouds that live in the memory.
use orbit_core::{
    books::{self, golden},
    catalog::Edits,
    cloud::{exchange, fetch, send, together, Asked, Remote, Round},
    drive::{self, renewing, Drive},
    dropbox::{self, Dropbox},
    history::{self, History},
    partner::{Contents, File, Heard, Kind, Partner, Reply, Told},
    progress::decode_snapshot,
    shelf::{later, now, Entry, Shelf, SILENT},
    statistics::{ByBook, Counters},
    trouble::{Code, Trouble},
    Progress, Snapshot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

#[path = "../examples/mock_clouds.rs"]
mod clouds;

/// All shelves of a process have one clock, and some of the checks here move it by days: one after the other.
fn alone() -> MutexGuard<'static, ()> {
    static CLOCK: Mutex<()> = Mutex::new(());
    // One that fell is no reason for the others to fall.
    CLOCK.lock().unwrap_or_else(|broken| broken.into_inner())
}

const HOUR: u64 = 3_600;

// ---------------------------------------------------------------- with the stand-ins

struct World {
    root: PathBuf,
    dropbox: clouds::dropbox::Shared,
    drive: clouds::drive::Shared,
    server: Option<String>,
    _alone: MutexGuard<'static, ()>,
}

struct Device {
    dir: PathBuf,
    id: String,
    shelf: Mutex<Shelf>,
    dropbox: Option<Dropbox>,
    drive: Option<Drive>,
    moon: bool,
}

impl World {
    fn new(name: &str) -> Self {
        let alone = alone();
        let root = PathBuf::from(format!("target/test-fixtures/two-clouds-{name}-{:x}", rand::random::<u64>()));
        fs::create_dir_all(root.join("Apps/Books")).unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Some(format!("http://{}", listener.local_addr().unwrap()));
        let (dropbox, drive) = (clouds::dropbox::Shared::default(), clouds::drive::Shared::default());
        let (there, states) = (root.clone(), (dropbox.clone(), drive.clone()));
        std::thread::spawn(move || clouds::serve(there, listener, states.0, states.1));
        Self { root, dropbox, drive, server, _alone: alone }
    }

    fn dropbox(&self) -> Dropbox {
        let config = dropbox::Config { app_key: "mock".into(), enabled: true, test_server: self.server.clone(), ..Default::default() };
        Dropbox::open(&config, "refresh").unwrap()
    }

    fn drive(&self, device: &str) -> Drive {
        let config = drive::Config { client_id: "pc".into(), client_secret: "said".into(), test_server: self.server.clone() };
        Drive::open(&config, renewing(&config, "refresh").unwrap(), device).unwrap()
    }

    /// A device that is signed in to these clouds.
    fn empty(&self, name: &str, clouds: &[Kind]) -> Device {
        let dir = self.root.join(name);
        let shelf = Shelf::open(&dir, if name == "pc" { "desktop" } else { "android" }).unwrap();
        let drive = clouds.contains(&Kind::Drive).then(|| self.drive(shelf.device()));
        let dropbox = clouds.contains(&Kind::Dropbox).then(|| self.dropbox());
        Device { dir, id: books::digest(&golden::epub()), shelf: Mutex::new(shelf), dropbox, drive, moon: false }
    }

    /// The same with the book on its shelf.
    fn device(&self, name: &str, clouds: &[Kind]) -> Device {
        let device = self.empty(name, clouds);
        device.shelf().add("golden.epub", &golden::epub()).unwrap();
        device
    }

    /// From now on this cloud answers nobody, or everybody again.
    fn silence(&self, cloud: Kind, on: bool) {
        match cloud {
            Kind::Dropbox => self.dropbox.lock().trouble = on.then(|| "/Apps".to_owned()),
            Kind::Drive => self.drive.lock().trouble = on.then(|| "/drive/".to_owned()),
        }
    }

    /// Lays a progress file into Drive, as a device with this id left it there.
    fn leaves(&self, device: &str, bytes: &[u8]) {
        let name = format!("orbit-progress-v1.{device}.json");
        self.drive.lock().put(&name, bytes, &[("orbit", "progress"), ("device", device)]);
    }

    fn in_dropbox(&self, name: &str) -> PathBuf {
        self.root.join("Apps/Books").join(name)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Device {
    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        self.shelf.lock().unwrap()
    }

    /// A round while these clouds rest.
    fn round_without(&self, resting: &[Kind]) -> Round {
        let dropbox = self.dropbox.as_ref().filter(|_| !resting.contains(&Kind::Dropbox));
        let drive = self.drive.as_ref().filter(|_| !resting.contains(&Kind::Drive));
        let mut partners: Vec<&dyn Partner> = Vec::new();
        partners.extend(dropbox.map(|dropbox| dropbox as &dyn Partner));
        partners.extend(drive.map(|drive| drive as &dyn Partner));
        exchange(&self.shelf, &Asked { partners: &partners, resting, moon: dropbox.filter(|_| self.moon) }, Some(&self.id))
    }

    fn round(&self) -> Round {
        self.round_without(&[])
    }

    /// A round in which everything goes well.
    fn good(&self) -> Round {
        let round = self.round();
        assert!(round.complete && round.ends.iter().all(|(_, end)| end.is_ok()), "{:?} {:?}", round.ends, round.log);
        round
    }

    /// As a window writes a page: nobody was asked after it.
    fn turns(&self, to: (usize, usize)) {
        let from = self.place();
        assert!(self.shelf().move_position(&self.id, from, to, false).unwrap().is_some());
    }

    fn reads(&self, seconds: f64, words: usize, hour: u32) {
        self.shelf().add_reading(&self.id, seconds, words, hour).unwrap();
    }

    fn place(&self) -> (usize, usize) {
        self.shelf().progress(&self.id).map_or((0, 0), |place| (place.chapter, place.offset))
    }

    fn time(&self) -> u64 {
        self.shelf().progress(&self.id).unwrap().updated_at
    }

    /// How many pages wait for the others.
    fn waits(&self) -> usize {
        self.shelf().unsure_pages().len()
    }

    fn owes(&self, cloud: Kind) -> bool {
        self.shelf().owes(cloud)
    }

    fn marks(&self) -> Vec<(usize, usize)> {
        self.shelf().progress(&self.id).unwrap().bookmarks.clone()
    }

    /// Everything that was read in the book, on all devices: as totals, and by the hours.
    fn total(&self) -> (Counters, f64) {
        let shelf = self.shelf();
        let mut total = Counters::default();
        shelf.statistics(&self.id).into_values().for_each(|device| total.add(device));
        let hours = shelf.history().get(&self.id).into_iter().flat_map(|devices| devices.values()).flat_map(|hours| hours.values());
        (total, hours.map(|slot| slot.0).sum())
    }

    /// The program ends and starts again.
    fn starts_anew(&self) {
        *self.shelf() = Shelf::open(&self.dir, "desktop").unwrap();
    }
}

/// How it went with each cloud.
fn ends(round: &Round) -> Vec<(Kind, Option<Code>)> {
    round.ends.iter().map(|(cloud, end)| (*cloud, end.as_ref().err().map(|trouble| trouble.code))).collect()
}

fn counters(seconds: f64, words: usize) -> (Counters, f64) {
    (Counters { seconds, words }, seconds)
}

#[test]
fn what_is_read_in_one_cloud_reaches_the_other_through_a_device_that_is_in_both() {
    let world = World::new("bridge");
    let (phone, tablet, pc) = (world.device("phone", &[Kind::Dropbox]), world.device("tablet", &[Kind::Drive]), world.device("pc", &Kind::ALL));
    phone.turns((2, 9));
    phone.reads(600., 2_000, 2026122220);
    phone.shelf().toggle_bookmark(&phone.id, 1, 3).unwrap();
    phone.good();
    later(60);
    // The computer hears it in the one cloud and leaves it in the other in the same round.
    let round = pc.good();
    assert_eq!((round.moved.as_slice(), round.ends.len()), (std::slice::from_ref(&pc.id), 2));
    tablet.good();
    assert_eq!((tablet.place(), tablet.marks(), tablet.total()), ((2, 9), vec![(1, 3)], counters(600., 2_000)));
    // And back: the tablet reads on in the same hour, takes the bookmark away and gives stars.
    later(60);
    assert!(!tablet.shelf().toggle_bookmark(&tablet.id, 1, 3).unwrap());
    tablet.turns((3, 1));
    tablet.reads(300., 1_000, 2026122220);
    tablet.shelf().set_edits(&tablet.id, Edits { rating: 4, ..Edits::default() }).unwrap();
    // However often they meet afterwards.
    for device in [&tablet, &pc, &phone, &phone, &pc, &tablet, &pc, &phone] {
        device.good();
        assert!(!device.shelf().dirty());
    }
    for device in [&phone, &tablet, &pc] {
        assert_eq!((device.place(), device.marks(), device.total()), ((3, 1), vec![], counters(900., 3_000)));
        assert_eq!(device.shelf().book(&device.id).unwrap().edits.rating, 4);
    }
    assert!(Kind::ALL.iter().all(|cloud| !pc.owes(*cloud)));
    assert_eq!((phone.owes(Kind::Dropbox), phone.owes(Kind::Drive)), (false, true), "it was never in Drive");
}

#[test]
fn a_page_counts_only_after_both_clouds_have_answered() {
    for (dead, alive) in [(Kind::Dropbox, Kind::Drive), (Kind::Drive, Kind::Dropbox)] {
        let world = World::new("both");
        let (pc, phone) = (world.device("pc", &Kind::ALL), world.device("phone", &[dead]));
        pc.turns((1, 2));
        pc.good();
        phone.good();
        assert_eq!((phone.place(), pc.waits()), ((1, 2), 0));
        // An evening on the phone, which only one cloud hears of.
        later(2 * HOUR);
        phone.turns((2, 9));
        phone.good();
        // In the morning a page is turned here, and that cloud does not answer.
        later(8 * HOUR);
        let before = pc.time();
        pc.turns((1, 3));
        world.silence(dead, true);
        let round = pc.round();
        assert_eq!(BTreeMap::from_iter(ends(&round)), BTreeMap::from([(dead, Some(Code::Busy)), (alive, None)]));
        assert!(!round.complete && round.log.is_empty(), "{:?}", round.log);
        assert_eq!((pc.place(), pc.waits(), pc.time()), ((1, 3), 1, before + 1));
        // It rests: whoever is asked has everything, and the page waits all the same.
        let round = pc.round_without(&[dead]);
        assert_eq!((round.complete, ends(&round)), (true, vec![(alive, None)]));
        assert_eq!((pc.waits(), pc.time()), (1, before + 1));
        assert!(pc.owes(alive) && pc.owes(dead) && pc.shelf().dirty());
        // It answers: what was read there since the page before this one is not lost.
        world.silence(dead, false);
        assert_eq!(pc.good().moved, std::slice::from_ref(&pc.id));
        assert_eq!((pc.place(), pc.waits()), ((2, 9), 0));
        assert!(!pc.owes(alive) && !pc.owes(dead) && !pc.shelf().dirty());
    }
}

#[test]
fn a_cloud_that_is_silent_for_a_day_is_not_waited_for_any_longer() {
    let world = World::new("silent");
    let pc = world.device("pc", &Kind::ALL);
    pc.turns((1, 2));
    pc.good();
    // The computer lies in a bag for a week. That is no silence of anybody.
    later(7 * 24 * HOUR);
    pc.turns((1, 3));
    let read_at = pc.shelf().unsure_pages()[&pc.id];
    world.silence(Kind::Drive, true);
    for _ in 0..4 {
        pc.round();
        assert_eq!(pc.waits(), 1);
        later(SILENT / 4);
    }
    later(60);
    assert_eq!(Kind::ALL.map(|cloud| pc.shelf().waits_for(cloud)), [true, false]);
    // Also after a start, and when it is not even asked.
    pc.starts_anew();
    pc.round_without(&[Kind::Drive]);
    assert_eq!((pc.waits(), pc.time(), pc.place()), (0, read_at, (1, 3)));
    // Without any answer nothing counts, however long that takes.
    world.silence(Kind::Dropbox, true);
    pc.turns((1, 4));
    later(3 * 24 * HOUR);
    pc.round();
    assert_eq!(pc.waits(), 1);
    // It is back, and from now on it is waited for again.
    world.silence(Kind::Dropbox, false);
    world.silence(Kind::Drive, false);
    pc.good();
    assert!(pc.shelf().waits_for(Kind::Drive) && pc.waits() == 0);
    world.silence(Kind::Drive, true);
    pc.turns((1, 5));
    pc.round();
    assert_eq!(pc.waits(), 1);
}

#[test]
fn a_round_without_news_asks_drive_for_one_list_and_nothing_else() {
    let world = World::new("quiet");
    let (pc, tablet) = (world.device("pc", &Kind::ALL), world.device("tablet", &[Kind::Drive]));
    for (device, place) in [(&pc, (1, 2)), (&tablet, (2, 5))] {
        later(5);
        device.turns(place);
        device.reads(61.3, 200, 2026122220);
    }
    for device in [&pc, &tablet, &pc, &tablet] {
        device.good();
    }
    let seen = || {
        let state = world.drive.lock();
        (state.writes.clone(), state.downloads, state.asked.len())
    };
    let (writes, downloads, asked) = seen();
    assert_eq!(writes.values().sum::<usize>(), 3, "one by the computer, one by the tablet, and what the computer then knew: {writes:?}");
    // Also after a start: what was heard stands in the library.
    pc.starts_anew();
    for device in [&pc, &tablet, &pc] {
        assert!(device.good().moved.is_empty());
    }
    assert_eq!(seen(), (writes, downloads, asked + 3));
}

#[test]
fn a_lost_answer_makes_no_second_file_and_loses_nothing() {
    let world = World::new("lost");
    let (pc, tablet) = (world.device("pc", &Kind::ALL), world.device("tablet", &[Kind::Drive]));
    pc.turns((1, 2));
    pc.reads(60., 200, 2026122220);
    // The beginning of the upload arrives, its answer does not; then the same with the last piece.
    world.drive.lock().lost.extend(["uploadType=resumable".to_owned(), "PUT ".to_owned()]);
    for _ in 0..3 {
        pc.round();
    }
    pc.good();
    let own = format!("orbit-progress-v1.{}.json", pc.shelf().device());
    assert_eq!(world.drive.lock().named(&own).len(), 1);
    tablet.good();
    assert_eq!((tablet.place(), tablet.total()), ((1, 2), counters(60., 200)));
}

#[test]
fn the_file_of_a_phone_in_a_drawer_holds_a_page_back_for_one_round_only() {
    let world = World::new("drawer");
    let pc = world.device("pc", &Kind::ALL);
    pc.turns((1, 2));
    pc.good();
    // It has read on in the text that an older version makes of the same file.
    later(HOUR);
    let mut said = pc.shelf().snapshot();
    let place = &mut said.progress[0];
    (place.chapter, place.offset, place.device, place.text_revision) = (2, 9, "android-1".into(), Some("another".into()));
    place.updated_at += 60;
    world.leaves("android-1", &serde_json::to_vec(&said).unwrap());
    later(HOUR);
    pc.turns((1, 3));
    let read_at = pc.shelf().unsure_pages()[&pc.id];
    pc.good();
    assert_eq!((pc.place(), pc.waits()), ((1, 3), 1));
    // The file lies there for ever, and is heard no more: not by the program that is started anew either.
    pc.starts_anew();
    pc.good();
    assert_eq!((pc.place(), pc.waits(), pc.time()), ((1, 3), 0, read_at));
    pc.turns((1, 4));
    pc.good();
    assert_eq!(pc.waits(), 0);
    // A book that comes onto the shelf may be the one whose places were refused before: then every file is heard once more.
    let heard = world.drive.lock().downloads;
    pc.good();
    assert_eq!(world.drive.lock().downloads, heard);
    pc.shelf().add("golden.fb2", &golden::fb2()).unwrap();
    pc.good();
    assert_eq!(world.drive.lock().downloads, heard + 1);
}

#[test]
fn a_page_that_waits_ends_the_same_whoever_is_heard_first() {
    for order in [[0, 1], [1, 0]] {
        let world = World::new("order");
        let pc = world.device("pc", &Kind::ALL);
        pc.turns((2, 0));
        pc.good();
        let left = pc.time();
        // Somebody was somewhere else for a moment, and then somebody read again the very page that is left here.
        let files = [((2, 0), 14), ((3, 0), 12)].map(|(place, after)| {
            let mut said = pc.shelf().snapshot();
            let device = format!("android-{after}");
            (said.progress[0].chapter, said.progress[0].offset) = place;
            (said.progress[0].updated_at, said.progress[0].device) = (left + after, device.clone());
            (device, serde_json::to_vec(&said).unwrap())
        });
        order.iter().for_each(|n: &usize| world.leaves(&files[*n].0, &files[*n].1));
        later(60);
        pc.turns((1, 9));
        assert!(pc.good().moved.is_empty());
        assert_eq!((pc.place(), pc.waits()), ((1, 9), 0));
    }
}

#[test]
fn a_damaged_file_stops_nobody_and_is_not_written_over() {
    let world = World::new("damaged");
    let (pc, tablet, phone) = (world.device("pc", &Kind::ALL), world.device("tablet", &[Kind::Drive]), world.device("phone", &[Kind::Dropbox]));
    // One in Drive, of somebody else: a line in the journal, once.
    world.leaves("android-1", br#"{"version":1,"#);
    pc.turns((1, 2));
    let round = pc.good();
    assert_eq!(round.log.iter().map(|line| line.code).collect::<Vec<_>>(), [Code::ProgressUnknown]);
    assert_eq!(pc.waits(), 0);
    assert!(pc.good().log.is_empty());
    // The one of all devices in Dropbox: nobody knows what stood in it, so it stays, and Drive goes on.
    let file = world.in_dropbox("orbit-progress-v1.json");
    fs::write(&file, b"damaged").unwrap();
    later(60);
    pc.reads(60., 200, 2026122220);
    pc.turns((1, 9));
    let round = pc.round();
    assert_eq!(ends(&round), [(Kind::Dropbox, Some(Code::ProgressUnknown)), (Kind::Drive, None)]);
    assert_eq!((fs::read(&file).unwrap().as_slice(), pc.waits()), (&b"damaged"[..], 1));
    tablet.good();
    assert_eq!((tablet.place(), tablet.total()), ((1, 9), counters(60., 200)));
    // Somebody takes it away, and everything comes back from the devices.
    fs::remove_file(&file).unwrap();
    pc.good();
    phone.good();
    assert_eq!((phone.place(), phone.total(), pc.waits()), ((1, 9), counters(60., 200), 0));
}

#[test]
fn whoever_signs_out_of_one_cloud_loses_nothing() {
    let world = World::new("left");
    let (mut pc, tablet) = (world.device("pc", &Kind::ALL), world.device("tablet", &[Kind::Drive]));
    pc.turns((1, 2));
    pc.good();
    tablet.good();
    // Drive is dead, and what was read here has not reached it.
    world.silence(Kind::Drive, true);
    later(60);
    pc.turns((1, 9));
    pc.reads(60., 200, 2026122220);
    pc.round();
    assert_eq!(pc.waits(), 1);
    let drive = pc.drive.take();
    pc.shelf().left(Kind::Drive).unwrap();
    // The page waits for nobody any more who is not there.
    pc.good();
    assert_eq!((pc.waits(), pc.place(), pc.total()), (0, (1, 9), counters(60., 200)));
    assert!(!pc.owes(Kind::Dropbox) && !pc.shelf().dirty());
    // Later he signs in again: that cloud gets everything, and so does everybody in it.
    world.silence(Kind::Drive, false);
    pc.drive = drive;
    assert!(pc.owes(Kind::Drive) && pc.shelf().waits_for(Kind::Drive));
    pc.good();
    tablet.good();
    assert_eq!((tablet.place(), tablet.total()), ((1, 9), counters(60., 200)));
}

#[test]
fn what_another_device_writes_in_between_reaches_both_clouds() {
    let world = World::new("rival");
    let (pc, phone, tablet) = (world.device("pc", &Kind::ALL), world.device("phone", &[Kind::Dropbox]), world.device("tablet", &[Kind::Drive]));
    pc.turns((1, 2));
    pc.good();
    phone.good();
    // The phone writes after the computer has read the file, and before it writes.
    later(60);
    phone.shelf().set_position(&phone.id, 2, 5).unwrap();
    phone.reads(30., 100, 2026122221);
    let theirs = serde_json::to_vec(&phone.shelf().snapshot()).unwrap();
    world.dropbox.lock().rivals.push_back(theirs);
    assert_eq!(pc.good().moved, std::slice::from_ref(&pc.id));
    tablet.good();
    assert_eq!((tablet.place(), tablet.total()), ((2, 5), counters(30., 100)));
    // Somebody is always faster: that is told, and Drive has everything nevertheless.
    later(60);
    pc.reads(5., 10, 2026122222);
    let theirs: Vec<Vec<u8>> = (1..5).map(|step| {
        let mut said = phone.shelf().snapshot();
        said.progress[0].updated_at += step;
        serde_json::to_vec(&said).unwrap()
    }).collect();
    world.dropbox.lock().rivals.extend(theirs);
    let round = pc.round();
    assert_eq!((round.complete, ends(&round)), (false, vec![(Kind::Dropbox, Some(Code::Rival)), (Kind::Drive, None)]));
    assert!(pc.owes(Kind::Dropbox) && !pc.owes(Kind::Drive));
    tablet.good();
    assert_eq!(tablet.total(), counters(35., 110));
}

/// A plain EPUB with an NCX contents, the kind that places of Moon+ Reader fit onto.
fn moon_epub() -> Vec<u8> {
    use std::io::Write;
    let all = |part: &dyn Fn(usize) -> String| (0..4).map(part).collect::<String>();
    let (items, spine) = (all(&|n| format!("<item id=\"c{n}\" href=\"c{n}.xhtml\"/>")), all(&|n| format!("<itemref idref=\"c{n}\"/>")));
    let points = all(&|n| format!("<navPoint><navLabel><text>{n}</text></navLabel><content src=\"c{n}.xhtml\"/></navPoint>"));
    let ncx = "<item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>";
    let mut files = vec![
        ("META-INF/container.xml".to_owned(), "<container><rootfiles><rootfile full-path=\"OPS/p.opf\"/></rootfiles></container>".to_owned()),
        ("OPS/p.opf".into(), format!("<package><metadata><title>Moon</title></metadata><manifest>{ncx}{items}</manifest><spine toc=\"ncx\">{spine}</spine></package>")),
        ("OPS/toc.ncx".into(), format!("<ncx><navMap>{points}</navMap></ncx>")),
    ];
    files.extend((0..4).map(|n| (format!("OPS/c{n}.xhtml"), format!("<html><body><h1>Chapter {n}</h1><p>{}</p></body></html>", "Word by word. ".repeat(200)))));
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in files {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn the_files_of_moon_reader_are_an_affair_of_dropbox_alone() {
    let world = World::new("moon");
    let device = |name: &str, clouds: &[Kind]| {
        let device = world.empty(name, clouds);
        let id = device.shelf().add("moon.epub", &moon_epub()).unwrap().id;
        Device { id, moon: true, ..device }
    };
    let (pc, tablet) = (device("pc", &Kind::ALL), device("tablet", &[Kind::Drive]));
    let po = world.in_dropbox(".Moon+/Cache/moon.epub.po");
    fs::create_dir_all(po.parent().unwrap()).unwrap();
    fs::write(world.in_dropbox("moon.epub"), moon_epub()).unwrap();
    // Moon+ Reader has read in it: the computer takes that over, and Drive hears of it in the same round.
    fs::write(&po, "1761302579746*2@0#0:60.0%").unwrap();
    let round = pc.good();
    assert_eq!((round.log[0].code, round.moved.as_slice()), (Code::MoonTaken, std::slice::from_ref(&pc.id)));
    tablet.good();
    assert_eq!((tablet.place(), pc.place()), ((2, 0), (2, 0)));
    // It is read on here, and the file cannot be written: that is trouble with Dropbox, about this book.
    later(60);
    pc.turns((3, 40));
    world.dropbox.lock().trouble = Some(".po".into());
    let round = pc.round();
    let trouble = round.ends[0].1.clone().unwrap_err();
    assert_eq!((trouble.code, trouble.with.last().unwrap()), (Code::Busy, &("title", "Moon".to_owned())));
    assert!(!round.complete && round.ends[1].1.is_ok() && round.log.is_empty(), "{:?}", round.log);
    world.dropbox.lock().trouble = None;
    assert_eq!(pc.good().log.iter().map(|line| line.code).collect::<Vec<_>>(), [Code::MoonSent]);
    assert!(fs::read_to_string(&po).unwrap().starts_with(pc.shelf().device()));
    // The list of these files cannot be read: pages wait for Dropbox then, as for a cloud that does not answer.
    world.dropbox.lock().trouble = Some("/Cache".into());
    later(60);
    pc.turns((3, 90));
    let round = pc.round();
    assert_eq!(ends(&round), [(Kind::Dropbox, Some(Code::Busy)), (Kind::Drive, None)]);
    assert!(round.log.is_empty() && pc.waits() == 1, "{:?}", round.log);
    // While Dropbox rests nobody asks for them, and Drive has never heard of them.
    let tokens = world.dropbox.lock().issued();
    let round = pc.round_without(&[Kind::Dropbox]);
    assert!(round.complete && pc.waits() == 1);
    let state = world.drive.lock();
    assert!(state.asked.iter().all(|line| !line.contains("Moon") && !line.contains(".po")), "{:?}", state.asked);
    assert_eq!(world.dropbox.lock().issued(), tokens);
}

// ---------------------------------------------------------------- books

/// What lies in both clouds, each book once.
fn list(device: &Device, first: &[Kind]) -> Vec<Remote> {
    let lists = [device.dropbox.as_ref().map(|it| it.books().unwrap()), device.drive.as_ref().map(|it| it.books().unwrap())];
    together(lists.into_iter().flatten().collect(), &device.shelf(), first)
}

#[test]
fn a_book_in_both_clouds_is_one_and_comes_from_the_other_when_one_fails() {
    let world = World::new("books");
    let (pc, tablet) = (world.device("pc", &Kind::ALL), world.empty("tablet", &Kind::ALL));
    let (dropbox, drive) = (pc.dropbox.as_ref().unwrap(), pc.drive.as_ref().unwrap());
    for cloud in [dropbox as &dyn Partner, drive] {
        assert_eq!(send(&pc.shelf, cloud, &pc.id, &mut |_, _| false).unwrap_err().code, Code::Stopped);
        let mut told = Vec::new();
        assert_eq!(send(&pc.shelf, cloud, &pc.id, &mut |done, size| { told.push((done, size)); true }).unwrap(), "golden.epub");
        assert!(told.len() >= 2 && told[0].0 == 0 && told.last().unwrap().0 == golden::epub().len() as u64, "{told:?}");
        // Once more is as good.
        send(&pc.shelf, cloud, &pc.id, &mut |_, _| true).unwrap();
    }
    let both = list(&tablet, &Kind::ALL);
    assert_eq!((both.len(), both[0].places.len(), both[0].places[0].cloud), (1, 2, Kind::Dropbox));
    assert_eq!(both[0].contents, Contents::of(&golden::epub()));
    assert_eq!(list(&tablet, &[Kind::Drive, Kind::Dropbox])[0].places[0].cloud, Kind::Drive);

    // The first cloud fails, each time in another way, and the book comes from the second one, from its beginning.
    let partners: [&dyn Partner; 2] = [tablet.dropbox.as_ref().unwrap(), tablet.drive.as_ref().unwrap()];
    let get = |told: &mut dyn FnMut(u64, u64) -> bool| fetch(&tablet.shelf, &partners, &both[0].places, told);
    world.silence(Kind::Dropbox, true);
    let mut heard = Vec::new();
    let entry = get(&mut |done, _| { heard.push(done); true }).unwrap();
    assert_eq!((entry.id.as_str(), heard[0], tablet.shelf().dropbox_name(&entry.id).as_deref()), (pc.id.as_str(), 0, Some("golden.epub")));
    tablet.shelf().remove(&entry.id).unwrap();
    // When nobody gives it the trouble of the first one is told; whoever stops it has stopped it.
    world.silence(Kind::Drive, true);
    let trouble = get(&mut |_, _| true).unwrap_err();
    assert_eq!((trouble.code, trouble.with[0].1.as_str()), (Code::Busy, "dropbox"));
    // One that rests is not asked, and is not to blame.
    let of = |partners: &[&dyn Partner]| fetch(&tablet.shelf, partners, &both[0].places, &mut |_, _| true).unwrap_err();
    assert_eq!((of(&partners[1..]).code, of(&partners[1..]).with[0].1.as_str(), of(&[]).code), (Code::Busy, "drive", Code::SignedOut));
    world.silence(Kind::Dropbox, false);
    world.silence(Kind::Drive, false);
    assert_eq!(get(&mut |_, _| false).unwrap_err().code, Code::Stopped);
    fs::remove_file(world.in_dropbox("golden.epub")).unwrap();
    let downloads = world.drive.lock().downloads;
    let entry = get(&mut |_, _| true).unwrap();
    assert_eq!(world.drive.lock().downloads, downloads + 1);
    // A book that was only taken off the shelf needs nobody.
    tablet.shelf().hide(&entry.id).unwrap();
    fetch(&tablet.shelf, &[], &both[0].places, &mut |_, _| false).unwrap();
    assert_eq!((tablet.shelf().books().len(), world.drive.lock().downloads), (1, downloads + 1));
}

#[test]
fn a_name_that_dropbox_or_windows_refuse_is_made_fit() {
    let world = World::new("names");
    let pc = world.empty("pc", &Kind::ALL);
    let (dropbox, drive) = (pc.dropbox.as_ref().unwrap(), pc.drive.as_ref().unwrap());
    // Google takes any name.
    drive.put_book("Part 1: Up/Down?.txt", b"a book of some words".to_vec()).unwrap();
    let there = list(&pc, &Kind::ALL);
    assert_eq!((there.len(), there[0].name.as_str()), (1, "Part 1: Up/Down?.txt"));
    let entry = fetch(&pc.shelf, &[drive], &there[0].places, &mut |_, _| true).unwrap();
    assert_eq!(entry.filename.as_deref(), Some("Part 1_ Up_Down_.txt"));
    assert_eq!(send(&pc.shelf, dropbox, &entry.id, &mut |_, _| true).unwrap(), "Part 1_ Up_Down_.txt");
    // Both are known as one book by their contents, whatever they are called.
    assert_eq!(list(&pc, &Kind::ALL).iter().map(|book| book.places.len()).collect::<Vec<_>>(), [2]);
    // Another book under the same name is another one, and nothing is written over.
    let other = pc.shelf().add("Part 1_ Up_Down_.txt", b"quite another book").unwrap();
    for cloud in [dropbox as &dyn Partner, drive] {
        let sent = send(&pc.shelf, cloud, &other.id, &mut |_, _| true);
        match cloud.kind() {
            Kind::Dropbox => assert_eq!(sent.unwrap_err().code, Code::OtherFile),
            Kind::Drive => assert_eq!(sent.unwrap(), "Part 1_ Up_Down_.txt"),
        }
    }
    assert_eq!(fs::read(world.in_dropbox("Part 1_ Up_Down_.txt")).unwrap(), b"a book of some words");
    assert_eq!(list(&pc, &Kind::ALL).len(), 2);
}

#[test]
fn the_same_book_is_found_by_contents_then_by_name_and_size() {
    let file = |cloud, key: &str, name: &str, size, sha256: Option<&str>, dropbox: Option<&str>| {
        let contents = Contents { sha256: sha256.map(str::to_owned), dropbox: dropbox.map(str::to_owned) };
        File { cloud, key: key.into(), name: name.into(), size, version: "1".into(), contents, modified: 0 }
    };
    let (a, b) = (Kind::Dropbox, Kind::Drive);
    let shelf = Shelf::in_memory("pc", &[Entry { dropbox_hash: Some("d-shelf".into()), ..entry("s-shelf") }]);
    let found = |here: Vec<File>, there: Vec<File>| -> Vec<Vec<String>> {
        let both = |lists: Vec<Vec<File>>| -> Vec<Vec<String>> {
            let places = |book: Remote| book.places.into_iter().map(|file| file.key).collect();
            together(lists, &shelf, &Kind::ALL).into_iter().map(places).collect()
        };
        let found = both(vec![here.clone(), there.clone()]);
        // Who is listed first makes no difference.
        assert_eq!(both(vec![there, here]), found);
        found
    };
    // By either hash, under any name; the shelf and a third file know which hashes belong together.
    let large = 90 << 20;
    assert_eq!(found(vec![file(a, "1", "Sea.epub", 5, None, Some("d1"))], vec![file(b, "2", "Море.epub", 5, Some("s1"), Some("d1"))]), [["1", "2"]]);
    assert_eq!(found(vec![file(a, "1", "A.epub", 5, None, Some("d-shelf"))], vec![file(b, "2", "B.epub", 5, Some("s-shelf"), None)]), [["1", "2"]]);
    let three = vec![file(b, "2", "B.epub", 5, Some("s1"), None), file(b, "3", "C.epub", 5, Some("s1"), Some("d1"))];
    assert_eq!(found(vec![file(a, "1", "A.epub", 5, None, Some("d1"))], three), [["1", "2", "3"]]);
    // Nobody can compare the contents: the name without regard to case, and the size.
    let sea = |size| vec![file(a, "1", "Sea.epub", size, None, Some("d1"))];
    assert_eq!(found(sea(large), vec![file(b, "2", "SEA.epub", large, Some("s1"), None)]), [["1", "2"]]);
    assert_eq!(found(sea(large), vec![file(b, "2", "Sea.epub", large + 1, Some("s1"), None)]).len(), 2);
    // Same name and size, and certainly other contents: two books, also in one cloud.
    assert_eq!(found(sea(5), vec![file(b, "2", "Sea.epub", 5, Some("s2"), Some("d2"))]).len(), 2);
    let twins = vec![file(b, "2", "Sea.epub", 5, Some("s2"), Some("d2")), file(b, "3", "Sea.epub", 5, Some("s3"), Some("d3"))];
    assert_eq!(found(vec![], twins).len(), 2);
}

/// A book with six chapters of a hundred characters, for shelves in the memory.
fn entry(id: &str) -> Entry {
    let chapters: Vec<_> = (0..6).map(|n| serde_json::json!({"title": format!("{n}"), "length": 100})).collect();
    serde_json::from_value(serde_json::json!({"id": id, "title": id, "author": "", "format": "TXT", "parser": 1, "text_revision": "text", "chapters": chapters})).unwrap()
}
// ---------------------------------------------------------------- in the memory

type Job = Box<dyn FnOnce() + Send>;
type Place = (usize, usize);

/// What a cloud in the memory holds: Drive one progress file for each device, Dropbox a single one under no name.
#[derive(Default)]
struct There {
    /// SHA-256 and contents.
    files: BTreeMap<String, (String, Vec<u8>)>,
    revision: u64,
    dead: bool,
    /// Files that were written there and read from there.
    traffic: (usize, usize),
}

/// The way of one device to such a cloud.
struct Way {
    cloud: Kind,
    there: Arc<Mutex<There>>,
    device: String,
    next: Mutex<Next>,
}

/// What happens on it in the next round.
#[derive(Default)]
struct Next {
    /// No answer comes.
    deaf: bool,
    /// What is told does not arrive, or it does and only the answer is lost.
    lost: Option<bool>,
    /// What others do while it is asked, and just before it is told.
    asked: Option<Job>,
    told: Option<Job>,
    /// Whether it has answered the first question.
    answered: Option<bool>,
}

impl Way {
    fn next(&self) -> MutexGuard<'_, Next> {
        self.next.lock().unwrap()
    }

    fn there(&self) -> MutexGuard<'_, There> {
        self.there.lock().unwrap()
    }

    fn revision(&self, there: &There) -> Option<String> {
        there.files.contains_key("").then(|| there.revision.to_string())
    }
}

impl Partner for Way {
    fn kind(&self) -> Kind {
        self.cloud
    }

    fn hear(&self, known: &BTreeSet<String>) -> Result<Heard, Trouble> {
        let job = self.next().asked.take();
        job.into_iter().for_each(|job| job());
        let mut there = self.there();
        let silent = there.dead || std::mem::take(&mut self.next().deaf);
        self.next().answered.get_or_insert(!silent);
        if silent {
            return Err(self.cloud.trouble(Code::Offline));
        }
        let mut heard = Heard { expected: self.revision(&there), ..Heard::default() };
        for (device, (sha256, bytes)) in there.files.clone() {
            let is_known = self.cloud == Kind::Drive && (known.contains(&sha256) || heard.listed.contains(&sha256));
            heard.listed.insert(sha256.clone());
            if device == self.device {
                let contents = Contents { sha256: Some(sha256.clone()), dropbox: None };
                heard.own.push(File { cloud: self.cloud, key: device.clone(), name: device, size: 0, version: String::new(), contents, modified: 0 });
            }
            if !is_known {
                there.traffic.1 += 1;
                heard.files.push((sha256, decode_snapshot(&bytes).unwrap()));
            }
        }
        Ok(heard)
    }

    fn tell(&self, snapshot: &Snapshot, heard: &Heard) -> Result<Told, Trouble> {
        let (job, lost) = {
            let mut next = self.next();
            (next.told.take(), next.lost.take())
        };
        job.into_iter().for_each(|job| job());
        let mut there = self.there();
        if there.dead || lost == Some(false) {
            return Err(self.cloud.trouble(Code::Offline));
        }
        let bytes = serde_json::to_vec(snapshot).unwrap();
        let sha256 = books::digest(&bytes);
        if self.cloud == Kind::Dropbox && self.revision(&there) != heard.expected {
            return Ok(Told::Rival);
        }
        if self.cloud == Kind::Dropbox || heard.own.first().is_none_or(|own| own.contents.sha256.as_ref() != Some(&sha256)) {
            let name = if self.cloud == Kind::Dropbox { String::new() } else { self.device.clone() };
            there.files.insert(name, (sha256.clone(), bytes));
            there.revision += 1;
            there.traffic.0 += 1;
        }
        if lost.is_some() { Err(self.cloud.trouble(Code::Late)) } else { Ok(Told::Saved(sha256)) }
    }

    fn books(&self) -> Result<Vec<File>, Trouble> {
        unreachable!("a round is no affair of books")
    }

    fn read(&self, _: &File, _: u64, _: Option<u64>) -> Result<Reply, Trouble> {
        unreachable!()
    }

    fn put_book_with(&self, _: &str, _: Vec<u8>, _: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), Trouble> {
        unreachable!()
    }

    fn app_file(&self, _: &str) -> Result<Option<(Vec<u8>, u64)>, Trouble> {
        unreachable!()
    }

    fn put_app_file(&self, _: &str, _: Vec<u8>) -> Result<(), Trouble> {
        unreachable!()
    }
}

/// Throws that are the same for the same case.
struct Dice(u64);

impl Dice {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % end as u64) as usize
    }

    fn once_in(&mut self, times: usize) -> bool {
        self.below(times) == 0
    }
}

const BOOKS: [&str; 2] = ["lake", "sea"];

/// Three devices, some of them in both clouds, and what their reader has really done.
struct Sky {
    /// Says what happens: for one case, see the check itself.
    told: bool,
    readers: Vec<Reader>,
    clouds: Vec<Arc<Mutex<There>>>,
    truth: Mutex<Truth>,
}

struct Reader {
    name: &'static str,
    shelf: Mutex<Shelf>,
    ways: Vec<Way>,
    seen: Mutex<Seen>,
}

/// What this check knows of a device without asking its shelf.
#[derive(Default)]
struct Seen {
    signed_in: BTreeSet<Kind>,
    /// Since when a cloud has not answered while another one did.
    silent: BTreeMap<Kind, u64>,
    /// The page that each waiting page was turned from, and how many were turned in all.
    left: BTreeMap<String, Place>,
    turned: BTreeMap<String, usize>,
}

#[derive(Default)]
struct Truth {
    read: ByBook,
    hours: History,
    /// Bookmarks and stars as they were set last.
    marks: BTreeMap<(String, Place), bool>,
    stars: BTreeMap<String, u8>,
    /// When the last page was read that has counted.
    counted: BTreeMap<String, u64>,
}

fn at(place: &Progress) -> Place {
    (place.chapter, place.offset)
}

impl Seen {
    /// Whether a page may count after these clouds have answered.
    fn may_count(&self, yes: &[Kind]) -> bool {
        let is_silent = |cloud: &Kind| self.silent.get(cloud).is_some_and(|since| now() - since >= SILENT);
        !yes.is_empty() && self.signed_in.iter().all(|cloud| yes.contains(cloud) || is_silent(cloud))
    }
}

impl Reader {
    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        self.shelf.lock().unwrap()
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap()
    }
}

impl Sky {
    fn new(told: bool, dice: &mut Dice) -> Self {
        let clouds: Vec<Arc<Mutex<There>>> = Kind::ALL.iter().map(|_| Arc::default()).collect();
        // One device at least is a bridge, and stands anywhere among them.
        let bridge = dice.below(3);
        let books = BOOKS.map(entry);
        let reader = |(n, name): (usize, &'static str)| {
            let which = if n == bridge { 2 } else { dice.below(3) };
            let ways: Vec<Way> = (0..2).filter(|cloud| which == 2 || which == *cloud).map(|cloud| {
                Way { cloud: Kind::ALL[cloud], there: clouds[cloud].clone(), device: name.into(), next: Mutex::default() }
            }).collect();
            let seen = Seen { signed_in: ways.iter().map(|way| way.cloud).collect(), ..Seen::default() };
            Reader { name, shelf: Mutex::new(Shelf::in_memory(name, &books)), ways, seen: Mutex::new(seen) }
        };
        let readers = ["android-phone", "android-tablet", "desktop-pc"].into_iter().enumerate().map(reader).collect();
        Self { told, readers, clouds, truth: Mutex::default() }
    }

    fn tells(&self, what: impl FnOnce() -> String) {
        if self.told {
            eprintln!("{} {}", now(), what());
        }
    }

    fn truth(&self) -> MutexGuard<'_, Truth> {
        self.truth.lock().unwrap()
    }

    fn cloud(&self, cloud: Kind) -> MutexGuard<'_, There> {
        self.clouds[cloud as usize].lock().unwrap()
    }

    /// A page is turned, as a window or a phone writes it: nobody was asked after it.
    fn turn(&self, who: usize, book: &str, to: Place) {
        let reader = &self.readers[who];
        let mut shelf = reader.shelf();
        let from = shelf.progress(book).map_or((0, 0), at);
        let waited = shelf.unsure_pages().contains_key(book);
        if from == to {
            return;
        }
        assert!(shelf.move_position(book, from, to, false).unwrap().is_some());
        self.tells(|| format!("{} turns {book} from {from:?} to {to:?} @{}", reader.name, shelf.progress(book).unwrap().updated_at));
        let mut seen = reader.seen();
        *seen.turned.entry(book.into()).or_default() += 1;
        if !waited {
            seen.left.insert(book.into(), from);
        }
    }

    fn counts(&self, book: &str, read_at: u64) {
        let mut truth = self.truth();
        let last = truth.counted.entry(book.into()).or_default();
        *last = read_at.max(*last);
    }

    /// A round of one device, and a look at what became of the pages that waited.
    fn round(&self, who: usize, resting: &[Kind]) -> Round {
        let reader = &self.readers[who];
        let signed_in = reader.seen().signed_in.clone();
        let asked: Vec<&Way> = reader.ways.iter().filter(|way| signed_in.contains(&way.cloud) && !resting.contains(&way.cloud)).collect();
        let resting: Vec<Kind> = resting.iter().copied().filter(|cloud| signed_in.contains(cloud)).collect();
        if asked.is_empty() {
            return Round::default();
        }
        let (before, waited) = {
            let shelf = reader.shelf();
            (BOOKS.map(|book| shelf.progress(book).cloned()), shelf.unsure_pages())
        };
        let turned = reader.seen().turned.clone();
        let said: BTreeMap<Kind, Vec<Progress>> = asked.iter().filter(|_| !waited.is_empty() || self.told).map(|way| {
            let files: Vec<_> = way.there().files.values().cloned().collect();
            (way.cloud, files.iter().flat_map(|(_, bytes)| decode_snapshot(bytes).unwrap().progress).collect())
        }).collect();
        asked.iter().for_each(|way| way.next().answered = None);
        let short = |place: &Progress| format!("{}{:?}@{} {}", place.book_id, at(place), place.updated_at, place.device);
        let names = || asked.iter().map(|way| way.cloud).collect::<Vec<_>>();
        self.tells(|| format!("{} asks {:?} while {resting:?} rest, waits with {waited:?}: {:?}", reader.name, names(),
            said.iter().map(|(cloud, said)| (cloud, said.iter().map(short).collect::<Vec<_>>())).collect::<Vec<_>>()));

        let partners: Vec<&dyn Partner> = asked.iter().map(|way| *way as &dyn Partner).collect();
        let round = exchange(&reader.shelf, &Asked { partners: &partners, resting: &resting, moon: None }, None);

        assert_eq!(round.ends.iter().map(|end| end.0).collect::<Vec<_>>(), asked.iter().map(|way| way.cloud).collect::<Vec<_>>());
        assert!(round.log.is_empty(), "{:?}", round.log);
        let yes: Vec<Kind> = asked.iter().filter(|way| way.next().answered == Some(true)).map(|way| way.cloud).collect();
        let shelf = reader.shelf();
        self.tells(|| format!("{} has heard {yes:?}, has {:?}, waits with {:?}", reader.name,
            BOOKS.map(|book| shelf.progress(book).map(short)), shelf.unsure_pages()));
        let mut seen = reader.seen();
        for cloud in &signed_in {
            if yes.contains(cloud) {
                seen.silent.remove(cloud);
            } else if !yes.is_empty() {
                seen.silent.entry(*cloud).or_insert_with(now);
            }
        }
        for (book, ours) in BOOKS.into_iter().zip(before) {
            let waits = shelf.unsure_pages().contains_key(book);
            if seen.turned.get(book) != turned.get(book) {
                // Turned while the clouds were asked: only one that was asked once more says something about it.
                let moved = round.moved.iter().any(|moved| moved == book);
                assert!(waits || moved || yes.iter().any(|cloud| seen.may_count(&[*cloud])), "{} counts a page that nobody was asked about", reader.name);
                continue;
            }
            let (Some(ours), Some(read_at)) = (ours, waited.get(book)) else { continue };
            let after = shelf.progress(book).unwrap();
            if waits {
                assert_eq!(at(after), at(&ours));
                continue;
            }
            let left = seen.left.remove(book);
            // It gave way, and the reader hears of it. When another page waited for the same second, and each of the two devices has heard the
            // other one through another cloud, both have given way, and one of the pages may be back already.
            let gave_way = round.moved.iter().any(|moved| moved == book);
            if gave_way || at(after) != at(&ours) {
                let hears = gave_way && round.replaced.iter().any(|old| at(old) == at(&ours));
                assert!(hears, "{}: {ours:?} gave way to {after:?}, moved {:?}, replaced {:?}", reader.name, round.moved, round.replaced);
                continue;
            }
            assert!(seen.may_count(&yes), "{} counts a page after {yes:?} of {signed_in:?} alone", reader.name);
            assert!(after.updated_at >= *read_at);
            self.counts(book, *read_at);
            // What was read last elsewhere, as far as it lay there, was read before the page that this one was turned from; or the reader has seen it.
            let theirs = yes.iter().filter_map(|cloud| said.get(cloud)).flatten().filter(|theirs| theirs.book_id == book && theirs.device != reader.name);
            if let Some(theirs) = theirs.max_by_key(|theirs| (theirs.updated_at, at(theirs))) {
                let was_seen = Some(at(theirs)) == left && theirs.updated_at < *read_at;
                assert!(was_seen || at(theirs) == at(&ours) || theirs.updated_at < ours.updated_at, "{}: {ours:?} has counted over {theirs:?}", reader.name);
            }
        }
        round
    }

    fn step(self: &Arc<Self>, dice: &mut Dice) {
        // No two things happen in the same second; now and then a day goes by.
        later(2 + match dice.below(12) {
            0 => 26 * HOUR,
            1..=3 => dice.below(5 * HOUR as usize) as u64,
            _ => dice.below(90) as u64,
        });
        let who = dice.below(self.readers.len());
        let reader = &self.readers[who];
        let (book, place) = (BOOKS[dice.below(2)], (dice.below(6), dice.below(100)));
        let what = dice.below(17);
        self.tells(|| format!("-- {what} {}", reader.name));
        match what {
            0..=4 => self.turn(who, book, place),
            5 | 6 => {
                let (seconds, words, hour) = (dice.below(100) as f64 / 2., dice.below(500), 2026122200 + dice.below(24) as u32);
                reader.shelf().add_reading(book, seconds, words, hour).unwrap();
                let mut truth = self.truth();
                truth.read.entry(book.into()).or_default().entry(reader.name.into()).or_default().add(Counters { seconds, words });
                history::add(&mut truth.hours, book, reader.name, hour, seconds, words);
            }
            7 => {
                let place = (dice.below(2), 7);
                let on = reader.shelf().toggle_bookmark(book, place.0, place.1).unwrap();
                self.truth().marks.insert((book.into(), place), on);
            }
            8 => {
                let stars = 1 + dice.below(5) as u8;
                reader.shelf().set_edits(book, Edits { rating: stars, ..Edits::default() }).unwrap();
                self.truth().stars.insert(book.into(), stars);
            }
            9 => {
                let mut cloud = self.cloud(Kind::ALL[dice.below(2)]);
                cloud.dead = !cloud.dead;
            }
            10 => {
                let anew = reader.shelf().started_anew();
                *reader.shelf() = anew;
            }
            11 => self.signs_out_or_in(who, reader.ways[dice.below(reader.ways.len())].cloud),
            _ => self.any_round(who, dice),
        }
    }

    fn signs_out_or_in(&self, who: usize, cloud: Kind) {
        let reader = &self.readers[who];
        let (mut shelf, mut seen) = (reader.shelf(), reader.seen());
        if !seen.signed_in.remove(&cloud) {
            seen.signed_in.insert(cloud);
            assert!(shelf.owes(cloud) && shelf.waits_for(cloud));
            return;
        }
        seen.silent.remove(&cloud);
        shelf.left(cloud).unwrap();
        if seen.signed_in.is_empty() {
            // There is nobody to ask.
            shelf.unsure_pages().iter().for_each(|(book, read_at)| self.counts(book, *read_at));
            shelf.count_all_pages().unwrap();
        }
    }

    /// A round in which anything may go wrong, and others go on meanwhile.
    fn any_round(self: &Arc<Self>, who: usize, dice: &mut Dice) {
        let reader = &self.readers[who];
        for way in &reader.ways {
            let mut next = way.next();
            next.deaf = dice.once_in(8);
            next.lost = dice.once_in(8).then(|| dice.once_in(2));
            if dice.once_in(5) {
                let (sky, other) = (self.clone(), (who + 1 + dice.below(2)) % 3);
                next.told = Some(Box::new(move || _ = sky.round(other, &[])));
            }
        }
        if dice.once_in(5) {
            let (sky, book, place) = (self.clone(), BOOKS[dice.below(2)], (dice.below(6), dice.below(100)));
            reader.ways[dice.below(reader.ways.len())].next().asked = Some(Box::new(move || sky.turn(who, book, place)));
        }
        let resting: Vec<Kind> = Kind::ALL.into_iter().filter(|cloud| dice.once_in(if self.cloud(*cloud).dead { 2 } else { 12 })).collect();
        self.round(who, &resting);
        // What did not come to pass does not happen later.
        reader.ways.iter().for_each(|way| *way.next() = Next::default());
    }

    /// Everybody meets so many times, in any order.
    fn meet(&self, times: usize, resting: &[Kind], dice: &mut Dice) {
        for _ in 0..times {
            let first = dice.below(3);
            let step = 1 + dice.below(2);
            (0..3).for_each(|n| _ = self.round((first + n * step) % 3, resting));
        }
    }

    /// One cloud never comes back: whoever is in the other one hears everything all the same, and after a day no page waits.
    fn goes_on_without(&self, dead: Kind, dice: &mut Dice) {
        let alive = if dead == Kind::Dropbox { Kind::Drive } else { Kind::Dropbox };
        (self.cloud(dead).dead, self.cloud(alive).dead) = (true, false);
        for resting in [&[][..], &[dead]] {
            self.meet(2, resting, dice);
            later(25 * HOUR);
        }
        self.meet(3, &[], dice);
        let there: Vec<&Reader> = self.readers.iter().filter(|reader| reader.seen().signed_in.contains(&alive)).collect();
        let truth = self.truth();
        for reader in &there {
            let shelf = reader.shelf();
            assert!(shelf.unsure_pages().is_empty() && !shelf.owes(alive), "{}", reader.name);
            for (book, devices) in &truth.read {
                for (device, read) in devices.iter().filter(|(device, _)| there.iter().any(|other| other.name == *device)) {
                    assert_eq!(shelf.statistics(book).get(device), Some(read), "{} knows of {device}", reader.name);
                }
            }
        }
    }

    /// Everything works again, and everybody meets until nobody has any news. Then all know the same, and that is what has happened.
    fn ends(&self, dice: &mut Dice) {
        self.clouds.iter().for_each(|cloud| cloud.lock().unwrap().dead = false);
        for reader in &self.readers {
            reader.seen().signed_in = reader.ways.iter().map(|way| way.cloud).collect();
        }
        self.meet(5, &[], dice);
        let traffic = self.cloud(Kind::Drive).traffic;
        for who in 0..3 {
            let round = self.round(who, &[]);
            assert!(round.complete && round.moved.is_empty() && round.replaced.is_empty(), "{:?} {:?}", round.ends, round.moved);
        }
        assert_eq!(self.cloud(Kind::Drive).traffic, traffic, "a round without news writes nothing to Drive and reads nothing there");
        let truth = self.truth();
        let known: Vec<String> = self.readers.iter().map(|reader| serde_json::to_string(&reader.shelf().snapshot()).unwrap()).collect();
        assert!(known.iter().all(|one| *one == known[0]), "{known:#?}");
        for reader in &self.readers {
            let shelf = reader.shelf();
            assert_eq!((&shelf.all_statistics(), shelf.history()), (&truth.read, &truth.hours));
            assert!(shelf.unsure_pages().is_empty() && !shelf.dirty() && reader.ways.iter().all(|way| !shelf.owes(way.cloud)));
            for book in BOOKS {
                let set = |marks: &BTreeMap<(String, Place), bool>| -> Vec<Place> {
                    marks.iter().filter(|((marked, _), on)| marked == book && **on).map(|((_, place), _)| *place).collect()
                };
                let place = shelf.progress(book);
                assert_eq!(place.map_or(vec![], |place| place.bookmarks.clone()), set(&truth.marks));
                assert_eq!(shelf.book(book).unwrap().edits.rating, truth.stars.get(book).copied().unwrap_or_default());
                // No page that has counted is lost to an older one.
                let last = truth.counted.get(book).copied().unwrap_or_default();
                assert!(place.map_or(0, |place| place.updated_at) >= last, "{book}: {place:?} is older than {last}");
            }
        }
    }
}

/// Says which case fell.
struct Case(u64);

impl Drop for Case {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("case {}", self.0);
        }
    }
}

#[test]
fn in_whatever_order_and_whatever_fails_nothing_is_lost_or_counted_too_early() {
    let _alone = alone();
    let wanted = |name: &str| -> Option<u64> { std::env::var(name).ok()?.parse().ok() };
    // ORBIT_CASES=100000 tries more of them, and ORBIT_CASE=1307 one alone, which tells everything it does.
    let one = wanted("ORBIT_CASE");
    for number in one.map_or(0..wanted("ORBIT_CASES").unwrap_or(400), |one| one..one + 1) {
        let case = Case(number);
        let mut dice = Dice(number);
        let sky = Arc::new(Sky::new(one.is_some(), &mut dice));
        for _ in 0..12 + dice.below(24) {
            sky.step(&mut dice);
        }
        if dice.once_in(3) {
            sky.goes_on_without(Kind::ALL[dice.below(2)], &mut dice);
        }
        sky.ends(&mut dice);
        drop(case);
    }
}
