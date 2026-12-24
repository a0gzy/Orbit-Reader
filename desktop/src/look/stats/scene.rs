//! What the chart of a period shows, without a pixel: columns made of books, the ribbon under them, where a shorter period lies
//! inside of a longer one, the days ahead. The painting is in `chart`.
use super::{
    light::{Light, Sum},
    share::OfDay,
    words,
};
use crate::{
    model::{Bar, Model, Period, Report, Span},
    ui::{numbers, prelude::*},
};
use std::{ops::Range, rc::Rc};

/// Books and their seconds.
pub type Parts = Vec<(usize, f32)>;

/// Less than this nobody sees in a column: a book was looked into, not read.
pub const GLANCE: f32 = 30.;

/// The books of a bar with their seconds, in the order of its report.
pub fn parts(report: &Report, bar: &Bar) -> Parts {
    let parts = report.books.iter().zip(&bar.books).map(|(share, read)| (share.book, read.seconds as f32));
    parts.filter(|part| part.1 >= GLANCE).collect()
}

/// A column is a piece of time and what was read in it.
pub struct Column {
    /// Its first and its last day; an hour has the day it belongs to.
    pub days: (u32, u32),
    pub when: When,
    /// Under the column, over it where columns are wide enough to say how long it was, and in full.
    pub name: SharedString,
    pub value: Option<SharedString>,
    pub title: SharedString,
    /// The book that was read most in the period first.
    pub parts: Parts,
    pub seconds: f32,
    /// Its time in words: the hours of a day add up to it.
    pub minutes: u32,
    pub leads: Lead,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum When {
    Past,
    /// This hour, this day, this month.
    Now,
    Ahead,
}

/// A piece of the ribbon under the columns: the next larger time, as long as its columns are, in the colours of its books.
pub struct Strip {
    pub columns: Range<usize>,
    pub label: SharedString,
    pub title: SharedString,
    pub seconds: f32,
    /// Its time in words: parts of a day, working and free days add up to their time.
    pub minutes: u32,
    /// The most read first.
    pub parts: Parts,
    pub leads: Lead,
}

/// Where a press leads: into a time or to a book.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lead {
    Time(Period),
    Book(usize),
    Nowhere,
}

pub struct Scene {
    pub period: Period,
    pub report: Rc<Report>,
    pub columns: Vec<Column>,
    pub strips: Vec<Strip>,
    /// Seconds that reach the upper edge of the chart.
    pub most: f32,
    /// Why the first columns are empty, and how many of them: reading was not counted yet.
    pub before: Option<(usize, SharedString)>,
}

/// So many weeks of all time are shown one by one: three months would be three blocks. And so many there have to be: one or two weeks are blocks
/// as well, and nothing to compare.
const WEEKS: i32 = 26;
const LEAST_WEEKS: i32 = 4;

/// Whether all time has too few weeks for a chart. `begun`: the first day on which reading was written down.
pub fn is_short(begun: u32, today: u32) -> bool {
    let monday = numbers::shift(begun, -(numbers::weekday(begun) as i32));
    numbers::between(monday, today) / 7 + 1 < LEAST_WEEKS
}

impl Scene {
    /// `of_day`: the minutes of the hours of a single day.
    pub fn new(period: Period, model: &Model, of_day: &OfDay) -> Self {
        let (now, report) = (model.today(), model.report(period.span, period.date, None));
        let weeks = period.span == Span::All && numbers::between(report.from, report.to) < WEEKS * 7;
        let mut columns = if weeks { by_week(&report, model) } else { by_bar(period, &report, (now.date, now.now as u32), of_day) };
        let longest = columns.iter().map(|column| column.seconds).fold(0., f32::max);
        // Half an hour at least, so that a minute is no tower; and the line of the goal has its place.
        let least = if has_goal(period.span) { (now.goal as f32 * 60. * 1.15).max(1800.) } else { 1800. };
        let mut strips = strips(period, weeks, &columns, &report, model);
        // The hours of a day, the halves of a week have minutes of their own, so here the minutes decide, see `words::drawn`.
        columns.iter_mut().for_each(|column| emptied(column.minutes, &mut column.parts, &mut column.seconds, &mut column.leads));
        strips.iter_mut().for_each(|strip| emptied(strip.minutes, &mut strip.parts, &mut strip.seconds, &mut strip.leads));
        let all = model.report(Span::All, now.date, None);
        let first = all.from;
        let before = holder(&columns, first).filter(|&count| count > 0 && all.total.seconds > 0.);
        let before = before.map(|count| (count, words::since(first, now.date)));
        Self { period, report, columns, strips, most: longest.max(least), before }
    }

