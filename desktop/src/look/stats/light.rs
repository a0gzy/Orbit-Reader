//! One thing lies under the mouse, and everything on the screen that knows something about it answers. A `Light` says which
//! reading is meant, in words that every chart understands: days, hours, a book, a device. What was read in it is added up from
//! the smallest pieces, so ring, columns, hours, pile and the words in the middle always tell the same.
use super::scene::{Parts, main_book};
use crate::{
    model::{Device, Piece},
    ui::numbers,
};
use std::{collections::BTreeMap, rc::Rc};

/// Which reading is meant. Whatever is not said is not asked for.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Light {
    /// The first and the last day.
    pub days: Option<(u32, u32)>,
    /// Or single days, in their order.
    pub some: Option<Rc<[u32]>>,
    pub book: Option<usize>,
    pub device: Option<Device>,
    /// An hour of the day, and how many from there on, also over midnight.
    pub hours: Option<(u32, u32)>,
    pub weekday: Option<usize>,
}

impl Light {
    pub fn days(from: u32, to: u32) -> Self {
        Self { days: Some((from, to)), ..Self::default() }
    }

    /// Whether this day has a part in it, as far as days are asked for.
    pub fn has_day(&self, date: u32) -> bool {
        self.days.is_none_or(|(from, to)| (from..=to).contains(&date))
            && self.some.as_ref().is_none_or(|some| some.binary_search(&date).is_ok())
            && self.weekday.is_none_or(|weekday| numbers::weekday(date) == weekday)
    }

    pub fn has_hour(&self, hour: u32) -> bool {
        self.hours.is_none_or(|(from, count)| (hour + 24 - from) % 24 < count)
    }

    pub fn holds(&self, piece: &Piece) -> bool {
        self.has_hour(piece.hour)
            && self.book.is_none_or(|book| book == piece.book)
            && self.device.is_none_or(|device| device == piece.device)
            && self.has_day(piece.date)
    }

    pub fn is_one_day(&self) -> bool {
        self.days.is_some_and(|(from, to)| from == to)
    }

    /// Whether it means whole days: then a day is lit as it is, and not only a part of it.
    pub fn is_of_days(&self) -> bool {
        self.book.is_none() && self.device.is_none() && self.hours.is_none()
    }
}

/// Days in a row: the first one, the last one, how many.
pub type Stretch = (u32, u32, u32);

/// Reading that belongs to a light, added up.
#[derive(Clone, Debug, Default)]
pub struct Sum {
    pub seconds: f64,
    pub words: usize,
    /// Seconds of every day that has some, and the book that was read longest on it.
    pub days: BTreeMap<u32, (f32, usize)>,
    pub hours: [f32; 24],
    /// Of the devices, in their order.
    pub devices: [f32; 4],
    /// The book that was read longest in every hour.
    pub in_hours: [Option<usize>; 24],
    /// The longest first.
    pub books: Parts,
}

/// So many seconds make a day of reading, as in the core.
const ACTIVE: f32 = 59.95;

fn add(parts: &mut Parts, book: usize, seconds: f32) {
    match parts.iter_mut().find(|part| part.0 == book) {
        Some(part) => part.1 += seconds,
        None => parts.push((book, seconds)),
    }
}

impl Sum {
    /// What both lights hold: the one of the period, and the one under the mouse or of a chosen book.
    pub fn of(pieces: &[Piece], lights: &[&Light]) -> Self {
        // The pieces stand in the order of time: only those of the days that are asked for are looked at.
        let first = lights.iter().filter_map(|light| light.days).map(|days| days.0).max().unwrap_or(0);
        let last = lights.iter().filter_map(|light| light.days).map(|days| days.1).min().unwrap_or(u32::MAX);
        let from = pieces.partition_point(|piece| piece.date < first);
        let to = pieces.partition_point(|piece| piece.date <= last).max(from);
        let mut sum = Self::default();
        let (mut hours, mut day): ([Parts; 24], Parts) = Default::default();
        let mut date = 0;
        let close = |day: &mut Parts, date: u32, sum: &mut Self| {
            if let Some(book) = main_book(day) {
                sum.days.insert(date, (day.iter().map(|part| part.1).sum(), book));
                day.clear();
            }
        };
        for piece in pieces[from..to].iter().filter(|piece| lights.iter().all(|light| light.holds(piece))) {
            if piece.date != date {
                close(&mut day, date, &mut sum);
                date = piece.date;
            }
            let seconds = piece.read.seconds as f32;
            sum.seconds += piece.read.seconds;
            sum.words += piece.read.words;
            sum.hours[piece.hour as usize % 24] += seconds;
            sum.devices[piece.device as usize] += seconds;
            add(&mut hours[piece.hour as usize % 24], piece.book, seconds);
            add(&mut day, piece.book, seconds);
            add(&mut sum.books, piece.book, seconds);
        }
        close(&mut day, date, &mut sum);
        sum.in_hours = std::array::from_fn(|hour| main_book(&hours[hour]));
        sum.books.sort_by(|a, b| b.1.total_cmp(&a.1));
        sum
    }

