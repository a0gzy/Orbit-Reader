//! The shelf as the reader wants to see it. Grouping, filters and names come from `orbit_core::catalog`, so that the phone and
//! the computer agree; here come what only a wide window has: a place for the books in Dropbox, and series that stay together.
use super::shelf::{Book, State};
use crate::{
    book::letters::fold,
    ui::{fill, t},
};
use gpui::SharedString;
use orbit_core::catalog::{self, Card, Name};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, collections::HashMap};

pub use orbit_core::catalog::Group;

/// Where the books are that are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Where {
    #[default]
    Everywhere,
    Here,
    Cloud,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sort {
    /// The most recently read first; a series stays together in the order of its numbers.
    #[default]
    Recent,
    /// Series by name and number, then the other books by title: always the same place for a book.
    Order,
    Title,
    Author,
    /// The most recently added first.
    Added,
    /// The most read first.
    Progress,
}

/// How the shelf is shown. `Model::remember` can keep it for the next start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub place: Where,
    pub group: Group,
    pub sort: Sort,
    /// Which books are shown by how far they are read. A book in Dropbox counts as not begun.
    pub unread: bool,
    pub reading: bool,
    pub finished: bool,
    /// Words of the title, author, series or tags, in any order; empty shows everything.
    pub query: String,
}

impl Default for View {
    fn default() -> Self {
        Self {
            place: Where::default(),
            group: Group::All,
            sort: Sort::default(),
            unread: true,
            reading: true,
            finished: true,
            query: String::new(),
        }
    }
}

/// One group of the shelf.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// Empty when the shelf is not grouped, and for the rest: the screens have their words for that.
    pub title: SharedString,
    /// The books that belong to no group: "without a series", always the last one.
    pub rest: bool,
    /// Indices in `Shelf::books`.
    pub books: Vec<usize>,
}

/// How many books the filters would show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub everywhere: usize,
    pub here: usize,
    pub cloud: usize,
    /// Of the books in the chosen place.
    pub unread: usize,
    pub reading: usize,
    pub finished: usize,
}

/// A book as the core arranges it, with everything a search looks into.
pub struct Item {
    card: Card,
    index: usize,
    place: Where,
    state: State,
    words: String,
}

impl Item {
    /// None for a book that is on no shelf.
    pub fn new(index: usize, book: &Book) -> Option<Self> {
        let place = match book.state {
            State::Gone => return None,
            State::Cloud => Where::Cloud,
            _ => Where::Here,
        };
        let text = |s: &SharedString| s.to_string();
        let mut words = vec![fold(&book.title), fold(&book.author)];
        words.extend(book.series.iter().chain(&book.tags).map(|s| fold(s)));
        let card = Card {
            id: book.id.clone(),
            title: text(&book.title),
            author: text(&book.author),
            series: book.series.as_ref().map(text),
            series_index: book.number,
            tags: book.tags.iter().map(text).collect(),
            favorite: book.favorite,
            rating: book.stars,
            format: text(&book.format),
            added: book.added,
            read_at: book.read_at,
            percent: book.percent / 100.,
            started: book.state == State::Reading,
            ..Card::default()
        };
        Some(Self { card, index, place, state: book.state, words: words.join("\n") })
    }
}

fn in_place(item: &Item, place: Where) -> bool {
    place == Where::Everywhere || item.place == place
}

pub fn counts(items: &[Item], place: Where) -> Counts {
    let number = |test: &dyn Fn(&Item) -> bool| items.iter().filter(|item| test(item)).count();
    let shown = |item: &Item| in_place(item, place);
    Counts {
        everywhere: items.len(),
        here: number(&|item| item.place == Where::Here),
        cloud: number(&|item| item.place == Where::Cloud),
        unread: number(&|item| shown(item) && matches!(item.state, State::Unread | State::Cloud)),
        reading: number(&|item| shown(item) && item.state == State::Reading),
        finished: number(&|item| shown(item) && item.state == State::Finished),
    }
}

/// Series by name and number, then the other books by title.
fn in_order(a: &Card, b: &Card) -> Ordering {
    let series = |card: &Card| card.series.is_none();
    let name = |card: &Card| card.series.clone().unwrap_or_default();
    series(a).cmp(&series(b)).then_with(|| catalog::natural(&name(a), &name(b))).then_with(|| by_number(a, b))
}

fn by_number(a: &Card, b: &Card) -> Ordering {
    let number = |card: &Card| card.series_index.unwrap_or(f32::MAX);
    number(a).total_cmp(&number(b)).then_with(|| catalog::natural(&a.title, &b.title))
}