    /// All time in weeks: it is too short for months.
    pub fn is_by_weeks(&self) -> bool {
        self.period.span == Span::All && self.columns.first().is_some_and(|column| numbers::between(column.days.0, column.days.1) == 6)
    }

    pub fn slots(&self) -> f32 {
        self.columns.len().max(1) as f32
    }

    /// The part of this chart that a shorter period takes, from 0 to 1.
    pub fn place_of(&self, inner: &Scene) -> Option<(f32, f32)> {
        let (from, to) = (at(&self.columns, inner.report.from)?, at(&self.columns, numbers::shift(inner.report.to, 1))?);
        Some((from / self.slots(), to / self.slots()))
    }

    /// Seconds of every column that belong to a light.
    pub fn lit(&self, sum: &Sum) -> Vec<f32> {
        let part = |(i, column): (usize, &Column)| match self.period.span {
            _ if column.minutes == 0 => 0.,
            Span::Day => sum.hours.get(i).copied().unwrap_or(0.),
            _ => sum.between(column.days.0, column.days.1),
        };
        self.columns.iter().enumerate().map(part).collect()
    }

    /// The reading that a column stands for.
    pub fn light_of(&self, i: usize) -> Option<Light> {
        let column = self.columns.get(i)?;
        let hours = (self.period.span == Span::Day).then_some((i as u32, 1));
        Some(Light { hours, ..Light::days(column.days.0, column.days.1) })
    }

    /// The same for a piece of the ribbon.
    pub fn light_under(&self, i: usize) -> Option<Light> {
        let columns = self.strips.get(i)?.columns.clone();
        let hours = (self.period.span == Span::Day).then_some((columns.start as u32, columns.len() as u32));
        Some(Light { hours, ..Light::days(self.columns.get(columns.start)?.days.0, self.columns.get(columns.end - 1)?.days.1) })
    }

    /// The columns of the days that come, in which a plan is seen.
    pub fn ahead(&self) -> Option<Range<usize>> {
        let first = self.columns.iter().position(|column| column.when == When::Ahead)?;
        has_goal(self.period.span).then_some(first..self.columns.len())
    }
}

/// A time that has no minute in words has no column and no band, and a press on it leads to no book.
fn emptied(minutes: u32, parts: &mut Parts, seconds: &mut f32, leads: &mut Lead) {
    if minutes == 0 {
        parts.clear();
        *seconds = 0.;
        if matches!(leads, Lead::Book(_)) {
            *leads = Lead::Nowhere;
        }
    }
}

/// Where a day begins, in columns from the first one; before and after the columns it goes on at their pace.
fn at(columns: &[Column], date: u32) -> Option<f32> {
    let (first, last) = (columns.first()?.days, columns.last()?.days);
    let length = |days: (u32, u32)| (numbers::between(days.0, days.1) + 1) as f32;
    if date < first.0 {
        return Some(-(numbers::between(date, first.0) as f32) / length(first));
    }
    let i = columns.partition_point(|column| column.days.1 < date);
    let next = (numbers::shift(last.1, 1), numbers::shift(last.1, length(last) as i32));
    let days = columns.get(i).map_or(next, |column| column.days);
    Some(i as f32 + numbers::between(days.0, date) as f32 / length(days))
}

fn holder(columns: &[Column], date: u32) -> Option<usize> {
    columns.iter().position(|column| (column.days.0..=column.days.1).contains(&date))
}

/// Only days are measured by the goal of a day.
pub fn has_goal(span: Span) -> bool {
    matches!(span, Span::Week | Span::Month)
}

pub fn main_book(parts: &[(usize, f32)]) -> Option<usize> {
    parts.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|part| part.0)
}

