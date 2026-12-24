//! One number for one thing. Every time is said in full minutes, so its parts alone would come to a minute or two less than the whole. What is
//! left goes to some of them, by one rule for the whole page: over the columns, in the pile, in the diary, on the plate under the mouse.
//!
//! A book keeps its own number where that stands somewhere else as well (`keeps`): when it was read in no other time, for all screens say this
//! (`Book::spent`), and when it is the open one, whose days stand on the left.
use super::words;
use crate::{
    model::{Piece, Shelf},
    ui::numbers,
};
use std::collections::BTreeMap;

/// Which books keep their own minutes: the open one, and the shelf that knows how long every book was read.
#[derive(Clone, Copy)]
pub struct Keeps<'a> {
    pub open: usize,
    pub shelf: &'a Shelf,
}

impl Keeps<'_> {
    fn holds(&self, book: usize, minutes: u32) -> bool {
        // Less than a minute is no reading and gets none.
        minutes == 0 || book == self.open || self.shelf.books.get(book).is_some_and(|book| book.spent == minutes)
    }
}

/// The minutes of some books, given with their seconds, as parts of so many minutes.
pub fn among(whole: u32, parts: &[(usize, f32)], keeps: Keeps) -> Vec<(usize, u32)> {
    let seconds: Vec<f64> = parts.iter().map(|part| f64::from(part.1)).collect();
    let minutes = numbers::shared(whole, &seconds, |i| keeps.holds(parts[i].0, words::minutes(parts[i].1)));
    parts.iter().map(|part| part.0).zip(minutes).collect()
}

/// The minutes of a single day by book and hour: every book has its part of the day, and every hour its part of the book.
#[derive(Default)]
pub struct OfDay(BTreeMap<(usize, u32), u32>);

impl OfDay {
    /// `whole`: the minutes of the day.
    pub fn new(pieces: &[Piece], day: u32, whole: u32, keeps: Keeps) -> Self {
        let mut books: BTreeMap<usize, BTreeMap<u32, f64>> = BTreeMap::new();
        for piece in pieces.iter().filter(|piece| piece.date == day) {
            *books.entry(piece.book).or_default().entry(piece.hour).or_default() += piece.read.seconds;
        }
        let sums: Vec<(usize, f32)> = books.iter().map(|(&book, hours)| (book, hours.values().sum::<f64>() as f32)).collect();
        let mut cells = BTreeMap::new();
        for (book, minutes) in among(whole, &sums, keeps) {
            let hours = &books[&book];
            let shared = numbers::shared(minutes, &hours.values().copied().collect::<Vec<_>>(), |_| false);
            cells.extend(hours.keys().map(|&hour| (book, hour)).zip(shared));
        }
        Self(cells)
    }

    /// Minutes of a book, or of all, in so many hours from this one on, also over midnight.
    pub fn of(&self, book: Option<usize>, (from, count): (u32, u32)) -> u32 {
        let meant = |cell: &(usize, u32)| book.is_none_or(|book| book == cell.0) && (cell.1 + 24 - from) % 24 < count;
        self.0.iter().filter(|(cell, _)| meant(cell)).map(|(_, minutes)| minutes).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Book, Counters, Device};

    const ALL: (u32, u32) = (0, 24);

    fn shelf(spent: [u32; 3]) -> Shelf {
        Shelf { books: spent.map(|spent| Book { spent, ..Book::default() }).into(), ..Shelf::default() }
    }

    fn piece(hour: u32, book: usize, seconds: f64) -> Piece {
        Piece { date: 20261224, hour, book, device: Device::Computer, read: Counters { seconds, words: 0 } }
    }

    #[test]
    fn every_number_of_a_day_agrees_with_every_other() {
        // 12:40 in the morning, 4:50 and 2:45 with another book in the evening: 20:15.
        let pieces = [piece(7, 0, 760.), piece(19, 1, 290.), piece(20, 1, 165.)];
        let shelf = shelf([900, 800, 0]);
        let day = OfDay::new(&pieces, 20261224, 20, Keeps { open: 1, shelf: &shelf });
        // The open book keeps what stands on the left, and the hours of a book are the book.
        assert_eq!((day.of(None, ALL), day.of(Some(0), ALL), day.of(Some(1), ALL)), (20, 13, 7));
        assert_eq!((day.of(None, (7, 1)), day.of(None, (19, 1)), day.of(None, (20, 1)), day.of(None, (18, 6))), (13, 5, 2, 7));
        assert_eq!((day.of(Some(1), (22, 10)), day.of(None, (20, 12)), day.of(Some(2), ALL)), (0, 15, 0));
        // Another day has nothing.
        assert_eq!(OfDay::new(&pieces, 20261223, 0, Keeps { open: 1, shelf: &shelf }).of(None, ALL), 0);
    }

    #[test]
    fn a_book_that_was_read_in_no_other_time_keeps_its_number() {
        let of = |spent, open| {
            let shelf = shelf(spent);
            among(20, &[(0, 760.), (1, 455.), (2, 20.)], Keeps { open, shelf: &shelf }).iter().map(|part| part.1).collect::<Vec<_>>()
        };
        assert_eq!((of([900, 800, 0], 9), of([12, 800, 0], 9), of([900, 800, 0], 0)), (vec![13, 7, 0], vec![12, 8, 0], vec![12, 8, 0]));
    }
}
