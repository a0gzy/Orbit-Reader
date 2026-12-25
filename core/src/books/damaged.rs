//! Files that are not as they should be: what can be read of them is read, what they are is told, and none of them ends the program.
use super::{beside::tests::epub_with, *};
use std::io::Write;

const CONTAINER: &str = "<container><rootfiles><rootfile full-path=\"OPS/a.opf\"/></rootfiles></container>";

fn page(title: &str, body: &str) -> String {
    format!("<html><body><h1>{title}</h1>{body}</body></html>")
}

/// An archive as somebody else packed it.
fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The package of a book with these chapters and one picture.
fn package(chapters: &[&str]) -> String {
    let items: String = chapters.iter().enumerate().map(|(n, name)| format!("<item id=\"c{n}\" href=\"{name}\"/>")).collect();
    let spine: String = (0..chapters.len()).map(|n| format!("<itemref idref=\"c{n}\"/>")).collect();
    format!("<package><metadata><title>Маяк</title></metadata><manifest>{items}</manifest><spine>{spine}</spine></package>")
}

fn epub(bytes: &[u8]) -> Result<Book, Trouble> {
    import_bytes("a.epub".as_ref(), "a.epub", bytes)
}

fn fb2(body: &str) -> Result<Book, Trouble> {
    import_bytes("a.fb2".as_ref(), "a.fb2", format!("<FictionBook><body>{body}</body></FictionBook>").as_bytes())
}

/// Words of a chapter that a packer cannot make smaller: then a damaged place in the file is one in the words.
fn noise(seed: u32) -> String {
    let mut n = seed;
    let mut next = || {
        n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        char::from_u32(0x430 + (n >> 16) % 32).unwrap()
    };
    (0..4000).map(|k| if k % 7 == 6 { ' ' } else { next() }).collect()
}

#[test]
fn a_damaged_or_missing_chapter_costs_only_itself() {
    let pages = [1, 2, 3].map(|n| page(&format!("Глава {n}"), &format!("<p>{}</p>", noise(n))));
    let names = ["1.xhtml", "2.xhtml", "3.xhtml"];
    let opf = package(&names);
    let whole = |with: &[usize]| {
        let mut files: Vec<(&str, &[u8])> = vec![("META-INF/container.xml", CONTAINER.as_bytes()), ("OPS/a.opf", opf.as_bytes())];
        let paths = ["OPS/1.xhtml", "OPS/2.xhtml", "OPS/3.xhtml"];
        files.extend(with.iter().map(|&n| (paths[n], pages[n].as_bytes())));
        archive(&files)
    };
    let titles = |book: &Book| book.chapters.iter().map(|chapter| chapter.title.clone()).collect::<Vec<_>>();
    let good = epub(&whole(&[0, 1, 2])).unwrap();
    assert_eq!((titles(&good).len(), good.missing), (3, 0));
    // The second one is not there.
    let gone = epub(&whole(&[0, 2])).unwrap();
    assert_eq!((titles(&gone), gone.missing), (vec!["Глава 1".to_owned(), "Глава 3".to_owned()], 1));
    // It is there, and some bytes of it are others.
    let mut bytes = whole(&[0, 1, 2]);
    let at = bytes.windows(11).position(|name| name == b"OPS/2.xhtml").unwrap() + 600;
    bytes[at..at + 40].fill(0xa5);
    let broken = epub(&bytes).unwrap();
    assert_eq!((titles(&broken), broken.missing), (titles(&gone), 1));
    assert_eq!(broken.chapters[1].text, good.chapters[2].text);
    // For Moon+ Reader the same chapters are missing.
    let texts: Vec<String> = moon_models(&bytes).unwrap().into_iter().map(|(text, _)| text).collect();
    assert_eq!(text_revision(texts.iter().map(String::as_str)), golden::revision(&broken));
    // The shelf remembers it, and says nothing about a whole book.
    let entry = |book: &Book| serde_json::to_value(crate::shelf::unpack(&std::env::temp_dir().join(format!("orbit-damaged-{}", std::process::id())), book, None).unwrap()).unwrap();
    assert_eq!((entry(&broken)["missing"].as_u64(), entry(&good).get("missing")), (Some(1), None));
    std::fs::remove_dir_all(std::env::temp_dir().join(format!("orbit-damaged-{}", std::process::id()))).unwrap();
    // Nothing left: then the book cannot be read, and the reason is told.
    let none = epub(&whole(&[])).map(drop).unwrap_err();
    assert!(none.code == Code::Unreadable && none.detail.contains("not found"), "{none}");
    assert_eq!(epub(&epub_with(&[("one.xhtml", "<html><body><p> </p></body></html>")])).err().unwrap().code, Code::NoText);
}

