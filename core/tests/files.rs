//! Books that are not on the shelf yet: downloads that can be watched, stopped and taken up
//! again, and files that lie in a folder of this device.
use orbit_core::{
    books::{self, golden},
    cloud::{self, Covers},
    dropbox::{content_hash, Config, Dropbox},
    partner::{download, Contents, File, Kind},
    shelf::Shelf,
    trouble::Code,
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

#[path = "../examples/mock_dropbox.rs"]
mod mock;

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(format!("target/test-fixtures/{name}-{:x}", rand::random::<u64>()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A Dropbox with one long book, a client for it, its state and the folder of the books.
fn dropbox(name: &str) -> (Dropbox, mock::Shared, PathBuf, Vec<u8>) {
    let root = folder(name);
    let there = root.join("Apps/Books");
    fs::create_dir_all(&there).unwrap();
    let text = (0..40_000).map(|n| format!("Строка {n}. ")).collect::<String>().into_bytes();
    fs::write(there.join("Длинная.txt"), &text).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let config = Config { app_key: "mock".into(), test_server: Some(format!("http://{}", listener.local_addr().unwrap())), ..Config::default() };
    let state = mock::Shared::default();
    let shared = state.clone();
    std::thread::spawn(move || mock::serve(root, listener, shared));
    (Dropbox::connect(&config, "refresh").unwrap(), state, there, text)
}

fn listed(client: &Dropbox) -> File {
    cloud::remote_books(client).unwrap().remove(0)
}

#[test]
fn illustrated_edition_preserves_the_card_history_and_places_across_restarts() {
    use orbit_core::{catalog::Edits, edition::Replacement};
    let dir = folder("illustrated");
    let shelf = Mutex::new(Shelf::open(&dir, "pc").unwrap());
    let old = golden::epub();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&old)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let file = zip.by_index(i).unwrap();
        if file.name() == "OPS/img/pic.png" {
            out.start_file(file.name(), zip::write::SimpleFileOptions::default()).unwrap();
            out.write_all(b"new illustration").unwrap();
        } else {
            out.raw_copy_file(file).unwrap();
        }
    }
    let new = out.finish().unwrap().into_inner();
    let id = {
        let mut s = shelf.lock().unwrap();
        let id = s.add("five.epub", &old).unwrap().id;
        s.set_edits(&id, Edits { series: Some("Series".into()), series_index: Some(5.), tags: Some(vec!["tag".into()]), ..Default::default() }).unwrap();
        s.set_position(&id, 1, 23).unwrap();
        s.toggle_bookmark(&id, 1, 17).unwrap();
        s.add_reading(&id, 120., 456, 2026122609).unwrap();
        id
    };
    let preview = || Replacement::prepare(&shelf, &id, None, Some(("five.epub", new.clone()))).unwrap();
    drop(preview());
    assert_eq!(shelf.lock().unwrap().book(&id).unwrap().file_id(), id);
    assert!(Replacement::prepare(&shelf, &id, None, Some(("bad.epub", vec![0; 31]))).is_err());
    let stale = preview();
    let update = preview();
    assert!(!update.text_changed());
    assert_eq!(update.confirm(&shelf, None).unwrap().id, id);
    assert!(stale.confirm(&shelf, None).is_err());
    drop(shelf);
    let mut s = Shelf::open(&dir, "pc").unwrap();
    assert_eq!(s.add("old.epub", &old).unwrap().id, id);
    assert_eq!(s.add("new.epub", &new).unwrap().id, id);
    assert_eq!(s.books().len(), 1);
    assert_eq!(s.book(&id).unwrap().file_id(), books::digest(&new));
    assert_eq!(s.cards()[0].series_index, Some(5.));
    assert_eq!(s.cards()[0].tags, ["tag"]);
    assert_eq!(s.statistics(&id).values().next().unwrap().words, 456);
    let place = s.progress(&id).unwrap();
    assert_eq!((place.chapter, place.offset), (1, 23));
    assert_eq!(place.bookmarks, [(1, 17)]);
    assert_eq!(fs::read(s.source_path(&id)).unwrap(), new);
    s.read_anew(&id).unwrap();
    s.remove(&id).unwrap();
    assert_eq!(s.add("again.epub", &new).unwrap().id, id);
}

#[test]
fn an_upgrade_offers_a_comparison_without_linking_by_name() {
    let mut shelf = Shelf::open(&folder("upgrade"), "pc").unwrap();
    let id = shelf.add("story.txt", b"Original story").unwrap().id;
    let file = File { cloud: Kind::Dropbox, name: "story.txt".into(), key: "id:one".into(), version: "2".into(),
        contents: Contents::of(b"Another story"), size: 13, modified: 0 };
    let files = std::slice::from_ref(&file);
    assert_eq!(shelf.edition_offers(files)[0].0, id);
    assert_eq!(shelf.book(&id).unwrap().file_id(), id);
    let other = shelf.add("story.txt", b"A third story").unwrap().id;
    assert!(shelf.edition_offers(files).is_empty());
    shelf.hide(&other).unwrap();
    assert_eq!(shelf.edition_offers(files).len(), 1);
    let before = File { contents: Contents::of(b"Original story"), version: "1".into(), ..file.clone() };
    cloud::follow_names(&mut shelf, &[before]).unwrap();
    let moved = File { name: "renamed.txt".into(), ..file };
    assert_eq!(shelf.edition_offers(&[moved])[0].0, id);
}

#[test]
fn conditional_dropbox_update_is_shared_and_never_overwrites_a_rival() {
    use orbit_core::edition::Replacement;
    let (client, _, there, _) = dropbox("editions");
    let file = listed(&client);
    let open = || Mutex::new(Shelf::open(&folder("editions-device"), "test").unwrap());
    let (pc, phone, tablet) = (open(), open(), open());
    let get = |shelf| cloud::download_with(shelf, &client, &listed(&client), &mut |_, _| true).unwrap().id;
    let id = get(&pc);
    assert_eq!(get(&phone), id);
    let prepare = |text: &str| Replacement::prepare(&pc, &id, Some(&client), Some(("book.txt", text.as_bytes().to_vec()))).unwrap();
    let pending = prepare("The new edition of the book.");
    assert!(pending.publishes() && pending.text_changed());
    let path = there.join(&file.name);
    fs::write(&path, "Another device has already changed this file.").unwrap();
    {
        let current = listed(&client);
        let files = std::slice::from_ref(&current);
        let mut local = phone.lock().unwrap();
        let offers = local.edition_offers(files);
        assert_eq!(offers.len(), 1);
        assert!(!offers[0].2);
        local.defer_edition(&id, &current.version).unwrap();
        assert!(local.edition_offers(files)[0].2);
    }
    assert!(pending.confirm(&pc, Some(&client)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "Another device has already changed this file.");
    assert_eq!(pc.lock().unwrap().book(&id).unwrap().file_id(), id);
    let pull = |shelf| Replacement::prepare(shelf, &id, Some(&client), None).unwrap().confirm(shelf, Some(&client)).unwrap();
    pull(&pc);
    let text = "Final edition of the book.";
    prepare(text).confirm(&pc, Some(&client)).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    assert!(!phone.lock().unwrap().edition_offers(&[listed(&client)])[0].2);
    assert_eq!(pull(&phone).file_id(), books::digest(text.as_bytes()));
    assert!(phone.lock().unwrap().edition_offers(&[listed(&client)]).is_empty());
    assert_eq!(get(&tablet), id);
    assert_eq!(get(&tablet), id);
    assert_eq!(tablet.lock().unwrap().books().len(), 1);
}

#[test]
fn a_different_text_moves_the_bookmark_and_a_hidden_book_is_never_claimed() {
    use orbit_core::edition::Replacement;
    let dir = folder("new-text");
    let mut shelf = Shelf::open(&dir, "test").unwrap();
    let story = (1..=90).map(|i| format!("Paragraph number {i} is at the beginning of a long line.\n")).collect::<String>();
    let id = shelf.add("story.txt", story.as_bytes()).unwrap().id;
    let old_text = shelf.chapter(&id, 0).unwrap().text;
    let offset = old_text.find("number 50").unwrap();
    shelf.set_position(&id, 0, offset).unwrap();
    shelf.toggle_bookmark(&id, 0, offset).unwrap();
    let unrelated = b"A different book on the shelf.";
    let other = shelf.add("other.txt", unrelated).unwrap().id;
    shelf.hide(&other).unwrap();
    let shelf = Mutex::new(shelf);
    assert!(Replacement::prepare(&shelf, &id, None, Some(("story.txt", unrelated.to_vec()))).is_err());
    let new = format!("New introduction.\n{story}").into_bytes();
    let update = Replacement::prepare(&shelf, &id, None, Some(("story.txt", new))).unwrap();
    assert!(update.text_changed());
    update.confirm(&shelf, None).unwrap();
    let s = Shelf::open(&dir, "test").unwrap();
    let moved = s.chapter(&id, 0).unwrap().text.find("number 50").unwrap();
    assert!(moved > offset);
    let page = s.progress(&id).unwrap();
    assert_eq!(page.offset, moved);
    assert_eq!(page.bookmarks, [(0, moved)]);
}

#[test]
fn chapter_778_survives_an_illustration_update_and_an_offline_reader() {
    use orbit_core::{catalog::Edits, edition::Replacement};
    fn volume(picture: &[u8]) -> Vec<u8> {
        let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let mut add = |name: &str, data: &[u8]| {
            archive.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            archive.write_all(data).unwrap();
        };
        add("META-INF/container.xml", br#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#);
        let (mut items, mut spine) = (String::new(), String::new());
        for n in 1..=778 {
            items.push_str(&format!(r#"<item id="c{n}" href="{n}.xhtml"/>"#));
            spine.push_str(&format!(r#"<itemref idref="c{n}"/>"#));
            let image = if n == 778 { r#"<img src="pic.png"/>"# } else { "" };
            add(&format!("{n}.xhtml"), format!("<html><body><h1>Chapter {n}</h1><p>Here is the text of chapter {n} of volume five.</p>{image}</body></html>").as_bytes());
        }
        add("pic.png", picture);
        add("book.opf", format!(r#"<package><metadata><title>Five</title></metadata><manifest>{items}<item id="pic" href="pic.png"/></manifest><spine>{spine}</spine></package>"#).as_bytes());
        archive.finish().unwrap().into_inner()
    }
    let old = volume(b"first");
    let new = volume(b"second");
    let first = folder("volume-five");
    let mut pc = Shelf::open(&first, "windows").unwrap();
    let id = pc.add("five.epub", &old).unwrap().id;
    pc.set_edits(&id, Edits { series: Some("Test series".into()), series_index: Some(5.), ..Default::default() }).unwrap();
    pc.set_position(&id, 777, 13).unwrap();
    pc.toggle_bookmark(&id, 777, 11).unwrap();
    pc.add_reading(&id, 120., 456, 2026122609).unwrap();
    let mut tablet = Shelf::open(&folder("volume-tablet"), "android").unwrap();
    tablet.add("five.epub", &old).unwrap();
    tablet.merge(pc.snapshot()).unwrap();
    let replace = |s: Shelf| {
        let s = Mutex::new(s);
        let next = Replacement::prepare(&s, &id, None, Some(("five.epub", new.clone()))).unwrap();
        assert!(!next.text_changed());
        next.confirm(&s, None).unwrap();
        s.into_inner().unwrap()
    };
    let mut pc = replace(pc);
    assert_eq!(pc.progress(&id).unwrap().offset, 13);
    tablet.set_position(&id, 777, 31).unwrap();
    tablet.add_reading(&id, 60., 123, 2026122610).unwrap();
    let mut offline = tablet.snapshot();
    offline.progress.iter_mut().for_each(|p| p.updated_at += 60);
    for _ in 0..2 {
        pc.merge(offline.clone()).unwrap();
        tablet.merge(pc.snapshot()).unwrap();
    }
    let tablet = replace(tablet);
    drop(pc);
    let pc = Shelf::open(&first, "windows").unwrap();
    for s in [&pc, &tablet] {
        assert_eq!(s.books().len(), 1);
        assert_eq!(s.cards()[0].series_index, Some(5.));
        let place = s.progress(&id).unwrap();
        assert_eq!((place.chapter, place.offset), (777, 31));
        assert_eq!(place.bookmarks, [(777, 11)]);
        assert_eq!(s.statistics(&id).values().map(|c| c.words).sum::<usize>(), 579);
        let picture = &s.chapter(&id, 777).unwrap().images[0];
        assert_eq!(fs::read(s.image_path(&id, &picture.file)).unwrap(), b"second");
    }
}

/// What is left of books in the library: folders, also unfinished ones.
fn left(library: &Path) -> usize {
    fs::read_dir(library.join("books")).unwrap().count()
}

#[test]
fn a_download_tells_how_it_goes_on_and_stops_when_asked() {
    let (client, state, _, text) = dropbox("watched");
    let file = listed(&client);
    let library = folder("watched-library");
    let shelf = Mutex::new(Shelf::open(&library, "desktop").unwrap());
    state.lock().pace = Some(4_000_000);
    // Stopped before it began, and in the middle: at once, and nothing is left of it.
    let stop_at = |share: u64| {
        let mut heard = Vec::new();
        let result = cloud::download_with(&shelf, &client, &file, &mut |done, all| {
            heard.push((done, all));
            done < all * share / 100
        });
        assert_eq!(result.map(drop).unwrap_err().code, Code::Stopped);
        heard
    };
    assert_eq!(stop_at(0), [(0, text.len() as u64)]);
    let heard = stop_at(40);
    assert!(heard.last().unwrap().0 < text.len() as u64 * 60 / 100, "{:?}", heard.last());
    assert_eq!((left(&library), shelf.lock().unwrap().books().len()), (0, 0));
    // And whole. The shelf is free for others while the file comes.
    let mut heard = Vec::new();
    let entry = cloud::download_with(&shelf, &client, &file, &mut |done, all| {
        assert!(shelf.try_lock().is_ok());
        heard.push((done, all));
        true
    });
    let entry = entry.unwrap();
    assert_eq!(fs::read(shelf.lock().unwrap().source_path(&entry.id)).unwrap(), text);
    assert!(heard.len() > 5 && heard.windows(2).all(|two| two[0].0 <= two[1].0));
    assert_eq!((heard[0].0, *heard.last().unwrap()), (0, (text.len() as u64, text.len() as u64)));
    // A book that was only taken off the shelf needs no download.
    shelf.lock().unwrap().hide(&entry.id).unwrap();
    let before = state.lock().downloads;
    cloud::download_with(&shelf, &client, &file, &mut |_, _| false).unwrap();
    assert_eq!((state.lock().downloads, shelf.lock().unwrap().books().len()), (before, 1));
}

#[test]
fn a_download_that_breaks_off_goes_on_where_it_was() {
    let (client, state, there, text) = dropbox("broken");
    let file = listed(&client);
    state.lock().cut = Some(text.len() / 4 + 1);
    let mut last = 0;
    let bytes = download(&client, &file, &mut |done, _| {
        assert!(done >= last, "it never goes back");
        last = done;
        true
    });
    assert!(bytes.unwrap() == text);
    assert_eq!(state.lock().downloads, 4);
    // It can be stopped while it waits for the network.
    let begun = Instant::now();
    let quarter = text.len() as u64 / 4;
    let mut calls_there = 0;
    let stopped = download(&client, &file, &mut |done, _| {
        calls_there += usize::from(done > quarter);
        calls_there < 2
    });
    assert_eq!(stopped.unwrap_err().code, Code::Stopped);
    assert!(begun.elapsed() < Duration::from_secs(2));
    // Another file under this name by the time it goes on: the halves of two books are none.
    let changed = download(&client, &file, &mut |done, _| {
        if done > quarter {
            fs::write(there.join("Длинная.txt"), "другая книга").unwrap();
        }
        true
    });
    assert_eq!(changed.unwrap_err().code, Code::Changed);
    fs::remove_file(there.join("Длинная.txt")).unwrap();
    assert_eq!(download(&client, &file, &mut |_, _| true).unwrap_err().code, Code::Vanished);
}

#[test]
fn without_a_network_the_reader_hears_it_at_once() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let config = Config { app_key: "mock".into(), test_server: Some(format!("http://{address}")), ..Config::default() };
    // It gives a token and is gone.
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut request = [0; 4096];
        let _ = std::io::Read::read(&mut socket, &mut request).unwrap();
        let token = r#"{"access_token":"a","expires_in":14400}"#;
        write!(socket, "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{token}", token.len()).unwrap();
    });
    let client = Dropbox::connect(&config, "refresh").unwrap();
    server.join().unwrap();
    let file = File { cloud: Kind::Dropbox, key: "a.txt".into(), name: "a.txt".into(), size: 10, version: "1".into(), contents: Contents::default(), modified: 0 };
    let begun = Instant::now();
    let error = download(&client, &file, &mut |_, _| true).unwrap_err();
    // The log gets the cause of it, and no address.
    assert!(error.code == Code::Offline && !error.detail.is_empty() && !error.detail.contains("127.0.0.1"), "{error}");
    // Windows itself tries a closed port for two seconds.
    assert!(begun.elapsed() < Duration::from_secs(5));
}

#[test]
fn an_answer_that_breaks_off_is_no_strange_one() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let config = Config { app_key: "mock".into(), test_server: Some(format!("http://{}", listener.local_addr().unwrap())), ..Config::default() };
    for (length, body, code) in [(200, r#"{"access_token":"a""#, Code::BrokenOff), (13, "<html></html>", Code::Strange), (2, "{}", Code::Strange)] {
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let (mut socket, _) = listener.accept().unwrap();
                let _ = std::io::Read::read(&mut socket, &mut [0; 4096]).unwrap();
                write!(socket, "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n{body}").unwrap();
            });
            let error = Dropbox::connect(&config, "refresh").err().unwrap();
            assert_eq!((error.code, error.with[0].1.as_str()), (code, "dropbox"), "{error}");
        });
    }
}

/// An EPUB whose first page is a picture; it names it as its cover, or does not.
fn pictured(named: bool) -> Vec<u8> {
    let cover = if named { "<meta name=\"cover\" content=\"pic\"/>" } else { "" };
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in [
        ("META-INF/container.xml", "<container><rootfiles><rootfile full-path=\"OPS/b.opf\"/></rootfiles></container>".to_owned()),
        ("OPS/b.opf", format!("<package><metadata><title>Маяк</title><creator>Лев Островский</creator><meta name=\"calibre:series\" content=\"Берег\"/><meta name=\"calibre:series_index\" content=\"2\"/>{cover}</metadata><manifest><item id=\"pic\" href=\"img/a.png\"/><item id=\"t\" href=\"text/title.xhtml\"/><item id=\"a\" href=\"text/a.xhtml\"/></manifest><spine><itemref idref=\"t\"/><itemref idref=\"a\"/></spine></package>")),
        ("OPS/text/title.xhtml", "<html><body>&nbsp;<div><img src=\"../img/a.png\" alt=\"\"/></div></body></html>".to_owned()),
        ("OPS/text/a.xhtml", "<html><body><h1>Глава</h1><p>Текст</p></body></html>".to_owned()),
        ("OPS/img/a.png", "a picture".to_owned()),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// A zip file with one file in it.
fn packed(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(bytes).unwrap();
    zip.finish().unwrap().into_inner()
}

#[test]
fn a_file_of_this_device_shows_the_same_before_and_after_it_is_added() {
    use base64::Engine;
    let dir = folder("local");
    let books = [
        ("named.epub", pictured(true)),
        ("unnamed.epub", pictured(false)),
        ("golden.epub", golden::epub()),
        ("golden.fb2", golden::fb2()),
        ("Просто текст.txt", golden::txt()),
        ("packed.fb2.zip", packed("golden.fb2", &golden::fb2())),
        ("packed.zip", packed("a.epub", &pictured(false))),
        ("packed text.zip", packed("1.txt", &golden::txt())),
    ];
    for (name, bytes) in &books {
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        let (found, cover) = cloud::peek_file(&path).unwrap();
        let added = books::import_bytes(&path, name, bytes).unwrap();
        let meta = added.meta.unwrap_or_default();
        assert_eq!((&found.id, found.size, Some(&found.content_hash)), (&added.id, bytes.len() as u64, added.dropbox_hash.as_ref()), "{name}");
        assert_eq!(found.content_hash, content_hash(bytes));
        assert_eq!((&found.peek.title, &found.peek.series, found.peek.series_index), (&added.title, &meta.series, meta.series_index), "{name}");
        // Nobody is named "Автор не указан" on the shelf of what is not here yet.
        assert!(found.peek.author == added.author || found.peek.author.is_empty(), "{name}");
        assert_eq!(cover.map(|bytes| base64::engine::general_purpose::STANDARD.encode(bytes)), added.cover, "{name}");
    }
    fs::write(dir.join("damaged.epub"), "no zip").unwrap();
    fs::write(dir.join("notes.pdf"), "x").unwrap();
    fs::write(dir.join("photos.zip"), packed("a.jpg", b"x")).unwrap();
    assert!(cloud::peek_file(&dir.join("photos.zip")).is_err() && Covers::new(&dir.join("covers")).local(&dir.join("photos.zip")).is_err());
    fs::create_dir_all(dir.join("folder.epub")).unwrap();
    assert!(cloud::peek_file(&dir.join("damaged.epub")).is_err() && cloud::peek_file(&dir.join("notes.pdf")).is_err());
    let names: Vec<_> = cloud::local_books(&dir).unwrap().into_iter().map(|path| path.file_name().unwrap().to_str().unwrap().to_owned()).collect();
    assert_eq!(names, [
        "damaged.epub", "golden.epub", "golden.fb2", "named.epub", "packed text.zip", "packed.fb2.zip", "packed.zip", "photos.zip", "unnamed.epub",
        "Просто текст.txt",
    ]);
    assert!(cloud::local_books(&dir.join("nowhere")).is_err());
}

#[test]
fn a_zip_file_in_dropbox_is_a_book_when_one_lies_in_it() {
    let (client, state, there, _) = dropbox("zips");
    let large = "Слово за словом. ".repeat(400_000);
    for (name, bytes) in [
        ("book.fb2.zip", packed("golden.fb2", &golden::fb2())),
        ("photos.zip", packed("a.jpg", b"x")),
        ("sea.zip", packed("b.epub", &pictured(true))),
        ("text.zip", packed("1.txt", large.as_bytes())),
        ("damaged.zip", b"no archive".to_vec()),
        ("itself.zip", pictured(true)),
    ] {
        fs::write(there.join(name), bytes).unwrap();
    }
    let covers = Covers::new(&folder("zips-covers"));
    let files = cloud::remote_books(&client).unwrap();
    let known = |file: &File| covers.fetch(&client, file).map(|peek| (peek.title, peek.author, peek.cover.is_some(), peek.other)).unwrap();
    let told = |name: &str| known(files.iter().find(|file| file.name == name).unwrap());
    let is = |title: &str, author: &str, cover, other| (title.to_owned(), author.to_owned(), cover, other);
    for _ in 0..2 {
        assert_eq!(told("book.fb2.zip"), is("Golden FB2", "Орбит Тестов", true, false));
        assert_eq!(told("sea.zip"), is("Маяк", "Лев Островский", true, false));
        assert_eq!(told("itself.zip"), is("Маяк", "Лев Островский", true, false));
        assert_eq!(told("text.zip"), is("text", "", false, false));
        assert_eq!(told("photos.zip"), is("photos", "", false, true));
        assert!(told("damaged.zip").3, "nobody can read it");
        // Everything is kept: the second time nothing is asked for.
        fs::remove_dir_all(&there).unwrap_or_default();
        fs::create_dir_all(&there).unwrap();
    }
    assert!(state.lock().downloads < 30);
}

#[test]
fn a_file_of_this_device_is_read_once() {
    let dir = folder("kept");
    let covers = Covers::new(&dir.join("covers"));
    let path = dir.join("book.epub");
    fs::write(&path, pictured(true)).unwrap();
    let first = covers.local(&path).unwrap();
    assert_eq!(first.peek.title, "Маяк");
    assert_eq!(fs::read(first.peek.cover.as_ref().unwrap()).unwrap(), b"a picture");
    // Something else of the same size and time: it is not looked into again.
    let time = fs::metadata(&path).unwrap().modified().unwrap();
    let replace = |bytes: Vec<u8>, time| {
        fs::write(&path, bytes).unwrap();
        fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
    };
    replace(vec![0; pictured(true).len()], time);
    assert_eq!(covers.local(&path).unwrap(), first);
    // The time says that it is another one. That one is damaged, and that is remembered too.
    let later = time + Duration::from_secs(5);
    replace(vec![0; pictured(true).len()], later);
    assert_eq!(covers.local(&path).unwrap_err().code, Code::Unreadable);
    replace(pictured(true), later);
    assert_eq!(covers.local(&path).unwrap_err().code, Code::Unreadable);
    // As version 0.7.0 kept it, with a sentence.
    let of_failure = |file: &fs::DirEntry| fs::read_to_string(file.path()).is_ok_and(|json| json == r#"{"Err":"book.unreadable"}"#);
    let kept = fs::read_dir(dir.join("covers")).unwrap().flatten().find(of_failure).unwrap().path();
    fs::write(&kept, r#"{"Err":"EPUB не читается: no archive"}"#).unwrap();
    assert_eq!(covers.local(&path).unwrap_err().code, Code::Unreadable);
    replace(pictured(true), later + Duration::from_secs(5));
    assert_eq!(covers.local(&path).unwrap().id, first.id);
    fs::remove_file(&path).unwrap();
    assert!(covers.local(&path).is_err());
}
