//! Files that somebody adds, whatever is in them: the program stands, says what came of them, and goes on.
use super::*;
use crate::samples::{check, clear, headless, model};
use gpui::{AsyncApp, Entity};
use orbit_core::books::golden;
use std::{cell::RefCell, fs, io::Write};

type Told = Rc<RefCell<Vec<Event>>>;

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("orbit-files-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// A model that writes down what it tells.
fn heard(data: &Path, cx: &mut AsyncApp) -> (Entity<Model>, Told) {
    let (model, told) = (cx.update(|cx| model(data, cx)), Told::default());
    let events = told.clone();
    cx.update(|cx| cx.subscribe(&model, move |_, event: &Event, _| events.borrow_mut().push(event.clone())).detach());
    (model, told)
}

async fn bring(model: &Entity<Model>, file: &Path, cx: &mut AsyncApp) -> Option<usize> {
    cx.update(|cx| model.update(cx, |model, cx| model.bring(file, cx))).await
}

fn epub(chapter: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let package = "<package><metadata><title>One</title></metadata><manifest><item id=\"a\" href=\"a.xhtml\"/></manifest><spine><itemref \
                   idref=\"a\"/></spine></package>";
    let container = "<container><rootfiles><rootfile full-path=\"OPS/book.opf\"/></rootfiles></container>";
    for (name, text) in [("META-INF/container.xml", container), ("OPS/book.opf", package), ("OPS/a.xhtml", chapter)] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn the_same_file_twice_is_a_book_that_is_known() {
    let folder = folder("twice");
    let place = folder.clone();
    headless(async move |cx| {
        let file = place.join("golden.epub");
        fs::write(&file, golden::epub()).unwrap();
        let (model, told) = heard(&place.join("data"), cx);
        for _ in 0..2 {
            check!(bring(&model, &file, cx).await == Some(0), "it is the first book");
        }
        check!(*told.borrow() == [Event::Added(0), Event::Known(0)], "{:?}", told.borrow());
        // Off the shelf and added again it is a new one.
        cx.update(|cx| model.update(cx, |model, cx| model.take_off(0, cx)));
        check!(bring(&model, &file, cx).await == Some(0) && told.borrow().last() == Some(&Event::Added(0)), "{:?}", told.borrow());
        Ok(())
    });
    clear(&folder);
}

#[test]
fn many_files_come_together_and_the_broken_ones_hold_nobody() {
    let folder = folder("many");
    let place = folder.clone();
    headless(async move |cx| {
        let (model, told) = heard(&place.join("data"), cx);
        // Chapters that are no clean XML, with quotations and lists in each other as in a printed thread of mails, and sections as deep.
        let deep = |tag: &str, n: usize| {
            format!("<html><body><p>Letter<br></p>{}deep{}</body></html>", format!("<{tag}>").repeat(n), format!("</{tag}>").repeat(n))
        };
        let sections =
            |n: usize| format!("<FictionBook><body>{}<p>Words</p>{}</body></FictionBook>", "<section>".repeat(n), "</section>".repeat(n));
        let mut files = vec![
            ("quotes.epub".to_owned(), epub(&deep("blockquote", 80))),
            ("lists.epub".to_owned(), epub(&deep("ul", 80))),
            ("sections.fb2".to_owned(), sections(3000).into_bytes()),
            ("empty.epub".to_owned(), epub("<html><body></body></html>")),
            ("words.epub".to_owned(), b"no book at all".to_vec()),
        ];
        files.extend((0..12).map(|n| (format!("{n}.txt"), format!("Book {n}\n\nIts words.").into_bytes())));
        let coming: Vec<_> = files
            .into_iter()
            .map(|(name, bytes)| {
                let file = place.join(name);
                fs::write(&file, bytes).unwrap();
                cx.update(|cx| model.update(cx, |model, cx| model.bring(&file, cx)))
            })
            .collect();
        check!(cx.update(|cx| model.read(cx).adding()) == 17, "all of them wait");
        let mut came = Vec::new();
        for book in coming {
            came.push(book.await);
        }
        check!(came[5..].iter().all(Option::is_some) && came[3..5] == [None, None], "{came:?}");
        check!(cx.update(|cx| model.read(cx).adding()) == 0 && told.borrow().len() == 17, "one word about each");
        // Nobody holds the shelf: what is read now comes to the disk.
        let book = came[5].unwrap_or_default();
        cx.update(|cx| {
            model.update(cx, |model, cx| {
                model.open(book, cx);
                model.go(book, (0, 8).into(), cx);
                model.library().flush();
            })
        });
        let kept = fs::read_to_string(place.join("data/reading.json")).unwrap_or_default();
        check!(kept.contains("\"offset\":8"), "the page is not on the disk");
        Ok(())
    });
    clear(&folder);
}

#[test]
fn a_refusal_says_what_is_wrong() {
    let why = |error: &str| refused(error, "a.epub");
    let words =
        [why("a shelf: invalid checksum"), why(&format!("The book: {}", books::LOCKED)), why(books::NO_TEXT), why(books::TOO_LARGE)];
    assert!(words.iter().all(|words| words.contains("a.epub")), "{words:?}");
    assert!((0..4).all(|n| !words[..n].contains(&words[n])), "{words:?}");
}
