//! The places of all devices against each other, as this window sees them: which place lies on the disk, whether there are others who may
//! have read on, what somebody has read elsewhere, where this computer was before. No files and no books here, only the rules:
//!
//! - what is on the disk and is not from here came from another device, and nothing is written over it before somebody has seen it;
//! - **a page that is turned here counts when the others were asked after it and have read nothing since.** Until then it lies on the disk with
//!   a time right after the place before it, and gives way to them (`sure`; the core does the rest, `Shelf::move_position` and `cloud::sync`).
//!   So it is all the same whether the window stood open the whole evening, the computer slept, the network came later than the hand, the
//!   exchange was switched off or the program ended: nobody was asked, so nobody knows. Only when there is nobody to ask, without
//!   Dropbox, a page counts at once;
//! - for a book before somebody's eyes a newer place is a question, any other book simply goes there and remembers where it was;
//! - while the question is open the disk keeps the place from elsewhere, and the page here is kept beside it (`Lefts`), so that neither of
//!   them is lost when the program ends;
//! - so is the page that somebody left to look something up: the way back outlives the program, and other books that are read meanwhile.
use super::about::Elsewhere;
use crate::book::Place;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// So many pages after a place from elsewhere was taken nobody goes back to the one before.
const SETTLED: usize = 6;

/// A page this computer was on, for the file `left.json`: by the id of the book. It holds for one text of the book.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    pub chapter: usize,
    pub offset: usize,
    #[serde(default)]
    pub revision: String,
    /// Somebody has left it himself, to look something up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub jumped: bool,
    /// Pages that were turned here since: with one of them he was reading there, and the way back is another one when the next place comes.
    #[serde(default, skip_serializing_if = "is_none")]
    pub pages: usize,
    /// It was read here at that time, later than the place on the disk, and nobody has said yet which of the two it shall be: 0 for a way back.
    #[serde(default, skip_serializing_if = "is_never")]
    pub read_at: u64,
}

fn is_never(time: &u64) -> bool {
    *time == 0
}

fn is_none(pages: &usize) -> bool {
    *pages == 0
}

pub type Lefts = BTreeMap<String, Left>;

/// What becomes of a place that the disk has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// It is known already, or the reader is there.
    Nothing,
    /// The book goes there.
    Goes,
    /// Somebody has to be asked.
    Asks,
}

/// The way back to a page where somebody was reading here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Way {
    to: Place,
    /// Pages that were turned since.
    pages: usize,
    /// He has left it himself, to look something up. Otherwise a place from another device was taken.
    jumped: bool,
}

#[derive(Default)]
pub struct Places {
    /// The place of every book that this window knows to be on the disk.
    kept: HashMap<usize, Place>,
    /// Whether there are others who can be asked; None as long as nobody has said so.
    others: Option<bool>,
    /// Newer places that nobody has said yes or no to.
    asked: HashMap<usize, Elsewhere>,
    /// Where this computer was before.
    left: HashMap<usize, Way>,
    /// When a page was turned here last, as long as this computer stands for that page.
    turned: HashMap<usize, u64>,
}

impl Places {
    /// The disk has this place now, and the window knows it.
    pub fn know(&mut self, book: usize, place: Place) {
        self.kept.insert(book, place);
    }

    /// A page of this book was read here at that time.
    pub fn read(&mut self, book: usize, at: u64) {
        self.turned.insert(book, at);
    }

    /// A question that was open when the program ended, about a page that was read here later than the place on the disk.
    pub fn asks(&mut self, book: usize, there: Elsewhere, read_at: u64) {
        self.kept.insert(book, there.place);
        self.asked.insert(book, there);
        self.turned.insert(book, read_at);
    }

    /// When the page here was read, if it waits for an answer and was read later than the place it is asked about; otherwise 0.
    pub fn waits(&self, book: usize) -> u64 {
        let later = |there: &Elsewhere| self.turned.get(&book).copied().filter(|at| *at > there.at);
        self.asked.get(&book).and_then(later).unwrap_or(0)
    }

    pub fn kept(&self, book: usize) -> Place {
        self.kept.get(&book).copied().unwrap_or_default()
    }

    /// Whether a page that is turned now counts at once.
    pub fn sure(&self) -> bool {
        self.others != Some(true)
    }

    /// The reader is somewhere else now. Gives the place to write over, and whether the new one is surely the latest; None when nothing is
    /// to be written, either because it is there or because a question is open.
    pub fn go(&mut self, book: usize, to: Place) -> Option<(Place, bool)> {
        if let Some(way) = self.left.get_mut(&book) {
            way.pages += 1;
            if way.to == to || way.pages > SETTLED {
                self.left.remove(&book);
            }
        }
        if self.asked.get(&book).is_some_and(|there| there.place == to) {
            // He is there himself: nobody has to be asked any more.
            self.asked.remove(&book);
        }
        if self.asked.contains_key(&book) {
            return None;
        }
        let from = self.kept.insert(book, to).unwrap_or_default();
        (from != to).then(|| (from, self.sure()))
    }

