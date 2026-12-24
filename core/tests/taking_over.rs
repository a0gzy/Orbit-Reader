//! The library of the old Windows program comes along and both go on: whenever the program is
//! ended meanwhile, and whatever the two read afterwards.
use orbit_core::{
    cloud::sync,
    dropbox::{Config, Dropbox},
    legacy,
    shelf::Shelf,
    statistics::Counters,
};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::Duration,
};

#[path = "../examples/mock_dropbox.rs"]
mod mock;

const FOLDER: &str = "ORBIT_TAKES_OVER_IN";
const BOOKS: usize = 3;
const CHAPTERS: usize = 60;

/// The process that is ended: this very program, started for one test.
#[test]
fn takes_over_in_another_process() {
    if let Some(folder) = std::env::var_os(FOLDER).map(PathBuf::from) {
        legacy::take_over(&folder.join("Data"), &folder.join("Library"), &mut |_, _| {}).unwrap();
    }
}

fn old_library(folder: &Path) {
    let texts = |n: usize| (0..CHAPTERS).map(|c| format!("Книга {n}, глава {c}. ").repeat(200)).collect::<Vec<_>>();
    let book = |n: usize| {
        let chapters: Vec<_> = texts(n).iter().enumerate().map(|(c, text)| json!({"title": format!("Глава {c}"), "text": text})).collect();
        json!({"id": format!("book-{n}"), "title": format!("Книга {n}"), "author": "А", "format": "EPUB", "chapters": chapters})
    };
    let place = |n: usize| {
        json!({"book_id": format!("book-{n}"), "title": "", "chapter": n, "offset": 10 + n, "percent": 0.1, "updated_at": 1_797_000_000,
            "device": "desktop-1", "text_revision": orbit_core::books::text_revision(texts(n).iter().map(String::as_str))})
    };
    let progress: serde_json::Map<_, _> = (0..BOOKS).map(|n| (format!("book-{n}"), place(n))).collect();
    let state = json!({"device": "desktop-1", "generation": 1, "books": (0..BOOKS).map(book).collect::<Vec<_>>(), "progress": progress});
    fs::create_dir_all(folder.join("Data")).unwrap();
    fs::write(folder.join("Data/state.json"), state.to_string()).unwrap();
}

fn fixtures(name: &str) -> PathBuf {
    let folder = PathBuf::from(format!("target/test-fixtures/{name}-{:x}", rand::random::<u64>()));
    fs::create_dir_all(&folder).unwrap();
    fs::canonicalize(folder).unwrap()
}

