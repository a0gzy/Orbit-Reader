//! Reading progress, the `orbit-progress-v1.json` snapshot and the rule that
//! merges snapshots from other devices into the local state.
use crate::{
    history::{self, History},
    marks::{self, Marks},
    statistics::{ByBook, Counters},
    trouble::{Code, Trouble},
};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Progress {
    pub book_id: String,
    pub title: String,
    pub chapter: usize,
    pub offset: usize,
    pub percent: f32,
    /// When the reader came to this place, by the clock of that device; 0 for a
    /// book that was only opened.
    pub updated_at: u64,
    pub device: String,
    /// The bookmarks of the book in the order of the text, for the screens and for
    /// older versions of the apps; what became of each of them is in `Snapshot::marks`.
    #[serde(default)]
    pub bookmarks: Vec<(usize, usize)>,
    #[serde(default)]
    pub moon_raw: Option<String>,
    #[serde(default)]
    pub text_revision: Option<String>,
    /// `updated_at` really is the time of reading. Up to version 0.4.0 it was also
    /// the time at which a book was opened, or a place taken over from Moon+ Reader;
    /// those versions do not know this field.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub timed: bool,
}

impl Progress {
    /// The text the offsets belong to.
    pub fn text(&self) -> &str {
        self.text_revision.as_deref().unwrap_or_default()
    }

    /// When this place was read, 0 when it never was: at the very start of a book an
    /// older version was perhaps only opened.
    pub fn read_at(&self) -> u64 {
        if !self.timed && (self.chapter, self.offset) == (0, 0) { 0 } else { self.updated_at }
    }

    /// Which of two positions of a book holds: the one read later. Two that are equally
    /// late are told apart by what is the same everywhere, so that all devices agree on
    /// one of them, in whatever order they meet: the one further on in the book.
    pub(crate) fn beats(&self, other: &Progress) -> bool {
        self.rank(other).is_gt()
    }

    fn rank(&self, other: &Progress) -> Ordering {
        (self.read_at(), self.timed, self.chapter, self.offset, &self.device)
            .cmp(&(other.read_at(), other.timed, other.chapter, other.offset, &other.device))
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub version: u32,
    pub progress: Vec<Progress>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub statistics: ByBook,
    /// Changes readers made to the description of books (series, tags…), by
    /// book id; the later change of a book wins.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub edits: BTreeMap<String, crate::catalog::Edits>,
    /// Hours of reading of every device. Older versions of the apps drop the
    /// field when they rewrite the file; the next exchange puts it back.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "history::lenient")]
    pub history: History,
    /// Bookmarks with the time each was set or taken away; dropped and put back
    /// like the hours.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "marks::lenient")]
    pub marks: Marks,
    /// Old local book id -> shared edition id. Only for grouping statistics:
    /// raw per-device counters must keep their keys across offline exchanges.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stat_links: BTreeMap<String, String>,
}

pub(crate) fn merge_stat_links(known: &mut BTreeMap<String, String>, incoming: BTreeMap<String, String>) {
    for (from, to) in incoming {
        if from != to && [&from, &to].iter().all(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())) {
            let value = known.entry(from).or_insert_with(|| to.clone());
            if to < *value {
                *value = to;
            }
        }
    }
}

