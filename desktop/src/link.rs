//! The joint between the model and the reader, which do not know each other: texts, places, bookmarks, speed and counted
//! reading of the shelf, as the reader asks for them. A finished book that is only looked into stays finished: `pass`.
mod pass;

use crate::{
    book::{Chapter, Line, Mark, Measure, Place},
    model::{FINISHED, Model, State, Stir, Texts},
    reader::{Link, Opened, Read, Reader, Store, behind},
};
use gpui::{App, AppContext as _, Entity, SharedString};
use orbit_core::shelf::StoredChapter;
use pass::{Pass, Spot, Told};
use std::{cell::RefCell, rc::Rc, sync::Arc};

/// Words a minute that the reader chose for the automatic reading.
const SPEED: &str = "reader.speed";

/// A reader for the shelf that is in the model now, without a book: the program opens one when its screen is made. For another shelf there
/// is a new one, because every index means another book then.
///
/// What happens to the open book behind its back comes here too: another device has read on while nobody looked at it, it has another
/// text, or it is not on the shelf any more.
pub fn reader(model: &Entity<Model>, cx: &mut App) -> Entity<Reader> {
    let (memory, speed) = (model.read(cx).folder().join("pages.json"), model.read(cx).recall(SPEED));
    cx.new(|cx| {
        // Bookmarks can be changed on the shelf too.
        cx.observe(model, |reader: &mut Reader, _, cx| reader.marks_changed(cx)).detach();
        cx.subscribe(model, |reader: &mut Reader, model, stir: &Stir, cx| {
            let open = reader.book();
            match *stir {
                // The way back leads to the page that was open here, or to the one that was left to look something up.
                Stir::Moved(book, place) if open == Some(book) => {
                    reader.follow(place, cx);
                    let (left, jumped) = (model.read(cx).left(book), model.read(cx).has_jumped(book));
                    if let Some(left) = left {
                        if jumped { reader.bring_back(left, cx) } else { reader.offer_back(left, cx) }
                    }
                }
                Stir::Renewed(book) if open == Some(book) => reader.reopen(book, cx),
                Stir::Gone(book) if open == Some(book) => {
                    let current = model.read(cx).shelf().current;
                    reader.reopen(current, cx);
                }
                _ => {}
            }
        })
        .detach();
        Reader::new(Rc::new(Shelf { model: model.clone(), pass: RefCell::default() }), Some(memory), speed)
    })
}

/// Part of the story before a place, 0 to 1. Whoever reads the notes behind it has finished it, and that does not begin it anew.
fn of_story(chapters: &[Chapter], lines: &[Line], measure: &Measure, place: Place) -> f32 {
    let end = behind(chapters, lines).map_or(1., |chapter| measure.share((chapter, 0).into()));
    if end > 0. { (measure.share(place) / end).min(1.) } else { 1. }
}

struct Shelf {
    model: Entity<Model>,
    /// What is not told yet about a finished book.
    pass: RefCell<Pass>,
}

impl Shelf {
    /// What a place means in a book, and whether the shelf has that book as finished.
    fn spot(&self, book: usize, place: Place, cx: &App) -> (Spot, bool) {
        let shelf = self.model.read(cx).shelf();
        let found = shelf.books.get(book);
        let share = found.map_or(0., |book| of_story(&book.chapters, &book.lines, &book.measure, place));
        let ends = found.is_some_and(|book| book.measure.share(place) * 100. >= FINISHED);
        (Spot { place, share, ends }, found.is_some_and(|book| book.state == State::Finished))
    }

    fn tell(&self, book: usize, told: Told, cx: &mut App) {
        self.model.update(cx, |model, cx| {
            if let Some(read) = told.read {
                model.count(book, read.seconds, read.words, cx);
            }
            if let Some(place) = told.place {
                model.go(book, place, cx);
            }
        });
    }
}

impl Link for Shelf {
    fn open(&self, book: usize, cx: &App) -> Option<Opened> {
        let model = self.model.read(cx);
        let (shelf, texts) = (model.shelf(), model.texts(book)?);
        let found = shelf.books.get(book)?;
        let (id, chapters, toc) = (found.id.clone(), found.chapters.clone(), texts.toc.clone());
        let (spot, finished) = self.spot(book, found.place, cx);
        self.pass.borrow_mut().open(book, finished.then_some(spot));
        Some(Opened { id, chapters, toc, place: found.place, store: texts.into_store() })
    }

