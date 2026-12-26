//! The shelf as the reader arranges it, shared by the Windows and Android apps.
//!
//! - `FileMeta`: what the book file says besides its text: series, number in
//!   the series, subjects (tags).
//! - `Edits`: what the reader changed or added by hand, as in the book
//!   information of Moon+ (title, author, series, tags, favourite with a
//!   category, rating). A field that is set wins over the file.
//! - `arrange`: grouping (series, author, tag, favourites, rating, format),
//!   sorting and the read/unread filter of the shelf.
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Metadata a book file carries besides its text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileMeta {
    pub series: Option<String>,
    pub series_index: Option<f32>,
    pub tags: Vec<String>,
}

/// Changes the reader made to the description of a book.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Edits {
    pub title: Option<String>,
    pub author: Option<String>,
    /// `Some("")` removes a series the file names.
    pub series: Option<String>,
    pub series_index: Option<f32>,
    pub tags: Option<Vec<String>>,
    pub favorite: bool,
    /// Category inside the favourites, as in Moon+; empty is "Избранное".
    pub category: String,
    /// 0 (no rating) to 5 stars.
    pub rating: u8,
    pub description: Option<String>,
    /// When the reader saved these changes, seconds since the Unix epoch;
    /// between devices the later save wins.
    pub updated_at: u64,
}

impl Edits {
    /// Keeps only what differs from the file and drops blanks, so that a later
    /// correction of the file still shows through untouched fields.
    pub fn normalized(mut self, title: &str, author: &str, meta: &FileMeta, description: &str) -> Self {
        let trim = |value: Option<String>| value.map(|v| v.trim().to_owned());
        self.title = trim(self.title).filter(|t| !t.is_empty() && t != title);
        self.author = trim(self.author).filter(|a| !a.is_empty() && a != author);
        self.series = trim(self.series)
            .filter(|s| Some(s) != meta.series.as_ref() && !(s.is_empty() && meta.series.is_none()));
        if self.series_index.is_some_and(|i| !i.is_finite() || i < 0.) {
            self.series_index = None;
        }
        if self.series_index == meta.series_index && self.series.is_none() {
            self.series_index = None;
        }
        self.tags = self.tags.map(clean_tags).filter(|t| *t != meta.tags);
        self.category = self.category.trim().to_owned();
        self.rating = self.rating.min(5);
        self.description = self.description.filter(|d| d.trim() != description.trim());
        self
    }
}

impl Edits {
    /// Whether these are the ones that hold: the later ones. Of two that were saved in the same second every device has to choose the same,
    /// in whatever order they come: the one whose text is the greater.
    pub(crate) fn beats(&self, other: &Edits) -> bool {
        let text = |edits: &Edits| serde_json::to_string(edits).unwrap_or_default();
        match self.updated_at.cmp(&other.updated_at) {
            Ordering::Equal => self.updated_at > 0 && text(self) > text(other),
            order => order == Ordering::Greater,
        }
    }
}

/// Takes over the edits of other devices that are newer than the ones here.
/// Returns the ids of the books whose edits changed.
pub fn merge_edits(local: &mut BTreeMap<String, Edits>, remote: &BTreeMap<String, Edits>) -> Vec<String> {
    let mut changed = Vec::new();
    for (id, theirs) in remote {
        if local.get(id).is_none_or(|ours| theirs.beats(ours)) {
            local.insert(id.clone(), theirs.clone());
            changed.push(id.clone());
        }
    }
    changed
}

/// Splits "фэнтези, ЛитРПГ; цикл" into tags, without repeats or blanks.
pub fn parse_tags(text: &str) -> Vec<String> {
    clean_tags(text.split([',', ';']).map(str::to_owned).collect())
}

fn clean_tags(tags: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.trim().to_owned();
        if !tag.is_empty() && !out.iter().any(|t| t.to_lowercase() == tag.to_lowercase()) {
            out.push(tag);
        }
    }
    out
}

/// A book as the shelf sees it, with the reader's edits applied.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub author: String,
    pub series: Option<String>,
    pub series_index: Option<f32>,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub category: String,
    pub rating: u8,
    pub format: String,
    /// When the book was added; larger is newer. Any increasing number works.
    pub added: u64,
    /// When the book was read last, 0 if never.
    pub read_at: u64,
    pub percent: f32,
    pub started: bool,
}

