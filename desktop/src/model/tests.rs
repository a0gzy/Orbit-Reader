//! The model as an entity: what happens behind the window and comes back into it.
use super::*;
use crate::{
    cloud::{Account, Cloud},
    prefs::{self, prefs},
    samples::{self, check, clear, headless, model},
};
use gpui::{AsyncApp, Entity};
use orbit_core::books::golden;
use std::{cell::RefCell, fs, time::Instant};

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("orbit-model-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

async fn until(model: &Entity<Model>, cx: &mut AsyncApp, is: impl Fn(&Model) -> bool) -> bool {
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_secs(12) {
        if cx.update(|cx| is(model.read(cx))) {
            return true;
        }
        cx.background_executor().timer(Duration::from_millis(10)).await;
    }
    false
}

#[test]
fn the_library_of_the_old_program_comes_over_once_with_its_settings() {
    let folder = folder("moving");
    let place = folder.clone();
    // A person's old library: two books without their files, a place, hours, a sign-in.
    let texts = |n: usize| (0..3).map(|c| format!("Book {n}, chapter {c}. ").repeat(80)).collect::<Vec<_>>();
    let book = |n: usize| {
        let chapters: Vec<_> = texts(n).iter().map(|text| serde_json::json!({"title": "One", "text": text})).collect();
        serde_json::json!({"id": format!("book-{n}"), "title": format!("Book {n}"), "author": "A", "format": "EPUB", "chapters": chapters})
    };
    let revision = orbit_core::books::text_revision(texts(1).iter().map(String::as_str));
    let state = serde_json::json!({
        "device": "desktop-1", "generation": 1, "books": [book(0), book(1)],
        "progress": {"book-1": {"book_id": "book-1", "title": "", "chapter": 1, "offset": 7, "percent": 0.4, "updated_at": 1_797_000_000,
            "device": "desktop-1", "text_revision": revision}},
        "reading_seconds": {"book-1": 600.0}, "reading_words": {"book-1": 2000},
        "font": 24.0, "settings": {"auto": false, "books_dir": "", "dropbox": {"app_key": "key", "root": "/Apps/Mine", "enabled": true}},
    });
    fs::create_dir_all(folder.join("Data")).unwrap();
    fs::write(folder.join("Data/state.json"), state.to_string()).unwrap();
    headless(async move |cx| {
        let library = place.join("Library");
        fs::create_dir_all(&library).unwrap();
        let old = fs::read(place.join("Data/state.json")).unwrap();
        for start in 0..2 {
            let told = Rc::new(RefCell::new(0));
            let (model, cloud) = cx.update(|cx| {
                let model = model(&library, cx);
                prefs::load(&model, cx);
                let cloud = cx.new(|cx| Cloud::new(&model, cx));
                (model, cloud)
            });
            let count = told.clone();
            cx.update(|cx| {
                cx.subscribe(&model, move |_, event: &Event, _| *count.borrow_mut() += i32::from(*event == Event::Swapped)).detach()
            });
            check!(cx.update(|cx| model.read(cx).moving_in().is_some()) == (start == 0), "start {start}: another beginning");
            // A file that is opened in the middle of it waits, and comes to the books that have come over.
            let file = place.join("golden.epub");
            fs::write(&file, golden::epub()).unwrap();
            let opened = cx.update(|cx| model.update(cx, |model, cx| model.bring(&file, cx))).await;
            check!(opened.is_some(), "start {start}: the file is lost");
            check!(
                until(&model, cx, |model| model.moving_in().is_none() && model.shelf().books.len() == 3).await,
                "start {start}: no books"
            );
            check!(*told.borrow() == 1 - start, "start {start}: told {} times", told.borrow());
            let shelf = cx.update(|cx| model.read(cx).shelf());
            let read = shelf.books.iter().find(|book| book.title == "Book 1").unwrap();
            check!(read.place == (1, 7).into() && read.state == State::Reading, "start {start}: {:?}", read.place);
            let minutes = cx.update(|cx| model.read(cx).report(Span::All, 0, None).minutes);
            check!(minutes == 10, "start {start}: {minutes} minutes");
            // Both books have no file, and that is said.
            check!(
                until(&model, cx, |model| (0..3).filter(|&book| model.file(book).is_some_and(|file| file.missing)).count() == 2).await,
                "files out of nothing"
            );
            let (size, root) = cx.update(|cx| (prefs(cx).page.size, prefs(cx).cloud.root.clone()));
            check!((size, root.as_str()) == (21.5, "/Apps/Mine"), "start {start}: {size} {root}");
            check!(cx.update(|cx| cloud.read(cx).account()) == Account::In, "start {start}: nobody is signed in");
            check!(until(&model, cx, |_| !library.join("carried.json").exists()).await, "the settings are still waiting");
        }
        check!(fs::read(place.join("Data/state.json")).unwrap() == old, "the old library was touched");
        Ok(())
    });
    clear(&folder);
    // The empty shelf that was seen meanwhile.
    clear(&store::nowhere());
}

#[test]
fn trouble_with_a_file_is_the_end_of_a_sentence() {
    assert_eq!(reason("Not saved: D:/x.json: Access is denied. (os error 5)"), "access is denied");
    assert_eq!((reason("The disk is full"), reason("")), ("the disk is full".to_owned(), String::new()));
}

#[test]
fn a_shelf_that_cannot_be_read_stays_as_it_is() {
    let folder = folder("broken");
    let place = folder.clone();
    headless(async move |cx| {
        let (library, file) = (place.join("Library"), place.join("golden.epub"));
        fs::create_dir_all(&library).unwrap();
        fs::write(library.join("reading.json"), "{\"progress\": {").unwrap();
        fs::write(&file, golden::epub()).unwrap();
        let model = cx.update(|cx| model(&library, cx));
        let (broken, trouble) = cx.update(|cx| (model.read(cx).is_broken(), model.read(cx).trouble()));
        check!(broken && trouble.is_some_and(|trouble| !trouble.contains("line")), "nobody is told");
        let told = Rc::new(RefCell::new(0));
        let count = told.clone();
        cx.update(|cx| {
            cx.subscribe(&model, move |_, event: &Event, _| *count.borrow_mut() += i32::from(matches!(event, Event::Refused(_)))).detach()
        });
        let book = cx.update(|cx| model.update(cx, |model, cx| model.bring(&file, cx))).await;
        check!(book.is_none() && *told.borrow() == 1, "a book for a shelf that lies nowhere");
        check!(fs::read(library.join("reading.json")).unwrap() == b"{\"progress\": {", "it was written over");
        check!(fs::read_dir(library.join("books")).unwrap().next().is_none(), "a book came there");
        Ok(())
    });
    clear(&folder);
}

/// The settings and back: what goes on for a shelf goes on, and is there when it is seen again.
#[test]
fn a_shelf_that_is_not_seen_is_the_same_one_afterwards() {
    let folder = folder("parked");
    let place = folder.clone();
    headless(async move |cx| {
        for shelf in ["mine", "example"] {
            fs::create_dir_all(place.join("data").join(shelf)).unwrap();
        }
        let files = [("golden.epub", golden::epub()), ("golden.fb2", golden::fb2()), ("golden.txt", golden::txt())];
        let file = |n: usize| {
            let file = place.join(files[n].0);
            fs::write(&file, &files[n].1).unwrap();
            file
        };
        let model = cx.update(|cx| model(&place.join("data"), cx));
        for n in 0..2 {
            check!(cx.update(|cx| model.update(cx, |model, cx| model.bring(&file(n), cx))).await == Some(n), "not added");
        }
        let of = |cx: &mut AsyncApp| cx.update(|cx| model.read(cx).library());
        let (own, ids) = (of(cx), cx.update(|cx| model.read(cx).shelf().books.iter().map(|book| book.id.clone()).collect::<Vec<_>>()));
        // One is still on its way, one goes while the example is seen, and somebody reads elsewhere.
        let coming = cx.update(|cx| model.update(cx, |model, cx| model.bring(&file(2), cx)));
        check!(cx.update(|cx| model.update(cx, |model, cx| model.other_shelf(cx))), "no example");
        check!(cx.update(|cx| model.read(cx).example() && model.read(cx).shelf().books.is_empty()), "it has books");
        check!(!own.is(&of(cx)) && coming.await.is_none(), "it came to the example");
        keeper::with(own.shelf(), |shelf| shelf.set_position(&ids[0], 2, 3).and_then(|_| shelf.remove(&ids[1]))).unwrap();
        check!(
            cx.update(|cx| model.update(cx, |model, cx| model.other_shelf(cx))) && own.is(&of(cx)),
            "another shelf from the same folder"
        );
        let there = |model: &Model| {
            let books = &model.shelf().books;
            books.len() == 3 && books[0].place == (2, 3).into() && books[1].state == State::Gone && books[2].here()
        };
        check!(
            until(&model, cx, there).await,
            "{:?}",
            cx.update(|cx| model.read(cx).shelf().books.iter().map(|b| (b.place, b.state)).collect::<Vec<_>>())
        );
        Ok(())
    });
    clear(&folder);
}

/// Off the shelf by a slip of the hand, and back as it was, at the same index: also when Dropbox has it and it stood there as a book that can be
/// fetched meanwhile, and after a restart.
#[test]
fn a_book_that_was_taken_off_comes_back_as_it_was() {
    let folder = folder("back");
    let place = folder.clone();
    headless(async move |cx| {
        let files = [("golden.epub", golden::epub()), ("golden.fb2", golden::fb2())];
        let model = cx.update(|cx| samples::model(&place, cx));
        for (n, (name, bytes)) in files.into_iter().enumerate() {
            fs::write(place.join(name), bytes).unwrap();
            let book = cx.update(|cx| model.update(cx, |model, cx| model.bring(&place.join(name), cx))).await;
            check!(book == Some(n), "{name}: {book:?}");
        }
        cx.update(|cx| {
            model.update(cx, |model, cx| {
                model.open(0, cx);
                model.go(0, (2, 5).into(), cx);
                model.count(0, 300., 900, cx);
                model.mark(0, (1, 2).into(), true, "".into(), cx);
                model.stars(0, 4, cx);
                model.favorite(0, true, cx);
                model.set_words(0, Words { series: "Coast".into(), tags: "sea, night".into(), ..model.words(0) }, cx).unwrap();
            })
        });
        let known = |book: &Book| {
            let names = (book.id.clone(), book.title.clone(), book.series.clone(), book.tags.clone(), book.added);
            (names, book.place, book.percent, book.state, book.marks.len(), book.stars, book.favorite)
        };
        let all = |cx: &mut AsyncApp| {
            cx.update(|cx| {
                let shelf = model.read(cx).shelf();
                (shelf.books.iter().map(known).collect::<Vec<_>>(), shelf.current, model.read(cx).book_days(0).minutes)
            })
        };
        let before = all(cx);
        for lies_there in [false, true] {
            let id = before.0[0].0.0.clone();
            cx.update(|cx| {
                model.update(cx, |model, cx| {
                    model.take_off(0, cx);
                    if lies_there {
                        let away =
                            CloudBook { file: "golden.epub".into(), id: Some(id.clone()), title: "Golden".into(), ..CloudBook::default() };
                        model.lie(vec![away], &[Away::Dropbox], cx);
                    }
                })
            });
            let state = cx.update(|cx| model.read(cx).shelf().books[0].state);
            check!(state == if lies_there { State::Cloud } else { State::Gone }, "{lies_there}: {state:?}");
            let back = cx.update(|cx| model.update(cx, |model, cx| model.put_back(0, id, true, cx))).await;
            check!(back && all(cx) == before, "{lies_there}: {:?} and not {before:?}", all(cx));
        }
        // What is on the disk says the same.
        cx.update(|cx| model.read(cx).library().flush());
        let again = Loaded::open(&place).map_err(|error| format!("not opened: {error}"))?;
        let desk = Desk::new(again, clock::now());
        let there = desk.shelf().books.iter().map(known).find(|book| book.0.0 == before.0[0].0.0);
        check!(there.as_ref() == Some(&before.0[0]), "after a restart: {there:?}");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_file_with_the_progress_goes_out_and_comes_back() {
    let folder = folder("progress");
    let place = folder.clone();
    headless(async move |cx| {
        let file = place.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        let mut models = Vec::new();
        for name in ["one", "two"] {
            fs::create_dir_all(place.join(name)).unwrap();
            let model = cx.update(|cx| model(&place.join(name), cx));
            let book = cx.update(|cx| model.update(cx, |model, cx| model.bring(&file, cx))).await;
            check!(book == Some(0), "{name}: not added");
            models.push(model);
        }
        let (one, two) = (&models[0], &models[1]);
        cx.update(|cx| {
            one.update(cx, |model, cx| {
                model.go(0, (2, 5).into(), cx);
                model.count(0, 120., 400, cx);
                model.mark(0, (1, 2).into(), true, "".into(), cx);
                model.set_words(0, Words { series: "Coast".into(), number: "2,5".into(), ..model.words(0) }, cx).unwrap();
            })
        });
        let out = place.join("orbit-progress-v1.json");
        let saved = cx.update(|cx| one.update(cx, |model, cx| model.save_progress(out.clone(), cx))).await;
        check!(saved.is_ok(), "{saved:?}");
        // A file that is none changes nothing.
        fs::write(place.join("none.json"), "{}").unwrap();
        let none = cx.update(|cx| two.update(cx, |model, cx| model.load_progress(place.join("none.json"), cx))).await;
        check!(none.is_err(), "{none:?}");
        let loaded = cx.update(|cx| two.update(cx, |model, cx| model.load_progress(out, cx))).await;
        check!(loaded == Ok(1), "{loaded:?}");
        let book = cx.update(|cx| two.read(cx).shelf().books[0].clone());
        check!(book.place == (2, 5).into() && book.marks.len() == 1 && book.number == Some(2.5), "{:?} {:?}", book.place, book.number);
        check!(cx.update(|cx| two.read(cx).report(Span::All, 0, None).minutes) == 2, "no hours");
        // On another computer, where the book itself is not yet: something has come, and that is said. The same once more is nothing.
        fs::create_dir_all(place.join("three")).unwrap();
        let three = cx.update(|cx| crate::samples::model(&place.join("three"), cx));
        for came in [1, 0] {
            let file = place.join("orbit-progress-v1.json");
            let loaded = cx.update(|cx| three.update(cx, |model, cx| model.load_progress(file, cx))).await;
            check!(loaded == Ok(came), "{loaded:?} instead of {came}");
        }
        // Only a star is new.
        orbit_core::shelf::later(2);
        cx.update(|cx| one.update(cx, |model, cx| model.stars(0, 5, cx)));
        let star = place.join("star.json");
        let saved = cx.update(|cx| one.update(cx, |model, cx| model.save_progress(star.clone(), cx))).await;
        let loaded = cx.update(|cx| three.update(cx, |model, cx| model.load_progress(star, cx))).await;
        check!(saved.is_ok() && loaded == Ok(1), "{saved:?} {loaded:?}");
        // Read anew it is the same book at the same place.
        let told = Rc::new(RefCell::new(Vec::new()));
        let list = told.clone();
        cx.update(|cx| cx.subscribe(two, move |_, stir: &Stir, _| list.borrow_mut().push(stir.clone())).detach());
        cx.update(|cx| two.update(cx, |model, cx| model.read_anew(0, cx)));
        check!(until(two, cx, |_| told.borrow().contains(&Stir::Renewed(0))).await, "{:?}", told.borrow());
        let again = cx.update(|cx| two.read(cx).shelf().books[0].clone());
        check!(again.place == book.place && again.series == book.series && again.marks.len() == 1, "{:?}", again.place);
        Ok(())
    });
    clear(&folder);
}
