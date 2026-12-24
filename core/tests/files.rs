//! Books that are not on the shelf yet: downloads that can be watched, stopped and taken up
//! again, and files that lie in a folder of this device.
use orbit_core::{
    books::{self, golden},
    cloud::{self, Covers},
    dropbox::{content_hash, Config, Dropbox, File, OFFLINE, STOPPED},
    shelf::Shelf,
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
        assert_eq!(result.map(drop).unwrap_err(), STOPPED);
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
    let bytes = client.download_book_with(&file, &mut |done, _| {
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
    let stopped = client.download_book_with(&file, &mut |done, _| {
        calls_there += usize::from(done > quarter);
        calls_there < 2
    });
    assert_eq!(stopped.unwrap_err(), STOPPED);
    assert!(begun.elapsed() < Duration::from_secs(2));
    // Another file under this name by the time it goes on: the halves of two books are none.
    let changed = client.download_book_with(&file, &mut |done, _| {
        if done > quarter {
            fs::write(there.join("Длинная.txt"), "другая книга").unwrap();
        }
        true
    });
    assert!(changed.unwrap_err().contains("изменилась"));
    fs::remove_file(there.join("Длинная.txt")).unwrap();
    assert!(client.download_book(&file).unwrap_err().contains("исчезла"));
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
    let file: File = serde_json::from_str(r#"{"name":"a.txt","size":10,"rev":"1"}"#).unwrap();
    let begun = Instant::now();
    assert_eq!(client.download_book(&file).unwrap_err(), OFFLINE);
    // Windows itself tries a closed port for two seconds.
    assert!(begun.elapsed() < Duration::from_secs(5));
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
    assert!(covers.local(&path).is_err());
    replace(pictured(true), later);
    assert!(covers.local(&path).is_err());
    replace(pictured(true), later + Duration::from_secs(5));
    assert_eq!(covers.local(&path).unwrap().id, first.id);
    fs::remove_file(&path).unwrap();
    assert!(covers.local(&path).is_err());
}