fn when<T: Ord>(this: T, now: T) -> When {
    match this.cmp(&now) {
        std::cmp::Ordering::Less => When::Past,
        std::cmp::Ordering::Equal => When::Now,
        std::cmp::Ordering::Greater => When::Ahead,
    }
}

/// One column for every bar of the report: hours, days or months.
fn by_bar(period: Period, report: &Report, (today, hour): (u32, u32), of_day: &OfDay) -> Vec<Column> {
    let one = |bar: &Bar| {
        // An hour is only a part of its day. A day, a month has a page of its own and the same number there.
        let minutes = if period.span == Span::Day { of_day.of(None, (bar.key, 1)) } else { bar.minutes };
        let (days, when) = match period.span {
            Span::Day => ((period.date, period.date), if period.date == today { when(bar.key, hour) } else { when(period.date, today) }),
            Span::Week | Span::Month => ((bar.key, bar.key), when(bar.key, today)),
            Span::Year | Span::All => {
                let first = bar.key * 100 + 1;
                ((first, numbers::shift(words::next_month(first), -1)), when(bar.key, today / 100))
            }
        };
        let parts = parts(report, bar);
        let leads = match period.inside(bar.key) {
            _ if when == When::Ahead => Lead::Nowhere,
            Some(inside) => Lead::Time(inside),
            // The hours of a day have no inside: they lead to the book that was read then.
            None => main_book(&parts).map_or(Lead::Nowhere, Lead::Book),
        };
        Column {
            days,
            when,
            name: words::column(period.span, bar.key),
            value: words::value(period.span, bar.read.seconds, minutes),
            title: period.bar(bar.key),
            parts,
            seconds: bar.read.seconds as f32,
            minutes,
            leads,
        }
    };
    report.bars.iter().map(one).collect()
}

/// One column for every week since the first one with reading.
fn by_week(report: &Report, model: &Model) -> Vec<Column> {
    let today = report.to;
    let monday = numbers::shift(report.from, -(numbers::weekday(report.from) as i32));
    let pieces = model.pieces();
    let one = |week: i32| {
        let first = numbers::shift(monday, week * 7);
        let days = (first, numbers::shift(first, 6));
        let sum = Sum::of(&pieces, &[&Light::days(days.0, days.1)]);
        let (seconds, minutes) = (sum.seconds as f32, words::minutes(sum.seconds as f32));
        Column {
            days,
            when: if days.1 < today { When::Past } else { When::Now },
            name: format!("{} {}", first % 100, pick("ui.months.short", numbers::parts(first).1 - 1)).into(),
            value: words::value(Span::Year, f64::from(seconds), minutes),
            title: numbers::range(days.0, days.1, today),
            parts: sum.books.into_iter().filter(|part| part.1 >= GLANCE).collect(),
            seconds,
            minutes,
            leads: Lead::Time(Period::new(Span::Week, first)),
        }
    };
    (0..=numbers::between(monday, today) / 7).map(one).collect()
}

/// Times of the same books or devices added up, the longest first.
fn together<'a, T: Copy + PartialEq + 'a>(lists: impl IntoIterator<Item = &'a Vec<(T, f32)>>) -> Vec<(T, f32)> {
    let mut sums: Vec<(T, f32)> = Vec::new();
    for &(what, seconds) in lists.into_iter().flatten() {
        match sums.iter_mut().find(|sum| sum.0 == what) {
            Some(sum) => sum.1 += seconds,
            None => sums.push((what, seconds)),
        }
    }
    sums.sort_by(|a, b| b.1.total_cmp(&a.1));
    sums
}

