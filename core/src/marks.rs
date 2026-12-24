//! Bookmarks of all devices, put together one by one.
//!
//! The list inside a position says which bookmarks a book has. It cannot tell a
//! device that took a bookmark away from one that never heard of it, and the
//! list of the later reading used to replace the other one whole: a bookmark
//! set without a network was lost as soon as somebody read on elsewhere. So
//! every bookmark is kept with the time it was last set or taken away, and the
//! later of the two holds, in whatever order the devices meet.
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

/// Chapter and character offset, as in the position of a book.
pub type Place = (usize, usize);

/// Chapter, offset, the time the bookmark was last set or taken away, and
/// whether it is set: `[3,4999,1797969176,true]`. The time is 0 when nobody
/// noted it, which any noted change overrules.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark(pub usize, pub usize, pub u64, pub bool);

impl Mark {
    fn place(&self) -> Place {
        (self.0, self.1)
    }
}

/// Book id -> text revision -> bookmarks in the order of the text. An offset
/// means nothing in another extraction of the same book.
pub type Marks = BTreeMap<String, BTreeMap<String, Vec<Mark>>>;

fn put(list: &mut Vec<Mark>, mark: Mark) {
    match list.binary_search_by_key(&mark.place(), Mark::place) {
        // Of two changes made at the same moment the bookmark stays.
        Ok(index) if (mark.2, mark.3) > (list[index].2, list[index].3) => list[index] = mark,
        Ok(_) => {}
        Err(index) => list.insert(index, mark),
    }
}

/// Takes in the list of a position: of an older version of the apps, or of this
/// device before it noted times. Bookmarks known to be taken away stay away.
pub fn learn(marks: &mut Marks, book: &str, revision: &str, list: &[Place]) {
    if list.is_empty() {
        return;
    }
    let known = marks.entry(book.to_owned()).or_default().entry(revision.to_owned()).or_default();
    for &(chapter, offset) in list {
        put(known, Mark(chapter, offset, 0, true));
    }
}

/// Sets a bookmark, or takes it away.
pub fn set(marks: &mut Marks, book: &str, revision: &str, place: Place, on: bool, now: u64) {
    let known = marks.entry(book.to_owned()).or_default().entry(revision.to_owned()).or_default();
    // Later than what it undoes, also when that was done by a clock that runs ahead.
    let before = known.iter().find(|mark| mark.place() == place).map_or(0, |mark| mark.2);
    put(known, Mark(place.0, place.1, now.max(before + 1), on));
}

/// The bookmarks a book has now, in the order of the text.
pub fn list(marks: &Marks, book: &str, revision: &str) -> Vec<Place> {
    let known = marks.get(book).and_then(|texts| texts.get(revision));
    known.into_iter().flatten().filter(|mark| mark.3).map(Mark::place).collect()
}

/// Takes over what another device knows.
pub fn merge(marks: &mut Marks, other: Marks) {
    for (book, texts) in other {
        let known = marks.entry(book).or_default();
        for (revision, list) in texts {
            let known = known.entry(revision).or_default();
            for mark in list {
                put(known, mark);
            }
        }
    }
}

/// Reads bookmarks and leaves out what is none: one damaged entry must not make
/// the whole progress file unreadable.
pub fn lenient<'de, D: Deserializer<'de>>(source: D) -> Result<Marks, D::Error> {
    type Raw = BTreeMap<String, BTreeMap<String, Vec<serde_json::Value>>>;
    let mut marks = Marks::new();
    for (book, texts) in Raw::deserialize(source)? {
        let known = marks.entry(book).or_default();
        for (revision, list) in texts {
            let known = known.entry(revision).or_default();
            for mark in list.into_iter().filter_map(|mark| serde_json::from_value(mark).ok()) {
                put(known, mark);
            }
        }
    }
    Ok(marks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(changes: &[(Place, bool, u64)]) -> Marks {
        let mut marks = Marks::new();
        for &(place, on, now) in changes {
            set(&mut marks, "book", "rev", place, on, now);
        }
        marks
    }

    fn joined(devices: &[&Marks]) -> Vec<Place> {
        let mut marks = Marks::new();
        for device in devices {
            merge(&mut marks, (*device).clone());
        }
        list(&marks, "book", "rev")
    }

    #[test]
    fn bookmarks_of_two_devices_add_up_and_stay_taken_away() {
        let tablet = device(&[((1, 5), true, 10), ((0, 7), true, 12)]);
        let phone = device(&[((2, 1), true, 11), ((1, 5), false, 13)]);
        for order in [[&tablet, &phone], [&phone, &tablet]] {
            assert_eq!(joined(&order), [(0, 7), (2, 1)]);
        }
        // Set again after it was taken away, by a clock that is behind.
        let mut both = Marks::new();
        merge(&mut both, tablet);
        merge(&mut both, phone.clone());
        set(&mut both, "book", "rev", (1, 5), true, 9);
        assert_eq!(joined(&[&phone, &both]), [(0, 7), (1, 5), (2, 1)]);
        // Repeated exchanges change nothing.
        let before = both.clone();
        merge(&mut both, phone);
        merge(&mut both, before.clone());
        assert_eq!(both, before);
    }

    #[test]
    fn lists_without_times_add_bookmarks_and_take_none_away() {
        let mut marks = device(&[((1, 5), true, 10), ((2, 2), false, 11)]);
        learn(&mut marks, "book", "rev", &[(3, 3), (2, 2)]);
        learn(&mut marks, "book", "rev", &[]);
        assert_eq!(list(&marks, "book", "rev"), [(1, 5), (3, 3)]);
        // Another text of the book has places of its own.
        learn(&mut marks, "book", "new", &[(9, 9)]);
        assert_eq!(list(&marks, "book", "new"), [(9, 9)]);
        assert_eq!(list(&marks, "book", "rev"), [(1, 5), (3, 3)]);
        assert!(list(&marks, "other", "rev").is_empty());
    }

    #[test]
    fn the_file_keeps_them_and_a_damaged_entry_costs_only_itself() {
        #[derive(Deserialize)]
        struct File {
            #[serde(deserialize_with = "lenient")]
            marks: Marks,
        }
        let marks = device(&[((3, 4999), true, 1_797_969_176), ((0, 7), false, 5)]);
        let text = serde_json::to_string(&serde_json::json!({ "marks": marks })).unwrap();
        assert_eq!(text, r#"{"marks":{"book":{"rev":[[0,7,5,false],[3,4999,1797969176,true]]}}}"#);
        assert_eq!(serde_json::from_str::<File>(&text).unwrap().marks, marks);
        // Out of order, twice, and nonsense.
        let odd = r#"{"marks":{"book":{"rev":[[3,4999,1797969176,true],"soon",[1,-1,2,true],[0,7,4,true],[0,7,5,false]]}}}"#;
        assert_eq!(serde_json::from_str::<File>(odd).unwrap().marks, marks);
    }
}