impl Card {
    /// Applies the edits to what the file says.
    #[allow(clippy::too_many_arguments)]
    pub fn new(id: &str, title: &str, author: &str, format: &str, meta: &FileMeta, edits: &Edits) -> Self {
        let series = match &edits.series {
            Some(s) if s.is_empty() => None,
            Some(s) => Some(s.clone()),
            None => meta.series.clone().filter(|s| !s.trim().is_empty()),
        };
        Self {
            id: id.to_owned(),
            title: edits.title.clone().unwrap_or_else(|| title.to_owned()),
            author: edits.author.clone().unwrap_or_else(|| author.to_owned()),
            series_index: series.as_ref().and(edits.series_index.or(meta.series_index)),
            series,
            tags: edits.tags.clone().unwrap_or_else(|| meta.tags.clone()),
            favorite: edits.favorite,
            category: edits.category.clone(),
            rating: edits.rating.min(5),
            format: format.to_owned(),
            ..Self::default()
        }
    }

    pub fn finished(&self) -> bool {
        self.percent >= 0.995
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Group {
    #[default]
    All,
    Favorites,
    Series,
    Author,
    Tag,
    Rating,
    Format,
}

impl Group {
    pub const ALL: [Group; 7] = [
        Group::All,
        Group::Favorites,
        Group::Series,
        Group::Author,
        Group::Tag,
        Group::Rating,
        Group::Format,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    /// The most recently read first (Moon+ "Список последних").
    #[default]
    Recent,
    Title,
    Author,
    /// The most recently added first.
    Added,
    /// The most read first.
    Progress,
}

impl Sort {
    pub const ALL: [Sort; 5] = [Sort::Recent, Sort::Title, Sort::Author, Sort::Added, Sort::Progress];
}

/// How the shelf is shown; kept by each app between starts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub group: Group,
    pub sort: Sort,
    pub unread: bool,
    pub reading: bool,
    pub finished: bool,
    /// Search over title, author, series and tags; empty shows everything.
    pub query: String,
}

impl Default for View {
    fn default() -> Self {
        Self {
            group: Group::All,
            sort: Sort::Recent,
            unread: true,
            reading: true,
            finished: true,
            query: String::new(),
        }
    }
}

/// One group of the shelf: a series, an author, a tag...
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub name: Name,
    pub ids: Vec<String>,
}

/// What stands over a group. An app has its own words for those that no book gives.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Name {
    /// A series, an author, a tag, a category, a format, or stars. Empty when the shelf is not grouped.
    Own(String),
    /// Favourite books that the reader has given no category.
    Favorites,
    NoSeries,
    NoTags,
    NoRating,
}

/// Groups, filters and sorts the books for the shelf.
pub fn arrange(cards: &[Card], view: &View) -> Vec<Section> {
    let query = view.query.trim().to_lowercase();
    let shown: Vec<&Card> = cards
        .iter()
        .filter(|c| {
            let state = if c.finished() {
                view.finished
            } else if c.started {
                view.reading
            } else {
                view.unread
            };
            state && (query.is_empty() || matches(c, &query))
        })
        .collect();
    let order = |a: &&Card, b: &&Card| compare(a, b, view.sort);
    let mut groups: BTreeMap<GroupKey, Vec<&Card>> = BTreeMap::new();
    for card in shown {
        for key in keys(card, view.group) {
            groups.entry(key).or_default().push(card);
        }
    }
    groups
        .into_iter()
        .map(|(key, mut books)| {
            if view.group == Group::Series && key.rank == 0 {
                // Inside a series the books go by their number in it.
                books.sort_by(|a, b| {
                    let (x, y) = (a.series_index.unwrap_or(f32::MAX), b.series_index.unwrap_or(f32::MAX));
                    x.partial_cmp(&y).unwrap_or(Ordering::Equal).then_with(|| natural(&a.title, &b.title))
                });
            } else {
                books.sort_by(order);
            }
            Section {
                name: key.name,
                ids: books.into_iter().map(|c| c.id.clone()).collect(),
            }
        })
        .collect()
}

