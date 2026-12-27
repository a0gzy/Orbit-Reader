//! Google Drive as the core speaks to it, against the stand-in: what a book and a progress file become there when the network, the limits or
//! another device get in the way.
use orbit_core::{
    books,
    drive::{begin_device, begin_login, finish_login, poll_device, renewing, Brought, Config, Drive, Polled},
    dropbox::{self, content_hash, Dropbox},
    partner::{download, File, Heard, Kind, Partner, Told},
    session::Access,
    statistics::Counters,
    trouble::{Code, Trouble},
    Snapshot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::PathBuf,
    sync::Arc,
};

#[path = "../examples/mock_clouds.rs"]
mod clouds;
use clouds::drive as mock;

const KIB: usize = 1024;

/// A Drive that holds nothing yet, and a way in.
struct World {
    root: PathBuf,
    state: mock::Shared,
    config: Config,
}

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(format!("target/test-fixtures/drive-{name}-{:x}", rand::random::<u64>()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn world(name: &str) -> World {
    let (root, state) = (folder(name), mock::Shared::default());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let test_server = Some(format!("http://{}", listener.local_addr().unwrap()));
    let (there, shared) = (root.clone(), state.clone());
    std::thread::spawn(move || mock::serve(there, listener, shared));
    World { root, state, config: Config { client_id: "pc".into(), client_secret: "said".into(), test_server } }
}

impl World {
    /// A device that is signed in.
    fn device(&self, name: &str) -> Drive {
        Drive::open(&self.config, renewing(&self.config, "refresh").unwrap(), name).unwrap()
    }

    fn file(&self, name: &str) -> File {
        self.device("list").books().unwrap().into_iter().find(|file| file.name == name).unwrap()
    }
}

/// Bytes that are nowhere the same, so that a piece in a wrong place is seen.
fn book(size: usize) -> Vec<u8> {
    let mut state = 7u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    };
    (0..size).map(|_| next()).collect()
}

fn snapshot(seconds: f64) -> Snapshot {
    let devices = BTreeMap::from([("phone".to_owned(), Counters { seconds, words: 10 })]);
    let statistics = BTreeMap::from([("book".to_owned(), devices)]);
    Snapshot { version: 1, progress: vec![], statistics, edits: BTreeMap::new(), history: BTreeMap::new(), marks: BTreeMap::new(), stat_links: BTreeMap::new() }
}

fn seconds(snapshot: &Snapshot) -> f64 {
    snapshot.statistics["book"]["phone"].seconds
}

fn code<T>(result: Result<T, Trouble>) -> Code {
    let trouble = result.err().expect("it went well");
    assert_eq!(trouble.with.first(), Some(&("cloud", "drive".to_owned())), "{trouble}");
    trouble.code
}

/// Hears everything and leaves what this device knows.
fn tell(device: &Drive, seconds: f64) -> Heard {
    let heard = device.hear(&BTreeSet::new()).unwrap();
    assert!(matches!(device.tell(&snapshot(seconds), &heard).unwrap(), Told::Saved(_)));
    heard
}

// ---------------------------------------------------------------- books

#[test]
fn the_list_has_the_books_of_every_page_and_nothing_else() {
    let world = world("list");
    let large = book(4 * KIB * KIB + 1);
    {
        let mut state = world.state.lock();
        state.page = 2;
        state.put("Sea.epub", b"sea", &[("orbit", "book")]);
        state.put("Sea.epub", b"another sea", &[]);
        state.put("Part 1: \"Up/Down\".FB2", b"up", &[]);
        state.put("large.txt", &large, &[("orbit", "book"), ("dbx", &content_hash(&large))]);
        state.put("large by hand.txt", &large, &[]);
        // None of these is a book that could be read.
        state.put("orbit-progress-v1.phone.json", b"{}", &[("orbit", "progress")]);
        state.put("orbit-notes.txt", b"ours", &[("orbit", "app")]);
        state.put("photo.jpg", b"photo", &[]);
        let (folder, document, gone) = (state.put("shelf.epub", b"", &[]), state.put("letter.txt", b"", &[]), state.put("old.epub", b"old", &[]));
        state.files.get_mut(&folder).unwrap().mime = "application/vnd.google-apps.folder".into();
        state.files.get_mut(&document).unwrap().mime = "application/vnd.google-apps.document".into();
        state.files.get_mut(&gone).unwrap().trashed = true;
    }
    let files = world.device("pc").books().unwrap();
    let names: Vec<&str> = files.iter().map(|file| file.name.as_str()).collect();
    assert_eq!(names, ["Sea.epub", "Sea.epub", "Part 1: \"Up/Down\".FB2", "large.txt", "large by hand.txt"]);
    assert_eq!(world.state.lock().lists, 5, "ten files outside of the bin, two on a page");
    let (sea, other) = (&files[0], &files[1]);
    assert_eq!((sea.cloud, sea.size), (Kind::Drive, 3));
    assert_eq!(sea.contents.sha256, Some(books::digest(b"sea")));
    assert_eq!(sea.contents.dropbox, Some(content_hash(b"sea")), "it follows from the other one");
    assert!(sea.key != other.key && sea.version != other.version);
    assert_eq!(files[3].contents.dropbox, Some(content_hash(&large)), "somebody has noted it");
    assert_eq!(files[4].contents.dropbox, None, "nobody has");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    assert!(now.abs_diff(sea.modified) < 60, "{}", sea.modified);
    // Two with one name are two books.
    let device = world.device("pc");
    assert_eq!(download(&device, sea, &mut |_, _| true).unwrap(), b"sea");
    assert_eq!(download(&device, other, &mut |_, _| true).unwrap(), b"another sea");
}

#[test]
fn a_list_is_whole_or_an_error() {
    let world = world("half");
    (0..5).for_each(|at| _ = world.state.lock().put(&format!("{at}.epub"), b"book", &[]));
    world.state.lock().page = 2;
    world.state.lock().lost.push_back("pageToken=page-2".into());
    let device = world.device("pc");
    assert!(device.books().unwrap_err().is_passing());
    assert_eq!(device.books().unwrap().len(), 5);
    world.state.lock().incomplete = true;
    assert!(device.books().unwrap_err().is_passing());
}

#[test]
fn a_download_that_breaks_off_goes_on_where_it_was() {
    let world = world("cut");
    let whole = book(300_000);
    world.state.lock().put("Sea.epub", &whole, &[]);
    world.state.lock().cut = Some(120_000);
    let (device, file) = (world.device("pc"), world.file("Sea.epub"));
    let mut told = Vec::new();
    let bytes = download(&device, &file, &mut |here, of| {
        told.push(here);
        assert_eq!(of, 300_000);
        true
    });
    assert!(bytes.unwrap() == whole);
    assert_eq!(world.state.lock().downloads, 3, "120, 120 and 60 thousand");
    assert!(told.is_sorted() && told.first() == Some(&0) && told.last() == Some(&300_000), "{told:?}");
    // Whoever listens may stop it.
    assert_eq!(code(download(&device, &file, &mut |here, _| here < 100_000)), Code::Stopped);
    // Nothing comes any more: it ends, and what is wrong may be over the next time.
    world.state.lock().cut = Some(0);
    let trouble = download(&device, &file, &mut |_, _| true).unwrap_err();
    assert!(trouble.is_passing(), "{trouble}");
}

#[test]
fn a_book_that_became_another_one_since_the_list_is_not_taken() {
    let world = world("changed");
    let id = world.state.lock().put("Sea.epub", b"the sea", &[]);
    let (device, file) = (world.device("pc"), world.file("Sea.epub"));
    let becomes = |bytes: &[u8]| world.state.lock().files.get_mut(&id).unwrap().bytes = bytes.into();
    for other in [&b"the great sea"[..], b"a", b"the lake"] {
        becomes(other);
        assert_eq!(code(download(&device, &file, &mut |_, _| true)), Code::Changed);
    }
    becomes(b"the sun");
    assert_eq!(code(download(&device, &file, &mut |_, _| true)), Code::Changed, "as long, and only its hash tells");
    assert_eq!(code(device.read(&File { size: 40, ..file.clone() }, 20, Some(4)).map(|_| ())), Code::Changed, "nothing lies there any more");
    world.state.lock().files.remove(&id);
    assert_eq!(code(download(&device, &file, &mut |_, _| true)), Code::Vanished);
    // An id out of a damaged list leads to no other address.
    let odd = File { key: "../../../token?".into(), ..file };
    assert_eq!(code(download(&device, &odd, &mut |_, _| true)), Code::Vanished);
}

#[test]
fn a_part_of_a_book_is_read_without_the_rest() {
    let world = world("part");
    let whole = book(200_000);
    world.state.lock().put("Sea.epub", &whole, &[]);
    let (device, file) = (world.device("pc"), world.file("Sea.epub"));
    let part = |start: u64, len: Option<u64>| {
        let mut reply = device.read(&file, start, len).unwrap();
        let mut bytes = Vec::new();
        reply.body.read_to_end(&mut bytes).unwrap();
        assert_eq!(reply.size, 200_000);
        (reply.start, bytes)
    };
    assert!(part(70_000, Some(5_000)) == (70_000, whole[70_000..75_000].to_vec()));
    assert!(part(199_000, Some(5_000)) == (199_000, whole[199_000..].to_vec()));
    assert!(part(150_000, None) == (150_000, whole[150_000..].to_vec()));
    assert!(part(0, None) == (0, whole.clone()));
    assert_eq!(world.state.lock().downloads, 4);
    assert_eq!(part(200_000, None), (200_000, vec![]), "nobody has to be asked for that");
    assert_eq!(world.state.lock().downloads, 4);
}

#[test]
fn a_book_is_sent_in_pieces_into_the_folder_and_can_be_stopped() {
    let world = world("send");
    let device = world.device("pc");
    let whole = book(3 * KIB * KIB + 5);
    let mib = |count: usize| (count * KIB * KIB) as u64;
    let stopped = device.put_book_with("Sea.epub", whole.clone(), &mut |there, _| there < mib(2));
    assert_eq!(code(stopped), Code::Stopped);
    assert!(world.state.lock().named("Sea.epub").is_empty(), "half a book is none");
    let mut told = Vec::new();
    device.put_book_with("Sea.epub", whole.clone(), &mut |there, of| {
        told.push(there);
        of == whole.len() as u64
    }).unwrap();
    assert_eq!(told, [0, mib(1), mib(2), mib(3), whole.len() as u64]);
    let state = world.state.lock();
    let (folders, files) = (state.named("Orbit Reader"), state.named("Sea.epub"));
    assert_eq!((folders.len(), files.len()), (1, 1));
    assert_eq!(folders[0].properties["orbit"], "folder");
    let file = files[0];
    assert!(file.bytes == whole);
    assert_eq!((file.properties["orbit"].as_str(), &file.properties["dbx"]), ("book", &content_hash(&whole)));
    assert_eq!((state.files[&file.parents[0]].name.as_str(), file.mime.as_str()), ("Orbit Reader", "application/octet-stream"));
}

#[test]
fn an_upload_goes_on_after_what_has_arrived_and_not_after_what_was_sent() {
    let world = world("takes");
    let whole = book(2 * KIB * KIB + 77);
    // It takes only a part of each piece, says no in between, and loses one of its answers.
    {
        let mut state = world.state.lock();
        state.takes = Some(300_000);
        state.lost.extend(["PUT ".to_owned(), "PUT ".to_owned()]);
    }
    let device = world.device("pc");
    let mut told = Vec::new();
    let busy = world.state.clone();
    device.put_book_with("Sea.epub", whole.clone(), &mut |there, _| {
        if told.len() == 6 {
            busy.lock().limited.extend([503, 429, 403]);
        }
        told.push(there);
        true
    }).unwrap();
    assert!(told.is_sorted(), "{told:?}");
    let state = world.state.lock();
    assert!(state.named("Sea.epub").len() == 1 && state.named("Sea.epub")[0].bytes == whole);
    assert!(state.limited.is_empty() && state.lost.is_empty());
}

#[test]
fn an_upload_survives_a_token_that_ends_and_begins_anew_when_drive_has_forgotten_it() {
    let world = world("forgotten");
    let (device, whole) = (world.device("pc"), book(2 * KIB * KIB));
    let (state, mut told) = (world.state.clone(), Vec::new());
    device.put_book_with("Sea.epub", whole.clone(), &mut |there, _| {
        told.push(there);
        match told.len() {
            2 => state.lock().expire_tokens(),
            3 => state.lock().forget_uploads(),
            _ => {}
        }
        true
    }).unwrap();
    let state = world.state.lock();
    assert!(state.named("Sea.epub").len() == 1 && state.named("Sea.epub")[0].bytes == whole);
    assert_eq!((state.issued(), state.count("POST /upload")), (2, 1));
    drop(state);
    // Forgotten after the first piece: it is sent once more from the beginning.
    let whole = book(3 * KIB * KIB);
    let (state, mut told) = (world.state.clone(), Vec::new());
    device.put_book_with("Lake.epub", whole.clone(), &mut |there, _| {
        if told.len() == 1 {
            state.lock().forget_uploads();
        }
        told.push(there);
        true
    }).unwrap();
    let state = world.state.lock();
    assert!(state.named("Lake.epub").len() == 1 && state.named("Lake.epub")[0].bytes == whole);
    assert_eq!(state.count("POST /upload"), 3, "one for the sea, two for the lake");
}

#[test]
fn whoever_sends_at_the_same_time_makes_one_folder_and_one_file_of_a_book() {
    let world = world("together");
    let device = world.device("pc");
    std::thread::scope(|scope| {
        for (name, contents) in [("Sea.epub", "the sea"), ("Sea.epub", "the sea"), ("Lake.epub", "the lake"), ("Sea.epub", "the sea")] {
            let device = &device;
            scope.spawn(move || device.put_book(name, contents.into()).unwrap());
        }
    });
    let state = world.state.lock();
    assert_eq!((state.named("Orbit Reader").len(), state.named("Sea.epub").len(), state.named("Lake.epub").len()), (1, 1, 1));
    assert_eq!(state.issued(), 1, "and all of them asked for one token");
}

#[test]
fn a_lost_answer_makes_no_second_file() {
    // What is lost, how often in a row, and whether the same call gets over it.
    let cases = [("generateIds", 1, false), ("POST /upload", 1, false), ("POST /drive", 1, false), ("PUT ", 1, true), ("PUT ", 6, false)];
    for (part, times, alone) in cases {
        let world = world("lost");
        world.state.lock().lost = std::iter::repeat_n(part.to_owned(), times).collect();
        let device = world.device("pc");
        let first = device.put_book("Sea.epub", b"the sea".to_vec());
        assert_eq!(first.is_ok(), alone, "{part} {times}");
        // The lists do not show yet what has got through, and the program did not end meanwhile.
        world.state.lock().late = 1;
        device.put_book("Sea.epub", b"the sea".to_vec()).unwrap();
        // Or it did: then the list tells.
        world.device("pc").put_book("Sea.epub", b"the sea".to_vec()).unwrap();
        let state = world.state.lock();
        assert_eq!((state.named("Sea.epub").len(), state.named("Orbit Reader").len()), (1, 1), "{part} {times}");
        assert_eq!(state.named("Sea.epub")[0].bytes, b"the sea");
        assert!(state.lost.is_empty(), "{part} {times}");
    }
}

#[test]
fn a_book_that_is_there_is_not_sent_again_and_no_other_one_is_written_over() {
    let world = world("again");
    let device = world.device("pc");
    device.put_book("Sea.epub", b"the sea".to_vec()).unwrap();
    device.put_book("Sea.epub", b"the sea".to_vec()).unwrap();
    device.put_book("The sea, for summer.epub", b"the sea".to_vec()).unwrap();
    assert_eq!(world.state.lock().writes, BTreeMap::from([("Sea.epub".to_owned(), 1)]));
    let other = device.put_book("sea.EPUB", b"the lake".to_vec()).unwrap_err();
    assert_eq!((other.code, other.with[1].1.as_str()), (Code::OtherFile, "sea.EPUB"));
    device.put_book("Part 1/2: up.epub", b"up".to_vec()).unwrap();
    for odd in ["Sea.rtf", "Sea", "", "a\nb.epub"] {
        assert_eq!(code(device.put_book(odd, b"b".to_vec())), Code::BadName);
    }
    // Two with one name lie there: either of them is there, and no third one comes to them.
    world.state.lock().put("Sea.epub", b"the lake", &[]);
    device.put_book("Sea.epub", b"the lake".to_vec()).unwrap();
    assert_eq!(code(device.put_book("Sea.epub", b"the river".to_vec())), Code::OtherFile);
    assert_eq!(world.state.lock().writes.len(), 2);
}

#[test]
fn a_book_in_the_bin_is_sent_anew() {
    let world = world("bin");
    let device = world.device("pc");
    let throw_away = || world.state.lock().files.values_mut().filter(|file| file.name == "Sea.epub").for_each(|file| file.trashed = true);
    device.put_book("Sea.epub", b"the sea".to_vec()).unwrap();
    throw_away();
    assert!(device.books().unwrap().is_empty());
    device.put_book("Sea.epub", b"the sea".to_vec()).unwrap();
    assert_eq!(world.state.lock().named("Sea.epub").len(), 1);
    // It got through, nobody heard of it, and it was thrown away: the same id does not count as sent.
    throw_away();
    world.state.lock().lost = std::iter::repeat_n("PUT ".to_owned(), 6).collect();
    assert!(device.put_book("Sea.epub", b"the sea".to_vec()).unwrap_err().is_passing());
    throw_away();
    device.put_book("Sea.epub", b"the sea".to_vec()).unwrap();
    assert_eq!(world.state.lock().named("Sea.epub").len(), 1);
    // The whole folder goes the same way, and a new one is made.
    world.state.lock().files.values_mut().for_each(|file| file.trashed = true);
    device.put_book("Sea.epub", b"the sea".to_vec()).unwrap();
    let state = world.state.lock();
    let file = state.named("Sea.epub")[0];
    assert!(!state.files[&file.parents[0]].trashed);
}

// ---------------------------------------------------------------- limits and the sign-in

#[test]
fn a_busy_drive_is_asked_again_a_few_times_and_then_left_alone() {
    let world = world("busy");
    world.state.lock().put("Sea.epub", b"the sea", &[]);
    let device = world.device("pc");
    world.state.lock().limited.extend([403, 429, 503]);
    assert_eq!(device.books().unwrap().len(), 1);
    assert_eq!(world.state.lock().asked.len(), 5, "a token, three times no and once yes");
    world.state.lock().limited.extend([403; 9]);
    let trouble = device.books().unwrap_err();
    assert!(trouble.is_passing());
    assert_eq!((trouble.code, &trouble.with[1]), (Code::Busy, &("status", "403".to_owned())));
    assert_eq!(world.state.lock().limited.len(), 5, "four requests and no more");
    world.state.lock().limited.clear();
    world.state.lock().trouble = Some("alt=media".into());
    let file = device.books().unwrap().remove(0);
    assert_eq!(code(download(&device, &file, &mut |_, _| true)), Code::Busy);
}

#[test]
fn a_full_drive_is_no_reason_to_try_again() {
    let world = world("full");
    let device = world.device("pc");
    tell(&device, 1.);
    world.state.lock().full = true;
    world.state.lock().asked.clear();
    assert_eq!(code(device.put_book("Sea.epub", b"the sea".to_vec())), Code::Full);
    let heard = device.hear(&BTreeSet::new()).unwrap();
    assert_eq!(code(device.tell(&snapshot(2.), &heard)), Code::Full);
    assert_eq!(world.state.lock().count("uploadType"), 2, "once for each");
    // There is room again.
    world.state.lock().full = false;
    device.put_book("Sea.epub", b"the sea".to_vec()).unwrap();
    tell(&device, 2.);
    assert_eq!(world.state.lock().named("orbit-progress-v1.pc.json").len(), 1);
}

#[test]
fn a_token_that_ends_during_a_round_is_renewed_and_a_sign_in_that_ends_is_said() {
    let world = world("out");
    let (phone, pc) = (world.device("phone"), world.device("pc"));
    tell(&phone, 1.);
    let counts = || {
        let state = world.state.lock();
        (state.issued(), state.refused)
    };
    assert_eq!(counts(), (1, 0));
    // One request more, the list, then the token ends.
    phone.books().unwrap();
    world.state.lock().tokens_last = Some(1);
    let heard = phone.hear(&BTreeSet::new()).unwrap();
    assert_eq!((heard.files.len(), counts()), (1, (2, 1)));
    // The person has taken back what he allowed.
    world.state.lock().signed_out = true;
    world.state.lock().tokens_last = Some(1);
    let trouble = phone.hear(&BTreeSet::new()).map(|_| ()).unwrap_err();
    assert!(!trouble.is_passing());
    assert_eq!(code::<()>(Err(trouble)), Code::SignedOut);
    assert_eq!(code(phone.tell(&snapshot(2.), &heard)), Code::SignedOut);
    assert_eq!(code(pc.books()), Code::SignedOut);
    assert_eq!(world.state.lock().writes["orbit-progress-v1.phone.json"], 1, "nothing was written");
    // He signs in again.
    world.state.lock().signed_out = false;
    tell(&phone, 2.);
    assert_eq!(world.state.lock().writes["orbit-progress-v1.phone.json"], 2);
}

#[test]
fn without_a_network_there_is_a_session_and_it_says_so_at_once() {
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let config = Config { client_id: "pc".into(), client_secret: "said".into(), test_server: Some(format!("http://127.0.0.1:{port}")) };
    let device = Drive::open(&config, renewing(&config, "refresh").unwrap(), "pc").unwrap();
    let begun = std::time::Instant::now();
    for trouble in [device.books().map(|_| ()), device.put_book("Sea.epub", b"the sea".to_vec()), device.hear(&BTreeSet::new()).map(|_| ())] {
        let trouble = trouble.unwrap_err();
        assert!(trouble.is_passing() && trouble.code == Code::Offline, "{trouble}");
        assert!(!trouble.to_string().contains("http"), "the address is nothing for a log: {trouble}");
    }
    assert!(begun.elapsed().as_secs() < 20);
}

/// Access as a phone has it from its system: nobody renews anything with a refresh token.
struct Lent(mock::Shared, std::sync::Mutex<String>);

impl Access for Lent {
    fn token(&self, refused: Option<&str>) -> Result<String, Trouble> {
        let mut token = self.1.lock().unwrap();
        if token.is_empty() || refused == Some(&token) {
            *token = self.0.lock().lend("phone");
        }
        Ok(token.clone())
    }
}

#[test]
fn access_may_come_from_the_system_and_every_app_sees_the_files_of_the_others() {
    let world = world("lent");
    let phone = Drive::open(&world.config, Arc::new(Lent(world.state.clone(), Default::default())), "phone").unwrap();
    phone.put_book("Sea.epub", b"the sea".to_vec()).unwrap();
    world.state.lock().expire_tokens();
    phone.put_book("Lake.epub", b"the lake".to_vec()).unwrap();
    assert_eq!(world.state.lock().count("/token"), 0);
    let pc = world.device("pc");
    assert_eq!(pc.books().unwrap().len(), 2);
    pc.put_book("River.epub", b"the river".to_vec()).unwrap();
    assert_eq!(world.state.lock().named("Orbit Reader").len(), 1, "one folder for all");
    // If Google kept them apart, each would see only its own.
    world.state.lock().apart = true;
    assert_eq!((pc.books().unwrap().len(), phone.books().unwrap().len()), (1, 2));
}

// ---------------------------------------------------------------- the progress of all devices

#[test]
fn every_device_writes_a_file_of_its_own_and_hears_all_others() {
    let world = world("places");
    let (phone, tablet) = (world.device("phone"), world.device("tablet"));
    let known = |parts: &[f64]| parts.iter().map(|part| books::digest(&serde_json::to_vec(&snapshot(*part)).unwrap())).collect::<BTreeSet<_>>();
    // For the first time: there is nothing, not even a folder.
    let nothing = tell(&phone, 1.);
    assert!(nothing.files.is_empty() && nothing.listed.is_empty() && nothing.own.is_empty() && nothing.broken.is_empty());
    let first = world.state.lock().named("orbit-progress-v1.phone.json")[0].clone();
    assert_eq!((first.properties["orbit"].as_str(), first.properties["device"].as_str()), ("progress", "phone"));
    // And again: the same file, with other contents.
    let heard = phone.hear(&known(&[1.])).unwrap();
    assert!(heard.files.is_empty() && heard.listed == known(&[1.]));
    assert_eq!(phone.tell(&snapshot(2.), &heard).unwrap(), Told::Saved(known(&[2.]).pop_first().unwrap()));
    // The tablet hears of it, and writes its own.
    let heard = tell(&tablet, 3.);
    assert_eq!(heard.files.iter().map(|(_, snapshot)| seconds(snapshot)).collect::<Vec<_>>(), [2.]);
    let heard = phone.hear(&known(&[2.])).unwrap();
    assert_eq!((heard.files.len(), &heard.files[0].0, seconds(&heard.files[0].1)), (1, known(&[3.]).first().unwrap(), 3.));
    assert_eq!(heard.listed, known(&[2., 3.]));
    // Both know the same now, their files are equal to the byte: nothing goes to and fro any more.
    phone.tell(&snapshot(3.), &heard).unwrap();
    let done = |state: &mock::State| (state.downloads, state.writes.clone());
    let before = done(&world.state.lock());
    for device in [&phone, &tablet, &phone] {
        let heard = device.hear(&known(&[3.])).unwrap();
        assert!(heard.files.is_empty());
        device.tell(&snapshot(3.), &heard).unwrap();
    }
    let state = world.state.lock();
    assert_eq!(done(&state), before);
    assert_eq!(state.writes, BTreeMap::from([("orbit-progress-v1.phone.json".into(), 3), ("orbit-progress-v1.tablet.json".into(), 1)]));
    assert_eq!((state.named("orbit-progress-v1.phone.json").len(), state.named("Orbit Reader").len()), (1, 1));
    // A checker finds them on the disk.
    let id = state.files.iter().find(|(_, file)| file.name.contains("tablet")).unwrap().0;
    assert_eq!(fs::read(world.root.join("Drive").join(id).join("orbit-progress-v1.tablet.json")).unwrap(), serde_json::to_vec(&snapshot(3.)).unwrap());
}

#[test]
fn equal_files_of_two_devices_are_read_once() {
    let world = world("equal");
    tell(&world.device("phone"), 1.);
    tell(&world.device("tablet"), 1.);
    let before = world.state.lock().downloads;
    let heard = world.device("pc").hear(&BTreeSet::new()).unwrap();
    assert_eq!((heard.files.len(), heard.listed.len()), (1, 1));
    assert_eq!(world.state.lock().downloads - before, 1);
}

#[test]
fn a_damaged_progress_file_of_somebody_else_stops_nobody() {
    let world = world("damaged");
    tell(&world.device("phone"), 1.);
    {
        let mut state = world.state.lock();
        state.put("orbit-progress-v1.tablet.json", b"{\"version\":1,", &[("orbit", "progress"), ("device", "tablet")]);
        state.put("orbit-progress-v1.later.json", br#"{"version":2,"progress":[]}"#, &[]);
        state.put("orbit-progress-v1.large.json", &vec![b' '; 8_000_001], &[]);
    }
    let pc = world.device("pc");
    let before = world.state.lock().downloads;
    let heard = pc.hear(&BTreeSet::new()).unwrap();
    assert_eq!((heard.files.len(), heard.listed.len()), (1, 4));
    let codes: Vec<Code> = heard.broken.iter().map(|trouble| trouble.code).collect();
    assert_eq!(codes, [Code::ProgressUnknown, Code::ProgressUnknown, Code::ProgressTooLarge]);
    assert!(heard.broken[0].detail.starts_with("orbit-progress-v1.tablet.json: "), "{}", heard.broken[0]);
    assert_eq!(world.state.lock().downloads - before, 3, "what is too large is not even fetched");
    pc.tell(&snapshot(1.), &heard).unwrap();
    // Its device is none of our affair: the file stays as it was. Once known it costs nothing.
    assert_eq!(world.state.lock().named("orbit-progress-v1.tablet.json")[0].bytes, b"{\"version\":1,");
    let before = world.state.lock().downloads;
    assert!(pc.hear(&heard.listed).unwrap().broken.len() <= 1);
    assert_eq!(world.state.lock().downloads, before);
}

#[test]
fn a_progress_file_is_found_by_its_mark_and_by_its_name() {
    let world = world("renamed");
    let phone = world.device("phone");
    tell(&phone, 1.);
    // Somebody tidies up his Drive; and another file has lost its mark.
    world.state.lock().files.values_mut().filter(|file| file.name.contains("phone")).for_each(|file| file.name = "What is this.json".into());
    world.state.lock().put("orbit-progress-v1.tablet.json", &serde_json::to_vec(&snapshot(5.)).unwrap(), &[]);
    let heard = world.device("pc").hear(&BTreeSet::new()).unwrap();
    assert_eq!(heard.files.iter().map(|(_, snapshot)| seconds(snapshot)).collect::<Vec<_>>(), [1., 5.]);
    // The phone goes on with its own.
    tell(&phone, 2.);
    let state = world.state.lock();
    assert_eq!((state.writes["What is this.json"], state.named("orbit-progress-v1.phone.json").len()), (1, 0));
}

#[test]
fn two_files_of_one_device_become_one() {
    let world = world("twins");
    let name = "orbit-progress-v1.phone.json";
    let (first, second) = {
        let mut state = world.state.lock();
        let mut put = |seconds| state.put(name, &serde_json::to_vec(&snapshot(seconds)).unwrap(), &[]);
        (put(4.), put(6.))
    };
    let phone = world.device("phone");
    let heard = phone.hear(&BTreeSet::new()).unwrap();
    assert_eq!((heard.files.len(), heard.own.len(), &heard.own[0].key), (2, 2, &first), "both may know something");
    phone.tell(&snapshot(6.), &heard).unwrap();
    let state = world.state.lock();
    assert!(!state.files[&first].trashed && state.files[&second].trashed);
    assert_eq!(state.files[&first].bytes, serde_json::to_vec(&snapshot(6.)).unwrap());
}

#[test]
fn a_file_of_this_device_that_cannot_be_read_is_not_written_over() {
    let world = world("unread");
    let name = "orbit-progress-v1.phone.json";
    let odd = world.state.lock().put(name, br#"{"version":2,"progress":[]}"#, &[]);
    let phone = world.device("phone");
    let heard = tell(&phone, 1.);
    assert_eq!((heard.own.len(), heard.own_broken.len(), heard.broken.len()), (0, 1, 1));
    {
        let state = world.state.lock();
        assert!(state.files[&odd].trashed && state.files[&odd].bytes.starts_with(b"{\"version\":2"), "it can still be brought back");
        assert_eq!((state.named(name).len(), &state.named(name)[0].bytes), (1, &serde_json::to_vec(&snapshot(1.)).unwrap()));
    }
    let heard = phone.hear(&BTreeSet::new()).unwrap();
    assert!(heard.own.len() == 1 && heard.broken.is_empty());
}

#[test]
fn the_first_progress_file_is_not_made_twice_when_the_answer_is_lost() {
    let world = world("first");
    let phone = world.device("phone");
    world.state.lock().lost = std::iter::repeat_n("PUT ".to_owned(), 6).collect();
    let heard = phone.hear(&BTreeSet::new()).unwrap();
    assert!(phone.tell(&snapshot(1.), &heard).unwrap_err().is_passing());
    // The next round: the list does not show it yet, and there is more to tell.
    world.state.lock().late = 2;
    let heard = phone.hear(&BTreeSet::new()).unwrap();
    assert!(heard.own.is_empty());
    phone.tell(&snapshot(2.), &heard).unwrap();
    {
        let state = world.state.lock();
        let there = state.named("orbit-progress-v1.phone.json");
        assert_eq!((there.len(), &there[0].bytes), (1, &serde_json::to_vec(&snapshot(2.)).unwrap()));
    }
    // Deleted between the hearing and the telling: it is written anew.
    let heard = phone.hear(&BTreeSet::new()).unwrap();
    assert_eq!(heard.own.len(), 1);
    world.state.lock().files.retain(|_, file| file.name == "Orbit Reader");
    phone.tell(&snapshot(3.), &heard).unwrap();
    assert_eq!(world.state.lock().named("orbit-progress-v1.phone.json").len(), 1);
}

#[test]
fn a_progress_file_that_does_not_arrive_is_an_error_and_no_broken_file() {
    let world = world("arrives");
    tell(&world.device("phone"), 1.);
    let pc = world.device("pc");
    world.state.lock().cut = Some(20);
    assert_eq!(code(pc.hear(&BTreeSet::new()).map(|_| ())), Code::BrokenOff);
    world.state.lock().cut = None;
    world.state.lock().lost.push_back("alt=media".into());
    assert!(pc.hear(&BTreeSet::new()).map(|_| ()).unwrap_err().is_passing());
    assert_eq!(pc.hear(&BTreeSet::new()).unwrap().files.len(), 1);
}

#[test]
fn of_the_small_files_of_the_app_the_last_one_holds() {
    let world = world("app");
    let (phone, tablet) = (world.device("phone"), world.device("tablet"));
    let name = "orbit-settings-v1.json";
    assert_eq!(phone.app_file(name).unwrap(), None);
    phone.put_app_file(name, b"{\"a\":1}".to_vec()).unwrap();
    tablet.put_app_file(name, b"{\"a\":2}".to_vec()).unwrap();
    let (bytes, modified) = phone.app_file(name).unwrap().unwrap();
    assert!(bytes == b"{\"a\":2}" && modified > 1_700_000_000);
    assert_eq!(world.state.lock().named(name).len(), 1);
    // Two devices have made one at the same time.
    world.state.lock().put(name, b"{\"a\":3}", &[]);
    assert_eq!(tablet.app_file(name).unwrap().unwrap().0, b"{\"a\":3}");
    phone.put_app_file("orbit-it's \u{444}.json", b"{}".to_vec()).unwrap();
    assert_eq!(tablet.app_file("orbit-it's \u{444}.json").unwrap().unwrap().0, b"{}");
    for foreign in ["Sea.epub", "orbit-progress-v1.json", "orbit-progress-v1.phone.json", "orbit-../a", ""] {
        assert_eq!(code(phone.app_file(foreign)), Code::BadName);
        assert_eq!(code(phone.put_app_file(foreign, vec![])), Code::BadName);
    }
    assert_eq!(code(phone.put_app_file(name, vec![0; 1_000_001])), Code::CloudTooLarge);
}

// ---------------------------------------------------------------- signing in

/// Opens the page as a browser does, and gives the address it is sent back to.
fn browse(url: &str) -> String {
    let reply = orbit_core::http::client().unwrap().get(url).send().unwrap();
    assert_eq!(reply.status().as_u16(), 302);
    reply.headers()["Location"].to_str().unwrap().strip_prefix("http://127.0.0.1:5000").unwrap().to_owned()
}

#[test]
fn a_browser_brings_a_code_that_only_this_sign_in_can_use() {
    let world = world("browser");
    let redirect = "http://127.0.0.1:5000";
    let login = begin_login(&world.config, redirect).unwrap();
    let back = browse(&login.url);
    let other = begin_login(&world.config, redirect).unwrap();
    assert!(other.brought(&back) == Brought::Nothing && login.brought("/favicon.ico") == Brought::Nothing);
    let Brought::Code(code_brought) = login.brought(&back) else { panic!("no code") };
    assert_eq!(code_brought, "mock-code");
    // Somebody has seen the code, but he has not begun this.
    assert_eq!(code(finish_login(&world.config, &other, &code_brought)), Code::CodeRefused);
    let back = browse(&login.url);
    assert!(login.brought(&back) == Brought::Code("mock-code".into()));
    let token = finish_login(&world.config, &login, "mock-code").unwrap();
    let device = Drive::open(&world.config, renewing(&world.config, &token).unwrap(), "pc").unwrap();
    assert!(device.books().unwrap().is_empty());
    // The person does not want to.
    world.state.lock().person = mock::Person::Refuses;
    assert!(login.brought(&browse(&login.url)) == Brought::Denied);
    assert_eq!(world.state.lock().count("revoke"), 0);
}

#[test]
fn a_short_code_is_asked_for_until_the_person_has_answered() {
    let world = world("short");
    let short = begin_device(&world.config).unwrap();
    assert_eq!((short.code.as_str(), short.every, short.lasts), ("MOCK-CODE", 5, 1_800));
    let poll = || poll_device(&world.config, &short.device);
    let says = |person: mock::Person| world.state.lock().person = person;
    assert!(poll().unwrap() == Polled::Waiting);
    says(mock::Person::Hurried);
    assert!(poll().unwrap() == Polled::Slower);
    says(mock::Person::Refuses);
    assert!(poll().unwrap() == Polled::Denied);
    says(mock::Person::TooLate);
    assert!(poll().unwrap() == Polled::Over);
    // He opens the page and allows it.
    assert!(orbit_core::http::client().unwrap().get(&short.page).send().unwrap().status().is_success());
    let Polled::In(token) = poll().unwrap() else { panic!("not in") };
    let device = Drive::open(&world.config, renewing(&world.config, &token).unwrap(), "tablet").unwrap();
    assert!(device.books().unwrap().is_empty());
    assert_eq!(code(poll_device(&world.config, "another").map(|_| ())), Code::CodeRefused);
}

#[test]
fn a_program_without_its_words_says_so_and_never_prints_them() {
    let none = Config { client_id: "id-of-the-client".into(), ..Config::default() };
    assert_eq!(code(begin_login(&none, "http://127.0.0.1:5000").map(|_| ())), Code::NoKey);
    assert_eq!(code(begin_device(&none).map(|_| ())), Code::NoKey);
    assert_eq!(code(renewing(&none, "refresh").map(|_| ())), Code::NoKey);
    let both = Config { client_secret: "the-secret".into(), ..none };
    let printed = format!("{both:?}");
    assert!(!printed.contains("the-secret") && !printed.contains("id-of-the-client"), "{printed}");
    let login = begin_login(&both, "http://127.0.0.1:5000").unwrap();
    assert!(login.url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?client_id=id-of-the-client&"));
    assert!(!login.url.contains("the-secret"));
    // A stored address never leads tokens away from this device.
    for server in ["https://evil.example", "http://192.168.1.2:80", "http://127.0.0.1.evil.example"] {
        let away = Config { test_server: Some(server.into()), ..both.clone() };
        assert!(begin_login(&away, "http://127.0.0.1:5000").is_err() && renewing(&away, "refresh").is_err());
    }
}

// ---------------------------------------------------------------- both on one port

#[test]
fn one_server_stands_in_for_both_clouds() {
    let root = folder("both");
    fs::create_dir_all(root.join("Apps/Books")).unwrap();
    fs::create_dir_all(root.join("Drive/lake")).unwrap();
    let (sea, lake) = (book(200_000), book(150_000));
    fs::write(root.join("Apps/Books/Sea.epub"), &sea).unwrap();
    fs::write(root.join("Drive/lake/Lake.epub"), &lake).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let test_server = Some(format!("http://{}", listener.local_addr().unwrap()));
    let (there, dropbox, google) = (root.clone(), clouds::dropbox::Shared::default(), mock::Shared::default());
    let states = (dropbox.clone(), google.clone());
    std::thread::spawn(move || clouds::serve(there, listener, states.0, states.1));
    let config = Config { client_id: "pc".into(), client_secret: "said".into(), test_server: test_server.clone() };
    let drive = Drive::open(&config, renewing(&config, "refresh").unwrap(), "pc").unwrap();
    let config = dropbox::Config { app_key: "mock".into(), enabled: true, test_server, ..Default::default() };
    let box_ = Dropbox::connect(&config, "refresh").unwrap();
    let (here, there) = (box_.books().unwrap(), drive.books().unwrap());
    assert_eq!((here.len(), here[0].name.as_str()), (1, "Sea.epub"));
    assert_eq!((there.len(), there[0].name.as_str(), there[0].key.as_str()), (1, "Lake.epub", "lake"));
    // The network of a check is that of both.
    (dropbox.lock().cut, google.lock().cut) = (Some(90_000), Some(90_000));
    assert!(download(&box_, &here[0], &mut |_, _| true).unwrap() == sea);
    assert!(download(&drive, &there[0], &mut |_, _| true).unwrap() == lake);
    // A server that is started again finds everything.
    drive.put_book("River.epub", b"the river".to_vec()).unwrap();
    let mut again = mock::State::default();
    again.open(&root);
    let river = again.named("River.epub")[0];
    assert_eq!((river.bytes.as_slice(), again.named("Lake.epub").len()), (&b"the river"[..], 1));
    assert_eq!(again.files[&river.parents[0]].properties["orbit"], "folder");
}

#[test]
fn what_drive_says_is_told_by_a_code() {
    // The names stand in files of settings and of the words.
    assert_eq!(Kind::ALL.map(Kind::key), ["dropbox", "drive"]);
    assert_eq!(serde_json::to_string(&Kind::Drive).unwrap(), "\"drive\"");
    let world = world("codes");
    world.state.lock().put("Sea.epub", b"the sea", &[]);
    let device = world.device("pc");
    let file = world.file("Sea.epub");
    world.state.lock().files.get_mut(&file.key).unwrap().mime = "application/vnd.google-apps.document".into();
    assert_eq!(code(device.read(&file, 0, None).map(|_| ())), Code::NoRight);
    let person = device.person().unwrap();
    assert_eq!((person.name.as_str(), person.email.as_str()), ("Mock Reader", "reader@example.com"));
}
