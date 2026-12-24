//! Hours of reading: when a book was read, not only how long. The history is
//! kept by every device in full and exchanged through the progress snapshot;
//! the reports of the statistics screens are computed from it here, so every
//! app shows the same numbers.
//!
//! All dates are local dates of the reader as numbers (20261222), months are
//! 202612, weeks start on Monday.
use crate::statistics::{ByBook, Counters};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;

/// Local calendar hour as the reader's clock showed it: yyyymmddhh, 2026122220.
/// Local, not UTC: "what I read on Monday evening" must not move when the
/// reader travels.
pub type Hour = u32;

/// Seconds and words read within one hour; serialised compactly as
/// `[seconds, words]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Slot(pub f64, pub usize);

/// Book id -> device id -> hour -> slot. Grow-only per (book, device, hour):
/// two reports of the same device are combined by maximum, different devices
/// are added up. So any order of exchanges, repeats and long offline periods
/// give the same result.
pub type History = BTreeMap<String, BTreeMap<String, BTreeMap<Hour, Slot>>>;

/// The month in which hours began to be counted.
const FIRST_HOUR: Hour = 2026120100;
/// Less reading than this does not make a day of reading.
const ACTIVE_SECONDS: f64 = 60.;
/// Differences between totals and hours below this are rounding, not reading.
const ROUNDING_SECONDS: f64 = 0.5;
/// Weeks of the calendar heat map, the current one included.
const STREAK_WEEKS: i32 = 53;
/// Days whose average pace the forecast of the last page is based on.
const PACE_DAYS: i32 = 14;

// ---------------------------------------------------------------- calendar

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
fn days_from_civil(year: i32, month: i32, day: i32) -> i32 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Year, month and day of a number of days since 1970-01-01.
fn civil(days: i32) -> (i32, i32, i32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    (year_of_era + era * 400 + i32::from(month <= 2), month, day)
}

fn month_length(year: i32, month: i32) -> i32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}

/// Day number of a date such as 20261222; None when there is no such day. Years
/// before 2000 are what a clock shows after a reset, not when a book was read.
pub fn day_number(date: u32) -> Option<i32> {
    let (year, month, day) = ((date / 10_000) as i32, (date / 100 % 100) as i32, (date % 100) as i32);
    let real = (2000..=4000).contains(&year)
        && (1..=12).contains(&month)
        && (1..=month_length(year, month)).contains(&day);
    real.then(|| days_from_civil(year, month, day))
}

/// The date of a day number, 20261222.
pub fn date_of(day: i32) -> u32 {
    let (year, month, day) = civil(day);
    (year * 10_000 + month * 100 + day) as u32
}

/// 0 for Monday .. 6 for Sunday.
pub(crate) fn weekday(day: i32) -> i32 {
    // 1970-01-01 was a Thursday.
    (day + 3).rem_euclid(7)
}

/// Whether hours can have been read then: a real date with a real hour, and not
/// before any version of the app counted them. Such an hour comes from a clock
/// that was reset, and would move the first counted day years into the past, on
/// every device and for good.
pub fn is_hour(hour: Hour) -> bool {
    hour >= FIRST_HOUR && hour % 100 < 24 && day_number(hour / 100).is_some()
}

/// The hour of a moment given in seconds since the Unix epoch of the local
/// clock (UTC plus the offset of the time zone).
pub fn hour_at(local_seconds: i64) -> Hour {
    let day = local_seconds.div_euclid(86_400) as i32;
    date_of(day) * 100 + (local_seconds.rem_euclid(86_400) / 3_600) as u32
}

// -------------------------------------------------------------------- data

/// Seconds rounded to a tenth, the precision of the history.
pub fn tenths(seconds: f64) -> f64 {
    (seconds * 10.).round() / 10.
}

/// Adds reading of one device. An hour that is not a real one is ignored: the
/// totals still count this reading, it only has no date.
pub fn add(history: &mut History, book: &str, device: &str, hour: Hour, seconds: f64, words: usize) {
    if !is_hour(hour) || !seconds.is_finite() || seconds < 0. || (tenths(seconds) == 0. && words == 0) {
        return;
    }
    let slot = history
        .entry(book.to_owned())
        .or_default()
        .entry(device.to_owned())
        .or_default()
        .entry(hour)
        .or_default();
    slot.0 = tenths(slot.0 + seconds);
    slot.1 = slot.1.saturating_add(words);
}

/// Takes over the hours another device knows of, its own and those of others.
pub fn merge(history: &mut History, other: History) {
    for (book, devices) in other {
        let known = history.entry(book).or_default();
        for (device, hours) in devices {
            let known = known.entry(device).or_default();
            for (hour, slot) in hours {
                if is_hour(hour) {
                    let mine = known.entry(hour).or_default();
                    mine.0 = mine.0.max(slot.0);
                    mine.1 = mine.1.max(slot.1);
                }
            }
        }
    }
}

/// Whether every number of seconds can be added up.
pub fn valid(history: &History) -> bool {
    history
        .values()
        .flat_map(BTreeMap::values)
        .flat_map(BTreeMap::values)
        .all(|slot| slot.0.is_finite() && slot.0 >= 0.)
}