#[test]
fn names_in_other_capitals_are_the_same_names() {
    let picture: &[u8] = b"picture";
    let one = page("Глава 1", "<p>Лодка.</p><img src=\"Img/Pic.PNG\" alt=\"Маяк\"/>");
    let opf = package(&["c1.xhtml", "глава2.xhtml"]).replace("<manifest>", "<manifest><item id=\"cover\" href=\"img/pic.png\" properties=\"cover-image\"/>");
    let two = page("Глава 2", "<p>Ветер.</p>");
    let files = |first: &'static str, second: &'static str| {
        let own: [(&str, &[u8]); 5] = [
            ("META-INF/container.xml", CONTAINER.as_bytes()), ("OPS/a.opf", opf.as_bytes()), (first, one.as_bytes()), (second, two.as_bytes()), ("OPS/IMG/PIC.PNG", picture),
        ];
        archive(&own)
    };
    let book = epub(&files("OPS/C1.XHTML", "OPS/ГЛАВА2.XHTML")).unwrap();
    assert_eq!((book.chapters.len(), book.missing, book.cover.is_some(), book.chapters[0].images.len()), (2, 0, true, 1));
    // This one could be read before: its text says that there is no picture, and goes on doing so. Only its cover is new.
    let known = epub(&files("OPS/c1.xhtml", "OPS/глава2.xhtml")).unwrap();
    assert_eq!(known.chapters[0].text, "Глава 1\n\nЛодка.\n\nМаяк");
    assert!(known.cover.is_some() && known.chapters[0].images.is_empty());
    for bytes in [files("OPS/C1.XHTML", "OPS/ГЛАВА2.XHTML"), files("OPS/c1.xhtml", "OPS/глава2.xhtml")] {
        let texts: Vec<String> = moon_models(&bytes).unwrap().into_iter().map(|(text, _)| text).collect();
        assert_eq!(text_revision(texts.iter().map(String::as_str)), golden::revision(&epub(&bytes).unwrap()));
    }
}

#[test]
fn a_book_of_a_shop_says_that_it_is_locked() {
    let list = |files: &[&str]| {
        let data: String = files.iter().map(|file| format!("<e:EncryptedData><e:CipherData><e:CipherReference URI=\"{file}\"/></e:CipherData></e:EncryptedData>")).collect();
        format!("<encryption xmlns:e=\"http://www.w3.org/2001/04/xmlenc#\">{data}</encryption>")
    };
    let opf = package(&["1.xhtml", "2 b.xhtml"]);
    let good = page("Глава 1", "<p>Лодка.</p>");
    let secret: Vec<u8> = (0..3000_u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let book = |second: &[u8], list: &str| {
        epub(&archive(&[
            ("META-INF/container.xml", CONTAINER.as_bytes()), ("META-INF/encryption.xml", list.as_bytes()), ("OPS/a.opf", opf.as_bytes()),
            ("OPS/1.xhtml", good.as_bytes()), ("OPS/2 b.xhtml", second),
        ]))
    };
    assert_eq!(book(&secret, &list(&["OPS/font.otf", "OPS/2%20b.xhtml"])).map(drop).unwrap_err().code, Code::Locked);
    // Only the letters are hidden, or the lock is gone and the list was forgotten.
    assert_eq!(book(good.as_bytes(), &list(&["OPS/font.otf"])).unwrap().chapters.len(), 2);
    assert_eq!(book(good.as_bytes(), &list(&["OPS/1.xhtml", "OPS/2%20b.xhtml"])).unwrap().chapters.len(), 2);
    // Without the list nobody knows why.
    assert_eq!(book(&secret, "<encryption/>").unwrap().missing, 1);
}

#[test]
fn quotations_in_each_other_leave_no_room_and_are_read_all_the_same() {
    // A mail with sixty answers, and no clean XML.
    for depth in [30, 49, 60, 2000] {
        let body = format!("<p>Начало<br>{}<p>Середина{}<p>Конец", "<blockquote>".repeat(depth), "</blockquote>".repeat(depth));
        let book = epub(&epub_with(&[("one.xhtml", &page("Почта", &body))])).unwrap();
        let text = &book.chapters[0].text;
        assert!(["Начало", "Середина", "Конец"].iter().all(|word| text.contains(word)), "{depth}: {text}");
    }
    // What had room before is as it was.
    let old = html2text::from_read("<p>a<br>b<ul><li>c<blockquote>d</ul>".as_bytes(), 100);
    assert_eq!(plain("<p>a<br>b<ul><li>c<blockquote>d</ul>").unwrap(), old.trim());
}

/// The threads of the programs have little room for functions that call themselves.
fn on_a_small_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new().stack_size(1 << 20).spawn(work).unwrap().join().unwrap()
}

