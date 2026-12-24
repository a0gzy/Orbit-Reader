//! A library of one invented book, for the tests.
pub use super::*;
use crate::{
    book::{Chapter, heading},
    samples,
};
pub use orbit_core::shelf::StoredChapter;
use std::cell::{Cell, RefCell};

/// Chapters of so many paragraphs of an invented story; 0 for a chapter of one word.
pub fn story(chapters: &[usize]) -> Vec<StoredChapter> {
    let (prose, name, nobody) = (samples::prose(), samples::text("reader.chapter"), samples::text("reader.nobody"));
    let chapter = |(n, &count): (usize, &usize)| {
        let title = name.replace("{}", &(n + 1).to_string());
        let body: Vec<&str> = (0..count).map(|k| prose[(k * 5 + n * 11) % prose.len()]).collect();
        let text = if count == 0 { nobody.clone() } else { format!("{title}\n\n{}", body.join("\n\n")) };
        StoredChapter { title, text, ..Default::default() }
    };
    chapters.iter().enumerate().map(chapter).collect()
}

#[derive(Default)]
struct Told {
    marks: Vec<Mark>,
    place: Place,
    seconds: f64,
    words: usize,
}

pub struct Shelf {
    pub chapters: RefCell<Vec<StoredChapter>>,
    told: RefCell<Told>,
    /// Where the book was left before it is opened.
    pub left: Cell<Place>,
    /// The way back that the reader has told of, and how often it was told.
    pub back: Cell<(Option<Place>, usize)>,
    pub toc: RefCell<Vec<orbit_core::books::TocEntry>>,
}

impl Shelf {
    pub fn new(chapters: Vec<StoredChapter>) -> Rc<Self> {
        let (told, left) = (Default::default(), Default::default());
        Rc::new(Self { chapters: chapters.into(), told, left, back: Default::default(), toc: Default::default() })
    }

    pub fn length(&self, chapter: usize) -> usize {
        self.chapters.borrow()[chapter].text.chars().count()
    }

    pub fn words(&self) -> usize {
        self.chapters.borrow().iter().map(|c| orbit_core::statistics::words(&c.text)).sum()
    }

    /// Whether the reader told that he is behind the last character.
    pub fn is_read(&self) -> bool {
        let last = self.chapters.borrow().len() - 1;
        self.told.borrow().place == Place { chapter: last, offset: self.length(last) }
    }

    pub fn read(&self) -> (f64, usize) {
        (self.told.borrow().seconds, self.told.borrow().words)
    }
}

impl Link for Shelf {
    fn open(&self, _: usize, _: &App) -> Option<Opened> {
        let chapters = self.chapters.borrow();
        let list = chapters.iter().map(|c| (heading(&c.title), c.text.chars().count(), orbit_core::statistics::words(&c.text)));
        Some(Opened {
            id: "test".into(),
            chapters: Chapter::list(list),
            toc: self.toc.borrow().clone().into(),
            place: self.left.get(),
            store: Arc::new(source::Memory { chapters: chapters.clone(), ..Default::default() }),
        })
    }

    fn marks(&self, _: usize, _: &App) -> Rc<[Mark]> {
        self.told.borrow().marks.clone().into()
    }

    fn speed(&self, _: usize, _: &App) -> u32 {
        220
    }

    fn moved(&self, _: usize, place: Place, _: &mut App) {
        self.told.borrow_mut().place = place;
    }

    fn left(&self, _: usize, from: Option<Place>, _: &mut App) {
        self.back.set((from, self.back.get().1 + 1));
    }

    fn mark(&self, _: usize, place: Place, on: bool, words: SharedString, _: &mut App) {
        let marks = &mut self.told.borrow_mut().marks;
        marks.retain(|m| m.place != place);
        if on {
            marks.push(Mark { place, share: 0., words });
        }
    }

    fn count(&self, _: usize, read: Read, _: &mut App) {
        let mut told = self.told.borrow_mut();
        told.seconds += read.seconds;
        told.words += read.words;
    }
}