/// Reads a history and leaves out keys that are not real hours: one damaged
/// key must not make the whole progress file unreadable.
pub fn lenient<'de, D: Deserializer<'de>>(source: D) -> Result<History, D::Error> {
    type Raw = BTreeMap<String, BTreeMap<String, BTreeMap<String, Slot>>>;
    let real = |(key, slot): (String, Slot)| {
        let hour = key.parse::<Hour>().ok().filter(|hour| is_hour(*hour))?;
        Some((hour, slot))
    };
    Ok(Raw::deserialize(source)?
        .into_iter()
        .map(|(book, devices)| {
            let devices = devices
                .into_iter()
                .map(|(device, hours)| (device, hours.into_iter().filter_map(real).collect()))
                .collect();
            (book, devices)
        })
        .collect())
}

/// One hour of one book on one device, as the reports walk through them.
struct Reading<'a> {
    book: &'a str,
    device: &'a str,
    day: i32,
    /// Hour of the day.
    hour: usize,
    read: Counters,
}

/// Reading between two days, both included, of one book or of all.
fn readings<'a>(
    history: &'a History,
    book: Option<&'a str>,
    from: i32,
    to: i32,
) -> impl Iterator<Item = Reading<'a>> {
    // An empty period (a future one) has no range to ask the map for.
    let range = (from <= to).then(|| date_of(from) * 100..=date_of(to) * 100 + 23);
    range.into_iter().flat_map(move |range| {
        history
            .iter()
            .filter(move |(id, _)| book.is_none_or(|wanted| wanted == id.as_str()))
            .flat_map(|(id, devices)| devices.iter().map(move |(device, hours)| (id, device, hours)))
            .flat_map(move |(id, device, hours)| {
                hours.range(range.clone()).filter_map(move |(&hour, &Slot(seconds, words))| {
                    Some(Reading {
                        book: id,
                        device,
                        day: day_number(hour / 100)?,
                        hour: (hour % 100 < 24).then_some((hour % 100) as usize)?,
                        read: Counters { seconds, words },
                    })
                })
            })
    })
    .filter(|reading| reading.read != Counters::default())
}

/// The earliest day the history can hold.
fn beginning() -> i32 {
    days_from_civil(2000, 1, 1)
}

fn first_day(history: &History, book: Option<&str>, today: i32) -> Option<i32> {
    readings(history, book, beginning(), today).map(|r| r.day).min()
}

fn sum(history: &History, book: Option<&str>, from: i32, to: i32) -> Counters {
    let mut total = Counters::default();
    for reading in readings(history, book, from, to) {
        total.add(reading.read);
    }
    total
}

/// Reading of all books by day, dense, from one day to another.
fn by_day(history: &History, from: i32, to: i32) -> Vec<Counters> {
    let mut days = vec![Counters::default(); (to - from + 1).max(0) as usize];
    for reading in readings(history, None, from, to) {
        days[(reading.day - from) as usize].add(reading.read);
    }
    days
}

/// What each device counted without a date, by book: reading from before the
/// history was kept, and hours dated after today by a wrong clock.
fn undated<'a>(history: &History, totals: &'a ByBook, book: Option<&str>, today: i32) -> Vec<(&'a str, &'a str, Counters)> {
    let last = date_of(today) * 100 + 23;
    let mut rest = Vec::new();
    for (id, devices) in totals.iter().filter(|(id, _)| book.is_none_or(|wanted| wanted == id.as_str())) {
        for (device, total) in devices {
            let mut dated = Counters::default();
            if let Some(hours) = history.get(id).and_then(|devices| devices.get(device)) {
                for (_, slot) in hours.range(..=last).filter(|(hour, _)| is_hour(**hour)) {
                    dated.add(Counters { seconds: slot.0, words: slot.1 });
                }
            }
            let seconds = total.seconds - dated.seconds;
            let left = Counters {
                seconds: if seconds < ROUNDING_SECONDS { 0. } else { seconds },
                words: total.words.saturating_sub(dated.words),
            };
            if left != Counters::default() {
                rest.push((id.as_str(), device.as_str(), left));
            }
        }
    }
    rest
}

// ----------------------------------------------------------------- reports

/// Reading of one day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Day {
    pub date: u32,
    pub read: Counters,
}

/// Reading of one book or one device.
#[derive(Clone, Debug, PartialEq)]
pub struct Share {
    pub id: String,
    pub read: Counters,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    Day,
    Week,
    Month,
    Year,
    All,
}

/// Which period a report is about.
#[derive(Clone, Copy, Debug)]
pub struct Query<'a> {
    pub span: Span,
    /// Any day inside the period; ignored for `All`.
    pub date: u32,
    pub today: u32,
    /// Only this book, or everything.
    pub book: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    /// Day: hour 0..=23. Week, Month: yyyymmdd. Year, All: yyyymm.
    pub key: u32,
    pub read: Counters,
    /// Seconds by device, in the order of `Report::devices`.
    pub devices: Vec<f64>,
    /// Reading by book, in the order of `Report::books`; zeros for a book that
    /// was not read then.
    pub books: Vec<Counters>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// First and last day of the period (All: first day with reading .. today).
    pub from: u32,
    pub to: u32,
    /// Complete and dense, also where nothing was read.
    pub bars: Vec<Bar>,
    /// Every day from `from` to the last one that has passed, today included,
    /// also those without reading.
    pub by_day: Vec<Day>,
    pub total: Counters,
    /// The period before; for a period still going on, only its same part.
    pub previous: Counters,
    /// Something was read before the period.
    pub has_earlier: bool,
    /// The period is over, so there is a later one to go to.
    pub has_later: bool,
    /// Days with at least a minute of reading.
    pub active_days: u32,
    /// Days of the period that have passed, today included.
    pub days: u32,
    pub best_day: Option<Day>,
    /// Seconds by hour of the day, and by weekday and hour (Monday first).
    pub hours: Vec<f64>,
    pub week_hours: Vec<f64>,
    /// The most read first.
    pub books: Vec<Share>,
    pub devices: Vec<Share>,
    /// Counted before reading had dates; only for `All`, part of `total`.
    pub undated: Counters,
}

