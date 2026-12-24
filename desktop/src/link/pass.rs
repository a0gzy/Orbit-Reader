//! A finished book that is opened once more. A look at its first pages, a word that somebody looks up in it, the last page read again: with
//! none of that it begins anew. It stays finished, on the shelf, on the disk and for the other devices, until the new reading is real; then the
//! shelf hears of it, with the page that is open at that moment. Whoever closes it before, opens another one or ends the program has only
//! looked into it.
//!
//! | What | when it is told |
//! |---|---|
//! | the time | after a minute in front of the pages, all of it |
//! | the place | after a minute in front of pages that are not the last ones, or with the third page that was read one after the other from the beginning, or when somebody says that he means this page (`meant`) |
//!
//! The very first page is never told: a book that lies there has not been begun, and this one was read to its end.
use crate::{book::Place, reader::Read};

/// So long is more than a look.
const MINUTE: f64 = 60.;
/// So many pages, and what counts as one: so many words of it can have been read. A cover, a motto and a page that is leafed past have less.
const PAGES: u32 = 3;
const WORDS: usize = 30;
/// From here on somebody only reads the end once more.
const LAST: f32 = 0.97;

/// What the shelf has to hear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    pub read: Option<Read>,
    pub place: Option<Place>,
}

/// A place in the book, and what it means there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub place: Place,
    /// Part of the story before it, 0 to 1. Notes and sources are behind it.
    pub share: f32,
    /// A book that is read up to here is finished.
    pub ends: bool,
}

/// What nobody knows yet about a finished book that is open.
#[derive(Clone, Copy, Debug)]
struct Look {
    book: usize,
    spot: Spot,
    /// Time that was not told, None since the first minute is over.
    held: Option<Read>,
    /// Seconds in front of pages that are not the last ones.
    seconds: f64,
    /// Pages read one after the other since the beginning; None when somebody jumped into the book.
    pages: Option<u32>,
    /// The next place comes from turning a page with so many words, not from a jump.
    turned: Option<usize>,
}

impl Look {
    fn new(book: usize, spot: Spot) -> Self {
        Self { book, spot, held: Some(Read::default()), seconds: 0., pages: None, turned: None }
    }

    /// The new reading is real, if this page can be told at all.
    fn is_real(&self) -> bool {
        self.spot.place != Place::default() && (self.pages >= Some(PAGES) || self.seconds >= MINUTE)
    }
}

/// The joint between the reader and the shelf asks it about every place and all time.
#[derive(Debug, Default)]
pub struct Pass {
    look: Option<Look>,
    /// A book is being opened: the last seconds of the one before are still to come.
    next: Option<(usize, Option<Look>)>,
}

impl Pass {
    /// A book is opened. `finished`: where a finished one was left.
    pub fn open(&mut self, book: usize, finished: Option<Spot>) {
        self.next = Some((book, finished.map(|spot| Look::new(book, spot))));
    }

    fn look(&mut self, book: usize) -> Option<&mut Look> {
        if self.next.as_ref().is_some_and(|(next, _)| *next == book) {
            self.look = self.next.take().and_then(|(_, look)| look);
        }
        self.look.as_mut().filter(|look| look.book == book)
    }

    /// The book is somewhere now that everybody may know of: what was held is told, nothing more is.
    fn end(&mut self, book: usize) -> Option<Read> {
        let held = self.look(book).and_then(|look| look.held).filter(|held| held.seconds > 0.);
        self.look = self.look.filter(|look| look.book != book);
        held
    }

    /// The reader is somewhere else in the book. `finished`: the shelf has it as read to its end.
    pub fn moved(&mut self, book: usize, spot: Spot, finished: bool) -> Told {
        if !finished {
            return Told { read: self.end(book), place: Some(spot.place) };
        } else if spot.ends {
            // Back at the end, or further there: it never was anywhere else.
            if let Some(look) = self.look(book) {
                (look.spot, look.seconds, look.pages, look.turned) = (spot, 0., None, None);
            }
            return Told { read: None, place: Some(spot.place) };
        }
        if self.look(book).is_none() {
            self.look = Some(Look::new(book, spot));
        }
        let Some(look) = self.look(book) else { return Told::default() };
        look.pages = match (look.pages, look.turned.take()) {
            _ if spot.place == Place::default() => Some(0),
            (Some(pages), Some(words)) => Some(pages + u32::from(words >= WORDS)),
            // A page back is still in what was read.
            (pages, None) if spot.place <= look.spot.place => pages,
            _ => None,
        };
        look.spot = spot;
        self.tell(book)
    }

