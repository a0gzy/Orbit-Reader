//! What the screens see of the shelf: plain data, cheap to clone, rebuilt by the model at every change.
use super::Away;
use crate::book::{Chapter, Line, Mark, Measure, Place, Unit, contents, minutes};
use gpui::SharedString;
use orbit_core::{books::TocEntry, catalog::natural};
use std::{path::PathBuf, rc::Rc};

/// From this share on a book counts as read: the last pages are often notes.
pub const FINISHED: f32 = 99.5;

#[derive(Clone, Default)]
pub struct Shelf {
    /// The order never changes while the program runs, new books go to the end: an index is a good key. Books known only by
    /// their history are here too (`State::Gone`), so that every index of a report leads to a title; `arrange` leaves them out.
    pub books: Vec<Book>,
    /// The book that is read now. 0 on an empty shelf: ask `open_book`.
    pub current: usize,
    /// Over all books. The speed of one book is `Book::words_per_minute`.
    pub words_per_minute: u32,
}

impl Shelf {
    /// The book that is read now, None on an empty shelf.
    pub fn open_book(&self) -> Option<&Book> {
        self.books.get(self.current)
    }

    /// All books of the series this one belongs to, in the order of their numbers, itself included. Only itself without a series.
    pub fn series(&self, book: usize) -> Vec<usize> {
        let Some(series) = self.books.get(book).and_then(|found| found.series.clone()) else { return vec![book] };
        let of_it = |i: &usize| self.books[*i].state != State::Gone && self.books[*i].series.as_ref() == Some(&series);
        let mut found: Vec<usize> = (0..self.books.len()).filter(of_it).collect();
        found.sort_by(|&a, &b| {
            let number = |i: usize| self.books[i].number.unwrap_or(f32::MAX);
            number(a).total_cmp(&number(b)).then_with(|| natural(&self.books[a].title, &self.books[b].title))
        });
        found
    }