/// Words per minute as measured, 0 when less than a minute was read.
pub fn words_per_minute(read: Counters) -> i32 {
    if active(read) {
        (read.words as f64 / (read.seconds / 60.)) as i32
    } else {
        0
    }
}

fn active(read: Counters) -> bool {
    // Tenths of a second do not add up to a minute exactly.
    read.seconds + 1e-6 >= ACTIVE_SECONDS
}

/// The most read first.
fn ranked(shares: BTreeMap<&str, Counters>) -> Vec<Share> {
    let mut list: Vec<Share> = shares
        .into_iter()
        .map(|(id, read)| Share { id: id.to_owned(), read })
        .collect();
    list.sort_by(|a, b| {
        b.read.seconds.total_cmp(&a.read.seconds).then(b.read.words.cmp(&a.read.words))
    });
    list
}

/// Where each book or device stands in its list.
fn places(shares: &[Share]) -> BTreeMap<&str, usize> {
    shares.iter().enumerate().map(|(place, share)| (share.id.as_str(), place)).collect()
}

/// The day with the most reading; of equal days the earliest.
fn best_day(days: &[Counters], from: i32) -> Option<Day> {
    let mut best: Option<Day> = None;
    for (index, &read) in days.iter().enumerate() {
        if read.seconds > best.map_or(0., |day| day.read.seconds) {
            best = Some(Day { date: date_of(from + index as i32), read });
        }
    }
    best
}

fn active_days(days: &[Counters]) -> u32 {
    days.iter().filter(|read| active(**read)).count() as u32
}

/// First and last day of the period around a day.
fn bounds(span: Span, day: i32) -> (i32, i32) {
    let (year, month, _) = civil(day);
    match span {
        Span::Day | Span::All => (day, day),
        Span::Week => {
            let monday = day - weekday(day);
            (monday, monday + 6)
        }
        Span::Month => {
            let first = days_from_civil(year, month, 1);
            (first, first + month_length(year, month) - 1)
        }
        Span::Year => (days_from_civil(year, 1, 1), days_from_civil(year, 12, 31)),
    }
}

/// The period before `from..=to`. While the period goes on, only the part of
/// it that has passed is compared: Monday to Wednesday with Monday to
/// Wednesday, the first ten days of the month with the first ten days. A day is
/// compared with the whole day before, for the time of day is not known here.
fn previous_bounds(span: Span, from: i32, to: i32, today: i32) -> (i32, i32) {
    let (start, end) = bounds(span, from - 1);
    if !(from..=to).contains(&today) {
        return (start, end);
    }
    let last = match span {
        // By date, not by number of days, so that a leap day shifts nothing.
        Span::Year => {
            let (year, month, day) = civil(today);
            days_from_civil(year - 1, month, day.min(month_length(year - 1, month)))
        }
        _ => start + (today - from),
    };
    (start, last.min(end))
}

/// Months since year 0, to count bars of `Year` and `All`.
fn month_index(day: i32) -> i32 {
    let (year, month, _) = civil(day);
    year * 12 + month - 1
}