#[test]
fn the_old_program_and_the_new_one_exchange_like_two_devices() {
    let folder = fixtures("side-by-side");
    old_library(&folder);
    let state = folder.join("Data/state.json");
    let mut old: Value = serde_json::from_slice(&fs::read(&state).unwrap()).unwrap();
    old["reading_seconds"] = json!({"book-0": 600.0, "book-1": 60.0});
    old["reading_words"] = json!({"book-0": 2000, "book-1": 200});
    old["peer_statistics"] = json!({"book-0": {"android-1": {"seconds": 1200.0, "words": 4000}}});
    fs::write(&state, old.to_string()).unwrap();

    // The progress file as version 0.4.0 of the old program and the phone have left it: no
    // hours, no bookmarks with times, no word about when a place was really read.
    let there = folder.join("Dropbox/Apps/Books");
    fs::create_dir_all(&there).unwrap();
    let progress_file = there.join("orbit-progress-v1.json");
    let old_writes = |updated_at: u64, offset: usize, seconds: f64, words: usize| {
        let known = fs::read(&progress_file).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
        let mut file = known.unwrap_or_else(|| json!({"version": 1, "progress": [], "statistics": {}}));
        let mut place = old["progress"]["book-0"].clone();
        (place["updated_at"], place["offset"]) = (updated_at.into(), offset.into());
        file["progress"] = json!([place, old["progress"]["book-1"], old["progress"]["book-2"]]);
        file["statistics"]["book-0"]["android-1"] = json!({"seconds": 1200.0, "words": 4000});
        file["statistics"]["book-0"]["desktop-1"] = json!({"seconds": seconds, "words": words});
        file["statistics"]["book-1"]["desktop-1"] = json!({"seconds": 60.0, "words": 200});
        for unknown in ["history", "marks"] {
            file.as_object_mut().unwrap().remove(unknown);
        }
        fs::write(&progress_file, file.to_string()).unwrap();
    };
    old_writes(1_797_000_000, 10, 600., 2000);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let config = Config { app_key: "mock".into(), test_server: Some(format!("http://{}", listener.local_addr().unwrap())), ..Config::default() };
    let root = folder.join("Dropbox");
    std::thread::spawn(move || mock::serve(root, listener, mock::Shared::default()));
    let client = Dropbox::connect(&config, "refresh").unwrap();

    let library = folder.join("Library");
    legacy::take_over(&folder.join("Data"), &library, &mut |_, _| {}).unwrap();
    let new = Mutex::new(Shelf::open(&library, "desktop").unwrap());
    let exchange = || {
        let round = sync(&new, &client, None, true);
        assert!(round.complete, "{:?}", round.log);
        round
    };
    let total = |id: &str| {
        let mut sum = Counters::default();
        new.lock().unwrap().statistics(id).into_values().for_each(|device| sum.add(device));
        sum
    };
    // All of it is known already: nobody moves, nothing is counted twice.
    for _ in 0..2 {
        let round = exchange();
        assert!(round.moved.is_empty() && round.replaced.is_empty() && round.log.is_empty(), "{:?}", round.log);
        assert_eq!((total("book-0"), total("book-1")), (Counters { seconds: 1800., words: 6000 }, Counters { seconds: 60., words: 200 }));
    }
    // Ten minutes in the old program, then five in the new one, from where the old one stopped.
    old_writes(1_797_100_000, 500, 1200., 4000);
    let round = exchange();
    assert_eq!((round.moved.as_slice(), round.replaced[0].offset), (&["book-0".to_owned()][..], 10));
    assert_eq!(new.lock().unwrap().progress("book-0").unwrap().offset, 500);
    new.lock().unwrap().set_position("book-0", 1, 7).unwrap();
    new.lock().unwrap().add_reading("book-0", 300., 1000, 2026122321).unwrap();
    exchange();
    // What the old one repeats of itself is no news, and it finds the place of the new one there.
    let file: Value = serde_json::from_slice(&fs::read(&progress_file).unwrap()).unwrap();
    let place = file["progress"].as_array().unwrap().iter().find(|place| place["book_id"] == "book-0").unwrap();
    assert_eq!((&place["chapter"], &place["offset"]), (&json!(1), &json!(7)));
    assert_eq!(file["statistics"]["book-0"].as_object().unwrap().len(), 3);
    old_writes(1_797_100_000, 500, 1200., 4000);
    assert!(exchange().moved.is_empty());
    assert_eq!(total("book-0"), Counters { seconds: 1200. + 1200. + 300., words: 9000 });
    fs::remove_dir_all(folder).unwrap();
}

fn is_whole(library: &Path) -> bool {
    let shelf = Shelf::open(library, "desktop").unwrap();
    let ids: Vec<String> = shelf.books().iter().map(|book| book.id.clone()).collect();
    ids.len() == BOOKS
        && ids.iter().all(|id| shelf.progress(id).is_some_and(|place| place.offset == 10 + place.chapter))
        && ids.iter().all(|id| (0..CHAPTERS).all(|n| shelf.chapter(id, n).is_ok_and(|chapter| chapter.text.contains(&format!("глава {n}. ")))))
}

#[test]
fn an_end_at_any_moment_leaves_the_old_library_and_no_half_of_a_new_one() {
    // The library has no folder yet, or the program keeps something in it already.
    for there in [false, true] {
        let folder = fixtures("killed");
        let (old, new) = (folder.join("Data"), folder.join("Library"));
        old_library(&folder);
        if there {
            fs::create_dir_all(&new).unwrap();
            fs::write(new.join("program.json"), "{}").unwrap();
        }
        let state = fs::read(old.join("state.json")).unwrap();
        let (mut ended, mut wait) = (0, 30.);
        loop {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "takes_over_in_another_process"])
                .env(FOLDER, &folder)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            std::thread::sleep(Duration::from_secs_f64(wait / 1000.));
            wait *= 1.4;
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            child.kill().unwrap();
            child.wait().unwrap();
            ended += 1;
            assert_eq!(fs::read_dir(&old).unwrap().count(), 1);
            assert!(fs::read(old.join("state.json")).unwrap() == state);
            // Either it is to be repeated, or it came to its end just before.
            if !legacy::waits(&old, &new) {
                break;
            }
            assert!(!new.join("reading.json").exists(), "a half of it looks like a library");
        }
        assert!(ended > 0, "it was too quick to be ended");
        assert!(is_whole(&new) && !legacy::waits(&old, &new));
        // Nothing of the attempts is left.
        let mut names: Vec<_> = fs::read_dir(&folder).unwrap().flatten().map(|file| file.file_name()).collect();
        names.sort();
        assert_eq!(names, ["Data", "Library"]);
        fs::remove_dir_all(&folder).unwrap();
    }
}