    /// Whether there are others who may have read on. True when that has changed and there is nobody any more: then the pages that waited for
    /// an answer count as they were read.
    pub fn others(&mut self, there: bool) -> bool {
        self.others.replace(there) != Some(there) && !there
    }

    /// The disk was read, and everything that this window has written is in it. `here` is where the book is in this window, `began` whether
    /// somebody has ever read it on this computer, `open` whether it is before somebody's eyes.
    pub fn compare(&mut self, book: usize, there: Elsewhere, here: Place, began: bool, open: bool) -> Came {
        if self.kept(book) == there.place {
            return Came::Nothing;
        }
        self.kept.insert(book, there.place);
        self.asked.remove(&book);
        if there.place == here {
            Came::Nothing
        } else if began && (open || self.turned.get(&book).is_some_and(|at| *at > there.at)) {
            // What was read here later than that is not turned back behind anybody's back: the question waits until the book is opened.
            self.asked.insert(book, there);
            Came::Asks
        } else {
            if began {
                // The first page that was left counts: that is where somebody was reading here. Whoever has turned pages at a place from
                // elsewhere was reading there since.
                let way = self.left.entry(book).or_insert(Way { to: here, pages: 0, jumped: false });
                if way.pages > 0 && !way.jumped {
                    *way = Way { to: here, pages: 0, jumped: false };
                }
            }
            self.turned.remove(&book);
            Came::Goes
        }
    }

    pub fn asked(&self, book: usize) -> Option<Elsewhere> {
        self.asked.get(&book).copied()
    }

    /// Yes: gives the place to go to. No: gives the place on the disk that the page here is written over.
    pub fn answer(&mut self, book: usize, go: bool, here: Place) -> Option<Result<Place, Place>> {
        let there = self.asked.remove(&book)?.place;
        if go {
            self.turned.remove(&book);
            self.left.insert(book, Way { to: here, pages: 0, jumped: false });
            return Some(Ok(there));
        }
        // The page he left to look something up stays the one to come back to.
        if !self.has_jumped(book) {
            self.left.remove(&book);
        }
        Some(Err(self.kept.insert(book, here).unwrap_or_default()))
    }

    pub fn left(&self, book: usize) -> Option<Place> {
        self.left.get(&book).map(|way| way.to)
    }

    /// Whether he has left it himself, to look something up.
    pub fn has_jumped(&self, book: usize) -> bool {
        self.left.get(&book).is_some_and(|way| way.jumped)
    }

    /// Somebody has gone away from this page of the open book, or there is no way back any more. True when that is news.
    pub fn jumped(&mut self, book: usize, from: Option<Place>) -> bool {
        let old = match from {
            Some(to) => self.left.insert(book, Way { to, pages: 0, jumped: true }),
            None => self.left.remove(&book),
        };
        old.map(|way| way.to) != from
    }

    /// From the file, at the start.
    pub fn was(&mut self, book: usize, place: Place, jumped: bool, pages: usize) {
        self.left.insert(book, Way { to: place, pages, jumped });
    }

    /// How many pages were turned here since somebody was on the page that `lefts` tells of.
    pub fn since(&self, book: usize) -> usize {
        self.left.get(&book).filter(|way| way.jumped || !self.asked.contains_key(&book)).map_or(0, |way| way.pages)
    }

    /// Everything of a book, when it goes from the shelf or gets another text.
    pub fn forget(&mut self, book: usize) {
        self.kept.remove(&book);
        self.asked.remove(&book);
        self.left.remove(&book);
        self.turned.remove(&book);
    }