    fn marks(&self, book: usize, cx: &App) -> Rc<[Mark]> {
        self.model.read(cx).shelf().books.get(book).map(|book| book.marks.clone()).unwrap_or_default()
    }

    fn speed(&self, book: usize, cx: &App) -> u32 {
        let shelf = self.model.read(cx).shelf();
        shelf.books.get(book).map_or(shelf.words_per_minute, |book| book.words_per_minute)
    }

    fn moved(&self, book: usize, place: Place, cx: &mut App) {
        let (spot, finished) = self.spot(book, place, cx);
        let told = self.pass.borrow_mut().moved(book, spot, finished);
        self.tell(book, told, cx);
    }

    fn meant(&self, book: usize, cx: &mut App) {
        let told = self.pass.borrow_mut().meant(book);
        self.tell(book, told, cx);
    }

    fn left(&self, book: usize, from: Option<Place>, cx: &mut App) {
        self.model.update(cx, |model, _| model.jumped(book, from));
    }

    fn mark(&self, book: usize, place: Place, on: bool, words: SharedString, cx: &mut App) {
        self.model.update(cx, |model, cx| model.mark(book, place, on, words, cx));
    }

    fn count(&self, book: usize, read: Read, cx: &mut App) {
        let finished = self.spot(book, Place::default(), cx).1;
        let told = self.pass.borrow_mut().count(book, read, finished);
        self.tell(book, told, cx);
    }

    fn chose(&self, speed: u32, cx: &mut App) {
        self.model.update(cx, |model, _| model.remember(SPEED, &speed));
    }
}

struct Files {
    texts: Texts,
    pdf: orbit_core::books::pages::PdfPages,
}

impl Texts {
    pub(crate) fn into_store(self) -> Arc<dyn Store> {
        Arc::new(Files { texts: self, pdf: Default::default() })
    }
}

impl Store for Files {
    fn chapter(&self, index: usize) -> Result<StoredChapter, String> {
        self.texts.chapter(index)
    }

    fn picture(&self, file: &str) -> Result<Vec<u8>, String> {
        self.texts.picture(file)
    }

