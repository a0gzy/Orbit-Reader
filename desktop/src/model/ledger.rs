//! Hours of reading and everything the screens say about them. The sums come from `orbit_core::history`, the same as on the
//! other devices; here books become indices, devices become kinds, and seconds become minutes.
//!
//! Minutes are always the full ones of their own seconds, as in the mobile app: a day has the same number in its month, in its
//! year and alone. So the parts of a sum may show a minute or two less than the whole. Where parts that have no page of their own stand
//! below it, the hours of a day or the devices, the screens give them what is left (`ui::numbers::shared`).
use super::clock::Moment;
use orbit_core::{
    history::{self, Day, History, Hour, Query, Slot, Span, Streak},
    statistics::{self, ByBook, Counters},
};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::BTreeMap, collections::HashMap, rc::Rc};

/// A pause shorter than this belongs to the session around it: tea was made, a page was looked up.
const PAUSE: u32 = 5 * 60;
/// The pace of a reader is that of as many days, like in the core; and what it has to hold to be one: so many seconds, or a minute on so
/// many days. Whoever reads less than so many minutes a day has none.
const PACE_DAYS: i32 = 14;
const PACE_SECONDS: f64 = 30. * 60.;
const PACE_ACTIVE: usize = 3;
const PACE_LEAST: f64 = 5.;
/// Differences between totals and hours below this are rounding, not reading, as in the core.
const ROUNDING: f64 = 0.5;
/// Reports of different periods that are kept at the same time.
const KEPT: usize = 200;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Device {
    Phone,
    Tablet,
    /// One of these two with the app on it: its id does not say which, and neither does anybody else.
    Android,
    Computer,
}

/// Reading of one book within a period.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BookShare {
    /// Index in `Shelf::books`.
    pub book: usize,
    pub read: Counters,
    pub minutes: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DeviceShare {
    pub device: Device,
    pub read: Counters,
    pub minutes: u32,
}

/// What was read of one book on one device within one hour: the smallest piece of reading that has a time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Piece {
    pub date: u32,
    pub hour: u32,
    pub book: usize,
    pub device: Device,
    pub read: Counters,
}

/// One stretch of reading of today, in hours since midnight.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Session {
    pub from: f32,
    pub to: f32,
    pub book: usize,
    pub device: Device,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Today {
    pub date: u32,
    /// Hours since midnight, 20.25 for a quarter past eight.
    pub now: f32,
    pub minutes: u32,
    pub words: usize,
    /// Minutes the reader wants to read every day.
    pub goal: u32,
    /// In the order of the day.
    pub sessions: Vec<Session>,
    /// The most read first.
    pub books: Vec<BookShare>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Bar {
    /// Day: hour 0..=23. Week, Month: yyyymmdd. Year, All: yyyymm.
    pub key: u32,
    pub read: Counters,
    pub minutes: u32,
    /// Seconds by device, in the order of `Report::devices`.
    pub devices: Vec<f64>,
    /// Reading by book, in the order of `Report::books`.
    pub books: Vec<Counters>,
}

/// Everything a statistics screen shows about one period. Fields as in `orbit_core::history::Report`.
#[derive(Clone, PartialEq, Debug)]
pub struct Report {
    pub span: Span,
    /// First and last day of the period (All: first day with reading .. today).
    pub from: u32,
    pub to: u32,
    /// Complete and dense, also where nothing was read.
    pub bars: Vec<Bar>,
    pub total: Counters,
    pub minutes: u32,
    /// Measured in this period, 0 when less than a minute was read.
    pub words_per_minute: u32,
    /// The period before; for a period still going on, only its same part.
    pub previous: Counters,
    pub has_earlier: bool,
    pub has_later: bool,
    /// Days with at least a minute of reading, and days of the period that have passed, today included.
    pub active_days: u32,
    pub days: u32,
    pub best_day: Option<Day>,
    /// Every day of the period that has passed.
    pub by_day: Vec<Day>,
    /// Seconds by hour of the day, and by weekday and hour (Monday first).
    pub hours: Vec<f64>,
    pub week_hours: Vec<f64>,
    /// The most read first.
    pub books: Vec<BookShare>,
    /// Phone, tablet, computer: only those that were read on, always in this order.
    pub devices: Vec<DeviceShare>,
    /// Counted before reading had dates; only for `All`, part of the total and not of the bars.
    pub undated: Counters,
}

/// When one book was read, and when it will end.
#[derive(Clone, PartialEq, Debug)]
pub struct BookDays {
    pub total: Counters,
    pub minutes: u32,
    pub words_per_minute: u32,
    /// Every day from the first to the last with reading, dense.
    pub days: Vec<Day>,
    pub active_days: u32,
    pub best_day: Option<Day>,
    /// Seconds by hour of the day.
    pub hours: Vec<f64>,
    pub devices: Vec<DeviceShare>,
    /// Minutes a day with this book, see `pace`; 0 as long as nobody can know.
    pub pace: u32,
    pub undated: Counters,
}

pub fn full_minutes(read: Counters) -> u32 {
    // Tenths do not add up exactly; 59.9999999 seconds are a minute.
    (history::tenths(read.seconds) / 60.) as u32
}

/// Words a minute as they were measured, 0 when less than a minute was read.
pub fn speed(read: Counters) -> u32 {
    history::words_per_minute(read).max(0) as u32
}

/// What this program counted since it runs: stretches of today to the second, which the history does not keep.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Live {
    pub date: u32,
    /// Book, first and last second of the day.
    pub stretches: Vec<(String, u32, u32)>,
    /// Seconds counted here by book and hour of the day.
    pub counted: Vec<(String, u32, f64)>,
}

impl Live {
    fn add(&mut self, book: &str, now: Moment, seconds: f64) {
        if self.date != now.date {
            *self = Self { date: now.date, ..Self::default() };
        }
        let from = now.seconds.saturating_sub(seconds.ceil() as u32);
        match self.stretches.last_mut() {
            Some((last, _, to)) if last == book && from <= *to + PAUSE => *to = now.seconds.max(*to),
            _ => self.stretches.push((book.to_owned(), from, now.seconds)),
        }
        self.add_hour(book, now.seconds / 3600, seconds);
    }