/// Everything a statistics screen shows about one period. Reading dated after
/// today comes from a wrong clock and only counts as undated.
pub fn report(history: &History, totals: &ByBook, query: Query) -> Report {
    let Query { span, book, .. } = query;
    let today = day_number(query.today).unwrap_or_else(beginning);
    let (from, to) = match span {
        Span::All => (first_day(history, book, today).unwrap_or(today), today),
        _ => bounds(span, day_number(query.date).unwrap_or(today)),
    };
    let passed = to.min(today);

    let first_month = month_index(from);
    let keys: Vec<u32> = match span {
        Span::Day => (0..24).collect(),
        Span::Week | Span::Month => (from..=to).map(date_of).collect(),
        Span::Year | Span::All => (first_month..=month_index(to))
            .map(|month| (month / 12 * 100 + month % 12 + 1) as u32)
            .collect(),
    };
    let bar_of = |reading: &Reading| match span {
        Span::Day => reading.hour,
        Span::Week | Span::Month => (reading.day - from) as usize,
        Span::Year | Span::All => (month_index(reading.day) - first_month) as usize,
    };

    let mut books: BTreeMap<&str, Counters> = BTreeMap::new();
    let mut devices: BTreeMap<&str, Counters> = BTreeMap::new();
    let mut total = Counters::default();
    let mut missing = Counters::default();
    let rest = if span == Span::All { undated(history, totals, book, today) } else { Vec::new() };
    for (id, device, read) in rest {
        books.entry(id).or_default().add(read);
        devices.entry(device).or_default().add(read);
        missing.add(read);
    }
    total.add(missing);
    for reading in readings(history, book, from, passed) {
        books.entry(reading.book).or_default().add(reading.read);
        devices.entry(reading.device).or_default().add(reading.read);
        total.add(reading.read);
    }
    // The bars need the final order of the devices and books, hence the second pass.
    let (devices, books) = (ranked(devices), ranked(books));
    let (device_at, book_at) = (places(&devices), places(&books));
    let mut bars: Vec<Bar> = keys
        .into_iter()
        .map(|key| Bar {
            key,
            read: Counters::default(),
            devices: vec![0.; devices.len()],
            books: vec![Counters::default(); books.len()],
        })
        .collect();
    let mut days = vec![Counters::default(); (passed - from + 1).max(0) as usize];
    let mut hours = vec![0.; 24];
    let mut week_hours = vec![0.; 7 * 24];
    for reading in readings(history, book, from, passed) {
        let bar = &mut bars[bar_of(&reading)];
        bar.read.add(reading.read);
        bar.devices[device_at[reading.device]] += reading.read.seconds;
        bar.books[book_at[reading.book]].add(reading.read);
        days[(reading.day - from) as usize].add(reading.read);
        hours[reading.hour] += reading.read.seconds;
        week_hours[weekday(reading.day) as usize * 24 + reading.hour] += reading.read.seconds;
    }

    let (previous, has_earlier) = if span == Span::All {
        (Counters::default(), false)
    } else {
        let (start, end) = previous_bounds(span, from, to, today);
        (
            sum(history, book, start, end.min(today)),
            readings(history, book, beginning(), today.min(from - 1)).next().is_some(),
        )
    };
    Report {
        from: date_of(from),
        to: date_of(to),
        bars,
        total,
        previous,
        has_earlier,
        has_later: to < today,
        active_days: active_days(&days),
        days: days.len() as u32,
        best_day: best_day(&days, from),
        by_day: dated(&days, from),
        hours,
        week_hours,
        books,
        devices,
        undated: missing,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Streak {
    /// Days in a row up to today, or up to yesterday while nothing is read yet.
    pub current: u32,
    pub best: u32,
    pub today: Counters,
    /// The last 53 weeks, dense, from a Monday to today.
    pub days: Vec<Day>,
}

/// Days in a row with at least a minute of reading, over all books.
pub fn streak(history: &History, today: u32) -> Streak {
    let today = day_number(today).unwrap_or_else(beginning);
    let monday = today - weekday(today) - (STREAK_WEEKS - 1) * 7;
    let from = first_day(history, None, today).unwrap_or(today).min(monday);
    let days = by_day(history, from, today);
    let (mut run, mut best) = (0, 0);
    let mut current = 0;
    for (index, read) in days.iter().enumerate() {
        run = if active(*read) { run + 1 } else { 0 };
        best = best.max(run);
        // Today only adds to the row, it cannot break it before it is over.
        if run > 0 || index + 1 < days.len() {
            current = run;
        }
    }
    Streak {
        current,
        best,
        today: days.last().copied().unwrap_or_default(),
        days: dated(&days[(monday - from) as usize..], monday),
    }
}

fn dated(days: &[Counters], from: i32) -> Vec<Day> {
    days.iter()
        .enumerate()
        .map(|(index, &read)| Day { date: date_of(from + index as i32), read })
        .collect()
}

/// When one book was read.
#[derive(Clone, Debug, PartialEq)]
pub struct BookDays {
    /// Everything counted for the book, dated or not.
    pub total: Counters,
    pub undated: Counters,
    /// Every day from the first to the last with reading, dense.
    pub days: Vec<Day>,
    pub active_days: u32,
    pub best_day: Option<Day>,
    /// Seconds by hour of the day.
    pub hours: Vec<f64>,
    /// The most read first.
    pub devices: Vec<Share>,
}

pub fn book_days(history: &History, totals: &ByBook, book: &str, today: u32) -> BookDays {
    let whole = report(history, totals, Query { span: Span::All, date: today, today, book: Some(book) });
    let mut days = whole.by_day;
    // The report goes on to today; the book ends with its last day of reading.
    let read = days.iter().rposition(|day| day.read != Counters::default()).map_or(0, |last| last + 1);
    days.truncate(read);
    BookDays {
        total: whole.total,
        undated: whole.undated,
        days,
        active_days: whole.active_days,
        best_day: whole.best_day,
        hours: whole.hours,
        devices: whole.devices,
    }
}

/// The day a book ends when it is read on at the average time per calendar day
/// of the last two weeks (or since its first day, when that is later). None
/// without reading in that time and when the end is over five years away.
pub fn finish_date(days: &[Day], minutes_left: u32, today: u32) -> Option<u32> {
    let today = day_number(today)?;
    let first = day_number(days.first()?.date)?;
    let from = first.max(today - PACE_DAYS + 1);
    let seconds: f64 = days
        .iter()
        .filter(|day| day_number(day.date).is_some_and(|number| (from..=today).contains(&number)))
        .map(|day| day.read.seconds)
        .sum();
    if seconds <= 0. {
        return None;
    }
    let per_day = seconds / f64::from(today - from + 1);
    let wait = (f64::from(minutes_left) * 60. / per_day).ceil();
    (wait <= 5. * 365.25).then(|| date_of(today + wait as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: u32 = 20261222; // a Tuesday

    fn history(slots: &[(&str, &str, Hour, f64, usize)]) -> History {
        let mut history = History::new();
        for (book, device, hour, seconds, words) in slots {
            add(&mut history, book, device, *hour, *seconds, *words);
        }
        history
    }

    fn totals(list: &[(&str, &str, f64, usize)]) -> ByBook {
        let mut totals = ByBook::new();
        for (book, device, seconds, words) in list {
            totals
                .entry((*book).into())
                .or_default()
                .insert((*device).into(), Counters { seconds: *seconds, words: *words });
        }
        totals
    }

    fn ask(history: &History, span: Span, date: u32, today: u32) -> Report {
        report(history, &ByBook::new(), Query { span, date, today, book: None })
    }

    #[test]
    fn calendar_arithmetic_holds_for_leap_years_and_centuries() {
        assert_eq!(day_number(20000101), Some(10_957));
        assert_eq!(date_of(0), 19700101);
        assert_eq!(weekday(day_number(TODAY).unwrap()), 1);
        assert_eq!(weekday(day_number(20240229).unwrap()), 3);
        let mut day = day_number(20000101).unwrap();
        for year in 2000..2110 {
            for month in 1..=12 {
                for date in 1..=month_length(year, month) {
                    let number = (year * 10_000 + month * 100 + date) as u32;
                    assert_eq!((day_number(number), date_of(day)), (Some(day), number));
                    day += 1;
                }
            }
        }
        for wrong in [0, 20260229, 21000229, 20261301, 20260100, 20260431, 19991231, 99999999, u32::MAX] {
            assert_eq!(day_number(wrong), None, "{wrong}");
        }
        assert!(is_hour(2026122223) && !is_hour(2026122224) && !is_hour(2027022900));
        // A tablet that was empty starts with the date its system was built.
        assert!(is_hour(2026120100) && !is_hour(2026113023) && !is_hour(2024030510));
        assert_eq!(hour_at(1_795_610_096), 2026112512);
        // An offset can move the hour into the day before.
        assert_eq!(hour_at(946_684_800 - 3_600), 1999123123);
    }

    #[test]
    fn hours_are_added_here_and_combined_by_maximum_between_devices() {
        let mut here = History::new();
        for _ in 0..3 {
            add(&mut here, "b", "tablet", 2026122220, 10.04, 30);
        }
        assert_eq!(here["b"]["tablet"][&2026122220], Slot(30., 90));
        // Neither a wrong clock nor nonsense gets into the history.
        for (hour, seconds) in [(2026133220, 5.), (2024030510, 5.), (2026122220, f64::NAN), (2026122220, -1.), (2026122220, 0.)] {
            add(&mut here, "b", "tablet", hour, seconds, 0);
        }
        assert_eq!(here["b"]["tablet"].len(), 1);
        assert_eq!(here["b"]["tablet"][&2026122220].0, 30.);
        // Not from another device either.
        let wrong = History::from([("b".into(), BTreeMap::from([("tv".into(), BTreeMap::from([(2024030510, Slot(9., 9))]))]))]);
        merge(&mut here, wrong);
        assert_eq!(here["b"].get("tv").map_or(0, BTreeMap::len), 0);

        let other = history(&[
            ("b", "tablet", 2026122220, 20., 100),
            ("b", "tablet", 2026122221, 5., 9),
            ("b", "pc", 2026122220, 7., 8),
            ("c", "pc", 2026122220, 1., 1),
        ]);
        let mut one = here.clone();
        merge(&mut one, other.clone());
        merge(&mut one, other.clone());
        merge(&mut one, here.clone());
        let mut two = other;
        merge(&mut two, here);
        assert_eq!(one, two);
        assert_eq!(one["b"]["tablet"], BTreeMap::from([(2026122220, Slot(30., 100)), (2026122221, Slot(5., 9))]));
        assert_eq!(one["b"]["pc"][&2026122220], Slot(7., 8));
    }

    #[test]
    fn a_week_that_goes_on_is_compared_with_the_same_part_of_the_last_one() {
        let read = history(&[
            ("a", "tablet", 2026122109, 600., 1000), // Monday
            ("a", "pc", 2026122210, 1200., 3000),    // Tuesday, today
            ("b", "pc", 2026122210, 30., 10),
            ("a", "tablet", 2026121410, 100., 1), // Monday before
            ("a", "tablet", 2026121523, 200., 2), // Tuesday before
            ("a", "tablet", 2026121600, 5000., 9), // Wednesday before: not compared
        ]);
        let week = ask(&read, Span::Week, 20261227, TODAY);
        assert_eq!((week.from, week.to, week.bars.len()), (20261221, 20261227, 7));
        assert_eq!(week.bars[1].key, 20261222);
        assert_eq!(week.total, Counters { seconds: 1830., words: 4010 });
        assert_eq!(week.previous, Counters { seconds: 300., words: 3 });
        assert_eq!((week.days, week.active_days, week.has_earlier, week.has_later), (2, 2, true, false));
        assert_eq!(week.best_day.unwrap().date, 20261222);
        let names: Vec<_> = week.devices.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(names, ["pc", "tablet"]);
        assert_eq!(week.bars[0].devices, [0., 600.]);
        assert_eq!(week.bars[1].devices, [1230., 0.]);
        // Every bar knows its books in the order of the list, also those it has not.
        let of = |seconds: f64, words: usize| Counters { seconds, words };
        assert_eq!(week.bars[0].books, [of(600., 1000), of(0., 0)]);
        assert_eq!(week.bars[1].books, [of(1200., 3000), of(30., 10)]);
        assert_eq!(week.bars[6].books, [of(0., 0); 2]);
        // The days go on to today and no further.
        assert_eq!(week.by_day, [Day { date: 20261221, read: of(600., 1000) }, Day { date: 20261222, read: of(1230., 3010) }]);
        assert_eq!(week.books[0], Share { id: "a".into(), read: Counters { seconds: 1800., words: 4000 } });
        assert_eq!((week.hours[9], week.hours[10], week.week_hours[24 + 10]), (600., 1230., 1230.));
        assert_eq!(week.undated, Counters::default());
        // A week that is over is compared with the whole one before it.
        let last = ask(&read, Span::Week, 20261216, TODAY);
        assert_eq!((last.total.seconds, last.previous.seconds, last.days), (5300., 0., 7));
        assert!(!last.has_earlier && last.has_later);
        assert_eq!((last.by_day.len(), last.by_day[6]), (7, Day { date: 20261220, read: Counters::default() }));
        // One book only.
        let only = report(&read, &ByBook::new(), Query { span: Span::Week, date: TODAY, today: TODAY, book: Some("b") });
        assert_eq!((only.total.seconds, only.active_days, only.has_earlier, only.devices.len()), (30., 0, false, 1));
        assert_eq!(words_per_minute(only.total), 0);
    }

    #[test]
    fn periods_keep_their_edges_over_new_years_and_february() {
        // The week of the new year belongs to both years.
        let read = history(&[("a", "pc", 2026123123, 60., 1), ("a", "pc", 2027010100, 60., 1)]);
        let week = ask(&read, Span::Week, 20270101, 20270103);
        assert_eq!((week.from, week.to, week.active_days, week.days), (20261228, 20270103, 2, 7));
        assert_eq!(ask(&read, Span::Year, 20270101, 20270103).total.seconds, 60.);
        assert_eq!(ask(&read, Span::Day, 20270101, 20270103).previous.seconds, 60.);

        let day = |date: u32| ("a", "pc", date * 100 + 12, 60., 1);
        // March 30 has no counterpart in February: all of February counts.
        let read = history(&[day(20270201), day(20270228), day(20270330)]);
        let march = ask(&read, Span::Month, 20270301, 20270330);
        assert_eq!((march.bars.len(), march.days, march.previous.seconds), (31, 30, 120.));
        // The first ten days of March against the first ten of February.
        assert_eq!(ask(&read, Span::Month, 20270301, 20270310).previous.seconds, 60.);
        assert_eq!(ask(&read, Span::Month, 20280210, 20280229).bars.len(), 29);
        assert_eq!(ask(&read, Span::Month, 20270210, 20270330).bars.last().unwrap().key, 20270228);
        // January looks back into the last year.
        let read = history(&[day(20261205), day(20261206)]);
        assert_eq!(ask(&read, Span::Month, 20270105, 20270105).previous.seconds, 60.);

        // Years are compared by date: a leap day moves nothing.
        let read = history(&[day(20270301), day(20270302), day(20280229)]);
        let year = ask(&read, Span::Year, 20280101, 20280301);
        assert_eq!((year.bars.len(), year.bars[1].key, year.bars[1].read.seconds), (12, 202802, 60.));
        assert_eq!((year.previous.seconds, year.days), (60., 61));
        let read = history(&[day(20270228), day(20270301)]);
        assert_eq!(ask(&read, Span::Year, 20280101, 20280229).previous.seconds, 60.);
        assert_eq!(ask(&read, Span::Year, 20270101, 20280229).total.seconds, 120.);
    }

    #[test]
    fn a_day_has_its_hours_and_the_future_has_nothing() {
        let read = history(&[("a", "pc", 2026122200, 60., 1), ("a", "pc", 2026122223, 30., 2), ("a", "pc", 2026122310, 99., 9)]);
        let day = ask(&read, Span::Day, TODAY, TODAY);
        assert_eq!((day.bars.len(), day.bars[23].key, day.bars[23].read.seconds), (24, 23, 30.));
        assert_eq!((day.days, day.has_earlier, day.has_later), (1, false, false));
        assert_eq!(day.by_day, [Day { date: TODAY, read: day.total }]);
        assert!(ask(&read, Span::Day, 20261221, TODAY).has_later);
        let ahead = ask(&read, Span::Month, 20270115, TODAY);
        assert_eq!((ahead.bars.len(), ahead.days, ahead.total.seconds), (31, 0, 0.));
        assert!(ahead.best_day.is_none() && ahead.has_earlier && !ahead.has_later && ahead.by_day.is_empty());
        // Nonsense instead of a date must not stop the app.
        assert_eq!(ask(&read, Span::Week, 0, TODAY).from, 20261221);
        assert_eq!(ask(&read, Span::Week, 99, 0).total.seconds, 0.);
    }

    #[test]
    fn all_time_includes_what_was_read_before_hours_were_kept() {
        const LATER: u32 = 20270122;
        let read = history(&[
            ("a", "tablet", 2026121510, 600., 2000),
            ("a", "tablet", 2030010100, 50., 5), // a wrong clock
        ]);
        let counted = totals(&[("a", "tablet", 1650.2, 5005), ("old", "phone", 300., 900), ("a", "pc", 0., 0)]);
        let query = Query { span: Span::All, date: 0, today: LATER, book: None };
        let all = report(&read, &counted, query);
        assert_eq!((all.from, all.to), (20261215, LATER));
        assert_eq!(all.bars.iter().map(|b| b.key).collect::<Vec<_>>(), [202612, 202701]);
        assert_eq!(all.bars[0].read, Counters { seconds: 600., words: 2000 });
        assert_eq!(all.bars[0].devices, [600., 0.]);
        assert_eq!(all.total.words, 5905);
        assert!((all.total.seconds - 1950.2).abs() < 1e-6);
        assert!((all.undated.seconds - 1350.2).abs() < 1e-6);
        assert_eq!(all.undated.words, 3905);
        assert_eq!((all.books.len(), all.books[1].id.as_str(), all.devices.len()), (2, "old", 2));
        // Reading without a date is in the list of the books and in no month.
        assert_eq!(all.bars[0].books, [Counters { seconds: 600., words: 2000 }, Counters::default()]);
        assert_eq!((all.by_day.len(), all.by_day[0].date, all.by_day[38].date), (39, 20261215, LATER));
        assert_eq!(all.by_day[0].read, all.bars[0].read);
        assert_eq!((all.previous, all.has_earlier, all.has_later, all.days), (Counters::default(), false, false, 39));
        // Tenths of a second lost in rounding are not undated reading.
        let exact = report(&read, &totals(&[("a", "tablet", 600.3, 2000)]), query);
        assert_eq!((exact.undated, exact.total.seconds), (Counters::default(), 600.));
        // Another span leaves undated reading out.
        assert_eq!(report(&read, &counted, Query { span: Span::Year, date: TODAY, ..query }).total.seconds, 600.);

        let query = Query { today: TODAY, ..query };
        let nothing = report(&History::new(), &ByBook::new(), query);
        assert_eq!((nothing.from, nothing.to, nothing.bars.len()), (TODAY, TODAY, 1));
        assert_eq!((nothing.bars[0].key, nothing.days, nothing.active_days), (202612, 1, 0));
        assert!(nothing.best_day.is_none() && nothing.books.is_empty() && nothing.devices.is_empty());
        let only_undated = report(&History::new(), &counted, query);
        assert_eq!((only_undated.bars.len(), only_undated.total), (1, only_undated.undated));
    }

    #[test]
    fn a_streak_lasts_until_a_day_is_over_without_reading() {
        let day = |date: u32, seconds: f64| ("a", "pc", date * 100 + 12, seconds, 10);
        let read = history(&[
            day(20261201, 60.), day(20261202, 60.), day(20261203, 60.), day(20261204, 60.),
            day(20261219, 59.), day(20261220, 60.), day(20261221, 3_000.),
        ]);
        let found = streak(&read, TODAY);
        assert_eq!((found.current, found.best, found.today), (2, 4, Counters::default()));
        assert_eq!((found.days[0].date, found.days.len()), (20251222, 52 * 7 + 2));
        assert_eq!(found.days.last().unwrap().date, TODAY);
        assert_eq!(found.days[found.days.len() - 2].read.seconds, 3_000.);
        assert_eq!(streak(&read, 20261223).current, 0);
        assert_eq!(streak(&read, 20261221).current, 2);
        // Two devices make a minute together; half a minute today changes nothing.
        let mut read = read;
        add(&mut read, "b", "phone", 2026122209, 30., 0);
        assert_eq!(streak(&read, TODAY).current, 2);
        add(&mut read, "a", "pc", 2026122209, 30., 0);
        assert_eq!((streak(&read, TODAY).current, streak(&read, TODAY).today.seconds), (3, 60.));
        // A row older than the calendar still counts as the best.
        let old = history(&[day(20261205, 60.), day(20261206, 60.), day(20281219, 60.)]);
        let found = streak(&old, 20281219);
        assert_eq!((found.current, found.best, found.days.len()), (1, 2, 52 * 7 + 2));
        let none = streak(&History::new(), 20261221);
        assert_eq!((none.current, none.best, none.days.len()), (0, 0, 52 * 7 + 1));
    }

    #[test]
    fn a_book_has_dense_days_and_a_day_it_will_end() {
        let read = history(&[
            ("a", "pc", 2026121810, 1200., 100),
            ("a", "tablet", 2026122011, 1800., 100),
            ("b", "tablet", 2026122211, 9999., 100),
        ]);
        let book = book_days(&read, &totals(&[("a", "pc", 4200., 700)]), "a", TODAY);
        assert_eq!(book.days.iter().map(|d| d.date).collect::<Vec<_>>(), [20261218, 20261219, 20261220]);
        assert_eq!((book.active_days, book.best_day.unwrap().date), (2, 20261220));
        assert_eq!((book.total.seconds, book.undated.seconds, book.undated.words), (6000., 3000., 600));
        assert_eq!((book.devices[0].id.as_str(), book.devices[0].read.seconds), ("pc", 4200.));
        assert_eq!((book.hours[10], book.hours[11]), (1200., 1800.));
        // 50 minutes in 5 days: ten a day.
        assert_eq!(finish_date(&book.days, 95, TODAY), Some(20270101));
        assert_eq!(finish_date(&book.days, 10, TODAY), Some(20261223));
        assert_eq!(finish_date(&book.days, 0, TODAY), Some(TODAY));
        assert_eq!(finish_date(&book.days, 10 * 2000, TODAY), None);
        // Two weeks without the book: no pace, no date.
        assert_eq!(finish_date(&book.days, 95, 20270103), None);
        // Only the last 14 days count: 30 minutes in them.
        assert_eq!(finish_date(&book.days, 30, 20270101), Some(20270115));
        let none = book_days(&read, &ByBook::new(), "c", TODAY);
        assert!(none.days.is_empty() && none.best_day.is_none() && none.devices.is_empty());
        assert_eq!(finish_date(&none.days, 95, TODAY), None);
    }

    #[test]
    fn the_parts_of_a_report_add_up_to_the_whole() {
        // Reading without a plan: 9 books on 3 devices over a year and a half.
        let mut read = History::new();
        let mut counted = ByBook::new();
        let (today, from) = (day_number(20280620).unwrap(), day_number(20261201).unwrap());
        for step in 0..2_000 {
            let mixed = |by: usize, size: usize| (step * by) % 1_009 % size;
            let (book, device) = (format!("book {}", mixed(7, 9)), format!("device {}", mixed(5, 3)));
            let hour = date_of(from + (step * 13 % 640) as i32) * 100 + mixed(11, 24) as u32;
            let read_then = Counters { seconds: 30. + mixed(17, 600) as f64, words: 100 + mixed(19, 900) };
            add(&mut read, &book, &device, hour, read_then.seconds, read_then.words);
            counted.entry(book).or_default().entry(device).or_default().add(read_then);
        }
        counted.entry("old".into()).or_default().insert("device 0".into(), Counters { seconds: 77., words: 7 });
        let together = |parts: &mut dyn Iterator<Item = Counters>| {
            parts.fold(Counters::default(), |mut sum, part| {
                sum.add(part);
                sum
            })
        };
        let same = |one: Counters, other: Counters| (one.seconds - other.seconds).abs() < 1e-6 && one.words == other.words;
        for span in [Span::Day, Span::Week, Span::Month, Span::Year, Span::All] {
            for (date, book) in [(20270115, None), (20280620, None), (20280619, Some("book 3")), (20271231, Some("nobody"))] {
                let found = report(&read, &counted, Query { span, date, today: date_of(today), book });
                for bar in &found.bars {
                    assert_eq!((bar.books.len(), bar.devices.len()), (found.books.len(), found.devices.len()));
                    assert!(same(bar.read, together(&mut bar.books.iter().copied())), "{span:?} {date} {}", bar.key);
                    assert!((bar.devices.iter().sum::<f64>() - bar.read.seconds).abs() < 1e-6);
                }
                // By book over the bars, by day and by bar: always the same reading.
                let mut dated = together(&mut found.bars.iter().map(|bar| bar.read));
                assert!(same(dated, together(&mut found.by_day.iter().map(|day| day.read))), "{span:?} {date}");
                dated.add(found.undated);
                assert!(same(dated, found.total), "{span:?} {date}");
                for (place, share) in found.books.iter().enumerate() {
                    let of_book = together(&mut found.bars.iter().map(|bar| bar.books[place]));
                    let undated = share.read.seconds - of_book.seconds;
                    assert!(undated.abs() < 1e-6 || (span == Span::All && undated > 0.), "{span:?} {date} {}", share.id);
                }
                assert_eq!(found.by_day.len(), found.days as usize);
                let dates: Vec<u32> = found.by_day.iter().map(|day| day.date).collect();
                let first = day_number(found.from).unwrap();
                assert!(dates.iter().enumerate().all(|(place, date)| *date == date_of(first + place as i32)));
            }
        }
    }

    /// Reports of all spans and the days in a row, each within 50 milliseconds.
    fn measure(years: i32, books: i32, devices: &[&str], hours: std::ops::Range<u32>) {
        let mut read = History::new();
        let mut counted = ByBook::new();
        let last = 20311222;
        let today = day_number(last).unwrap();
        for day in today - years * 365..=today {
            let book = format!("{:064x}", day % books);
            for hour in hours.clone() {
                for device in devices {
                    add(&mut read, &book, device, date_of(day) * 100 + hour, 3000.5, 9000);
                    let total = counted.entry(book.clone()).or_default().entry((*device).into()).or_default();
                    total.add(Counters { seconds: 3100.5, words: 9100 });
                }
            }
        }
        let bytes = serde_json::to_vec(&read).unwrap().len();
        println!("{years} years, {books} books, {} devices: {bytes} bytes as JSON", devices.len());
        for span in [Span::Day, Span::Week, Span::Month, Span::Year, Span::All] {
            let start = std::time::Instant::now();
            let found = report(&read, &counted, Query { span, date: last, today: last, book: None });
            println!("{span:?}: {:?}, {} bars, {} books", start.elapsed(), found.bars.len(), found.books.len());
            assert!(start.elapsed().as_millis() < 50);
        }
        let start = std::time::Instant::now();
        streak(&read, last);
        println!("streak: {:?}", start.elapsed());
        assert!(start.elapsed().as_millis() < 50);
    }

    /// `cargo test --release -p orbit-core -- --ignored --nocapture years_of_reading`
    #[test]
    #[ignore = "measures time; run it in release"]
    fn years_of_reading_are_reported_at_once() {
        let devices = ["android-1234567890abcdef", "android-fedcba0987654321", "desktop-0011223344556677", "android-8899aabbccddeeff"];
        measure(5, 100, &devices[..3], 19..22);
        measure(3, 60, &devices, 18..23);
    }
}