    /// So many books to show beside this one: what comes before and after it in a series of three or more, otherwise the books of
    /// the shelf that were read last.
    pub fn neighbours(&self, book: usize, count: usize) -> Vec<usize> {
        let mut run = self.series(book);
        if run.len() < 3 {
            let others = (0..self.books.len()).filter(|&i| i != book && self.books[i].state != State::Gone);
            let mut others: Vec<usize> = others.collect();
            others.sort_by_key(|&i| (!run.contains(&i), std::cmp::Reverse(self.books[i].read_at), i));
            others.truncate(count);
            return others;
        }
        // One before it and the rest after it, as far as there are any.
        let at = run.iter().position(|&i| i == book).unwrap_or(0);
        let from = at.saturating_sub(count / 2).min(run.len().saturating_sub(count + 1));
        run.drain(..from);
        run.into_iter().filter(|&i| i != book).take(count).collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum State {
    #[default]
    Unread,
    Reading,
    Finished,
    /// It lies somewhere else, see `Book::away`: a title and a cover, no text.
    Cloud,
    /// Taken off the shelf or read on another device only: a title and hours of reading.
    Gone,
}

#[derive(Clone, Default)]
pub struct Book {
    pub id: String,
    pub title: SharedString,
    /// Without the series and the number that the title repeats: "Coast. Volume 4. The box" of a series is "The box".
    pub short: SharedString,
    pub author: SharedString,
    pub series: Option<SharedString>,
    /// Number in the series, from the file, the reader or the title.
    pub number: Option<f32>,
    /// What the series calls its parts.
    pub unit: Unit,
    /// The picture as it lies in the file. To show it, ask `Pictures`.
    pub cover: Option<PathBuf>,
    /// 0 to 100, counted in characters like everywhere in the program.
    pub percent: f32,
    pub state: State,
    /// Where a book lies that is not here, for `State::Cloud`.
    pub away: Option<Away>,
    pub stars: u8,
    pub favorite: bool,
    pub tags: Vec<SharedString>,
    pub description: SharedString,
    /// Seconds since 1970, 0 for never.
    pub added: u64,
    pub read_at: u64,
    /// Its files: places are counted in them.
    pub chapters: Rc<[Chapter]>,
    /// Their lengths added up: shares and places of this book.
    pub measure: Rc<Measure>,
    /// The contents as the book has them: its chapters, also those that share a file, and the names over several of them.
    pub lines: Rc<[Line]>,
    /// The same without the names over others: what a person takes for the chapters of the book, however many files it has.
    pub sections: Rc<[Chapter]>,
    /// Chapters of its file that cannot be read.
    pub missing: usize,
    /// Where the reader is, and how much of that chapter lies behind him, 0 to 1.
    pub place: Place,
    pub within: f32,
    /// In the order of the text.
    pub marks: Rc<[Mark]>,
    /// The whole book, what is left of it and of the chapter, at the speed of this reader in this book.
    pub minutes: u32,
    pub minutes_left: u32,
    pub chapter_minutes_left: u32,
    /// The speed these minutes are counted with.
    pub words_per_minute: u32,
    pub words: usize,
    /// Minutes that were really read of it on all devices, with a date or without: the one number that every screen says. And the words that
    /// were counted in them.
    pub spent: u32,
    pub counted: usize,
    /// "EPUB", "FB2"; empty for a book that is not here.
    pub format: SharedString,
}

impl Book {
    pub fn fixed_pages(&self) -> bool {
        matches!(self.format.as_ref(), "PDF" | "CBZ")
    }

    /// Whether its text is on this computer.
    pub fn here(&self) -> bool {
        !matches!(self.state, State::Cloud | State::Gone)
    }

    /// How much of it is read, in percent. Of a finished book all of it: behind the last page that was read there may still be notes.
    pub fn read(&self) -> f32 {
        if self.state == State::Finished { 100. } else { self.percent }
    }

    /// Whether somebody counted while it was read: then `spent` is the time that it took. Of a book that was read elsewhere it is only a
    /// part, and how long the book is has to be estimated (`minutes`).
    pub fn is_timed(&self) -> bool {
        self.spent > 0 && self.counted as f32 >= 0.5 * self.words as f32 * self.read() / 100.
    }

    /// The chapter that is to be read now: that of the place, or the next one when it has no words. Many files begin with a page
    /// that is only the cover, and "0 minutes to the end of the cover" is nothing to say about a book.
    pub fn chapter_now(&self) -> usize {
        let at = self.place.chapter;
        if self.fixed_pages() {
            return at;
        }
        (at..self.chapters.len()).find(|&i| self.chapters[i].words > 0).unwrap_or(at)
    }

    /// The place that is to be read now, see `chapter_now`.
    pub fn place_now(&self) -> Place {
        let now = self.chapter_now();
        if now == self.place.chapter { self.place } else { Place { chapter: now, offset: 0 } }
    }

    /// The line of the contents that a place belongs to.
    pub fn line(&self, place: Place) -> Option<&Line> {
        contents::line_at(&self.lines, place).map(|n| &self.lines[n])
    }

    /// Gives the book its chapters, and its contents as the file has them.
    pub(super) fn set_chapters(&mut self, chapters: Rc<[Chapter]>, toc: &[TocEntry]) {
        self.measure = Rc::new(Measure::new(&chapters));
        self.lines = contents::lines(&chapters, toc, &self.measure);
        let section = |line: &Line| Chapter {
            heading: line.heading.clone(),
            words: line.words,
            at: self.measure.share(line.place),
            place: line.place,
            ..Chapter::default()
        };
        self.sections = self.lines.iter().filter(|line| !line.over).map(section).collect();
        (self.words, self.chapters) = (self.measure.words(), chapters);
    }

    /// Chapters as a person counts them: those with a number when most have one. A cover, a title page, the name of a part and the notes are
    /// sections too, but nobody calls them chapters.
    pub fn chapter_count(&self) -> usize {
        let numbered = self.sections.iter().filter(|section| section.heading.number.is_some()).count();
        if numbered * 2 >= self.sections.len() { numbered } else { self.sections.len() }
    }

    /// Which of the sections is to be read now.
    pub fn section_now(&self) -> usize {
        let now = self.place_now();
        self.sections.partition_point(|section| section.place <= now).saturating_sub(1)
    }

    /// Minutes to read one of the sections.
    pub fn section_minutes(&self, section: usize) -> u32 {
        self.sections.get(section).map_or(0, |c| minutes(c.words as f32, self.words_per_minute))
    }

    /// Words from a place to the end of its chapter, as the contents have it, and to the end of the book.
    pub fn words_left(&self, place: Place) -> (f32, f32) {
        contents::words_left(&self.lines, &self.measure, place)
    }

    /// Moves the reader and counts anew what depends on the place.
    pub(super) fn go(&mut self, place: Place) {
        self.place = self.measure.clamp(place);
        (self.within, self.percent) = (self.measure.within(self.place), self.measure.share(self.place) * 100.);
        if self.here() {
            self.state = match (self.place.chapter, self.place.offset) {
                _ if self.percent >= FINISHED => State::Finished,
                (0, 0) => State::Unread,
                _ => State::Reading,
            };
        }
        self.time();
    }

    /// Counts the minutes anew, after the place or the speed changed.
    pub(super) fn time(&mut self) {
        let (chapter, book) = self.words_left(self.place_now());
        self.minutes = minutes(self.words as f32, self.words_per_minute);
        let left = |words| if self.state == State::Finished { 0 } else { minutes(words, self.words_per_minute) };
        (self.chapter_minutes_left, self.minutes_left) = (left(chapter), left(book));
    }
}

/// Books for the tests of this module: `chapters` holds characters and words of each.
#[cfg(test)]
pub(super) fn sample(chapters: &[(usize, usize)]) -> Book {
    let mut book = Book { words_per_minute: 200, ..Book::default() };
    book.set_chapters(Chapter::list(chapters.iter().map(|&(chars, words)| (Default::default(), chars, words))), &[]);
    book
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_come_from_the_series() {
        let of = |series: &str, number: f32, read_at: u64| Book {
            series: (!series.is_empty()).then(|| series.to_owned().into()),
            number: Some(number),
            read_at,
            ..Book::default()
        };
        // The last volume was added later and stands at the end.
        let books = vec![
            of("Sea", 1., 9),
            of("Sea", 2., 8),
            of("Sea", 4., 0),
            of("", 0., 5),
            of("Hill", 1., 7),
            of("Hill", 2., 0),
            of("Sea", 3., 0),
        ];
        let shelf = Shelf { books, ..Shelf::default() };
        assert_eq!((shelf.series(0), shelf.series(3), shelf.series(5)), (vec![0, 1, 6, 2], vec![3], vec![4, 5]));
        assert_eq!(
            (shelf.neighbours(0, 2), shelf.neighbours(1, 2), shelf.neighbours(6, 2), shelf.neighbours(2, 2)),
            (vec![1, 6], vec![0, 6], vec![1, 2], vec![1, 6])
        );
        assert_eq!((shelf.neighbours(5, 2), shelf.neighbours(3, 3)), (vec![4, 0], vec![0, 1, 4]));
        assert_eq!((Shelf::default().series(0), Shelf::default().neighbours(0, 2)), (vec![0], vec![]));
    }

    #[test]
    fn minutes_follow_the_place_and_the_speed() {
        let mut book = sample(&[(6000, 1000), (4000, 700)]);
        book.go((0, 0).into());
        assert_eq!((book.state, book.percent, book.minutes, book.minutes_left, book.chapter_minutes_left), (State::Unread, 0., 9, 9, 5));
        book.go((0, 3000).into());
        assert_eq!((book.state, book.percent.round(), book.minutes_left, book.chapter_minutes_left), (State::Reading, 30., 6, 3));
        book.words_per_minute = 100;
        book.time();
        assert_eq!((book.minutes, book.minutes_left, book.chapter_minutes_left, book.section_minutes(1)), (17, 12, 5, 7));
        // A cover without words stands before the first chapter: that one is to be read.
        let mut book = sample(&[(1, 0), (6000, 1000), (4000, 700)]);
        book.go((0, 0).into());
        assert_eq!((book.chapter_now(), book.chapter_minutes_left, book.minutes_left, book.state), (1, 5, 9, State::Unread));
        let mut book = sample(&[(6000, 1000), (4000, 700)]);
        // The last lines of the notes are not worth a minute on the shelf.
        book.go((1, 3960).into());
        assert_eq!((book.state, book.minutes_left, book.chapter_minutes_left), (State::Finished, 0, 0));
    }

    #[test]
    fn some_minutes_of_a_whole_book_are_not_its_time() {
        let mut book = sample(&[(6000, 1000), (4000, 700)]);
        book.go((1, 4000).into());
        (book.spent, book.counted) = (3, 500);
        assert!(!book.is_timed());
        (book.spent, book.counted) = (8, 1500);
        assert!(book.is_timed());
        // Of a book that is being read the part that lies behind the reader counts.
        book.go((0, 3000).into());
        (book.spent, book.counted) = (3, 500);
        assert!(book.is_timed());
    }
}