    /// Time in front of the pages. With words a page was turned: its new place comes next.
    pub fn count(&mut self, book: usize, read: Read, finished: bool) -> Told {
        let Some(look) = self.look(book).filter(|_| finished) else {
            let held = self.end(book).unwrap_or_default();
            return Told { read: Some(Read { seconds: held.seconds + read.seconds, words: held.words + read.words }), place: None };
        };
        look.turned = Some(read.words).filter(|words| *words > 0);
        if look.spot.share < LAST {
            look.seconds += read.seconds;
        }
        let all = look.held.map_or(read, |held| Read { seconds: held.seconds + read.seconds, words: held.words + read.words });
        look.held = look.held.and(Some(all)).filter(|all| all.seconds < MINUTE);
        let read = look.held.is_none().then_some(all);
        // While a page turns the place is still the old one.
        let told = if look.turned.is_some() { Told::default() } else { self.tell(book) };
        Told { read: read.or(told.read), ..told }
    }

    /// Somebody says that this page is where he is.
    pub fn meant(&mut self, book: usize) -> Told {
        let place = self.look(book).map(|look| look.spot).filter(|spot| !spot.ends && spot.place != Place::default());
        if place.is_none() { Told::default() } else { Told { read: self.end(book), place: place.map(|spot| spot.place) } }
    }