    pub fn on(&self, date: u32) -> f32 {
        self.days.get(&date).map_or(0., |day| day.0)
    }

    pub fn between(&self, from: u32, to: u32) -> f32 {
        self.days.range(from..=to).map(|(_, day)| day.0).sum()
    }

    /// Days with at least a minute.
    pub fn active(&self) -> u32 {
        self.days.values().filter(|day| day.0 >= ACTIVE).count() as u32
    }

    /// The longest row of days; of two that are as long the later one.
    pub fn longest_row(&self) -> Option<Stretch> {
        let (mut best, mut run): (Option<Stretch>, Stretch) = (None, (0, 0, 0));
        for (&date, _) in self.days.iter().filter(|(_, day)| day.0 >= ACTIVE) {
            run = if run.2 > 0 && numbers::shift(run.1, 1) == date { (run.0, date, run.2 + 1) } else { (date, date, 1) };
            if best.is_none_or(|best| run.2 >= best.2) {
                best = Some(run);
            }
        }
        best
    }

    /// The day with the most reading.
    pub fn best_day(&self) -> Option<(u32, f32)> {
        self.days.iter().map(|(&date, day)| (date, day.0)).max_by(|a, b| a.1.total_cmp(&b.1)).filter(|day| day.1 >= ACTIVE)
    }

    /// The hours in a row, at most three, with the most reading: the first one, how many, their share. Empty ends are no habit.
    pub fn best_hours(&self) -> Option<(u32, u32, f32)> {
        let all: f32 = self.hours.iter().sum();
        if all < ACTIVE {
            return None;
        }
        let read = |hour: u32| self.hours[hour as usize % 24];
        let three = |from: u32| (0..3).map(|n| read(from + n)).sum::<f32>();
        let mut from = (0..24).rev().max_by(|&a, &b| three(a).total_cmp(&three(b)))?;
        let (share, mut count) = (three(from) / all, 3);
        while count > 1 && read(from) < ACTIVE {
            (from, count) = (from + 1, count - 1);
        }
        while count > 1 && read(from + count - 1) < ACTIVE {
            count -= 1;
        }
        Some((from % 24, count, share))
    }
}

const NICE: [u32; 18] = [1, 2, 3, 5, 10, 15, 20, 30, 45, 60, 90, 120, 150, 180, 240, 300, 420, 600];

/// Minutes that divide the four shades of the ring. They follow the days of this reader, as on the tablet: the strongest shade is
/// for the one day in ten that was long, or the ring would be all of one shade for somebody who reads a lot.
pub fn bounds(days: impl Iterator<Item = f32>) -> [u32; 3] {
    let mut read: Vec<f32> = days.filter(|seconds| *seconds >= ACTIVE).map(|seconds| seconds / 60.).collect();
    if read.is_empty() {
        return [15, 30, 60];
    }
    read.sort_by(f32::total_cmp);
    let mut last = 0;
    [0.3, 0.62, 0.9].map(|share| {
        let minutes = read[((read.len() - 1) as f32 * share) as usize];
        let away = |nice: u32| (nice as f32 / minutes - 1.).abs().min(9.);
        let mut nice = NICE.into_iter().min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(1);
        // Every shade needs a stretch of its own, also when all days are alike.
        if nice <= last {
            nice = NICE.into_iter().find(|nice| *nice > last).unwrap_or(last + 60);
        }
        last = nice;
        nice
    })
}