impl Snapshot {
    /// What two files say, as one: the same in whatever order and grouping they come, and however often. A page that waits for the others
    /// gives way to the latest of them (`Shelf::give_way`), so what is heard in one round has to be joined before it is taken over.
    pub fn join(mut self, other: Snapshot) -> Snapshot {
        // Lists of older versions, also those in places that lose here.
        for place in self.progress.iter().chain(&other.progress) {
            marks::learn(&mut self.marks, &place.book_id, place.text(), &place.bookmarks);
        }
        // Two records may differ in nothing that decides.
        let said = |place: &Progress| serde_json::to_string(place).unwrap_or_default();
        let order = |one: &Progress, two: &Progress| two.rank(one).then_with(|| said(two).cmp(&said(one)));
        self.progress.extend(other.progress);
        // The latest one first, and of each text of a book only that: a place in the text that is read here must not vanish behind a later one
        // that nobody here can go to.
        self.progress.sort_by(order);
        let mut known = BTreeSet::new();
        self.progress.retain(|place| known.insert((place.book_id.clone(), place.text().to_owned())));
        for (book, devices) in other.statistics {
            let known = self.statistics.entry(book).or_default();
            for (device, counters) in devices {
                known.entry(device).or_default().merge(counters);
            }
        }
        history::merge(&mut self.history, other.history);
        marks::merge(&mut self.marks, other.marks);
        merge_stat_links(&mut self.stat_links, other.stat_links);
        crate::catalog::merge_edits(&mut self.edits, &other.edits);
        self
    }
}

/// Positions replaced by a newer one are kept, at most this many.
pub const ARCHIVE_LIMIT: usize = 50;

fn validate(v: Snapshot) -> Result<Snapshot, Trouble> {
    if v.version != 1
        || v.progress
            .iter()
            .any(|p| !p.percent.is_finite() || p.percent < 0.0 || p.percent > 1.0)
        || v.statistics.values().flat_map(|devices| devices.values())
            .any(|s| !s.seconds.is_finite() || s.seconds < 0.0)
        || !history::valid(&v.history)
    {
        return Err(Code::ProgressUnknown.into());
    }
    Ok(v)
}

pub fn read_snapshot(path: &Path) -> Result<Snapshot, Trouble> {
    let b = fs::read(path).map_err(|e| e.to_string())?;
    decode_snapshot(&b)
}

pub fn decode_snapshot(b: &[u8]) -> Result<Snapshot, Trouble> {
    if b.len() > 8_000_000 {
        return Err(Code::ProgressTooLarge.into());
    }
    validate(serde_json::from_slice(b).map_err(|e| Trouble::new(Code::ProgressUnknown).because(e))?)
}

/// Validates a snapshot that was decoded by other means (an HTTP JSON body).
pub fn checked_snapshot(v: Snapshot) -> Result<Snapshot, Trouble> {
    validate(v)
}

/// Remembers a position that is being replaced, so the reader can return to
/// it. The very start of a book is not worth keeping.
pub fn archive(archive: &mut Vec<Progress>, old: Progress) {
    if old.chapter != 0 || old.offset != 0 {
        archive.push(old);
        let extra = archive.len().saturating_sub(ARCHIVE_LIMIT);
        archive.drain(..extra);
    }
}

/// Remembers a position in another text of its book. Nobody here can go to it, so it takes no room from those that were really left, and
/// is the first to go.
fn set_aside(archive: &mut Vec<Progress>, foreign: Progress) {
    if archive.len() < ARCHIVE_LIMIT && !archive.contains(&foreign) {
        archive.insert(0, foreign);
    }
}

fn own_counters(
    seconds: &BTreeMap<String, f64>,
    words: &BTreeMap<String, usize>,
    book_id: &str,
) -> Counters {
    Counters {
        seconds: seconds.get(book_id).copied().unwrap_or_default(),
        words: words.get(book_id).copied().unwrap_or_default(),
    }
}

/// Counters of every device, this one included, by book.
pub fn all_statistics(
    device: &str,
    seconds: &BTreeMap<String, f64>,
    words: &BTreeMap<String, usize>,
    peers: &ByBook,
) -> ByBook {
    let mut statistics = peers.clone();
    for book_id in seconds.keys().chain(words.keys()) {
        statistics
            .entry(book_id.clone())
            .or_default()
            .insert(device.to_owned(), own_counters(seconds, words, book_id));
    }
    statistics
}