/// The most recently read first. A series stands where its last read volume would stand, its volumes in their order.
fn recent_first(cards: &mut [&Card]) {
    let mut last: HashMap<&str, (u64, u64)> = HashMap::new();
    for card in cards.iter() {
        if let Some(series) = &card.series {
            let time = last.entry(series).or_default();
            *time = (*time).max((card.read_at, card.added));
        }
    }
    cards.sort_by(|a, b| {
        let time = |card: &Card| card.series.as_ref().map_or((card.read_at, card.added), |series| last[series.as_str()]);
        let same = a.series.is_some() && a.series == b.series;
        if same { by_number(a, b) } else { time(b).cmp(&time(a)).then_with(|| in_order(a, b)) }
    });
}

/// Tags that stand on exactly the same books are one group: somebody who gives forty tags to a whole series would find it forty times.
/// Three names are said, of more the first two and how many there are besides.
fn same_books(sections: Vec<Section>) -> Vec<Section> {
    let mut found: Vec<(Vec<SharedString>, Section)> = Vec::new();
    for section in sections {
        match found.iter_mut().find(|(_, known)| !known.rest && !section.rest && known.books == section.books) {
            Some((names, _)) => names.push(section.title),
            None => found.push((vec![section.title.clone()], section)),
        }
    }
    let name = |names: &[SharedString]| match names {
        [one] => one.clone(),
        [first, second, others @ ..] if others.len() > 1 => {
            fill("library.tags.more", &[("first", first), ("second", second), ("n", &others.len().to_string())])
        }
        few => few.join(", ").into(),
    };
    found.into_iter().map(|(names, section)| Section { title: name(&names), ..section }).collect()
}