    fn add_hour(&mut self, book: &str, hour: u32, seconds: f64) {
        match self.counted.iter_mut().find(|(b, h, _)| b == book && *h == hour) {
            Some((_, _, sum)) => *sum = history::tenths(*sum + seconds),
            None => self.counted.push((book.to_owned(), hour, seconds)),
        }
    }

    fn counted(&self, book: &str, hour: u32) -> f64 {
        self.counted.iter().find(|(b, h, _)| b == book && *h == hour).map_or(0., |(_, _, sum)| *sum)
    }
}

type Key = (u8, u32, Option<usize>);

#[derive(Default)]
struct Cache {
    /// The day the kept reports were made on: at midnight all of them are old.
    today: u32,
    reports: HashMap<Key, Rc<Report>>,
    days: HashMap<usize, Rc<BookDays>>,
    streak: Option<Rc<Streak>>,
    pieces: Option<Rc<[Piece]>>,
}

/// What a device is, by its id: as somebody has said, or as its name tells.
pub fn kind(device: &str, own: &str, kinds: &BTreeMap<String, Device>) -> Device {
    kinds.get(device).copied().unwrap_or_else(|| {
        let named = |names: &[&str]| names.iter().any(|name| device.starts_with(name));
        if device == own || named(&["desktop", "computer", "pc"]) {
            Device::Computer
        } else if named(&["tablet"]) {
            Device::Tablet
        } else if named(&["phone"]) {
            Device::Phone
        } else {
            Device::Android
        }
    })
}

pub struct Ledger {
    /// Every device, this one and the invented ones included.
    history: History,
    /// Reading of an example, which is no part of what the devices know.
    invented: History,
    /// What the devices counted in all, also without a date. Invented reading always has dates and is not in here.
    totals: ByBook,
    /// All reading of a book, dated or not, kept up to date.
    sums: HashMap<String, Counters>,
    /// Copies that are not on the shelf any more, and the book that each of them was a copy of: its hours are told with that one.
    copies: BTreeMap<String, String>,
    /// This computer in the history.
    own: String,
    kinds: BTreeMap<String, Device>,
    ids: Vec<String>,
    index: HashMap<String, usize>,
    /// Seconds that do not fill a tenth yet, by book.
    rest: HashMap<String, f64>,
    live: Live,
    cache: RefCell<Cache>,
}

/// Reading that was just counted, for the file on the disk.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Counted {
    pub hour: Hour,
    pub seconds: f64,
    pub words: usize,
}

impl Ledger {
    /// `invented` is reading of an example: it is shown like any other and never written into the real history.
    pub fn new(history: History, totals: ByBook, invented: History, own: &str, kinds: BTreeMap<String, Device>, live: Live) -> Self {
        let mut ledger = Self {
            history: History::new(),
            invented,
            totals: ByBook::new(),
            sums: HashMap::new(),
            copies: BTreeMap::new(),
            own: own.to_owned(),
            kinds,
            ids: Vec::new(),
            index: HashMap::new(),
            rest: HashMap::new(),
            live,
            cache: RefCell::default(),
        };
        ledger.fill(history, totals);
        ledger
    }

    fn fill(&mut self, mut history: History, totals: ByBook) {
        for (book, devices) in &self.invented {
            for (device, hours) in devices {
                history.entry(book.clone()).or_default().entry(device.clone()).or_default().extend(hours);
            }
        }
        self.sums = sums(&history, &totals, |_| true);
        (self.history, self.totals) = (history, totals);
        self.cache.take();
    }

    /// Every book with its seconds on one kind of device, dated or not, the longest first.
    pub fn read_on(&self, device: Device) -> Vec<(usize, f32)> {
        let read = sums(&self.history, &self.totals, |id| self.kind(id) == device);
        let mut books: Vec<(usize, f32)> = read.iter().filter_map(|(id, read)| Some((self.index(id)?, read.seconds as f32))).collect();
        books.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        books
    }

    /// These copies were read as well before they went from the shelf: from now on their hours are told with the book at this index.
    pub fn join(&mut self, copies: Vec<(String, usize)>) {
        if copies.is_empty() {
            return;
        }
        let (mut history, mut totals) = (std::mem::take(&mut self.history), std::mem::take(&mut self.totals));
        for (copy, book) in copies {
            pour(&mut history, &mut totals, &copy, &self.ids[book]);
            self.copies.insert(copy, self.ids[book].clone());
        }
        self.fill(history, totals);
    }

    /// Whether its hours are told with another book.
    #[cfg(test)]
    pub fn is_copy(&self, id: &str) -> bool {
        self.copies.contains_key(id)
    }

    /// The copy is a book of its own again. Its hours come back to it when the shelf is read the next time.
    pub fn part(&mut self, id: &str) {
        self.copies.remove(id);
    }

    /// Everything that all devices have read, as it lies on the disk now: this window has counted nothing that is not in it. Books keep
    /// their index. False when it was known already.
    pub fn renew(&mut self, mut history: History, mut totals: ByBook) -> bool {
        self.copies.iter().for_each(|(copy, book)| pour(&mut history, &mut totals, copy, book));
        // With invented hours among them the two histories cannot be compared, but nothing is read that the totals do not know.
        let same = self.totals == totals && (!self.invented.is_empty() || self.history == history);
        if !same {
            self.fill(history, totals);
        }
        !same
    }

    /// Gives a book its index; the books come in the order of the shelf.
    pub fn learn(&mut self, id: &str) -> usize {
        *self.index.entry(id.to_owned()).or_insert_with(|| {
            self.ids.push(id.to_owned());
            self.ids.len() - 1
        })
    }

    /// The same book under another id: it was in Dropbox and is here now.
    pub fn rename(&mut self, book: usize, id: &str) {
        if self.ids[book] == id {
            return;
        }
        self.index.remove(&self.ids[book]);
        let old = std::mem::replace(&mut self.ids[book], id.to_owned());
        if let Some(other) = self.index.insert(id.to_owned(), book) {
            self.ids[other].clone_from(&old);
        }
        for (key, _, _) in &mut self.live.stretches {
            if *key == old {
                id.clone_into(key);
            }
        }
        let moved: Vec<_> = self.live.counted.extract_if(.., |(key, _, _)| *key == old).collect();
        for (_, hour, seconds) in moved {
            self.live.add_hour(id, hour, seconds);
        }
        if let Some(rest) = self.rest.remove(&old) {
            *self.rest.entry(id.to_owned()).or_default() += rest;
        }
        // What was told with it before goes with it.
        self.copies.values_mut().filter(|known| **known == old).for_each(|known| id.clone_into(known));
        let (mut history, mut totals) = (std::mem::take(&mut self.history), std::mem::take(&mut self.totals));
        pour(&mut history, &mut totals, &old, id);
        self.fill(history, totals);
    }