/// Everything a device knows, in the form sent to the other devices: its
/// positions, its own counters and hours and what the others reported.
pub fn snapshot(
    device: &str,
    progress: &BTreeMap<String, Progress>,
    seconds: &BTreeMap<String, f64>,
    words: &BTreeMap<String, usize>,
    peers: &ByBook,
    history: &History,
    marks: &Marks,
) -> Snapshot {
    Snapshot {
        version: 1,
        progress: progress.values().cloned().collect(),
        statistics: all_statistics(device, seconds, words, peers),
        edits: BTreeMap::new(),
        history: history.clone(),
        marks: marks.clone(),
        stat_links: BTreeMap::new(),
    }
}

/// The reading state one device keeps between sessions, borrowed for a merge.
pub struct Local<'a> {
    /// Identifier of this device in the statistics.
    pub device: &'a str,
    pub progress: &'a mut BTreeMap<String, Progress>,
    /// Seconds and words read on this device, by book.
    pub seconds: &'a mut BTreeMap<String, f64>,
    pub words: &'a mut BTreeMap<String, usize>,
    /// Counters reported by the other devices, by book and device.
    pub peers: &'a mut ByBook,
    /// Hours of reading of every device, this one included.
    pub history: &'a mut History,
    /// Bookmarks of every device, with the time each was set or taken away.
    pub marks: &'a mut Marks,
    /// Positions that lost to a newer one or do not fit the local text.
    pub archive: &'a mut Vec<Progress>,
}

impl Local<'_> {
    /// Everything this device knows, in the form sent to the other devices.
    pub fn snapshot(&self) -> Snapshot {
        snapshot(self.device, self.progress, self.seconds, self.words, self.peers, self.history, self.marks)
    }

    /// Takes over what another device reported. Counters and hours of one
    /// device are combined by maximum, bookmarks one by one by their last change; the
    /// most recently read position of a book wins and the one it replaces goes to the
    /// archive. `revisions` holds the text revision of every book loaded here: a remote
    /// position made for another text cannot be applied and is archived instead.
    ///
    /// Returns the ids of the books that are at another place now.
    pub fn merge(&mut self, revisions: &BTreeMap<String, String>, snap: Snapshot) -> Vec<String> {
        for (book_id, devices) in snap.statistics {
            for (device, counters) in devices {
                if device == self.device {
                    let local = own_counters(self.seconds, self.words, &book_id);
                    self.seconds
                        .insert(book_id.clone(), local.seconds.max(counters.seconds));
                    self.words
                        .insert(book_id.clone(), local.words.max(counters.words));
                } else {
                    self.peers
                        .entry(book_id.clone())
                        .or_default()
                        .entry(device)
                        .or_default()
                        .merge(counters);
                }
            }
        }
        history::merge(self.history, snap.history);
        marks::merge(self.marks, snap.marks);
        for local in self.progress.values() {
            marks::learn(self.marks, &local.book_id, local.text(), &local.bookmarks);
        }
        let mut replaced = Vec::new();
        for remote in snap.progress {
            if self.progress.get(&remote.book_id).is_some_and(|local| {
                remote.device == self.device
                    && local.device == self.device
                    && remote.updated_at <= local.updated_at
            }) {
                continue;
            }
            if let Some(expected) = revisions.get(&remote.book_id) {
                if remote.text_revision.as_ref() != Some(expected) {
                    set_aside(self.archive, remote);
                    continue;
                }
            }
            marks::learn(self.marks, &remote.book_id, remote.text(), &remote.bookmarks);
            // The most recently read position wins; the other one is kept in the archive.
            if self.progress.get(&remote.book_id).is_none_or(|local| remote.beats(local)) {
                let (id, place) = (remote.book_id.clone(), (remote.chapter, remote.offset));
                match self.progress.insert(id.clone(), remote) {
                    // The same place, read there later: only the time is news. Without it an
                    // older place of a third device would come back.
                    Some(old) if (old.chapter, old.offset) == place => {}
                    old => {
                        if let Some(old) = old {
                            archive(self.archive, old);
                        }
                        replaced.push(id);
                    }
                }
            }
        }
        for local in self.progress.values_mut() {
            local.bookmarks = marks::list(self.marks, &local.book_id, local.text());
        }
        replaced
    }
}