/// 0 for less than a minute, 1 to 4 for the shades.
pub fn shade(seconds: f32, bounds: [u32; 3]) -> usize {
    if seconds < ACTIVE { 0 } else { 1 + bounds.iter().filter(|bound| seconds + 0.05 >= **bound as f32 * 60.).count() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Counters;

    fn piece(date: u32, hour: u32, book: usize, minutes: f64) -> Piece {
        let read = Counters { seconds: minutes * 60., words: (minutes * 200.) as usize };
        Piece { date, hour, book, device: if book == 0 { Device::Phone } else { Device::Computer }, read }
    }

    fn pieces() -> Vec<Piece> {
        vec![
            piece(20261201, 8, 0, 10.),
            piece(20261201, 21, 1, 30.),
            piece(20261202, 21, 0, 20.),
            piece(20261202, 22, 0, 5.),
            piece(20261204, 21, 1, 45.),
            piece(20261205, 0, 1, 15.),
        ]
    }

    #[test]
    fn a_light_adds_up_what_it_means() {
        let (all, whole) = (pieces(), Light::default());
        let sum = Sum::of(&all, &[&whole]);
        assert_eq!((sum.seconds, sum.active(), sum.books[0]), (125. * 60., 4, (1, 5400.)));
        assert_eq!((sum.on(20261201), sum.on(20261203), sum.between(20261202, 20261204)), (2400., 0., 4200.));
        assert_eq!((sum.days[&20261201].1, sum.in_hours[21], sum.in_hours[3]), (1, Some(1), None));
        assert_eq!(sum.devices, [2100., 0., 0., 5400.]);
        // The days of the period and the hours under the mouse.
        let (first, late) = (Light::days(20261201, 20261202), Light { hours: Some((21, 1)), ..Light::default() });
        let lit = Sum::of(&all, &[&first, &late]);
        assert_eq!((lit.seconds, lit.active(), lit.words), (50. * 60., 2, 10_000));
        // A book, a device, a weekday (the fourth was a Friday), single days.
        let of = |light: Light| Sum::of(&all, &[&light]).seconds / 60.;
        assert_eq!(of(Light { book: Some(0), ..Light::default() }), 35.);
        assert_eq!(of(Light { device: Some(Device::Computer), ..Light::default() }), 90.);
        assert_eq!(of(Light { weekday: Some(4), ..Light::default() }), 45.);
        assert_eq!(of(Light { some: Some([20261201, 20261205].into()), ..Light::default() }), 55.);
        // Around midnight.
        assert_eq!(of(Light { hours: Some((22, 4)), ..Light::default() }), 20.);
        assert_eq!(Sum::of(&all, &[&Light::days(20270101, 20270131)]).seconds, 0.);
        assert_eq!(Sum::of(&all, &[&Light::days(20261203, 20261203), &Light::days(20261201, 20261202)]).seconds, 0.);
    }

    #[test]
    fn records_come_from_the_same_sums() {
        let sum = Sum::of(&pieces(), &[&Light::default()]);
        // Two rows of two days: the later one.
        assert_eq!((sum.longest_row(), sum.best_day()), (Some((20261204, 20261205, 2)), Some((20261204, 2700.))));
        assert_eq!(sum.best_hours().map(|best| (best.0, best.1)), Some((21, 2)));
        let nothing = Sum::default();
        assert_eq!((nothing.longest_row(), nothing.best_day(), nothing.best_hours()), (None, None, None));
        // Only one hour, right after midnight.
        let night = Sum::of(&[piece(20261201, 0, 0, 9.)], &[]);
        assert_eq!(night.best_hours(), Some((0, 1, 1.)));
    }

    #[test]
    fn shades_follow_the_days_of_the_reader() {
        let minutes = |list: &[f32]| bounds(list.iter().map(|minutes| minutes * 60.));
        assert_eq!((minutes(&[]), minutes(&[30.; 9])), ([15, 30, 60], [30, 45, 60]));
        let long: Vec<f32> = (1..=100).map(|day| day as f32 * 2.).collect();
        assert_eq!(minutes(&long), [60, 120, 180]);
        let of = |minutes: f32| shade(minutes * 60., [30, 45, 60]);
        assert_eq!([0.5, 1., 29.9, 30., 45., 300.].map(of), [0, 1, 1, 2, 3, 4]);
    }
}
