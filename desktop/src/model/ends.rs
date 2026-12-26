//! On which day a book was read to its end. This is the only place that knows the rule:
//!
//! - it is the first day on which its last page was reached. Pages that are read afterwards, notes or a favourite chapter, do not move it;
//! - to open a finished book, to look into it or to leaf through it is no new end;
//! - whoever goes back and reads what lies between once more, has a new one: from the beginning to the end for a book that is read again,
//!   and from the place he went back to for a book whose last page he only looked at;
//! - what nobody knows is not said. Hours of an older program have no days, and some books are finished without a single counted hour.
//!
//! An end that is reached in this window is noted. For all others the hours tell: the last day on which the book was really read. That
//! would be a wrong day as soon as somebody looks into the book again, so it is noted right before the first such look is counted.
use orbit_core::history::Day;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// So much of what lies between has to be read for a new end: nobody reads every note.
const MOST: f32 = 0.8;
/// The days tell about the end of a book when they hold at least so much of it.
const PART: f32 = 0.1;
/// Less than this is no reading.
const MINUTE: f64 = 59.95;

/// How far a book was read when somebody asks: words read of it on all devices, and the words it has.
#[derive(Clone, Copy, Debug)]
pub struct Read {
    pub words: usize,
    pub of: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct End {
    /// None when nobody knows it.
    pub day: Option<u32>,
    /// Words that had been read of the book until then, on all devices.
    pub words: usize,
    /// The first place the reader has gone back to since then, as a share of the book; 1 as long as he is at the end.
    pub back: f32,
}

impl Default for End {
    fn default() -> Self {
        Self { day: None, words: 0, back: 1. }
    }
}

impl End {
    /// Whether what lies between the place somebody went back to and the end was read since then.
    fn is_read_again(&self, read: Read) -> bool {
        let between = (1. - self.back).max(0.) * read.of as f32;
        between > 0. && read.words.saturating_sub(self.words) as f32 >= between * MOST
    }
}

/// The ends that are noted, by the id of the book: the file `ends.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Ends(BTreeMap<String, End>);

impl Ends {
    pub fn rename(&mut self, old: &str, id: &str) {
        if let Some(end) = self.0.remove(old) {
            self.0.entry(id.to_owned()).or_insert(end);
        }
    }

    /// The last page is before the eyes. True when there is something to write down.
    pub fn reached(&mut self, id: &str, day: Option<u32>, read: Read) -> bool {
        match self.0.get_mut(id) {
            Some(end) if !end.is_read_again(read) => std::mem::replace(&mut end.back, 1.) != 1.,
            _ => {
                self.0.insert(id.to_owned(), End { day, words: read.words, back: 1. });
                true
            }
        }
    }

    /// The reader is at this place, before the end. True when there is something to write down: not for every page.
    pub fn went_back(&mut self, id: &str, share: f32) -> bool {
        let Some(end) = self.0.get_mut(id).filter(|end| share < end.back - 0.005) else { return false };
        end.back = share;
        true
    }

    /// A finished book is about to be read a little more: what its days say now holds. True when there is something to write down.
    pub fn keep(&mut self, id: &str, day: Option<u32>, read: Read) -> bool {
        let new = !self.0.contains_key(id);
        if new {
            self.0.insert(id.to_owned(), End { day, words: read.words, back: 1. });
        }
        new
    }

    /// The day on which a finished book was read to its end. `days` with dated reading, of which there are so many words.
    pub fn day(&self, id: &str, days: &[Day], read: Read) -> Option<u32> {
        match self.0.get(id) {
            // Another device has read it a second time while nobody looked.
            Some(end) if read.words.saturating_sub(end.words) as f32 >= MOST * read.of.max(1) as f32 => told(days, read.of),
            Some(end) => end.day,
            None => told(days, read.of),
        }
    }