pub fn arrange(items: &[Item], view: &View) -> Vec<Section> {
    let query = fold(&view.query);
    let words: Vec<&str> = query.split_whitespace().collect();
    let shown: Vec<&Item> =
        items.iter().filter(|item| in_place(item, view.place) && words.iter().all(|word| item.words.contains(word))).collect();
    let cards: Vec<Card> = shown.iter().map(|item| item.card.clone()).collect();
    let by_id: HashMap<&str, &Item> = shown.iter().map(|item| (item.card.id.as_str(), *item)).collect();
    let sort = match view.sort {
        Sort::Recent => catalog::Sort::Recent,
        Sort::Order | Sort::Title => catalog::Sort::Title,
        Sort::Author => catalog::Sort::Author,
        Sort::Added => catalog::Sort::Added,
        Sort::Progress => catalog::Sort::Progress,
    };
    let asked = catalog::View {
        group: view.group,
        sort,
        unread: view.unread,
        reading: view.reading,
        finished: view.finished,
        query: String::new(),
    };
    let sections = catalog::arrange(&cards, &asked).into_iter().map(|section| {
        let (title, rest) = match section.name {
            Name::Own(name) => {
                let nobody = view.group == Group::Author && name.is_empty();
                (name.into(), nobody)
            }
            Name::Favorites => (t("ui.group.favorites"), false),
            Name::NoSeries | Name::NoTags | Name::NoRating => (SharedString::default(), true),
        };
        let mut books: Vec<&Card> = section.ids.iter().filter_map(|id| by_id.get(id.as_str())).map(|item| &item.card).collect();
        match view.sort {
            // The core already put the volumes of a series in their order.
            _ if view.group == Group::Series && !rest => {}
            Sort::Recent => recent_first(&mut books),
            Sort::Order => books.sort_by(|a, b| in_order(a, b)),
            _ => {}
        }
        Section { title, rest, books: books.iter().map(|card| by_id[card.id.as_str()].index).collect() }
    });
    let mut sections: Vec<Section> = sections.collect();
    sections.sort_by_key(|section| section.rest);
    if view.group == Group::Tag { same_books(sections) } else { sections }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(title: &str, series: Option<(&str, f32)>, state: State, percent: f32, read_at: u64) -> Book {
        Book {
            id: title.to_owned(),
            title: title.to_owned().into(),
            author: "Author".into(),
            series: series.map(|s| s.0.to_owned().into()),
            number: series.map(|s| s.1),
            state,
            percent,
            read_at,
            added: 5,
            ..Book::default()
        }
    }

    fn shelf() -> Vec<Item> {
        let books = [
            book("Coast 2", Some(("Coast", 2.)), State::Unread, 0., 0),
            book("Clock", None, State::Finished, 100., 30),
            book("Coast 10", Some(("Coast", 10.)), State::Cloud, 0., 0),
            book("Letters", Some(("Signal", 1.)), State::Finished, 100., 10),
            book("Coast 1", Some(("Coast", 1.)), State::Reading, 34., 50),
            book("Tram", None, State::Reading, 12., 40),
            book("Forgotten", None, State::Gone, 100., 60),
            book("Silence \u{451}", Some(("Signal", 2.)), State::Reading, 48., 20),
        ];
        books.iter().enumerate().filter_map(|(i, book)| Item::new(i, book)).collect()
    }

    fn all(view: View) -> Vec<Vec<usize>> {
        arrange(&shelf(), &view).into_iter().map(|section| section.books).collect()
    }

    #[test]
    fn a_series_stays_together_where_it_was_read_last() {
        // The first volume was read a minute ago: its series leads, in the order of the numbers.
        assert_eq!(all(View::default()), [[4, 0, 2, 5, 1, 3, 7]]);
        assert_eq!(all(View { sort: Sort::Order, ..View::default() }), [[4, 0, 2, 3, 7, 1, 5]]);
        // An explicit order is kept strictly: nothing stands where nobody would look for it.
        assert_eq!(all(View { sort: Sort::Title, ..View::default() }), [[1, 4, 0, 2, 3, 7, 5]]);
        assert_eq!(all(View { sort: Sort::Progress, ..View::default() }), [[1, 3, 7, 4, 5, 0, 2]]);
    }

    #[test]
    fn groups_have_names_and_the_rest_comes_last() {
        let sections = arrange(&shelf(), &View { group: Group::Series, ..View::default() });
        let names: Vec<_> = sections.iter().map(|s| (s.title.to_string(), s.rest)).collect();
        assert_eq!(names, [("Coast".into(), false), ("Signal".into(), false), (String::new(), true)]);
        assert_eq!(sections.iter().map(|s| s.books.clone()).collect::<Vec<_>>(), [vec![4, 0, 2], vec![3, 7], vec![5, 1]]);
        assert!(arrange(&shelf(), &View { group: Group::Favorites, ..View::default() }).is_empty());
    }

    #[test]
    fn tags_on_the_same_books_are_one_group() {
        let tagged = |title: &str, tags: &[String]| Book {
            tags: tags.iter().map(|tag| tag.clone().into()).collect(),
            ..book(title, None, State::Unread, 0., 0)
        };
        let tags = |count: usize| (10..10 + count).map(|n| format!("tag {n}")).collect::<Vec<_>>();
        let of = |books: Vec<Book>| {
            let items: Vec<Item> = books.iter().enumerate().filter_map(|(i, book)| Item::new(i, book)).collect();
            let sections = arrange(&items, &View { group: Group::Tag, sort: Sort::Order, ..View::default() });
            sections.into_iter().map(|section| (section.title.to_string(), section.books)).collect::<Vec<_>>()
        };
        let four = || ["a", "b", "c", "d"].map(|title| tagged(title, &tags(47))).to_vec();
        let one = of(four());
        assert_eq!((one.len(), one[0].1.clone()), (1, vec![0, 1, 2, 3]));
        assert!(one[0].0.starts_with("tag 10, tag 11") && one[0].0.ends_with("45"), "{}", one[0].0);
        // A fifth book with one of these tags has a group with all five, and the other tags stay together.
        let mut five = four();
        five.push(tagged("e", &tags(1)));
        assert_eq!(of(five).iter().map(|group| group.1.len()).collect::<Vec<_>>(), [5, 4]);
        assert_eq!(of(vec![tagged("a", &tags(3))]), [("tag 10, tag 11, tag 12".to_owned(), vec![0])]);
    }

    #[test]
    fn places_states_and_words_narrow_the_shelf() {
        assert_eq!(all(View { place: Where::Cloud, ..View::default() }), [[2]]);
        assert_eq!(all(View { place: Where::Here, sort: Sort::Order, ..View::default() }), [[4, 0, 3, 7, 1, 5]]);
        // A book in Dropbox is one that is not begun.
        assert_eq!(all(View { reading: false, finished: false, sort: Sort::Order, ..View::default() }), [[0, 2]]);
        assert_eq!(all(View { query: " signal  SILENCE".into(), ..View::default() }), [[7]]);
        // "yo" is found by "ye", as people type it.
        assert_eq!(all(View { query: "\u{435}".into(), ..View::default() }), [[7]]);
        assert!(all(View { query: "nothing".into(), ..View::default() }).is_empty());
        let nobody = View { unread: false, reading: false, finished: false, ..View::default() };
        assert!(all(nobody).is_empty());
        let counted = Counts { everywhere: 7, here: 6, cloud: 1, unread: 2, reading: 3, finished: 2 };
        assert_eq!(counts(&shelf(), Where::Everywhere), counted);
        assert_eq!(counts(&shelf(), Where::Cloud), Counts { unread: 1, reading: 0, finished: 0, ..counted });
        assert_eq!((arrange(&[], &View::default()), counts(&[], Where::Here)), (vec![], Counts::default()));
    }
}