    /// The place, as soon as it is real.
    fn tell(&mut self, book: usize) -> Told {
        let real = self.look(book).filter(|look| look.is_real()).map(|look| look.spot.place);
        if real.is_none() { Told::default() } else { Told { read: self.end(book), place: real } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const END: Spot = Spot { place: Place { chapter: 30, offset: 900 }, share: 1., ends: true };
    const NONE: Told = Told { read: None, place: None };

    fn at(chapter: usize, offset: usize) -> Spot {
        Spot { place: Place { chapter, offset }, share: chapter as f32 / 31., ends: false }
    }

    fn read(seconds: f64, words: usize) -> Read {
        Read { seconds, words }
    }

    fn told(read: Read) -> Told {
        Told { read: Some(read), place: None }
    }

    /// Book 7, finished, opened at its beginning.
    fn again() -> Pass {
        let mut pass = Pass::default();
        pass.open(7, Some(END));
        assert_eq!(pass.moved(7, at(0, 0), true), NONE);
        pass
    }

    /// A page is read for so long and turned.
    fn turn(pass: &mut Pass, seconds: f64, words: usize, to: Spot) -> [Told; 2] {
        [pass.count(7, read(seconds, words), true), pass.moved(7, to, true)]
    }

    #[test]
    fn a_look_into_a_finished_book_leaves_no_trace() {
        let mut pass = again();
        assert_eq!((pass.count(7, read(15., 0), true), pass.count(7, read(15., 0), true)), (NONE, NONE));
        assert_eq!(turn(&mut pass, 5., 210, at(0, 400)), [NONE; 2]);
        // Another book is opened, a finished one too: the last seconds of this one are still a look, and then it is forgotten.
        pass.open(3, Some(END));
        assert_eq!((pass.count(7, read(20., 0), true), pass.moved(3, at(0, 0), true)), (NONE, NONE));
        pass.open(7, Some(END));
        assert_eq!((pass.count(3, read(50., 0), true), pass.count(7, read(40., 0), true)), (NONE, NONE));
        // One that is not finished has nothing to hide.
        pass.open(4, None);
        assert_eq!(pass.count(4, read(2., 0), false), told(read(2., 0)));
        assert_eq!(pass.moved(4, at(2, 0), false), Told { read: None, place: Some(at(2, 0).place) });
    }

    #[test]
    fn the_third_page_from_the_beginning_is_reading() {
        let mut pass = again();
        // The cover and the motto are no pages to read, and a page back takes nothing away.
        assert_eq!(turn(&mut pass, 3., 4, at(1, 0)), [NONE; 2]);
        assert_eq!(turn(&mut pass, 6., 120, at(1, 300)), [NONE; 2]);
        assert_eq!(turn(&mut pass, 8., 200, at(1, 700)), [NONE; 2]);
        assert_eq!((pass.count(7, read(1., 0), true), pass.moved(7, at(1, 300), true)), (NONE, NONE));
        let all = read(3. + 6. + 8. + 1. + 5., 4 + 120 + 200 + 90);
        assert_eq!(turn(&mut pass, 5., 90, at(1, 700)), [NONE, Told { read: Some(all), place: Some(at(1, 700).place) }]);
        // From now on the shelf has it as a book that is being read, and hears everything.
        assert_eq!(pass.count(7, read(9., 0), false), told(read(9., 0)));
        assert_eq!(pass.moved(7, at(1, 900), false).place, Some(at(1, 900).place));
    }

    #[test]
    fn a_minute_is_reading_but_leafing_is_not() {
        let mut pass = again();
        // Somebody looks for a scene.
        assert_eq!(pass.moved(7, at(12, 0), true), NONE);
        for page in 1..9 {
            assert_eq!(turn(&mut pass, 3., 75, at(12, page * 300)), [NONE; 2], "{page}");
        }
        // And stays there.
        assert_eq!((pass.count(7, read(15., 0), true), pass.count(7, read(15., 0), true)), (NONE, NONE));
        assert_eq!(pass.count(7, read(15., 0), true), Told { read: Some(read(69., 600)), place: Some(at(12, 2400).place) });
    }

    #[test]
    fn the_first_page_is_never_told() {
        let mut pass = again();
        assert_eq!((pass.count(7, read(45., 0), true), pass.count(7, read(15., 0), true)), (NONE, told(read(60., 0))));
        assert_eq!(pass.count(7, read(15., 0), true), told(read(15., 0)));
        // The next one is, at once.
        assert_eq!(turn(&mut pass, 5., 240, at(0, 500)), [told(read(5., 240)), Told { read: None, place: Some(at(0, 500).place) }]);
    }

    #[test]
    fn the_last_pages_can_be_read_once_more() {
        let mut pass = Pass::default();
        pass.open(7, Some(END));
        // Its time counts after a minute, but the book stays finished.
        assert_eq!(pass.moved(7, Spot { share: 0.985, ..at(30, 100) }, true), NONE);
        assert_eq!((pass.count(7, read(50., 0), true), pass.count(7, read(50., 0), true)), (NONE, told(read(100., 0))));
        assert_eq!(turn(&mut pass, 30., 300, Spot { share: 0.99, ..at(30, 500) }), [told(read(30., 300)), NONE]);
        // Nor does that count for the place somebody goes to from there.
        assert_eq!(pass.moved(7, at(5, 0), true), NONE);
        assert_eq!((pass.count(7, read(30., 0), true).place, pass.count(7, read(30., 0), true).place), (None, Some(at(5, 0).place)));
    }

    #[test]
    fn the_way_back_to_the_end_ends_it() {
        let mut pass = again();
        assert_eq!((pass.moved(7, at(9, 0), true), pass.count(7, read(40., 0), true)), (NONE, NONE));
        // The shelf hears of a place where it is already, or of a page further behind.
        assert_eq!(pass.moved(7, END, true), Told { read: None, place: Some(END.place) });
        assert_eq!((pass.moved(7, at(4, 0), true), pass.count(7, read(30., 0), true).place), (NONE, None));
    }

    #[test]
    fn a_book_that_was_just_finished_counts_on() {
        let mut pass = Pass::default();
        pass.open(7, None);
        assert_eq!(pass.moved(7, END, false).place, Some(END.place));
        assert_eq!(pass.count(7, read(8., 0), true), told(read(8., 0)));
        // From the last page back to the beginning: again only a look.
        assert_eq!((pass.moved(7, at(0, 0), true), pass.count(7, read(8., 0), true)), (NONE, NONE));
    }

    #[test]
    fn an_answer_about_another_device_means_this_page() {
        let mut pass = again();
        assert_eq!(pass.meant(7), NONE);
        turn(&mut pass, 6., 200, at(0, 300));
        assert_eq!(pass.meant(7), Told { read: Some(read(6., 200)), place: Some(at(0, 300).place) });
        assert_eq!((pass.meant(7), Pass::default().meant(0)), (NONE, NONE));
        // Yes to the other place: the shelf has it there, and the time until then was reading.
        let mut pass = again();
        pass.count(7, read(6., 0), true);
        assert_eq!(pass.moved(7, at(14, 0), false), Told { read: Some(read(6., 0)), place: Some(at(14, 0).place) });
    }
}