    pub fn index(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    /// Books with reading that have no index yet: they are gone from the shelf, their hours are not.
    pub fn strangers(&self) -> Vec<String> {
        let read = |id: &&String| self.sums.get(*id).is_some_and(|sum| *sum != Counters::default());
        let mut ids: Vec<String> = self.sums.keys().filter(read).filter(|id| !self.index.contains_key(*id)).cloned().collect();
        ids.sort();
        ids
    }

    pub fn live(&self) -> &Live {
        &self.live
    }

    /// Whether the reading of this book belongs to an example.
    pub fn is_invented(&self, id: &str) -> bool {
        self.invented.contains_key(id)
    }

    /// Everything read of a book, on all devices, with a date or without: what every screen says about it.
    pub fn sum(&self, book: usize) -> Counters {
        self.sums.get(&self.ids[book]).copied().unwrap_or_default()
    }

    /// The last hour in which a book was read.
    pub fn last_hour(&self, id: &str) -> Option<Hour> {
        self.history.get(id)?.values().filter_map(|hours| hours.keys().next_back().copied()).max()
    }

    /// Words per minute in every book and over all of them, by the rule of Moon+: a book after ten minutes of reading, else all
    /// books, else 220.
    pub fn speeds(&self) -> (Vec<u32>, u32) {
        let mut all = Counters::default();
        self.sums.values().for_each(|sum| all.add(*sum));
        let speed =
            |own: Counters| statistics::reading_speed(own.seconds, own.words, all.seconds, all.words, false).words_per_minute.max(1) as u32;
        ((0..self.ids.len()).map(|book| speed(self.sum(book))).collect(), speed(Counters::default()))
    }

    /// Counts reading that ends now. Whole tenths of a second go to the hours and to the totals alike, so that the two always
    /// agree; the rest waits. Around a full hour the reading is shared between the two hours. Returns what to write down.
    pub fn count(&mut self, book: usize, now: Moment, seconds: f64, words: usize) -> Vec<Counted> {
        let Some(id) = self.ids.get(book).cloned() else { return Vec::new() };
        if !seconds.is_finite() || seconds < 0. {
            return Vec::new();
        }
        let rest = self.rest.entry(id.clone()).or_default();
        // More than an hour in one go is a computer that slept, not reading.
        let sum = (*rest + seconds).min(3600.);
        let whole = (sum * 10. + 1e-6).floor() / 10.;
        *rest = (sum - whole).max(0.);
        if whole == 0. && words == 0 {
            return Vec::new();
        }
        // The hour before gets what was read before the clock struck; whole tenths here too.
        let passed = f64::from(now.seconds % 3600);
        let before = history::tenths((whole - passed).max(0.)).min(whole);
        let words_before = if whole > 0. { (words as f64 * before / whole).round() as usize } else { 0 };
        let last = now.hour_before();
        let mut counted = Vec::new();
        for (at, seconds, words) in [(last, before, words_before), (now, history::tenths(whole - before), words - words_before)] {
            if seconds == 0. && words == 0 {
                continue;
            }
            history::add(&mut self.history, &id, &self.own, at.hour(), seconds, words);
            let read = Counters { seconds, words };
            self.totals.entry(id.clone()).or_default().entry(self.own.clone()).or_default().add(read);
            self.sums.entry(id.clone()).or_default().add(read);
            if seconds > 0. {
                self.live.add(&id, at, seconds);
            }
            counted.push(Counted { hour: at.hour(), seconds, words });
        }
        self.cache.take();
        counted
    }

    /// The reports kept for this day; those of yesterday are thrown away.
    fn cached<T>(&self, today: u32, look: impl FnOnce(&mut Cache) -> T) -> T {
        let mut cache = self.cache.borrow_mut();
        if cache.today != today || cache.reports.len() > KEPT {
            *cache = Cache { today, ..Cache::default() };
        }
        look(&mut cache)
    }

    pub fn report(&self, span: Span, date: u32, book: Option<usize>, today: u32) -> Rc<Report> {
        let key = (span as u8, if span == Span::All { 0 } else { date }, book);
        if let Some(kept) = self.cached(today, |cache| cache.reports.get(&key).cloned()) {
            return kept;
        }
        let made = Rc::new(self.make(span, date, book, today));
        self.cached(today, |cache| cache.reports.insert(key, made.clone()));
        made
    }

    fn make(&self, span: Span, date: u32, book: Option<usize>, today: u32) -> Report {
        let id = book.map(|book| self.ids.get(book).map_or("", String::as_str));
        let made = history::report(&self.history, &self.totals, Query { span, date, today, book: id });
        let (devices, kinds) = self.by_kind(&made.devices);
        // Every book with reading has an index: `strangers` got theirs when the shelf was opened.
        let book = |id: &String| self.index.get(id).copied().unwrap_or(0);
        let books = made.books.iter().map(|share| BookShare { book: book(&share.id), read: share.read, minutes: full_minutes(share.read) });
        let bars = made.bars.into_iter().map(|bar| {
            let mut seconds = vec![0.; devices.len()];
            bar.devices.iter().zip(&kinds).for_each(|(s, &kind)| seconds[kind] += s);
            Bar { key: bar.key, read: bar.read, minutes: full_minutes(bar.read), devices: seconds, books: bar.books }
        });
        Report {
            span,
            from: made.from,
            to: made.to,
            bars: bars.collect(),
            total: made.total,
            minutes: full_minutes(made.total),
            words_per_minute: speed(made.total),
            previous: made.previous,
            has_earlier: made.has_earlier,
            has_later: made.has_later,
            active_days: made.active_days,
            days: made.days,
            best_day: made.best_day,
            by_day: made.by_day,
            hours: made.hours,
            week_hours: made.week_hours,
            books: books.collect(),
            devices,
            undated: made.undated,
        }
    }

    fn kind(&self, device: &str) -> Device {
        kind(device, &self.own, &self.kinds)
    }

    /// Devices by kind in a fixed order, and for every device of the list the place of its kind.
    fn by_kind(&self, list: &[history::Share]) -> (Vec<DeviceShare>, Vec<usize>) {
        let mut kinds: BTreeMap<Device, Counters> = BTreeMap::new();
        list.iter().for_each(|share| kinds.entry(self.kind(&share.id)).or_default().add(share.read));
        let place = |id: &str| kinds.keys().position(|kind| *kind == self.kind(id)).unwrap_or(0);
        let places = list.iter().map(|share| place(&share.id)).collect();
        let shares = kinds.iter().map(|(&device, &read)| DeviceShare { device, read, minutes: full_minutes(read) });
        (shares.collect(), places)
    }

    pub fn streak(&self, today: u32) -> Rc<Streak> {
        self.cached(today, |cache| cache.streak.get_or_insert_with(|| Rc::new(history::streak(&self.history, today))).clone())
    }

    /// Everything that has a date, the oldest first. Whoever asks for a day, an hour, a book and a device at once adds up what he
    /// wants of it: a year has some thousand pieces.
    pub fn pieces(&self, today: u32) -> Rc<[Piece]> {
        let make = || {
            let mut pieces = Vec::new();
            for (id, devices) in &self.history {
                let Some(&book) = self.index.get(id) else { continue };
                for (device, hours) in devices {
                    let device = self.kind(device);
                    pieces.extend(hours.range(..=today * 100 + 23).map(|(&hour, &Slot(seconds, words))| Piece {
                        date: hour / 100,
                        hour: hour % 100,
                        book,
                        device,
                        read: Counters { seconds, words },
                    }));
                }
            }
            pieces.sort_by_key(|piece| (piece.date, piece.hour));
            Rc::from(pieces)
        };
        self.cached(today, |cache| cache.pieces.get_or_insert_with(make).clone())
    }

    /// Minutes a day of this reader, whatever he reads; 0 as long as nobody can know.
    pub fn pace(&self, today: u32) -> u32 {
        pace(&self.streak(today).days, today)
    }

    pub fn book_days(&self, book: usize, today: u32) -> Rc<BookDays> {
        if let Some(kept) = self.cached(today, |cache| cache.days.get(&book).cloned()) {
            return kept;
        }
        let found = history::book_days(&self.history, &self.totals, self.ids.get(book).map_or("", String::as_str), today);
        let (devices, _) = self.by_kind(&found.devices);
        let made = Rc::new(BookDays {
            minutes: full_minutes(found.total),
            words_per_minute: speed(found.total),
            pace: pace(&found.days, today),
            total: found.total,
            days: found.days,
            active_days: found.active_days,
            best_day: found.best_day,
            hours: found.hours,
            devices,
            undated: found.undated,
        });
        self.cached(today, |cache| cache.days.insert(book, made.clone()));
        made
    }

    pub fn today(&self, now: Moment, goal: u32) -> Today {
        let hours = now.date * 100..=now.date * 100 + 23;
        let mut books: BTreeMap<usize, Counters> = BTreeMap::new();
        let mut slots: Vec<Vec<(usize, Device, f64)>> = vec![Vec::new(); 24];
        for (id, devices) in &self.history {
            let Some(&book) = self.index.get(id) else { continue };
            for (device, read) in devices {
                for (hour, &Slot(seconds, words)) in read.range(hours.clone()) {
                    books.entry(book).or_default().add(Counters { seconds, words });
                    let hour = hour % 100;
                    // What this program counted itself has its own stretches, to the second.
                    let known = if *device == self.own && self.live.date == now.date { self.live.counted(id, hour) } else { 0. };
                    if seconds - known >= 30. {
                        slots[hour as usize].push((book, self.kind(device), seconds - known));
                    }
                }
            }
        }
        let mut books: Vec<(usize, Counters)> = books.into_iter().collect();
        books.sort_by(|a, b| b.1.seconds.total_cmp(&a.1.seconds));
        let mut total = Counters::default();
        books.iter().for_each(|(_, read)| total.add(*read));
        let mut sessions = placed(&slots, now);
        if self.live.date == now.date {
            sessions.extend(self.live.stretches.iter().filter_map(|(id, from, to)| {
                Some(Session { from: *from as f32 / 3600., to: *to as f32 / 3600., book: self.index(id)?, device: Device::Computer })
            }));
        }
        sessions.sort_by(|a, b| a.from.total_cmp(&b.from));
        Today {
            date: now.date,
            now: now.hours(),
            minutes: full_minutes(total),
            words: total.words,
            goal,
            sessions: joined(sessions),
            books: books.into_iter().map(|(book, read)| BookShare { book, read, minutes: full_minutes(read) }).collect(),
        }
    }
}

/// What was read of every book on these devices, counted as the reports do: every hour that has a date, and what a device has counted beyond
/// its hours.
fn sums(history: &History, totals: &ByBook, wanted: impl Fn(&str) -> bool) -> HashMap<String, Counters> {
    let mut sums: HashMap<String, Counters> = HashMap::new();
    let dated = |hours: &BTreeMap<Hour, Slot>| {
        let mut sum = Counters::default();
        hours.values().for_each(|slot| sum.add(Counters { seconds: slot.0, words: slot.1 }));
        sum
    };
    for (book, devices) in history {
        for (_, hours) in devices.iter().filter(|(device, _)| wanted(device)) {
            sums.entry(book.clone()).or_default().add(dated(hours));
        }
    }
    for (book, devices) in totals {
        for (device, all) in devices.iter().filter(|(device, _)| wanted(device)) {
            let known = history.get(book).and_then(|devices| devices.get(device)).map(dated).unwrap_or_default();
            let seconds = Some(all.seconds - known.seconds).filter(|rest| *rest >= ROUNDING).unwrap_or(0.);
            sums.entry(book.clone()).or_default().add(Counters { seconds, words: all.words.saturating_sub(known.words) });
        }
    }
    sums
}

/// Puts the hours of one id to those of another one.
fn pour(history: &mut History, totals: &mut ByBook, from: &str, to: &str) {
    for (device, hours) in history.remove(from).unwrap_or_default() {
        let known = history.entry(to.to_owned()).or_default().entry(device).or_default();
        for (hour, Slot(seconds, words)) in hours {
            let slot = known.entry(hour).or_default();
            (slot.0, slot.1) = (history::tenths(slot.0 + seconds), slot.1 + words);
        }
    }
    for (device, read) in totals.remove(from).unwrap_or_default() {
        totals.entry(to.to_owned()).or_default().entry(device).or_default().add(read);
    }
}

/// Minutes a day of the last two weeks, or since the first day when that is later; 0 as long as nobody can know: somebody has only looked
/// into a book, or reads a few lines now and then. Hours without a date are not asked, they may be years old. And a day that has just
/// begun makes nobody slower: today counts as soon as it is as good as the days before it.
fn pace(days: &[Day], today: u32) -> u32 {
    let is_read = |day: &&Day| day.read.seconds >= 59.95;
    let number = |day: &Day| history::day_number(day.date);
    let Some((today, first)) = history::day_number(today).zip(days.iter().find(is_read).and_then(number)) else { return 0 };
    let within = |from: i32, to: i32| days.iter().filter(move |day| number(day).is_some_and(|day| (from..=to).contains(&day)));
    let last = || within(today - PACE_DAYS, today);
    if last().map(|day| day.read.seconds).sum::<f64>() < PACE_SECONDS && last().filter(is_read).count() < PACE_ACTIVE {
        return 0;
    }
    let mean = |to: i32| {
        let from = first.max(to - PACE_DAYS + 1);
        within(from, to).map(|day| day.read.seconds).sum::<f64>() / 60. / f64::from((to - from + 1).max(1))
    };
    let minutes = mean(today).max(mean(today - 1));
    if minutes >= PACE_LEAST { minutes.round() as u32 } else { 0 }
}

/// Finds a place in the day for reading of which only the hour is known: it leans on the reading of the hours around it, and
/// what stands alone gets a minute that is always the same.
fn placed(slots: &[Vec<(usize, Device, f64)>], now: Moment) -> Vec<Session> {
    let mut sessions: Vec<Session> = Vec::new();
    for (hour, slot) in slots.iter().enumerate() {
        if slot.is_empty() {
            continue;
        }
        let passed = if hour as u32 == now.seconds / 3600 { f64::from(now.seconds % 3600) } else { 3600. };
        let total: f64 = slot.iter().map(|item| item.2).sum::<f64>().min(passed);
        let busy = |hour: Option<usize>| hour.and_then(|hour| slots.get(hour)).is_some_and(|slot| !slot.is_empty());
        let free = passed - total;
        let start = if busy(hour.checked_sub(1)) {
            0.
        } else if busy(Some(hour + 1)) {
            free
        } else {
            let seed = (now.date as usize * 31 + hour * 7) * 2_654_435_761 % 1000;
            (free * seed as f64 / 1000. / 60.).floor() * 60.
        };
        // The book that goes on over the hour stands next to its other half.
        let mut order: Vec<&(usize, Device, f64)> = slot.iter().collect();
        let before = sessions.last().map(|session| session.book);
        let after = |book: usize| slots.get(hour + 1).is_some_and(|next| next.iter().any(|item| item.0 == book));
        order.sort_by_key(|item| (Some(item.0) != before, after(item.0)));
        let mut at = hour as f64 * 3600. + start;
        for (book, device, seconds) in order {
            let to = (at + seconds).min((hour as f64) * 3600. + passed);
            if to - at >= 30. {
                sessions.push(Session { from: (at / 3600.) as f32, to: (to / 3600.) as f32, book: *book, device: *device });
            }
            at = to;
        }
    }
    sessions
}

/// Stretches of one book that touch each other are one.
fn joined(sessions: Vec<Session>) -> Vec<Session> {
    let mut list: Vec<Session> = Vec::with_capacity(sessions.len());
    for session in sessions {
        match list.last_mut() {
            Some(last) if last.book == session.book && last.device == session.device && session.from - last.to < 1. / 60. => {
                last.to = last.to.max(session.to)
            }
            _ => list.push(session),
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Period;

    const TODAY: u32 = 20261222; // a Tuesday

    fn at(date: u32, hour: u32, minute: u32, second: u32) -> Moment {
        Moment { date, seconds: hour * 3600 + minute * 60 + second }
    }

    fn slots(list: &[(&str, &str, Hour, f64, usize)]) -> History {
        let mut history = History::new();
        for (book, device, hour, seconds, words) in list {
            history.entry((*book).into()).or_default().entry((*device).into()).or_default().insert(*hour, Slot(*seconds, *words));
        }
        history
    }

    fn ledger(invented: History) -> Ledger {
        let mut ledger = Ledger::new(History::new(), ByBook::new(), invented, "desktop-1", BTreeMap::new(), Live::default());
        for id in ["a", "b", "c"] {
            ledger.learn(id);
        }
        ledger
    }

    /// Two years of four books on four devices, among them two phones, with uneven tenths of seconds.
    fn years() -> Ledger {
        let mut list = Vec::new();
        let last = history::day_number(TODAY).unwrap();
        for back in 0..730_u32 {
            let date = history::date_of(last - back as i32);
            for (i, (hour, device)) in
                [(7, "phone-1"), (13, "phone-2"), (20, "tablet-1"), (21, "desktop-1"), (22, "tablet-1")].into_iter().enumerate()
            {
                let roll = (back * 7919 + i as u32 * 104_729) % 101;
                if roll > 40 {
                    list.push((
                        ["a", "b", "c", "d"][(back / 90) as usize % 4],
                        device,
                        date * 100 + hour,
                        f64::from(roll * 377) / 10.,
                        roll as usize * 11,
                    ));
                }
            }
        }
        let mut ledger = ledger(slots(&list));
        for id in ledger.strangers() {
            ledger.learn(&id);
        }
        ledger
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 0.01, "{a} is not {b}");
    }

    #[test]
    fn sums_agree_everywhere() {
        let ledger = years();
        assert_eq!(ledger.index("d"), Some(3));
        for span in [Span::Day, Span::Week, Span::Month, Span::Year, Span::All] {
            for book in [None, Some(1)] {
                let r = ledger.report(span, 20261120, book, TODAY);
                assert!(r.total.seconds > 0. || book.is_some(), "{span:?}");
                let bars: f64 = r.bars.iter().map(|bar| bar.read.seconds).sum();
                close(bars, r.total.seconds);
                close(r.books.iter().map(|b| b.read.seconds).sum(), r.total.seconds);
                close(r.devices.iter().map(|d| d.read.seconds).sum(), r.total.seconds);
                close(r.by_day.iter().map(|d| d.read.seconds).sum(), r.total.seconds);
                close(r.hours.iter().sum(), r.total.seconds);
                close(r.week_hours.iter().sum(), r.total.seconds);
                let words = r.total.words;
                assert_eq!(r.bars.iter().map(|bar| bar.read.words).sum::<usize>(), words);
                assert_eq!(r.books.iter().map(|b| b.read.words).sum::<usize>(), words);
                assert_eq!(r.devices.iter().map(|d| d.read.words).sum::<usize>(), words);
                for bar in &r.bars {
                    close(bar.devices.iter().sum(), bar.read.seconds);
                    close(bar.books.iter().map(|b| b.seconds).sum(), bar.read.seconds);
                    assert_eq!((bar.devices.len(), bar.books.len()), (r.devices.len(), r.books.len()));
                }
                assert_eq!(r.minutes, (r.total.seconds / 60. + 1e-6) as u32);
                // A bar says the same as the period inside of it.
                let inside = |bar: &Bar| Period::new(span, 20261120).inside(bar.key).filter(|inside| inside.date <= TODAY);
                for (bar, inside) in r.bars.iter().filter_map(|bar| Some((bar, inside(bar)?))) {
                    assert_eq!(bar.minutes, ledger.report(inside.span, inside.date, book, TODAY).minutes);
                }
                assert_eq!(r.days as usize, r.by_day.len());
                if let Some(book) = book {
                    assert!(r.books.iter().all(|b| b.book == book));
                }
            }
        }
        // Two phones are one kind, and the kinds always come in the same order.
        let year = ledger.report(Span::Year, TODAY, None, TODAY);
        assert_eq!(year.devices.iter().map(|d| d.device).collect::<Vec<_>>(), [Device::Phone, Device::Tablet, Device::Computer]);
        // Month by month it is the year; the days of a book are its part of the whole.
        let months: f64 = (1..=12).map(|month| ledger.report(Span::Month, 20260001 + month * 100, None, TODAY).total.seconds).sum();
        close(months, year.total.seconds);
        let all = ledger.report(Span::All, 0, None, TODAY);
        for share in &all.books {
            let days = ledger.book_days(share.book, TODAY);
            close(days.total.seconds, share.read.seconds);
            assert_eq!(days.minutes, share.minutes);
            close(days.days.iter().map(|day| day.read.seconds).sum(), share.read.seconds);
            close(ledger.sum(share.book).seconds, days.total.seconds);
            assert_eq!(ledger.sum(share.book).words, days.total.words);
        }
    }

    #[test]
    fn only_full_minutes_count() {
        let minutes = |seconds| full_minutes(Counters { seconds, words: 0 });
        assert_eq!([minutes(0.), minutes(59.9), minutes(60.), minutes(119.)], [0, 0, 1, 1]);
        assert_eq!(minutes([0.1; 600].iter().sum()), 1);
    }

    #[test]
    fn what_is_read_now_is_in_every_report_at_once() {
        let mut ledger = ledger(slots(&[("a", "tablet-1", 2026122120, 1200., 4000)]));
        let evening = at(TODAY, 20, 30, 0);
        // Asked before, so that the reports are kept and have to be forgotten.
        let before = [Span::Day, Span::Week, Span::Month, Span::Year, Span::All].map(|span| ledger.report(span, TODAY, None, TODAY).total);
        assert_eq!((ledger.streak(TODAY).current, ledger.streak(TODAY).today.seconds), (1, 0.));
        assert!(Rc::ptr_eq(&ledger.report(Span::Year, TODAY, None, TODAY), &ledger.report(Span::Year, TODAY, None, TODAY)));

        assert_eq!(ledger.count(1, evening, 90., 300), [Counted { hour: 2026122220, seconds: 90., words: 300 }]);
        for (span, before) in [Span::Day, Span::Week, Span::Month, Span::Year, Span::All].into_iter().zip(before) {
            let now = ledger.report(span, TODAY, None, TODAY);
            close(now.total.seconds, before.seconds + 90.);
            assert_eq!(now.total.words, before.words + 300);
        }
        let month = ledger.report(Span::Month, TODAY, Some(1), TODAY);
        assert_eq!((month.bars[21].read.seconds, month.minutes, month.active_days, month.devices[0].device), (90., 1, 1, Device::Computer));
        let today = ledger.today(evening, 60);
        assert_eq!((today.minutes, today.words, today.books[0].book, today.books[0].minutes, today.goal), (1, 300, 1, 1, 60));
        assert_eq!((ledger.streak(TODAY).current, ledger.streak(TODAY).today.words), (2, 300));
        assert_eq!(ledger.book_days(1, TODAY).total, Counters { seconds: 90., words: 300 });
        assert_eq!(ledger.sum(1), Counters { seconds: 90., words: 300 });
        assert_eq!(ledger.count(99, evening, 90., 300), []);
    }

    #[test]
    fn the_pieces_add_up_to_every_report() {
        let ledger = years();
        let pieces = ledger.pieces(TODAY);
        assert!(pieces.windows(2).all(|pair| (pair[0].date, pair[0].hour) <= (pair[1].date, pair[1].hour)));
        let sum = |of: &dyn Fn(&Piece) -> bool| pieces.iter().filter(|piece| of(piece)).map(|piece| piece.read.seconds).sum::<f64>();
        close(sum(&|_| true), ledger.report(Span::All, 0, None, TODAY).total.seconds);
        let month = ledger.report(Span::Month, 20261120, None, TODAY);
        for bar in &month.bars {
            close(sum(&|piece| piece.date == bar.key), bar.read.seconds);
        }
        let own = ledger.report(Span::Month, 20261120, Some(1), TODAY);
        close(sum(&|piece| piece.date / 100 == 202611 && piece.book == 1), own.total.seconds);
        for device in &month.devices {
            close(sum(&|piece| piece.date / 100 == 202611 && piece.device == device.device), device.read.seconds);
        }
        close(sum(&|piece| piece.date / 100 == 202611 && piece.hour == 21), month.hours[21]);
        // Nothing from tomorrow, and the same list again while nothing is read.
        assert!(pieces.iter().all(|piece| piece.date <= TODAY));
        assert!(Rc::ptr_eq(&pieces, &ledger.pieces(TODAY)));
    }

    #[test]
    fn a_book_has_its_own_speed_after_ten_minutes() {
        let mut ledger = ledger(slots(&[("a", "tablet-1", 2026122120, 1200., 4000), ("b", "tablet-1", 2026122121, 590., 5000)]));
        // 9000 words in 1790 seconds are 301 a minute; the second book was read too short to know.
        assert_eq!(ledger.speeds(), (vec![200, 301, 301], 301));
        ledger.count(1, at(TODAY, 20, 0, 30), 20., 100);
        assert_eq!(ledger.speeds(), (vec![200, 501, 301], 301));
    }

    #[test]
    fn small_pieces_of_time_are_not_lost() {
        let mut ledger = ledger(History::new());
        let now = at(TODAY, 20, 30, 0);
        for _ in 0..1000 {
            ledger.count(0, now, 1. / 60., 0);
        }
        close(ledger.today(now, 60).books[0].read.seconds, 16.6);
        // Words wait for nothing, nonsense is not counted.
        assert_eq!(ledger.count(0, now, 0., 7).len(), 1);
        assert!(ledger.count(0, now, f64::NAN, 7).is_empty() && ledger.count(0, now, -5., 7).is_empty());
        assert_eq!(ledger.today(now, 60).words, 7);
        // A computer that slept did not read the whole night.
        ledger.count(1, at(TODAY, 21, 0, 0), 30_000., 0);
        assert_eq!(ledger.sum(1).seconds, 3600.);
    }

    #[test]
    fn reading_over_a_full_hour_belongs_to_both() {
        let mut ledger = ledger(History::new());
        // A page of two minutes, turned half a minute after nine; another one over midnight.
        let counted = ledger.count(0, at(TODAY, 21, 0, 30), 120., 400);
        assert_eq!(
            counted,
            [Counted { hour: 2026122220, seconds: 90., words: 300 }, Counted { hour: 2026122221, seconds: 30., words: 100 }]
        );
        let sessions = ledger.today(at(TODAY, 21, 0, 30), 60).sessions;
        assert_eq!(sessions.len(), 1);
        assert!((sessions[0].from - (20. + 58.5 / 60.)).abs() < 0.001 && (sessions[0].to - (21. + 0.5 / 60.)).abs() < 0.001);
        ledger.count(1, at(20261223, 0, 1, 0), 180., 90);
        assert_eq!(ledger.report(Span::Day, TODAY, Some(1), 20261223).total, Counters { seconds: 120., words: 60 });
        let night = ledger.today(at(20261223, 0, 1, 0), 60);
        assert_eq!((night.date, night.minutes, night.sessions.len(), night.sessions[0].book), (20261223, 1, 1, 1));
        // The new day begins the row anew only when the old one had no reading.
        assert_eq!(ledger.streak(20261223).current, 2);
        // The last night of the year.
        ledger.count(0, at(20270101, 0, 0, 30), 60., 0);
        assert_eq!(ledger.report(Span::Year, 20261231, Some(0), 20270101).bars[11].read.seconds, 150.);
        assert_eq!(ledger.report(Span::Year, 20270101, Some(0), 20270101).total.seconds, 30.);
    }

    #[test]
    fn sessions_stand_in_the_day_as_they_were_read() {
        let invented = slots(&[
            ("a", "phone-1", 2026122208, 840., 2000),
            ("a", "tablet-1", 2026122219, 1500., 5000),
            ("b", "tablet-1", 2026122220, 600., 2000),
            ("a", "tablet-1", 2026122220, 600., 2000),
            ("a", "tablet-1", 2026122120, 600., 2000),
        ]);
        let mut ledger = ledger(invented);
        let now = at(TODAY, 20, 45, 0);
        let day = ledger.today(now, 60);
        assert_eq!((day.minutes, day.now, day.books.len()), (59, 20.75, 2));
        let all = day.sessions.clone();
        assert_eq!(
            all.iter().map(|s| (s.book, s.device)).collect::<Vec<_>>(),
            [(0, Device::Phone), (0, Device::Tablet), (1, Device::Tablet)]
        );
        // The morning stands alone somewhere between eight and nine, always at the same minute.
        assert!(all[0].from >= 8. && all[0].to <= 9. && (all[0].to - all[0].from - 14. / 60.).abs() < 0.001);
        assert_eq!(day, ledger.today(now, 60));
        // The evening goes on over eight o'clock in the same book, then in the other.
        assert!((all[1].from - (20. - 25. / 60.)).abs() < 0.001 && (all[1].to - (20. + 10. / 60.)).abs() < 0.001);
        assert!((all[2].from - all[1].to).abs() < 0.001 && (all[2].to - (20. + 20. / 60.)).abs() < 0.001);
        // What is counted here is known to the second, and a short pause does not break it.
        ledger.count(0, now, 60., 200);
        ledger.count(0, at(TODAY, 20, 48, 0), 60., 200);
        ledger.count(0, at(TODAY, 20, 58, 0), 60., 200);
        let live: Vec<_> = ledger.today(at(TODAY, 20, 58, 0), 60).sessions.into_iter().filter(|s| s.device == Device::Computer).collect();
        assert_eq!(live.len(), 2);
        assert!((live[0].from - (20. + 44. / 60.)).abs() < 0.001 && (live[0].to - (20. + 48. / 60.)).abs() < 0.001);
        // Every minute lies in some session.
        let sum: f32 = all.iter().map(|s| (s.to - s.from) * 60.).sum();
        assert!((sum - 59.).abs() < 0.1);
    }

    #[test]
    fn nothing_read_is_an_empty_page_and_no_error() {
        let empty = Ledger::new(History::new(), ByBook::new(), History::new(), "desktop-1", BTreeMap::new(), Live::default());
        let now = at(TODAY, 0, 0, 0);
        for span in [Span::Day, Span::Week, Span::Month, Span::Year, Span::All] {
            let report = empty.report(span, TODAY, None, TODAY);
            assert_eq!((report.minutes, report.words_per_minute, report.books.len(), report.devices.len()), (0, 0, 0, 0));
            assert!(!report.bars.is_empty() && report.best_day.is_none());
        }
        assert_eq!((empty.today(now, 60).minutes, empty.today(now, 60).sessions.len(), empty.streak(TODAY).current), (0, 0, 0));
        assert_eq!(empty.speeds(), (vec![], 220));
        let days = empty.book_days(5, TODAY);
        assert_eq!((days.minutes, days.pace, days.days.len(), empty.pace(TODAY)), (0, 0, 0, 0));
        assert_eq!(empty.report(Span::Month, TODAY, Some(7), TODAY).minutes, 0);
    }

    #[test]
    fn a_pace_comes_from_the_days_that_are_known() {
        // Fifty minutes in four days, and nothing yet on the fifth: it is not over.
        let mut ledger = ledger(slots(&[("a", "pc", 2026121810, 1200., 4000), ("a", "tablet-1", 2026122011, 1800., 6000)]));
        let days = ledger.book_days(0, TODAY);
        assert_eq!((days.pace, days.active_days, days.words_per_minute), (13, 2, 200));
        assert_eq!(days.days.iter().map(|day| day.date).collect::<Vec<_>>(), [20261218, 20261219, 20261220]);
        assert_eq!(days.devices.iter().map(|d| (d.device, d.minutes)).collect::<Vec<_>>(), [(Device::Tablet, 30), (Device::Computer, 20)]);
        ledger.count(0, at(TODAY, 12, 0, 0), 3000., 0);
        assert_eq!((ledger.book_days(0, TODAY).pace, ledger.pace(TODAY)), (20, 20));
        // Two weeks without a page: no pace, and nobody is told about a year far away.
        assert_eq!(ledger.book_days(0, 20270108).pace, 0);
    }

    #[test]
    fn who_has_only_looked_into_a_book_has_no_pace() {
        let of = |days: &[(u32, f64)]| {
            let days: Vec<Day> =
                days.iter().map(|&(date, minutes)| Day { date, read: Counters { seconds: minutes * 60., words: 1 } }).collect();
            pace(&days, TODAY)
        };
        assert_eq!((of(&[]), of(&[(TODAY, 0.2)]), of(&[(TODAY, 29.)])), (0, 0, 0));
        // Half an hour is a beginning, and it is as much on the next morning.
        assert_eq!((of(&[(TODAY, 40.)]), of(&[(20261221, 40.)]), of(&[(20261221, 40.), (TODAY, 10.)])), (40, 40, 40));
        assert_eq!(of(&[(20261221, 40.), (TODAY, 60.)]), 50);
        // Three short days are a habit, unless it is a minute a day.
        assert_eq!((of(&[(20261220, 7.), (20261221, 8.), (TODAY, 9.)]), of(&[(20261220, 1.), (20261221, 1.), (TODAY, 1.)])), (8, 0));
        // A look before the first evening does not make it longer.
        assert_eq!(of(&[(20261215, 0.3), (20261221, 40.)]), 40);
    }

    #[test]
    fn a_copy_that_is_gone_is_told_with_its_book() {
        let mut history =
            slots(&[("a", "pc", 2026122020, 600., 1000), ("old", "pc", 2026122020, 300., 500), ("old", "tablet-1", 2026121910, 60., 90)]);
        let mut totals = ByBook::new();
        for (book, device, seconds, words) in
            [("a", "pc", 900., 1500), ("old", "pc", 1200., 2000), ("old", "tablet-1", 60., 90), ("c", "pc", 4., 9)]
        {
            totals.entry(book.into()).or_default().insert(device.into(), Counters { seconds, words });
        }
        let mut ledger = Ledger::new(history.clone(), totals.clone(), History::new(), "pc", BTreeMap::new(), Live::default());
        ["a", "b"].iter().for_each(|id| _ = ledger.learn(id));
        assert_eq!(ledger.strangers(), ["c", "old"]);
        ledger.join(vec![("old".into(), 0)]);
        assert_eq!(
            (ledger.strangers(), ledger.is_copy("old"), ledger.sum(0)),
            (vec!["c".to_owned()], true, Counters { seconds: 2160., words: 3590 })
        );
        let all = ledger.report(Span::All, 0, None, TODAY);
        assert_eq!((all.books.iter().find(|share| share.book == 0).unwrap().minutes, ledger.book_days(0, TODAY).minutes), (36, 36));
        assert_eq!((ledger.read_on(Device::Computer), ledger.read_on(Device::Tablet)), (vec![(0, 2100.)], vec![(0, 60.)]));
        // The same from the disk is no news, and more of the copy is.
        assert!(!ledger.renew(history.clone(), totals.clone()));
        history.get_mut("old").unwrap().get_mut("tablet-1").unwrap().insert(2026122208, Slot(120., 200));
        totals.get_mut("old").unwrap().insert("tablet-1".into(), Counters { seconds: 180., words: 290 });
        assert!(ledger.renew(history.clone(), totals.clone()));
        assert_eq!(ledger.sum(0).seconds, 2280.);
        // The book gets another id, and its copy goes with it.
        ledger.rename(0, "new");
        assert_eq!((ledger.sum(0).seconds, ledger.index("new")), (2280., Some(0)));
        // The copy is back on the shelf: the disk gives it its hours again.
        ledger.part("old");
        history.insert("new".into(), history["a"].clone());
        assert!(ledger.renew(history, totals));
        assert_eq!(ledger.strangers(), ["a", "c", "old"]);
    }

    #[test]
    fn nobody_says_phone_to_a_tablet() {
        let kinds = BTreeMap::from([("android-2".to_owned(), Device::Tablet)]);
        let of = |device: &str| kind(device, "desktop-1", &kinds);
        assert_eq!(
            ["desktop-1", "desktop-2", "phone-1", "tablet-1"].map(of),
            [Device::Computer, Device::Computer, Device::Phone, Device::Tablet]
        );
        assert_eq!((of("android-1"), of("android-2")), (Device::Android, Device::Tablet));
    }

    /// `cargo test --release -- --ignored --nocapture a_year_is_reported`
    #[test]
    #[ignore = "measures time; run it in release"]
    fn a_year_is_reported_within_a_few_milliseconds() {
        for span in [Span::Day, Span::Week, Span::Month, Span::Year, Span::All] {
            let ledger = years();
            let start = std::time::Instant::now();
            let report = ledger.report(span, TODAY, None, TODAY);
            println!("{span:?}: {:?}, {} bars, {} books", start.elapsed(), report.bars.len(), report.books.len());
        }
        let ledger = years();
        let start = std::time::Instant::now();
        ledger.streak(TODAY);
        println!("streak: {:?}", start.elapsed());
        let start = std::time::Instant::now();
        ledger.today(at(TODAY, 21, 0, 0), 60);
        println!("today: {:?}", start.elapsed());
    }
}