fn matches(card: &Card, query: &str) -> bool {
    card.title.to_lowercase().contains(query)
        || card.author.to_lowercase().contains(query)
        || card.series.as_ref().is_some_and(|s| s.to_lowercase().contains(query))
        || card.tags.iter().any(|t| t.to_lowercase().contains(query))
}

/// Sections are ordered by `rank` (named groups before "without ..."), then
/// by `order` (natural order of names, or stars from five down; favourites
/// without a category before the categories).
#[derive(Clone, Debug, PartialEq, Eq)]
struct GroupKey {
    rank: u8,
    order: String,
    name: Name,
}

impl Ord for GroupKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.rank
            .cmp(&other.rank)
            .then_with(|| natural(&self.order, &other.order))
            .then_with(|| self.name.cmp(&other.name))
    }
}

impl PartialOrd for GroupKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn named(title: &str) -> GroupKey {
    GroupKey {
        rank: 0,
        order: title.to_lowercase(),
        name: Name::Own(title.to_owned()),
    }
}

fn rest(name: Name) -> GroupKey {
    GroupKey {
        rank: 1,
        order: String::new(),
        name,
    }
}

fn keys(card: &Card, group: Group) -> Vec<GroupKey> {
    match group {
        Group::All => vec![named("")],
        Group::Favorites if !card.favorite => vec![],
        Group::Favorites if card.category.is_empty() => vec![GroupKey { name: Name::Favorites, ..named("") }],
        Group::Favorites => vec![named(&card.category)],
        Group::Series => vec![card.series.as_deref().map_or_else(|| rest(Name::NoSeries), named)],
        Group::Author => vec![named(card.author.trim())],
        Group::Tag if card.tags.is_empty() => vec![rest(Name::NoTags)],
        Group::Tag => card.tags.iter().map(|t| named(t)).collect(),
        Group::Rating if card.rating == 0 => vec![rest(Name::NoRating)],
        Group::Rating => vec![GroupKey {
            rank: 0,
            order: format!("{}", 5 - card.rating),
            name: Name::Own("★".repeat(card.rating as usize)),
        }],
        Group::Format => vec![named(&card.format)],
    }
}

fn compare(a: &Card, b: &Card, sort: Sort) -> Ordering {
    let by_title = || natural(&a.title, &b.title);
    match sort {
        Sort::Title => by_title(),
        Sort::Author => natural(&a.author, &b.author).then_with(by_title),
        Sort::Added => b.added.cmp(&a.added).then_with(by_title),
        Sort::Recent => b
            .read_at
            .cmp(&a.read_at)
            .then_with(|| b.added.cmp(&a.added))
            .then_with(by_title),
        Sort::Progress => b
            .percent
            .partial_cmp(&a.percent)
            .unwrap_or(Ordering::Equal)
            .then_with(by_title),
    }
}