    /// Those that belong on the disk.
    pub fn kept(&self, wanted: impl Fn(&str) -> bool) -> Self {
        Self(self.0.iter().filter(|(id, _)| wanted(id)).map(|(id, end)| (id.clone(), end.clone())).collect())
    }
}

/// What the days of a finished book of so many words tell about its end: the last one with a minute of reading. Nothing when they hold only
/// a small part of the book: it was read before the days were written down.
pub fn told(days: &[Day], words: usize) -> Option<u32> {
    let read: usize = days.iter().map(|day| day.read.words).sum();
    days.iter().rev().find(|day| day.read.seconds >= MINUTE).map(|day| day.date).filter(|_| read as f32 >= PART * words as f32)
}

/// The days with a book up to the last one on which it was read for a minute: a look into it is no reading.
pub fn read_days(days: &[Day]) -> &[Day] {
    let last = days.iter().rposition(|day| day.read.seconds >= MINUTE).map_or(0, |last| last + 1);
    &days[..last]
}

/// Those of a finished book: up to the day on which it was finished, whatever was read in it since. None when nobody knows that day.
pub fn days_until(days: &[Day], end: Option<u32>) -> &[Day] {
    read_days(&days[..end.map_or(0, |end| days.partition_point(|day| day.date <= end))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_core::statistics::Counters;

    /// A book of ten thousand words.
    const ALL: usize = 10_000;

    fn days(list: &[(u32, usize)]) -> Vec<Day> {
        // Two hundred words a minute.
        list.iter().map(|&(date, words)| Day { date, read: Counters { seconds: words as f64 * 0.3, words } }).collect()
    }

    fn read(words: usize) -> Read {
        Read { words, of: ALL }
    }

    #[test]
    fn the_first_day_at_the_end_holds() {
        let mut ends = Ends::default();
        assert!(ends.reached("a", Some(20261220), read(ALL)));
        // The notes on the next day, a look on another one, the last page once more.
        let list = days(&[(20261219, 6000), (20261220, 4000), (20261221, 500), (20261224, 700)]);
        assert!(!ends.reached("a", Some(20261224), read(11_200)));
        assert_eq!(ends.day("a", &list, read(11_200)), Some(20261220));
    }

    #[test]
    fn a_look_into_a_finished_book_is_no_new_end() {
        let mut ends = Ends::default();
        ends.reached("a", Some(20261220), read(ALL));
        // To its beginning, some pages, and back by the way back.
        assert!(ends.went_back("a", 0.) && !ends.went_back("a", 0.02));
        assert!(ends.reached("a", Some(20261224), read(ALL + 800)));
        assert_eq!(ends.day("a", &days(&[(20261224, 800)]), read(ALL + 800)), Some(20261220));
    }

    #[test]
    fn reading_it_again_from_the_beginning_is_a_new_one() {
        let mut ends = Ends::default();
        ends.reached("a", Some(20261220), read(ALL));
        ends.went_back("a", 0.);
        assert!(ends.reached("a", Some(20270115), read(ALL + 8500)));
        assert_eq!(ends.day("a", &[], read(ALL + 8500)), Some(20270115));
        // On another device, while this program was not there.
        let again = days(&[(20270301, 5000), (20270302, 5000)]);
        assert_eq!(ends.day("a", &again, read(2 * ALL + 8500)), Some(20270302));
    }

    #[test]
    fn whoever_only_looked_at_the_last_page_ends_later() {
        let mut ends = Ends::default();
        // From the middle to the last page and back again; two weeks later he is really there.
        ends.reached("a", Some(20261224), read(5000));
        ends.went_back("a", 0.5);
        assert!(ends.reached("a", Some(20270107), read(9800)));
        assert_eq!(ends.day("a", &[], read(9800)), Some(20270107));
    }

    #[test]
    fn the_days_tell_about_a_book_that_was_finished_elsewhere() {
        let ends = Ends::default();
        let list = days(&[(20260917, 3000), (20260918, 4000), (20260919, 20)]);
        assert_eq!(ends.day("a", &list, read(7020)), Some(20260918));
        // Read with an older program, and ten minutes today: nobody knows the day.
        assert_eq!(ends.day("a", &days(&[(20261224, 600)]), read(ALL)), None);
        assert_eq!(ends.day("a", &[], read(0)), None);
        // What was known before a look is still known after it.
        let mut ends = Ends::default();
        assert!(ends.keep("a", ends.day("a", &list, read(7020)), read(7020)) && !ends.keep("a", None, read(9000)));
        let longer = days(&[(20260917, 3000), (20260918, 4000), (20261224, 1500)]);
        assert_eq!(ends.day("a", &longer, read(8500)), Some(20260918));
    }

    #[test]
    fn a_file_of_ends_may_be_older_or_half() {
        let ends: Ends = serde_json::from_str(r#"{"a":{"day":20261220},"b":{}}"#).unwrap();
        assert_eq!(ends.0["a"], End { day: Some(20261220), words: 0, back: 1. });
        assert_eq!((ends.0["b"].day, ends.kept(|id| id == "a").0.len()), (None, 1));
    }
}