/// The ribbon: parts of a day, working and free days, weeks of a month, the books of a year one after the other.
fn strips(period: Period, weeks: bool, columns: &[Column], report: &Report, model: &Model) -> Vec<Strip> {
    let today = model.today().date;
    let time = |range: &Range<usize>| numbers::range(columns[range.start].days.0, columns[range.end - 1].days.1, today);
    let read = |range: &Range<usize>| columns[range.clone()].iter().map(|column| f64::from(column.seconds)).sum::<f64>();
    let piece = |range: Range<usize>, minutes: u32, title: SharedString, label: &dyn Fn(&Parts) -> SharedString, leads: Option<Lead>| {
        let parts = together(columns[range.clone()].iter().map(|column| &column.parts));
        let seconds = parts.iter().map(|part| part.1).sum();
        let leads = leads.unwrap_or_else(|| main_book(&parts).map_or(Lead::Nowhere, Lead::Book));
        Strip { label: label(&parts), title, leads, columns: range, seconds, minutes, parts }
    };
    // A week, a month has a page of its own and the same number there.
    let own = |range: &Range<usize>| words::minutes(read(range) as f32);
    let inside = |range: &Range<usize>, span: Span, date: u32| {
        if columns[range.start].when == When::Ahead { Lead::Nowhere } else { Lead::Time(Period::new(span, date)) }
    };
    match period.span {
        Span::Day => {
            let part = |i: usize| {
                let (range, title) = (i * 6..i * 6 + 6, words::hours(i as u32 * 6, i as u32 * 6 + 6));
                let minutes = columns[range.clone()].iter().map(|column| column.minutes).sum();
                piece(range, minutes, title, &|_| words::strip(Some(pick("stats.day.parts", i)), minutes), None)
            };
            (0..4).map(part).collect()
        }
        Span::Week => {
            let halves = [0..5, 5..7];
            // A minute that is left over does not go to days that are empty.
            let days = |range: &Range<usize>| columns[range.clone()].iter().map(|day| f64::from(words::drawn(day.seconds))).sum::<f64>();
            let minutes = numbers::shared(report.minutes, &halves.each_ref().map(days), |_| false);
            let part = |(i, range): (usize, Range<usize>)| {
                piece(range.clone(), minutes[i], time(&range), &|_| words::strip(Some(pick("stats.week.parts", i)), minutes[i]), None)
            };
            halves.clone().into_iter().enumerate().map(part).collect()
        }
        Span::Month => {
            // Weeks go from Monday to Sunday; the first and the last one of a month are shorter.
            let first = (7 - numbers::weekday(report.from)) % 7;
            let week = |range: Range<usize>| {
                let (leads, minutes) = (inside(&range, Span::Week, columns[range.start].days.0), own(&range));
                piece(range.clone(), minutes, time(&range), &|_| words::strip(None, minutes), Some(leads))
            };
            cut(columns.len(), (first..columns.len()).step_by(7)).into_iter().map(week).collect()
        }
        Span::All if weeks => {
            let month = |i: usize| columns[i].days.0 / 100;
            let starts = (1..columns.len()).filter(|&i| month(i) != month(i - 1));
            let part = |range: Range<usize>| {
                let (date, minutes) = (columns[range.start].days.0, own(&range));
                let leads = inside(&range, Span::Month, date);
                piece(range, minutes, numbers::month_title(date), &|_| words::strip(None, minutes), Some(leads))
            };
            cut(columns.len(), starts).into_iter().map(part).collect()
        }
        Span::Year | Span::All => {
            let shelf = model.shelf();
            let name = |parts: &Parts| {
                let book = main_book(parts).and_then(|book| shelf.books.get(book));
                book.map(|book| book.short.clone()).unwrap_or_default()
            };
            let part = |range: Range<usize>| {
                let (months, minutes) = (words::months(columns[range.start].days.0, columns[range.end - 1].days.0), own(&range));
                piece(range, minutes, months, &name, None)
            };
            runs(columns).into_iter().map(part).collect()
        }
    }
}

/// Cuts so many columns before each of these.
fn cut(count: usize, starts: impl Iterator<Item = usize>) -> Vec<Range<usize>> {
    let mut from = 0;
    let mut out: Vec<Range<usize>> = starts.filter(|&start| start > 0).map(|start| std::mem::replace(&mut from, start)..start).collect();
    out.push(from..count);
    out.retain(|range| !range.is_empty());
    out
}

/// Columns next to each other in which the same book was read most. What was not read at all is a piece of its own.
fn runs(columns: &[Column]) -> Vec<Range<usize>> {
    let main = |i: usize| main_book(&columns[i].parts);
    cut(columns.len(), (1..columns.len()).filter(|&i| main(i) != main(i - 1)))
}