    /// The pages of this computer that the disk does not have as places: beside an open question the page here, unless he only looks something
    /// up there; otherwise the one before; and whether somebody has left it himself.
    pub fn lefts(&self, here: impl Fn(usize) -> Place) -> Vec<(usize, Place, bool)> {
        let asked = self.asked.keys().filter(|&&book| !self.has_jumped(book));
        let mut all: Vec<(usize, Place, bool)> = asked.map(|&book| (book, here(book), false)).collect();
        let left = self.left.iter().filter(|(book, way)| way.jumped || !self.asked.contains_key(book));
        all.extend(left.map(|(&book, way)| (book, way.to, way.jumped)));
        all.sort_unstable();
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Device;

    fn there(offset: usize) -> Elsewhere {
        Elsewhere { place: (1, offset).into(), share: 0.5, from: Device::Tablet, at: 7 }
    }

    fn at(offset: usize) -> Place {
        (1, offset).into()
    }

    #[test]
    fn a_page_counts_at_once_only_when_there_is_nobody_to_ask() {
        let mut places = Places::default();
        assert_eq!((places.go(0, at(1)), places.go(0, at(1))), (Some((Place::default(), true)), None));
        // Somebody signs in. From now on every page waits, however long nobody was asked.
        assert!(!places.others(true) && !places.others(true));
        assert_eq!((places.go(0, at(2)), places.go(0, at(3))), (Some((at(1), false)), Some((at(2), false))));
        // He signs out: what waited counts, once.
        assert_eq!((places.others(false), places.others(false)), (true, false));
        assert_eq!(places.go(0, at(4)), Some((at(3), true)));
        // The program ended before anybody was asked, and begins without Dropbox.
        assert!(Places::default().others(false));
    }

    #[test]
    fn an_open_book_asks_and_another_one_goes() {
        let mut places = Places::default();
        places.know(0, at(1));
        places.know(1, at(1));
        assert_eq!(places.compare(0, there(1), at(1), true, true), Came::Nothing);
        assert_eq!((places.compare(0, there(9), at(1), true, true), places.asked(0)), (Came::Asks, Some(there(9))));
        // Asked once. Pages turned meanwhile do not touch the disk, but are kept beside it.
        assert_eq!((places.compare(0, there(9), at(1), true, true), places.go(0, at(2))), (Came::Nothing, None));
        assert_eq!(places.lefts(|_| at(2)), [(0, at(2), false)]);
        // No: the page here goes over the other place. Nothing is left of it.
        assert_eq!((places.answer(0, false, at(2)), places.answer(0, false, at(2))), (Some(Err(at(9))), None));
        assert_eq!((places.kept(0), places.left(0), places.lefts(|_| at(0)).len()), (at(2), None, 0));
        // Yes: it is on the disk already, and there is a way back until some pages later.
        places.compare(0, there(9), at(2), true, true);
        assert_eq!((places.answer(0, true, at(2)), places.left(0)), (Some(Ok(at(9))), Some(at(2))));
        assert_eq!(places.go(0, at(9)), None);
        (0..SETTLED).for_each(|page| _ = places.go(0, at(10 + page)));
        assert_eq!(places.left(0), None);
        // A book that nobody has before his eyes goes there, and the first page that was left counts.
        assert_eq!((places.compare(1, there(5), at(1), true, false), places.left(1)), (Came::Goes, Some(at(1))));
        assert_eq!((places.compare(1, there(6), at(5), true, false), places.left(1)), (Came::Goes, Some(at(1))));
        // One that was never read here needs neither a question nor a way back.
        assert_eq!((places.compare(2, there(5), at(0), false, true), places.left(2)), (Came::Goes, None));
    }

    #[test]
    fn the_way_back_leads_to_where_somebody_was_reading_last() {
        let mut places = Places::default();
        places.know(0, at(1));
        places.compare(0, there(50), at(1), true, false);
        // A page was turned there: he was reading there since.
        places.go(0, at(51));
        assert_eq!((places.compare(0, there(90), at(51), true, false), places.left(0)), (Came::Goes, Some(at(51))));
        // He looks something up. Two pages read there do not make that the page he was reading.
        assert!(places.jumped(0, Some(at(90))) && !places.jumped(0, Some(at(90))) && places.has_jumped(0));
        assert_eq!(places.lefts(|_| at(0)), [(0, at(90), true)]);
        (0..2).for_each(|page| _ = places.go(0, at(20 + page)));
        assert_eq!((places.compare(0, there(95), at(21), true, false), places.left(0)), (Came::Goes, Some(at(90))));
        // Back again, or settled there.
        assert!(places.jumped(0, None) && !places.jumped(0, None) && places.left(0).is_none());
    }

    #[test]
    fn a_question_that_comes_while_somebody_looks_something_up() {
        let mut places = Places::default();
        places.know(0, at(70));
        places.jumped(0, Some(at(70)));
        assert_eq!(places.go(0, at(5)), Some((at(70), true)));
        assert_eq!(places.compare(0, there(80), at(5), true, true), Came::Asks);
        // When the program ends now, the page he was reading is the one to come back to, not the one he looked at.
        assert_eq!(places.lefts(|_| at(5)), [(0, at(70), true)]);
        // He stays: the way back stays, too.
        assert_eq!((places.answer(0, false, at(5)), places.left(0), places.has_jumped(0)), (Some(Err(at(80))), Some(at(70)), true));
        // Next time he finds the page himself, which is an answer.
        assert_eq!(places.compare(0, there(90), at(5), true, true), Came::Asks);
        assert_eq!((places.go(0, at(6)), places.asked(0)), (None, Some(there(90))));
        assert_eq!((places.go(0, at(90)), places.asked(0), places.kept(0), places.left(0)), (None, None, at(90), Some(at(70))));
    }

    #[test]
    fn a_newer_answer_takes_the_place_of_a_question() {
        let mut places = Places::default();
        places.know(0, at(1));
        places.compare(0, there(9), at(1), true, true);
        assert_eq!((places.compare(0, there(12), at(1), true, true), places.asked(0)), (Came::Asks, Some(there(12))));
        // The other device came to the page that is open here.
        assert_eq!((places.compare(0, there(1), at(1), true, true), places.asked(0)), (Came::Nothing, None));
        // The book was left without an answer: the next news simply moves it.
        places.compare(0, there(20), at(1), true, true);
        assert_eq!((places.compare(0, there(21), at(1), true, false), places.asked(0), places.left(0)), (Came::Goes, None, Some(at(1))));
        places.forget(0);
        assert!(places.asked(0).is_none() && places.kept(0) == Place::default() && places.left(0).is_none());
    }
}