#[test]
fn elements_without_end_in_each_other_end_nothing() {
    for depth in [250, 2000, 9000] {
        let sections = format!("{}<p>Дно.</p>{}<section><title><p>После</p></title><p>Лодка.</p></section>", "<section>".repeat(depth), "</section>".repeat(depth));
        let spans = format!("<section><p>Лодка {}пришла{}.</p></section>", "<emphasis>".repeat(depth), "</emphasis>".repeat(depth));
        let (deep, text, page) = on_a_small_thread(move || {
            let page = page("Глава", &format!("{}Лодка{}", "<div>".repeat(depth), "</div>".repeat(depth)));
            (fb2(&sections).unwrap(), fb2(&spans).unwrap(), epub(&epub_with(&[("one.xhtml", &page)])).unwrap())
        });
        assert_eq!(deep.chapters.iter().map(|chapter| chapter.text.as_str()).collect::<Vec<_>>(), ["Дно.", "Лодка."]);
        assert_eq!((text.chapters[0].text.as_str(), text.chapters[0].runs.len()), ("Лодка пришла.", 1));
        assert_eq!(page.chapters[0].text, "Глава\n\nЛодка");
    }
    // Nobody writes this; it is refused and does no harm, open or closed. A page that is no XML may have more of them, never closed: older
    // versions read it.
    for (depth, missing) in [(20_000, 0), (1_000_000, 1)] {
        let (closed, open, soup) = on_a_small_thread(move || {
            let page = page("Глава", &format!("<p>a<p>{}Лодка", "<div>".repeat(depth)));
            (
                fb2(&format!("{}<p>x</p>{}", "<section>".repeat(depth), "</section>".repeat(depth))).map(drop),
                fb2(&format!("{}<p>x</p>", "<section>".repeat(depth))).map(drop),
                epub(&epub_with(&[("one.xhtml", &page), ("two.xhtml", "<html><body><p>Маяк</p></body></html>")])).map(|book| (book.missing, book.chapters.len())),
            )
        });
        assert!(closed.is_err() && open.is_err(), "{depth}: {closed:?} {open:?}");
        assert_eq!(soup, Ok((missing, 2 - missing)));
    }
    // A quotation mark before them hides nothing.
    for before in ["<?x '?>", "<!DOCTYPE a [<!-- it's -->]>"] {
        let read = on_a_small_thread(move || fb2(&format!("{before}{}<p>x</p>", "<section>".repeat(1_000_000))).map(drop));
        assert!(read.is_err(), "{before}: {read:?}");
    }
}

#[test]
fn a_small_file_does_not_become_a_mountain() {
    // One chapter that is named forty times, and a picture shown without end. For tests a tenth of all numbers will do.
    let long = page("Глава", &format!("<p>{}</p>", "Лодка пришла. ".repeat(12_000)));
    let opf = package(&["1.xhtml"; 40]);
    let own: [(&str, &[u8]); 3] = [("META-INF/container.xml", CONTAINER.as_bytes()), ("OPS/a.opf", opf.as_bytes()), ("OPS/1.xhtml", long.as_bytes())];
    assert_eq!(epub(&archive(&own)).map(drop).unwrap_err().code, Code::TooMuch);
    let picture = "QUJD".repeat(100_000);
    let shown = "<image href=\"#a\"/>".repeat(200);
    let source = format!("<FictionBook><body><section><p>Лодка.</p>{shown}</section></body><binary id=\"a\">{picture}</binary></FictionBook>");
    assert_eq!(import_bytes("a.fb2".as_ref(), "a.fb2", source.as_bytes()).map(drop).unwrap_err().code, Code::TooMuch);
}

#[test]
fn parts_of_an_fb2_stand_over_their_chapters() {
    let source = "<title><p>Вся книга</p></title><epigraph><p>Море.</p></epigraph>\
        <section><title><p>Часть первая</p></title><section><title><p>Глава 1</p></title><p>Раз.</p></section><section><title><p>Глава 2</p></title><p>Два.</p></section></section>\
        <section><title><p>Часть вторая</p></title><p>Вступление.</p><section><title><p>Книга</p></title><section><title><p>Глава 1</p></title><p>Три.</p></section></section>\
        <section><p>Без имени.</p></section></section></body>\
        <body name=\"notes\"><section id=\"n1\"><title><p>1</p></title><p>Сноска.</p></section>";
    let book = fb2(source).unwrap();
    let chapters: Vec<_> = book.chapters.iter().map(|chapter| (chapter.title.as_str(), chapter.text.as_str())).collect();
    // As before: titles are not in the text, and parts have no chapter of their own.
    assert_eq!(
        chapters,
        [("Вся книга", "Море."), ("Глава 1", "Раз."), ("Глава 2", "Два."), ("Часть вторая", "Вступление."), ("Глава 1", "Три."), ("Часть 6", "Без имени."), ("1", "Сноска.")]
    );
    let toc: Vec<_> = book.toc.iter().map(|entry| (entry.title.as_str(), entry.chapter, entry.offset, entry.level)).collect();
    assert_eq!(
        toc,
        [
            ("Вся книга", 0, 0, 0), ("Часть первая", 1, 0, 0), ("Глава 1", 1, 0, 1), ("Глава 2", 2, 0, 1), ("Часть вторая", 3, 0, 0), ("Книга", 4, 0, 1), ("Глава 1", 4, 0, 2),
            // One line for all notes, however many there are.
            ("Примечания", 6, 0, 0),
        ]
    );
    // The present app for Android reads the same lines and does not know their depth.
    let json = serde_json::to_string(&book.toc[..2]).unwrap();
    assert_eq!(json, r#"[{"title":"Вся книга","chapter":0,"offset":0},{"title":"Часть первая","chapter":1,"offset":0}]"#);
}