    fn scaled_picture(&self, file: &str, edge: u32) -> Result<Vec<u8>, String> {
        if orbit_core::books::pages::dimensions(file).is_some() {
            return self.pdf.picture(&self.texts.picture_file(file), edge).map_err(|e| e.to_string());
        }
        self.picture(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        book::Heading,
        model::{Loaded, Span, State, clock},
        reader::PageStyle,
        samples::{check, headless, rows},
    };
    use gpui::AsyncApp;
    use orbit_core::books::golden;
    use std::time::Duration;

    /// "14 h to the end of the book" stands in the library, and a second later under the page: both count by the letters.
    #[test]
    fn the_page_and_the_shelf_say_the_same_time() {
        let folder = std::env::temp_dir().join(format!("orbit-link-time-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        // Paragraphs of long and of short words: a half of the letters is not a half of the words.
        let chapter = |n: usize| {
            let (short, long) = ("a bc de ".repeat(900 * n), "incomprehensibilities ".repeat(1500));
            format!("<section><title><p>{n}</p></title><p>{short}</p><p>{long}</p></section>")
        };
        let text = (1..=4).map(chapter).collect::<String>();
        let head = "<description><title-info><book-title>Long</book-title></title-info></description>";
        let text = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><FictionBook>{head}<body>{text}</body></FictionBook>");
        orbit_core::shelf::Shelf::open(&folder, "desktop").unwrap().add("long.fb2", text.as_bytes()).unwrap();
        let place = folder.clone();
        headless(async move |cx| {
            let model = cx.update(|cx| cx.new(|cx| Model::with(Loaded::open(&place).unwrap(), cx)));
            let chapters = cx.update(|cx| model.read(cx).shelf().books[0].chapters.clone());
            check!(chapters.len() > 2 && chapters.iter().map(|chapter| chapter.words).sum::<usize>() > 20_000, "{}", chapters.len());
            for (chapter, share) in [(0, 0.3), (1, 0.5), (2, 0.02), (2, 0.97), (chapters.len() - 1, 0.6)] {
                let (place, left, book) = cx.update(|cx| {
                    let length = model.read(cx).shelf().books[0].measure.length(chapter);
                    let place = Place { chapter, offset: (length as f32 * share) as usize };
                    model.update(cx, |model, cx| model.go(0, place, cx));
                    // A reader that has just been opened is there at once, before its pages are.
                    let reader = reader(&model, cx);
                    let style = PageStyle { turn: 0., ..PageStyle::new("Georgia", 19., 33., 300., 200., gpui::black()) };
                    reader.update(cx, |reader, cx| {
                        reader.set_style(style, cx);
                        reader.open(0, None, cx);
                    });
                    (place, reader.read(cx).left(), model.read(cx).shelf().books[0].clone())
                });
                let (page, shelf) = ((left.chapter_minutes, left.book_minutes), (book.chapter_minutes_left, book.minutes_left));
                check!(left.place == place && page == shelf && shelf.1 > 0, "at {place:?} the page says {page:?} and the shelf {shelf:?}");
            }
            Ok(())
        });
        crate::samples::clear(&folder);
    }

    #[test]
    fn notes_are_no_part_of_the_story() {
        let named = |name: &str| Heading { name: name.to_owned().into(), ..Heading::default() };
        let notes = &rows::<String>("reader.behind")[0];
        let story = |last: &str| [(named("1"), 1000, 200), (named("2"), 1000, 200), (named(last), 500, 100)];
        let share = |last: &str, place: (usize, usize)| {
            let chapters = Chapter::list(story(last));
            of_story(&chapters, &[], &Measure::new(&chapters), place.into())
        };
        // A long list of notes, a fifth of the book: in front of it and in it the story is over.
        assert_eq!([(0, 0), (1, 0), (2, 0), (2, 400)].map(|place| share(notes, place)), [0., 0.5, 1., 1.]);
        assert!((share("3", (2, 0)) - 0.8).abs() < 0.001, "{}", share("3", (2, 0)));
        assert_eq!(of_story(&[], &[], &Measure::new(&[]), Place::default()), 0.);
    }

    #[test]
    fn a_book_of_the_shelf_is_read_and_the_shelf_knows() {
        let folder = std::env::temp_dir().join(format!("orbit-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        orbit_core::shelf::Shelf::open(&folder, "desktop").unwrap().add("golden.epub", &golden::epub()).unwrap();
        let place = folder.clone();
        headless(async move |cx| {
            let model = cx.update(|cx| cx.new(|cx| Model::with(Loaded::open(&place).unwrap(), cx)));
            let reader = cx.update(|cx| reader(&model, cx));
            cx.update(|cx| {
                reader.update(cx, |reader, cx| {
                    reader.set_style(PageStyle { turn: 0., ..PageStyle::new("Georgia", 19., 33., 300., 200., gpui::black()) }, cx);
                    reader.open(0, Some((1, 0).into()), cx);
                    reader.present(true, cx);
                })
            });
            for _ in 0..200 {
                if cx.update(|cx| reader.read(cx).spread().is_some()) {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(10)).await;
            }
            let shelf = |cx: &mut AsyncApp| cx.update(|cx| model.read(cx).shelf());
            let book = shelf(cx).books[0].clone();
            check!(book.place == (1, 0).into() && book.state == State::Reading, "{:?} {:?}", book.place, book.state);
            // The same title on the page and in the contents.
            let title = cx.update(|cx| reader.read(cx).spread().map(|spread| spread.heading));
            check!(title.as_ref() == Some(&book.chapters[1].heading), "{title:?}");
            // A bookmark of the reader is one of the shelf, and one that the shelf takes away is gone here.
            cx.update(|cx| reader.update(cx, |reader, cx| reader.toggle_mark(cx)));
            let marks = shelf(cx).books[0].marks.clone();
            check!(marks.len() == 1 && marks[0].place == (1, 0).into() && !marks[0].words.is_empty(), "{marks:?}");
            check!(cx.update(|cx| reader.read(cx).marks()) == marks, "the reader has other bookmarks");
            cx.update(|cx| model.update(cx, |model, cx| model.mark(0, marks[0].place, false, "".into(), cx)));
            check!(cx.update(|cx| reader.read(cx).marks().is_empty()), "the bookmark stays in the reader");
            // Time in front of the page is in the report of today at once.
            cx.background_executor().timer(Duration::from_millis(300)).await;
            cx.update(|cx| reader.update(cx, |reader, cx| reader.present(false, cx)));
            let read = cx.update(|cx| model.read(cx).report(Span::Day, clock::now().date, Some(0)).total);
            check!((0.2..5.).contains(&read.seconds), "{} seconds", read.seconds);
            // The chosen speed comes back with the next reader.
            cx.update(|cx| reader.update(cx, |reader, cx| reader.set_speed(330, cx)));
            let next = cx.update(|cx| super::reader(&model, cx));
            check!(cx.update(|cx| next.read(cx).auto_speed()) == 330, "another speed");
            Ok(())
        });
        // The program writes in the background, the last time after its end.
        let gone = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            std::fs::remove_dir_all(&folder).is_ok()
        });
        assert!(gone, "{} is still in use", folder.display());
    }

    /// What the shelf shows, what the disk has for the other devices, and what the day counts: nothing of it knows of a look into a finished
    /// book, until somebody really reads it again.
    #[test]
    fn a_finished_book_stays_finished_until_it_is_read_again() {
        let folder = std::env::temp_dir().join(format!("orbit-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (id, end) = {
            let mut shelf = orbit_core::shelf::Shelf::open(&folder, "desktop").unwrap();
            let id = shelf.add("golden.fb2", &golden::fb2()).unwrap().id;
            let last = shelf.book(&id).unwrap().chapters.len() - 1;
            let end = shelf.set_position(&id, last, usize::MAX).unwrap();
            (id, end)
        };
        let place = folder.clone();
        headless(async move |cx| {
            let model = cx.update(|cx| cx.new(|cx| Model::with(Loaded::open(&place).unwrap(), cx)));
            let shelf = Shelf { model: model.clone(), pass: RefCell::default() };
            // On the shelf, on the disk: state, percent and minutes of today, place and its time.
            let known = |cx: &mut AsyncApp| {
                let library = cx.update(|cx| model.read(cx).library());
                library.flush();
                let there = library.shelf().lock().unwrap().progress(&id).cloned().unwrap();
                let (book, minutes) = cx.update(|cx| (model.read(cx).shelf().books[0].clone(), model.read(cx).today().minutes));
                ((book.state, book.read(), minutes, book.place), (there.chapter, there.offset, there.updated_at))
            };
            let last = Place { chapter: end.chapter, offset: end.offset };
            let finished = ((State::Finished, 100., 0, last), (end.chapter, end.offset, end.updated_at));
            let look = |cx: &mut AsyncApp| {
                cx.update(|cx| {
                    let opened = shelf.open(0, cx).map(|opened| opened.place);
                    shelf.moved(0, Place::default(), cx);
                    shelf.count(0, Read { seconds: 20., words: 0 }, cx);
                    shelf.moved(0, (2, 0).into(), cx);
                    shelf.count(0, Read { seconds: 25., words: 0 }, cx);
                    opened
                })
            };
            check!(known(cx) == finished, "{:?}", known(cx));
            check!(look(cx) == Some(last), "opened elsewhere");
            check!(known(cx) == finished, "a look is told: {:?}", known(cx));
            // The tablet is in the middle of it. Whoever stays means the page that he sees, not the end.
            cx.update(|cx| model.update(cx, |model, cx| model.pretend_elsewhere(0.4, cx)));
            check!(known(cx).0 == finished.0 && known(cx).1.0 < end.chapter, "{:?}", known(cx));
            cx.update(|cx| shelf.meant(0, cx));
            cx.update(|cx| model.update(cx, |model, cx| model.answer(0, false, cx)));
            let ((state, _, _, here), there) = known(cx);
            check!((state, here, there.0) == (State::Reading, (2, 0).into(), 2), "{state:?} {here:?} {there:?}");
            // Read to the end once more, and looked into again: finished at once, and still.
            cx.update(|cx| shelf.moved(0, last, cx));
            let again = known(cx);
            check!(again.0.0 == State::Finished && again.1.0 == end.chapter, "{again:?}");
            look(cx);
            check!(known(cx) == again, "{:?}", known(cx));
            // A minute of it is reading, all of it, and the page of that moment is the place.
            cx.update(|cx| shelf.count(0, Read { seconds: 15., words: 0 }, cx));
            let ((state, percent, minutes, here), there) = known(cx);
            check!((state, minutes, here) == (State::Reading, 1, (2, 0).into()) && percent < 60., "{state:?} {percent} {minutes} {here:?}");
            check!(there.0 == 2, "{there:?}");
            Ok(())
        });
        crate::samples::clear(&folder);
    }
}