/// Order of names as people expect it: "Том 2" before "Том 10", letters
/// without regard to case.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        digits.push(c);
                        it.next();
                    }
                    digits
                };
                let (m, n) = (take(&mut x), take(&mut y));
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let order = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(p), Some(q)) => {
                let order = p.to_lowercase().cmp(q.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Number in a series as people write it: "2", "2.5", "2,5".
pub fn parse_index(text: &str) -> Option<f32> {
    let value: f32 = text.trim().replace(',', ".").parse().ok()?;
    (value.is_finite() && value >= 0.).then_some(value)
}

/// "2" for 2.0, "2.5" for 2.5.
pub fn index_text(index: f32) -> String {
    if index.fract() == 0. {
        format!("{}", index as i64)
    } else {
        format!("{index}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, title: &str, series: Option<(&str, f32)>) -> Card {
        Card {
            id: id.into(),
            title: title.into(),
            author: "Автор".into(),
            series: series.map(|s| s.0.into()),
            series_index: series.map(|s| s.1),
            format: "EPUB".into(),
            ..Card::default()
        }
    }

    #[test]
    fn natural_order_counts_numbers() {
        assert_eq!(natural("Том 2", "Том 10"), Ordering::Less);
        assert_eq!(natural("том 2", "Том 2"), Ordering::Greater);
        assert_eq!(natural("а", "Б"), Ordering::Less);
        assert_eq!(natural("Глава 007", "Глава 8"), Ordering::Less);
    }

    #[test]
    fn series_go_by_number_and_books_without_one_come_last() {
        let cards = vec![
            card("c", "Сорок семь", Some(("Хроники побережья", 3.))),
            card("x", "Отдельная книга", None),
            card("a", "Северный маяк", Some(("Хроники побережья", 1.))),
            card("b", "Соль и ветер", Some(("Хроники побережья", 2.))),
        ];
        let view = View {
            group: Group::Series,
            sort: Sort::Title,
            ..View::default()
        };
        let sections = arrange(&cards, &view);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].name, Name::Own("Хроники побережья".into()));
        assert_eq!(sections[0].ids, ["a", "b", "c"]);
        assert_eq!(sections[1].name, Name::NoSeries);
    }

    #[test]
    fn of_two_edits_in_one_second_every_device_keeps_the_same() {
        let edits = |rating, updated_at| BTreeMap::from([("sea".to_owned(), Edits { rating, updated_at, ..Edits::default() })]);
        let meet = |mut here: BTreeMap<String, Edits>, there: &BTreeMap<String, Edits>| {
            merge_edits(&mut here, there);
            here
        };
        let (one, two) = (edits(2, 100), edits(5, 100));
        assert_eq!(meet(one.clone(), &two), meet(two.clone(), &one));
        assert_eq!(meet(two, &edits(1, 101)), edits(1, 101));
        // What nobody has saved says nothing.
        assert_eq!(meet(edits(0, 0), &edits(4, 0)), edits(0, 0));
    }

    #[test]
    fn edits_win_over_the_file_and_can_remove_a_series() {
        let meta = FileMeta {
            series: Some("Цикл".into()),
            series_index: Some(1.),
            tags: vec!["фэнтези".into()],
        };
        let plain = Card::new("id", "Название", "Автор", "EPUB", &meta, &Edits::default());
        assert_eq!((plain.series.as_deref(), plain.series_index), (Some("Цикл"), Some(1.)));
        let edits = Edits {
            title: Some("Другое".into()),
            series: Some(String::new()),
            ..Edits::default()
        };
        let edited = Card::new("id", "Название", "Автор", "EPUB", &meta, &edits);
        assert_eq!((edited.title.as_str(), edited.series, edited.series_index), ("Другое", None, None));
        // Saving the dialog unchanged stores nothing.
        let same = Edits {
            title: Some(" Название ".into()),
            author: Some("Автор".into()),
            series: Some("Цикл".into()),
            series_index: Some(1.),
            tags: Some(vec!["фэнтези".into()]),
            ..Edits::default()
        }
        .normalized("Название", "Автор", &meta, "");
        assert_eq!(same, Edits::default());
    }

    #[test]
    fn filters_tags_and_favourites() {
        let mut a = card("a", "А", None);
        a.tags = parse_tags("фэнтези, ЛитРПГ; фэнтези");
        a.favorite = true;
        a.percent = 1.;
        a.started = true;
        let b = card("b", "Б", None);
        assert_eq!(a.tags, ["фэнтези", "ЛитРПГ"]);
        let tags = arrange(&[a.clone(), b.clone()], &View { group: Group::Tag, ..View::default() });
        let names: Vec<_> = tags.into_iter().map(|s| s.name).collect();
        assert_eq!(names, [Name::Own("ЛитРПГ".into()), Name::Own("фэнтези".into()), Name::NoTags]);
        let ordered = Card { favorite: true, category: "Авторы".into(), ..b.clone() };
        let favourites = arrange(&[ordered, a.clone(), b.clone()], &View { group: Group::Favorites, ..View::default() });
        let names: Vec<_> = favourites.into_iter().map(|s| s.name).collect();
        assert_eq!(names, [Name::Favorites, Name::Own("Авторы".into())]);
        let unread_only = View { finished: false, reading: false, ..View::default() };
        assert_eq!(arrange(&[a, b], &unread_only)[0].ids, ["b"]);
    }

    #[test]
    fn series_numbers_are_read_and_written_plainly() {
        assert_eq!(parse_index("2,5"), Some(2.5));
        assert_eq!(parse_index("-1"), None);
        assert_eq!(index_text(3.), "3");
        assert_eq!(index_text(2.5), "2.5");
    }
}