/// What the camera sees of the longer period on its way into a part of it: all of it at 0, only the part at 1. It comes nearer
/// by the same factor in the same time, and one point of the picture stays where it is.
pub fn camera((from, to): (f32, f32), share: f32) -> (f32, f32) {
    let part = (to - from).max(1e-4);
    let fixed = if part < 1. { from / (1. - part) } else { 0. };
    let wide = part.powf(share);
    let left = fixed * (1. - wide);
    (left, left + wide)
}

/// Minutes of the days that come, from tomorrow on, when so many are read every day until the book ends.
pub fn ahead(left: f32, pace: f32, days: usize) -> Vec<f32> {
    (0..days).map(|day| (left - pace * day as f32).clamp(0., pace)).take_while(|&minutes| minutes > 0.).collect()
}

/// Days until a book ends that needs so many minutes.
pub fn days_left(left: u32, pace: f32) -> i32 {
    (left as f32 / pace.max(1.)).ceil() as i32
}

/// Shares a length out by weight, but gives nobody less than `least` nor more than `most`. What is left when all have the most
/// stays free.
pub fn share_out(weights: &[f32], length: f32, least: f32, most: f32) -> Vec<f32> {
    let mut out = vec![0.; weights.len()];
    let mut free: Vec<usize> = (0..weights.len()).collect();
    let mut room = length;
    loop {
        let sum: f32 = free.iter().map(|&i| weights[i]).sum();
        let fair = |i: usize| if sum > 0. { weights[i] / sum * room } else { room / free.len().max(1) as f32 };
        // First those that would be too small; the others then have less, and only then the ones that would be too large.
        let small: Vec<usize> = free.iter().copied().filter(|&i| fair(i) < least).collect();
        let (fixed, value) =
            if small.is_empty() { (free.iter().copied().filter(|&i| fair(i) > most).collect(), most) } else { (small, least) };
        if fixed.is_empty() {
            free.iter().for_each(|&i| out[i] = fair(i));
            return out;
        }
        for i in fixed {
            out[i] = value;
            room -= value;
            free.retain(|&other| other != i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        look::stats::share::Keeps,
        samples::{check, clear, headless, model},
    };
    use orbit_core::books::golden;

    fn column(parts: &[(usize, f32)]) -> Column {
        Column {
            days: (20261201, 20261201),
            when: When::Past,
            name: "".into(),
            value: None,
            title: "".into(),
            parts: parts.to_vec(),
            seconds: parts.iter().map(|part| part.1).sum(),
            minutes: 0,
            leads: Lead::Nowhere,
        }
    }

    /// As long as the words say that nobody read, nothing is drawn; with the first full minute all of its seconds are there.
    #[test]
    fn a_day_without_a_minute_is_empty_in_every_chart() {
        let folder = std::env::temp_dir().join(format!("orbit-scene-{}", std::process::id()));
        let place = folder.clone();
        headless(async move |cx| {
            let (library, file) = (place.join("Library"), place.join("golden.txt"));
            std::fs::create_dir_all(&library).unwrap();
            std::fs::write(&file, golden::txt()).unwrap();
            let model = cx.update(|cx| model(&library, cx));
            cx.update(|cx| model.update(cx, |model, cx| model.bring(&file, cx))).await;
            for (read, seconds, minutes) in [(40., 0., 0), (30., 70., 1)] {
                cx.update(|cx| model.update(cx, |model, cx| model.count(0, read, 90, cx)));
                for span in [Span::Day, Span::Week, Span::Month, Span::Year, Span::All] {
                    let (columns, strips, said) = cx.update(|cx| {
                        let (model, shelf) = (model.read(cx), model.read(cx).shelf());
                        let (date, report) = (model.today().date, model.report(span, model.today().date, None));
                        let of_day = OfDay::new(&model.pieces(), date, report.minutes, Keeps { open: 0, shelf: &shelf });
                        let scene = Scene::new(Period::new(span, date), model, &of_day);
                        let of = |parts: &Parts, seconds: f32| if parts.is_empty() { 0. } else { seconds };
                        let columns: f32 = scene.columns.iter().map(|column| of(&column.parts, column.seconds)).sum();
                        let strips: f32 = scene.strips.iter().map(|strip| of(&strip.parts, strip.seconds)).sum();
                        (columns, strips, report.minutes)
                    });
                    let near = |drawn: f32| (drawn - seconds).abs() < 0.5;
                    check!(near(columns) && near(strips) && said == minutes, "{span:?}: {columns} and {strips} seconds, {said} minutes");
                }
            }
            Ok(())
        });
        clear(&folder);
    }

    #[test]
    fn a_chart_of_weeks_needs_some_of_them() {
        // The 24th of December 2026 is a Thursday: the fourth week begins on the eleventh of January.
        assert_eq!([20261224, 20270110, 20270111].map(|today| is_short(20261224, today)), [true, true, false]);
    }

    #[test]
    fn the_camera_goes_into_a_part() {
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
        for part in [(0.2, 0.25), (0., 0.1), (0.9, 1.), (-0.05, 0.2)] {
            assert!(near(camera(part, 0.), (0., 1.)) && near(camera(part, 1.), part), "{part:?}");
            let half = camera(part, 0.5);
            // As much nearer in the first half as in the second one.
            assert!(((half.1 - half.0).powi(2) - (part.1 - part.0)).abs() < 1e-3);
        }
        assert_eq!(camera((0., 1.), 0.5), (0., 1.));
    }

    #[test]
    fn the_days_ahead_hold_what_is_left() {
        let days = ahead(100., 30., 9);
        assert_eq!(days, [30., 30., 30., 10.]);
        assert_eq!(days_left(100, 30.), days.len() as i32);
        // No room for all of them, nothing left, and an even end.
        assert_eq!(ahead(100., 30., 2), [30., 30.]);
        assert!(ahead(0., 30., 5).is_empty());
        assert_eq!((ahead(90., 30., 9).len(), days_left(90, 30.)), (3, 3));
    }

    #[test]
    fn everybody_gets_a_place() {
        assert_eq!(share_out(&[1., 1., 2.], 100., 10., 1000.), [25., 25., 50.]);
        // The smallest one is lifted, the others share the rest by their weight.
        assert_eq!(share_out(&[1., 30., 60.], 100., 10., 1000.), [10., 30., 60.]);
        // Nobody is a block, and what is left stays free.
        assert_eq!(share_out(&[3., 1.], 300., 28., 90.), [90., 90.]);
        assert_eq!(share_out(&[], 300., 28., 90.), [0.; 0]);
        // More than there is room for: everybody has the least.
        assert_eq!(share_out(&[5., 1., 1.], 60., 28., 90.), [28., 28., 28.]);
    }

    #[test]
    fn a_ribbon_of_one_book_after_the_other() {
        let columns = [&[][..], &[(1, 60.), (2, 30.)], &[(1, 10.)], &[(2, 40.), (1, 5.)], &[], &[]].map(column);
        assert_eq!(runs(&columns), [0..1, 1..3, 3..4, 4..6]);
        assert_eq!(together(columns.iter().map(|column| &column.parts)), [(1, 75.), (2, 70.)]);
        assert!(runs(&[]).is_empty());
        // Weeks of a month that begins on a Tuesday, and of one that begins on a Monday.
        assert_eq!(cut(31, (6..31).step_by(7)), [0..6, 6..13, 13..20, 20..27, 27..31]);
        assert_eq!(cut(28, (0..28).step_by(7)), [0..7, 7..14, 14..21, 21..28]);
    }

    #[test]
    fn a_shorter_time_has_its_place_in_a_longer_one() {
        let columns = [(20261101, 20261130), (20261201, 20261231)].map(|days| Column { days, ..column(&[]) });
        assert_eq!([20261101, 20261116, 20261201].map(|date| at(&columns, date)), [Some(0.), Some(0.5), Some(1.)]);
        // Beside the columns too: a week may begin in the month before.
        assert_eq!([20270101, 20261002].map(|date| at(&columns, date)), [Some(2.), Some(-1.)]);
        assert_eq!([20261231, 20270101].map(|date| holder(&columns, date)), [Some(1), None]);
        assert_eq!(at(&[], 20261222), None);
    }
}