/// A `.po` file that is written in another way than Moon+ Reader does it.
fn no_position(why: &str) -> Trouble {
    Trouble::new(Code::MoonUnreadable).because(why)
}

pub fn parse_po(s: &str) -> Result<(String, String), Trouble> {
    let (device, rest) = s
        .trim()
        .split_once('*')
        .ok_or_else(|| no_position("no device*position|extra"))?;
    let pos = rest;
    if device.is_empty() || pos.is_empty() {
        return Err(no_position("empty"));
    }
    legacy_coordinates(pos)?;
    Ok((device.into(), pos.into()))
}

pub fn legacy_coordinates(raw: &str) -> Result<(i64, i64, i64, i64), Trouble> {
    let (position, extra) = match raw.split_once('|') {
        Some((a, b)) => (
            a,
            Some(
                b.parse::<i64>()
                    .map_err(|_| no_position("the extra value is no number"))?,
            ),
        ),
        None => (raw, None),
    };
    let number = |s: &str| {
        s.parse::<i64>()
            .map_err(|_| no_position("a place is no number"))
    };
    let (chapter, split, rest) = if let Some((prefix, rest)) = position.split_once('#') {
        let (chapter, split) = prefix.split_once('@').unwrap_or((prefix, "0"));
        (number(chapter)?, number(split)?, rest)
    } else {
        (0, 0, position)
    };
    let offset = number(rest.split(':').next().unwrap_or(rest))?.max(0);
    Ok((chapter, split, offset, extra.unwrap_or(-1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(book: &str, chapter: usize, offset: usize, updated_at: u64, device: &str) -> Progress {
        Progress {
            book_id: book.into(),
            title: book.into(),
            chapter,
            offset,
            percent: 0.5,
            updated_at,
            device: device.into(),
            bookmarks: vec![],
            moon_raw: None,
            text_revision: Some("rev".into()),
            timed: true,
        }
    }

    #[derive(Default)]
    struct State {
        progress: BTreeMap<String, Progress>,
        seconds: BTreeMap<String, f64>,
        words: BTreeMap<String, usize>,
        peers: ByBook,
        history: History,
        marks: Marks,
        archive: Vec<Progress>,
    }

    impl State {
        fn local(&mut self) -> Local<'_> {
            Local {
                device: "tablet",
                progress: &mut self.progress,
                seconds: &mut self.seconds,
                words: &mut self.words,
                peers: &mut self.peers,
                history: &mut self.history,
                marks: &mut self.marks,
                archive: &mut self.archive,
            }
        }
    }

    fn snapshot(progress: Vec<Progress>) -> Snapshot {
        Snapshot {
            version: 1,
            progress,
            statistics: Default::default(),
            edits: Default::default(),
            history: Default::default(),
            marks: Default::default(),
            stat_links: Default::default(),
        }
    }

    fn revisions() -> BTreeMap<String, String> {
        BTreeMap::from([("book".to_owned(), "rev".to_owned())])
    }

    #[test]
    fn the_most_recently_read_position_wins_and_the_loser_is_archived() {
        let mut state = State::default();
        state.progress.insert("book".into(), at("book", 2, 100, 50, "tablet"));
        // An older position from the computer changes nothing.
        let replaced = state.local().merge(&revisions(), snapshot(vec![at("book", 1, 5, 40, "pc")]));
        assert!(replaced.is_empty());
        assert_eq!(state.progress["book"].chapter, 2);
        assert!(state.archive.is_empty());
        // A newer one is adopted; the tablet position can be returned to.
        let replaced = state.local().merge(&revisions(), snapshot(vec![at("book", 3, 7, 60, "pc")]));
        assert_eq!(replaced, ["book"]);
        assert_eq!((state.progress["book"].chapter, state.progress["book"].offset), (3, 7));
        assert_eq!(state.progress["book"].device, "pc");
        assert_eq!(state.archive, [at("book", 2, 100, 50, "tablet")]);
        // The same place read later is not a move, but it was read later: what a third
        // device read in between does not win any more.
        let replaced = state.local().merge(&revisions(), snapshot(vec![at("book", 3, 7, 90, "phone")]));
        assert!(replaced.is_empty());
        assert_eq!(state.progress["book"].updated_at, 90);
        assert!(state.local().merge(&revisions(), snapshot(vec![at("book", 4, 1, 80, "pc")])).is_empty());
        // A book unknown here is simply taken.
        let replaced = state.local().merge(&revisions(), snapshot(vec![at("other", 1, 1, 10, "pc")]));
        assert_eq!(replaced, ["other"]);
    }

    #[test]
    fn bookmarks_kept_in_lists_are_not_lost_to_a_later_reading() {
        let with = |record: Progress, bookmarks: &[(usize, usize)]| Progress { bookmarks: bookmarks.to_vec(), ..record };
        let mut state = State::default();
        // Set before bookmarks had times; the computer has read on and has another one.
        state.progress.insert("book".into(), with(at("book", 2, 100, 50, "tablet"), &[(2, 100), (1, 5)]));
        state.local().merge(&revisions(), snapshot(vec![with(at("book", 3, 7, 60, "pc"), &[(3, 7)])]));
        assert_eq!(state.progress["book"].bookmarks, [(1, 5), (2, 100), (3, 7)]);
        // An older position moves nobody, and its bookmarks are news all the same.
        state.local().merge(&revisions(), snapshot(vec![with(at("book", 1, 1, 10, "phone"), &[(0, 9)])]));
        assert_eq!((state.progress["book"].chapter, state.progress["book"].bookmarks.len()), (3, 4));
        // Offsets of another text are none here.
        let mut foreign = with(at("book", 3, 7, 70, "phone"), &[(0, 1)]);
        foreign.text_revision = Some("other".into());
        state.local().merge(&revisions(), snapshot(vec![foreign]));
        assert_eq!(state.progress["book"].bookmarks.len(), 4);
    }

    #[test]
    fn own_echo_and_foreign_text_are_not_applied() {
        let mut state = State::default();
        state.progress.insert("book".into(), at("book", 2, 100, 50, "tablet"));
        // Our own earlier report coming back from the cloud.
        state.local().merge(&revisions(), snapshot(vec![at("book", 1, 0, 50, "tablet")]));
        assert_eq!(state.progress["book"].chapter, 2);
        // A position made for a different extraction of the text.
        let mut foreign = at("book", 9, 9, 999, "pc");
        foreign.text_revision = Some("other".into());
        for _ in 0..2 {
            let replaced = state.local().merge(&revisions(), snapshot(vec![foreign.clone()]));
            assert!(replaced.is_empty());
        }
        assert_eq!(state.progress["book"].chapter, 2);
        assert_eq!(state.archive, [foreign]);
        // The start of a book is not worth archiving.
        state.progress.insert("book".into(), at("book", 0, 0, 50, "tablet"));
        state.archive.clear();
        state.local().merge(&revisions(), snapshot(vec![at("book", 4, 4, 70, "pc")]));
        assert!(state.archive.is_empty());
    }

    #[test]
    fn files_say_the_same_joined_in_whatever_order_and_however_often() {
        use rand::{rngs::StdRng, Rng, SeedableRng};
        for seed in 0..300 {
            let mut dice = StdRng::seed_from_u64(seed);
            // Few times, places and devices, so that many of them meet.
            let files: Vec<Snapshot> = (0..4).map(|_| {
                let mut said = snapshot(vec![]);
                for (book, text) in [("sea", "rev"), ("sea", "other"), ("lake", "rev")] {
                    let device = ["pc", "phone", "tablet"][dice.gen_range(0..3)];
                    let mut place = at(book, dice.gen_range(0..2), dice.gen_range(0..2), dice.gen_range(0..4), device);
                    (place.timed, place.text_revision, place.percent) = (dice.gen(), Some(text.into()), dice.gen_range(0..3) as f32 / 4.);
                    place.bookmarks = (0..3).map(|offset| (1, offset)).filter(|_| dice.gen()).collect();
                    marks::set(&mut said.marks, book, text, (1, dice.gen_range(0..3)), dice.gen(), dice.gen_range(0..3));
                    if dice.gen() {
                        said.progress.push(place);
                    }
                    let counters = Counters { seconds: dice.gen_range(0..90) as f64 / 7., words: dice.gen_range(0..90) };
                    said.statistics.entry(book.into()).or_default().insert(device.into(), counters);
                    history::add(&mut said.history, book, device, 2026122200 + dice.gen_range(0..3), 6., dice.gen_range(0..9));
                    let edits = crate::catalog::Edits { rating: dice.gen_range(0..5), updated_at: dice.gen_range(1..3), ..Default::default() };
                    said.edits.insert(book.into(), edits);
                }
                said
            }).collect();
            let said = |joined: Snapshot| serde_json::to_string(&joined).unwrap();
            let join = |order: &[usize]| order.iter().map(|n| files[*n].clone()).reduce(Snapshot::join).unwrap();
            let all = said(join(&[0, 1, 2, 3]));
            for order in [&[3, 2, 1, 0][..], &[1, 3, 0, 2], &[2, 2, 0, 3, 1, 0], &[0, 1, 2, 3, 3]] {
                assert_eq!(said(join(order)), all, "{seed} {order:?}");
            }
            assert_eq!(said(join(&[0, 1]).join(join(&[2, 3]))), all, "{seed}");
            // One for each text of a book, the latest first: whoever does not have the book takes that one.
            let joined = join(&[0, 1, 2, 3]);
            let texts: BTreeSet<_> = joined.progress.iter().map(|place| (place.book_id.as_str(), place.text())).collect();
            assert_eq!(texts.len(), joined.progress.len());
            assert!(joined.progress.windows(2).all(|two| !two[1].beats(&two[0])));
        }
    }

    #[test]
    fn places_in_another_text_take_no_room_from_those_that_were_left() {
        let mut state = State::default();
        for step in 0..10 {
            state.local().merge(&revisions(), snapshot(vec![at("book", 1, step + 1, step as u64 + 1, "pc")]));
        }
        assert_eq!(state.archive.len(), 9);
        let foreign = (0..60).map(|step| Progress { text_revision: Some("other".into()), ..at("book", 2, step + 1, 100, "phone") });
        for place in foreign.collect::<Vec<_>>() {
            for _ in 0..2 {
                state.local().merge(&revisions(), snapshot(vec![place.clone()]));
            }
        }
        assert_eq!(state.archive.len(), ARCHIVE_LIMIT);
        assert_eq!(state.archive.iter().filter(|place| place.device == "pc").count(), 9);
        for step in 10..60 {
            state.local().merge(&revisions(), snapshot(vec![at("book", 1, step + 1, step as u64 + 1, "pc")]));
        }
        assert!(state.archive.len() == ARCHIVE_LIMIT && state.archive.iter().all(|place| place.device == "pc"));
    }

    #[test]
    fn archive_keeps_the_latest_positions_only() {
        let mut state = State::default();
        for step in 0..(ARCHIVE_LIMIT as u64 + 5) {
            state.local().merge(&revisions(), snapshot(vec![at("book", 1, step as usize + 1, step + 1, "pc")]));
        }
        assert_eq!(state.archive.len(), ARCHIVE_LIMIT);
        assert_eq!(state.archive.last().unwrap().offset, ARCHIVE_LIMIT + 4);
    }

    #[test]
    fn statistics_merge_by_device_and_survive_a_round_trip() {
        let mut state = State::default();
        state.seconds.insert("book".into(), 100.);
        state.words.insert("book".into(), 400);
        let mut remote = snapshot(vec![]);
        remote.statistics.insert(
            "book".into(),
            BTreeMap::from([
                ("tablet".to_owned(), Counters { seconds: 80., words: 500 }),
                ("pc".to_owned(), Counters { seconds: 30., words: 90 }),
            ]),
        );
        state.local().merge(&revisions(), remote.clone());
        state.local().merge(&revisions(), remote);
        // Own counters: the maximum of what is stored here and in the cloud.
        assert_eq!((state.seconds["book"], state.words["book"]), (100., 500));
        assert_eq!(state.peers["book"]["pc"], Counters { seconds: 30., words: 90 });
        let sent = state.local().snapshot();
        assert_eq!(sent.statistics["book"]["tablet"], Counters { seconds: 100., words: 500 });
        assert_eq!(sent.statistics["book"]["pc"], Counters { seconds: 30., words: 90 });
        let bytes = serde_json::to_vec(&sent).unwrap();
        assert_eq!(decode_snapshot(&bytes).unwrap().statistics, sent.statistics);
    }

    #[test]
    fn hours_travel_with_the_snapshot_and_come_back_by_maximum() {
        let mut state = State::default();
        history::add(&mut state.history, "book", "tablet", 2026122220, 90.25, 300);
        let sent = state.local().snapshot();
        let json = serde_json::to_value(&sent).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["history"]["book"]["tablet"]["2026122220"], serde_json::json!([90.3, 300]));

        // Our own hours from the cloud, one behind and one lost here, and the
        // hours of another device, in any order and repeated.
        let text = r#"{"version":1,"progress":[],"history":{"book":{
            "tablet":{"2026122220":[60,350],"2026122119":[10,20]},
            "pc":{"2026122220":[5,6],"2026139999":[1,1],"soon":[1,1],"99999999999":[1,1]}}}}"#;
        let remote = decode_snapshot(text.as_bytes()).unwrap();
        // Keys that are no hours are left out, the rest of the file is used.
        assert_eq!(remote.history["book"]["pc"].len(), 1);
        for _ in 0..2 {
            state.local().merge(&revisions(), remote.clone());
        }
        use history::Slot;
        assert_eq!(
            state.history["book"]["tablet"],
            BTreeMap::from([(2026122119, Slot(10., 20)), (2026122220, Slot(90.3, 350))])
        );
        assert_eq!(state.history["book"]["pc"], BTreeMap::from([(2026122220, Slot(5., 6))]));
        // A snapshot of an older app has no history and takes nothing away.
        let before = state.history.clone();
        state.local().merge(&revisions(), snapshot(vec![]));
        assert_eq!(state.history, before);

        assert!(decode_snapshot(text.replace("[5,6]", "[-5,6]").as_bytes()).is_err());
        let mut broken = remote;
        history::merge(&mut broken.history, state.history);
        broken.history.get_mut("book").unwrap().get_mut("pc").unwrap().insert(2026122221, Slot(f64::NAN, 1));
        assert!(checked_snapshot(broken).is_err());
    }

    #[test]
    fn snapshot_format_is_the_documented_one() {
        let text = r#"{"version":1,"progress":[{"book_id":"sha256-of-source-bytes","title":"Book","chapter":0,"offset":123,"percent":0.2,"updated_at":1795590000,"device":"desktop-id","bookmarks":[[0,123]],"moon_raw":null}]}"#;
        let snap = decode_snapshot(text.as_bytes()).unwrap();
        assert_eq!(snap.progress[0].bookmarks, [(0, 123)]);
        assert_eq!(snap.progress[0].text_revision, None);
        let again: serde_json::Value = serde_json::to_value(&snap).unwrap();
        assert_eq!(again["progress"][0]["offset"], 123);
        assert!(again.get("statistics").is_none());
        assert!(again.get("history").is_none());
        assert!(decode_snapshot(br#"{"version":2,"progress":[]}"#).is_err());
        assert!(decode_snapshot(text.replace("0.2", "1.5").as_bytes()).is_err());
    }
}
