//! The left field: a book, its light on the day when it ends, its last days.
use super::{
    brush::{figures, painted},
    right::label,
    scene,
    swap::Swap,
    words,
};
use crate::{
    look::{MARGIN, Night, Seat, cover, figure, palette, state_words},
    model::{Book, BookDays, Day, Shelf, State},
    ui::{numbers, prelude::*},
};
use std::{ops::RangeInclusive, rc::Rc};

/// Width of the field, where its content begins and what stays free on its right.
pub const WIDE: f32 = 432.;
pub const LEFT: f32 = MARGIN;
const RIGHT: f32 = 24.;
const TOP: f32 = 64.;
const COVER: (f32, f32) = (204., 306.);
/// Lower edge of the cover: there the light leaves it. It is gone where the days begin.
const EDGE: f32 = TOP + COVER.1;
const DARK: f32 = 588.;
/// The lamp stands behind the cover; all edges of the light come from it.
const LAMP: (f32, f32) = (LEFT + COVER.0 / 2., 250.);
/// So many last days have room. When nine or ten are all there are, they find it too: a heading that counts them stands over them.
const DAYS: usize = 8;
const ALL_DAYS: usize = 10;
const BETWEEN: f32 = 6.;
/// Minutes a day that a forecast may ask for.
const PACE: RangeInclusive<f32> = 5. ..=240.;

/// Where the minutes a day of a forecast come from, as long as no hand is on them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Usual {
    /// This book in these weeks.
    Own,
    /// Other books in these weeks: this one has no days of its own yet.
    Reader,
    /// Nobody can know yet: the goal of the day.
    Goal,
}

/// When a book will end.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Forecast {
    /// Minutes a day.
    pub pace: u32,
    /// Those that hold when nobody has pulled them, and why these.
    pub usual: u32,
    pub from: Usual,
    pub day: u32,
}

impl Forecast {
    /// None for a book that is finished or has no text here. `wanted`: minutes that somebody chose; `reader`: those that this reader reads a
    /// day, whatever it is, 0 when nobody can know; `goal`: those that he wants to read.
    pub fn of(book: &Book, days: &BookDays, wanted: Option<f32>, (reader, goal): (u32, u32), today: u32) -> Option<Self> {
        if !book.here() || book.minutes_left == 0 {
            return None;
        }
        let (usual, from) = match (days.pace, reader) {
            (1.., _) => (days.pace, Usual::Own),
            (_, 1..) => (reader, Usual::Reader),
            _ => (goal.max(*PACE.start() as u32), Usual::Goal),
        };
        let pace = wanted.map_or(usual, |wanted| wanted.round() as u32);
        Some(Self { pace, usual, from, day: numbers::shift(today, scene::days_left(book.minutes_left, pace as f32)) })
    }

    pub fn is_usual(&self) -> bool {
        self.usual == self.pace
    }
}

/// Minutes that belong to a drag from `start` by so many units: the same way always doubles them.
pub fn dragged(start: f32, by: f32) -> f32 {
    snapped(start * (by / 170.).exp())
}

/// Minutes that are said without a fuss: every one up to an hour, then every fifth.
pub fn snapped(minutes: f32) -> f32 {
    let minutes = minutes.clamp(*PACE.start(), *PACE.end());
    if minutes < 60. { minutes.round() } else { (minutes / 5.).round() * 5. }
}

/// Where the reader is, in the numbers that the book itself has: a series often goes on counting from volume to volume.
fn chapter_told(book: &Book) -> SharedString {
    let (now, all) = (book.section_now(), book.sections.len());
    let number = |i: usize| book.sections.get(i).and_then(|chapter| chapter.heading.number);
    let left = (now + 1..all).filter(|&i| number(i).is_some()).count();
    match number(now) {
        Some(n) if n as usize != now + 1 && left == 0 => fill("stats.chapter.last", &[("n", &n.to_string())]),
        Some(n) if n as usize != now + 1 => fill("stats.chapter.far", &[("n", &n.to_string()), ("left", &left.to_string())]),
        // The cover, a prologue: it is not the first chapter.
        None if left > 0 => plural("stats.chapter.before", left as u64),
        _ => fill("stats.chapter", &[("n", &(now + 1).to_string()), ("all", &all.to_string())]),
    }
}

/// A column of the left field.
#[derive(Clone, PartialEq, Debug)]
pub struct Column {
    pub date: u32,
    pub seconds: f32,
    /// As they are said.
    pub minutes: u32,
    pub words: usize,
    /// It is still to come: so much will be read when the forecast is right.
    pub ahead: bool,
}

impl Column {
    /// What was read on this day, or what will be.
    pub fn say(&self) -> SharedString {
        let time = numbers::span(self.minutes);
        match self.minutes {
            _ if self.ahead => fill("ui.more", &[("time", &time)]),
            0 => t("ui.not.read"),
            _ => fill("stats.day.read", &[("time", &time), ("words", &words::words(self.words))]),
        }
    }
}

/// The last days with a book, up to today while it is being read. A book with only a few of them shows the days that come too.
pub fn columns(days: &[Day], goes_on: bool, forecast: Option<(f32, f32)>, today: u32) -> Vec<Column> {
    let column = |date: u32, seconds: f32, words: usize, ahead: bool| Column {
        date,
        seconds: words::drawn(seconds),
        minutes: words::minutes(seconds),
        words,
        ahead,
    };
    let mut all: Vec<Column> = days.iter().map(|day| column(day.date, day.read.seconds as f32, day.read.words, false)).collect();
    while let Some(last) = all.last().map(|column| column.date)
        && goes_on
        && (1..DAYS as i32).contains(&numbers::between(last, today))
    {
        all.push(column(numbers::shift(last, 1), 0., 0, false));
    }
    let mut all = if all.len() <= ALL_DAYS { all } else { all.split_off(all.len() - DAYS) };
    if let Some((left, pace)) = forecast.filter(|_| all.last().is_none_or(|last| last.date == today)) {
        // The days that come begin tomorrow, here as in the large chart and for the date over both. Of a book that nobody has begun today
        // stands before them all the same.
        if all.is_empty() {
            all.push(column(today, 0., 0, false));
        }
        let coming = scene::ahead(left, pace, DAYS.saturating_sub(all.len())).into_iter().enumerate();
        all.extend(coming.map(|(i, minutes)| column(numbers::shift(today, 1 + i as i32), minutes * 60., 0, true)));
    }
    all
}

/// The state of the field.
pub struct Side {
    book: Swap<usize>,
    percent: Glide,
    /// Minutes a day that somebody chose.
    pub wanted: Option<f32>,
    /// The minutes a drag began with, and where it took hold.
    pub grabbed: Option<(f32, f32)>,
    /// The day under the mouse.
    pub day: Option<usize>,
}

impl Side {
    pub fn new(book: usize, percent: f32) -> Self {
        Self { book: Swap::new(book, 300), percent: Glide::new(percent, 9.), wanted: None, grabbed: None, day: None }
    }

    pub fn show(&mut self, book: usize, percent: f32) {
        if book != self.book.now {
            self.book.show(book);
            (self.wanted, self.grabbed, self.day) = (None, None, None);
        }
        self.percent.to(percent);
    }

    pub fn moving(&mut self) -> [&mut dyn Moves; 2] {
        [&mut self.book, &mut self.percent]
    }

    pub fn book(&self) -> usize {
        self.book.now
    }

    /// The book whose words are seen now, and how much.
    pub fn words(&self) -> (usize, f32) {
        let (book, share) = self.book.seen();
        (*book, share)
    }

    /// Where the cover stands.
    pub fn seat(&self) -> Seat {
        let book = self.book.now;
        Seat { book, place: [LEFT, TOP, COVER.0, COVER.1], open: 0., light: palette::veil(book, false), lying: None }
    }

    /// The covers on each other: the new one appears over the old one. `away`: it is on its way between two screens.
    pub fn covers(&self, kit: &crate::app::Kit, away: bool, c: &Night, window: &Window, cx: &mut App) -> Div {
        let share = self.book.share();
        let mut both = div().absolute().size_full().when(away, |both| both.invisible());
        if share < 1. {
            both = both.child(at(0., 0.).child(cover(kit, self.book.before, COVER.0, COVER.1, window, cx)));
        }
        let both = both.child(at(0., 0.).opacity(share).child(cover(kit, self.book.now, COVER.0, COVER.1, window, cx)));
        let foot = at(0., COVER.1).w_full().h(px(3.)).bg(c.rim);
        at(LEFT, TOP).w(px(COVER.0)).h(px(COVER.1)).child(both).child(foot)
    }

    /// Percent, time and speed beside the cover. `light`: what stands large in the light under it is not said here a second time.
    pub fn facts(&self, shelf: &Shelf, days: &BookDays, light: Large, wide: f32, c: &Night, cx: &App) -> Div {
        let (index, share) = self.words();
        let empty = Book::default();
        let book = shelf.books.get(index).unwrap_or(&empty);
        let (known, finished) = (book.here(), book.state == State::Finished);
        let room = wide - LEFT - COVER.0 - 20. - 12.;
        // The notes at the end are not missed.
        let percent = numbers::percent(if finished { 100. } else { self.percent.number() });
        let size = [78., 66., 56.].into_iter().find(|size| Face::Narrow.width(900., &percent, cx) * size <= room).unwrap_or(48.);

        let chapter = (!book.chapters.is_empty())
            .then(|| if finished { plural("ui.chapters", book.chapter_count() as u64) } else { chapter_told(book) });
        let fact = |y: f32, number: SharedString, words: SharedString| {
            at(0., y).child(figure(34., 32., number).text_color(c.title)).child(label(words).text_color(c.soft))
        };
        let speed = if days.words_per_minute > 0 { days.words_per_minute } else { book.words_per_minute };
        let mut facts = Vec::new();
        if book.spent > 0 && light != Large::Time {
            // Some minutes of a book that was read elsewhere are not what was read of it.
            facts.push((numbers::span(book.spent), t(if known && !book.is_timed() { "stats.counted" } else { "ui.done" })));
        }
        if finished && light != Large::Words {
            facts.push((numbers::amount_short(book.words as u64), t("stats.long")));
        } else if known && !finished {
            facts.push((numbers::span(book.minutes_left), t("ui.left")));
        }
        if speed > 0 && (known || book.spent > 0) {
            facts.push((plural("ui.words", speed as u64), t("stats.speed")));
        }
        if let Some((pages, _)) = words::paper(book.words).filter(|_| light == Large::Time) {
            facts.push((plural("stats.pages", pages), t("stats.on.paper")));
        }
        let first = known.then(|| {
            div()
                .child(div().h(px(64.)).child(figure(size, 62., percent).text_color(c.lamp)))
                .children(chapter.map(|words| label(words).text_color(c.soft)))
        });
        let from = if known { 106. } else { 0. };
        at(LEFT + COVER.0 + 20., TOP)
            .opacity(share)
            .whitespace_nowrap()
            .children(first)
            .children(facts.into_iter().enumerate().map(|(i, (number, words))| fact(from + i as f32 * 74., number, words)))
    }

    /// The columns of the last days, `wide` and `high`, with their minutes over them and their dates under them.
    /// `lit`: the days that are told about; the others step back.
    pub fn days(
        &self,
        days: Rc<[Column]>,
        lit: Option<Rc<[bool]>>,
        today: u32,
        (wide, high): (f32, f32),
        c: &Night,
    ) -> impl IntoElement + use<> {
        let share = self.words().1;
        let (c, under) = (*c, self.day);
        painted(move |brush| {
            // What is still to come does not stand as high as what was read.
            let most = days.iter().map(|day| if day.ahead { day.seconds * 1.7 } else { day.seconds }).fold(20. * 60., f32::max);
            let (step, own) = steps(wide, days.len(), DAYS);
            for (i, &Column { date, seconds, minutes, ahead, .. }) in days.iter().enumerate() {
                let back = if lit.as_ref().is_some_and(|lit| !lit[i]) { 0.6 } else { 0. };
                let (x, on) = (i as f32 * step, under == Some(i));
                let (tall, now) = ((seconds / most * (high - 50.) * share).max(2.), date == today);
                let top = high - 24. - tall;
                if ahead {
                    brush.rect([x, top, own, tall], if on { c.beam.mix(c.core, 0.5) } else { c.beam });
                    brush.rect([x, top, own, 2.], c.rim);
                }
                let ground = if ahead {
                    gpui::transparent_black().into()
                } else if minutes == 0 {
                    c.well.into()
                } else if now || on {
                    if on { c.lamp.mix(c.text, 0.25) } else { c.lamp.mix(c.room, back) }.into()
                } else {
                    // A gradient spans its own rectangle, so every column begins in the light and ends in the dark.
                    linear_gradient(180., linear_color_stop(c.open.mix(c.room, back), 0.), linear_color_stop(c.core.mix(c.room, back), 1.))
                };
                brush.rect([x, top, own, tall], ground);
                let ink = if now {
                    c.lamp
                } else if on {
                    c.title
                } else {
                    c.soft
                };
                if minutes > 0 && !ahead {
                    let said = SharedString::from(minutes.to_string());
                    brush.words(&said, x + own / 2., top - 26., TextAlign::Center, figures(22., 26.), ink.mix(c.room, back).opacity(share));
                }
                let ink = if now || on { c.text } else { c.quiet };
                let day = SharedString::from((date % 100).to_string());
                brush.words(&day, x + own / 2., high - 24., TextAlign::Center, figures(18., 24.), ink.opacity(share));
            }
        })
    }

    pub fn day_at(x: f32, wide: f32, count: usize) -> Option<usize> {
        let i = (x / steps(wide, count, DAYS).0).floor();
        (i >= 0. && (i as usize) < count).then_some(i as usize)
    }
}

/// How far one of so many columns is from the next, and how wide it is. They are never wider than `least` of them would be.
pub fn steps(wide: f32, count: usize, least: usize) -> (f32, f32) {
    let step = (wide + BETWEEN) / count.max(least) as f32;
    (step, step - BETWEEN)
}

/// What stays for the content of a field of this width.
pub fn inner(wide: f32) -> f32 {
    wide - LEFT - RIGHT
}

/// The light that falls out of the cover into the night: a wide plane, and the same light once more on a narrower one, drawn twice.
/// Together they fall off fast at first and slowly later, as light does. `power` is how strong it is, 1 as in the sketch.
pub fn light(power: f32, c: &Night) -> Drawing {
    let plane = |inset: f32| {
        let (from, to) = (LEFT + inset, LEFT + COVER.0 - inset);
        // Where the edges of the light are when it is gone.
        let falls = |edge: f32| LAMP.0 + (edge - LAMP.0) / (EDGE - LAMP.1) * (DARK - LAMP.1);
        format!("M{from} {EDGE}L{to} {EDGE}L{} {DARK}L{} {DARK}Z", falls(to), falls(from))
    };
    let (beam, core) = (c.beam.opacity(power.min(1.)), c.core.opacity((0.6 * power).min(0.9)));
    let fall = |from: Hsla, gone: f32| linear_gradient(180., linear_color_stop(from, 0.), linear_color_stop(from.opacity(0.), gone));
    let mut light = Drawing::new();
    light.fill(&plane(0.), fall(beam, 1.));
    light.fill(&plane(12.), fall(core, 0.5));
    light.fill(&plane(12.), fall(core, 1.));
    light
}

/// What the large line in the light is about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Large {
    Day,
    /// The time that a book took, or its words: nobody knows the day on which it was finished.
    Time,
    Words,
    /// Nothing is known of this book.
    Nothing,
}

/// What stands in the light: three lines about the end of a book.
#[derive(PartialEq, Debug)]
pub struct Ending {
    pub above: SharedString,
    pub large: SharedString,
    pub about: Large,
    /// None when the days ahead are known: then `Forecast` says how many minutes, and the hand may change them.
    pub below: Option<SharedString>,
}

/// On how many days somebody read, and how long on each of them; None when more was read of the book than these days hold.
fn in_days(read: &[Day], spent: u32) -> Option<SharedString> {
    let minutes: Vec<u32> = read.iter().map(|day| (day.read.seconds / 60. + 1e-3) as u32).filter(|minutes| *minutes > 0).collect();
    let (all, count) = (minutes.iter().sum::<u32>(), minutes.len() as u32);
    let whole = count > 0 && all + count + spent / 20 >= spent;
    whole.then(|| plural_with("stats.in.days", u64::from(count), &[("span", &numbers::span(all / count))]))
}

impl Ending {
    /// `read`: the days that belong to its reading; `ended`: the day on which it was finished, when somebody knows it.
    pub fn of(book: &Book, read: &[Day], ended: Option<u32>, forecast: Option<Forecast>, today: u32) -> Self {
        let title = |key: &str| fill(key, &[("title", &book.short.clone())]);
        let day = |above, large, below| Self { above, large, about: Large::Day, below };
        if let Some(forecast) = forecast {
            return day(title("stats.finish"), words::finish(forecast.day, today), None);
        }
        let took = (book.spent > 0).then(|| fill("stats.took", &[("span", &numbers::span(book.spent))]));
        match (book.state, ended.or(read.last().map(|day| day.date))) {
            (State::Finished, Some(end)) => day(title("stats.finished"), numbers::when(end, today), in_days(read, book.spent).or(took)),
            (State::Finished, None) if book.is_timed() => {
                let evenings = (book.spent + 30) / 60;
                let below = (evenings > 1).then(|| plural("stats.evenings", u64::from(evenings)));
                Self { above: title("stats.finished"), large: numbers::span(book.spent), about: Large::Time, below }
            }
            (State::Finished, None) => {
                let large = fill("stats.amount", &[("n", &numbers::amount_short(book.words as u64))]);
                let below = words::paper(book.words).map(|(pages, _)| plural("stats.as.paper", pages));
                Self { above: title("stats.finished"), large, about: Large::Words, below }
            }
            (_, Some(last)) => day(t("stats.last"), numbers::when(last, today), in_days(read, book.spent).or(took)),
            _ if book.spent > 0 => Self { above: t("stats.with.it"), large: numbers::span(book.spent), about: Large::Time, below: None },
            (State::Cloud, _) => {
                let below = Some(t("stats.fetch.soon"));
                Self { above: title("stats.named"), large: sentence(&state_words(book)), about: Large::Nothing, below }
            }
            _ => Self { above: SharedString::default(), large: SharedString::default(), about: Large::Nothing, below: None },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        book::{Chapter, Heading},
        model::{Counters, days_until, read_days},
    };

    fn read(days: &[(u32, f64)]) -> Vec<Day> {
        days.iter().map(|&(date, seconds)| Day { date, read: Counters { seconds, words: 10 } }).collect()
    }

    fn with_pace(pace: u32) -> BookDays {
        BookDays {
            total: Counters::default(),
            minutes: 60,
            words_per_minute: 200,
            days: Vec::new(),
            active_days: 0,
            best_day: None,
            hours: Vec::new(),
            devices: Vec::new(),
            pace,
            undated: Counters::default(),
        }
    }

    #[test]
    fn a_forecast_follows_the_hand() {
        let book = Book { minutes_left: 460, state: State::Reading, ..Book::default() };
        let days = with_pace(30);
        let of = |wanted| Forecast::of(&book, &days, wanted, (45, 60), 20261222).unwrap();
        assert_eq!((of(None).day, of(None).is_usual(), of(None).pace), (20270107, true, 30));
        assert_eq!((of(Some(60.)).day, of(Some(60.)).is_usual(), of(Some(60.)).usual), (20261230, false, 30));
        assert_eq!(of(Some(30.)), of(None));
        assert_eq!(Forecast::of(&Book { minutes_left: 0, ..book }, &days, None, (45, 60), 20261222), None);
    }

    #[test]
    fn a_book_without_days_ends_at_the_pace_of_the_reader_or_at_his_goal() {
        // Fifteen hours are left of a book of which fifteen were read before there were days.
        let book = Book { minutes_left: 880, spent: 901, state: State::Reading, ..Book::default() };
        let of = |own, reader, goal| Forecast::of(&book, &with_pace(own), None, (reader, goal), 20261224).unwrap();
        assert_eq!(of(0, 45, 60), Forecast { pace: 45, usual: 45, from: Usual::Reader, day: 20270113 });
        assert_eq!(of(0, 0, 60), Forecast { pace: 60, usual: 60, from: Usual::Goal, day: 20270108 });
        assert_eq!((of(20, 45, 60).from, of(0, 0, 1).pace), (Usual::Own, 5));
    }

    #[test]
    fn a_finished_book_has_a_day_or_its_hours_or_its_words() {
        let book = Book { state: State::Finished, spent: 1388, counted: 200_000, words: 247_000, ..Book::default() };
        let days = read(&[(20260917, 1200.), (20260918, 1800.), (20261222, 600.)]);
        let of = |book: &Book, ended| Ending::of(book, days_until(&days, ended), ended, None, 20261224);
        // What was read in it after its end belongs neither to the days nor to the sentence.
        let known = of(&Book { spent: 52, ..book.clone() }, Some(20260918));
        assert_eq!((known.about, known.large), (Large::Day, numbers::when(20260918, 20261224)));
        assert_eq!(known.below, Some(plural_with("stats.in.days", 2, &[("span", &numbers::span(25))])));
        // More hours than these days hold: then nobody says on how many days it was read.
        assert_eq!(of(&book, Some(20260918)).below, Some(fill("stats.took", &[("span", &numbers::span(1388))])));
        let unknown = of(&book, None);
        assert_eq!((unknown.about, unknown.large, unknown.below), (Large::Time, numbers::span(1388), Some(plural("stats.evenings", 23))));
        // Read elsewhere: sixteen minutes are not its time.
        let elsewhere = of(&Book { spent: 16, counted: 2000, ..book }, None);
        assert_eq!((elsewhere.about, elsewhere.large.contains("247")), (Large::Words, true));
        // Only its name is known, or where it lies.
        let nothing = |state| Ending::of(&Book { state, ..Book::default() }, &[], None, None, 20261224);
        assert_eq!((nothing(State::Gone).about, nothing(State::Gone).large.is_empty()), (Large::Nothing, true));
        assert_eq!((nothing(State::Cloud).about, nothing(State::Cloud).large.is_empty()), (Large::Nothing, false));
    }

    #[test]
    fn a_chapter_has_the_number_that_the_book_gives_it() {
        let chapters = |numbers: &[Option<u32>]| {
            let heading = |number: Option<u32>| Heading { number, ..Heading::default() };
            Chapter::list(numbers.iter().map(|&number| (heading(number), 100, 20)))
        };
        let of = |numbers: &[Option<u32>], at: usize| {
            let all = chapters(numbers);
            chapter_told(&Book { sections: all.clone(), chapters: all, place: (at, 0).into(), ..Book::default() })
        };
        assert_eq!(of(&[Some(1), Some(2), Some(3)], 1), fill("stats.chapter", &[("n", "2"), ("all", "3")]));
        // The third volume goes on counting; its last chapter is the last one; a prologue is no first chapter.
        assert_eq!(of(&[Some(350), Some(351), Some(352)], 1), fill("stats.chapter.far", &[("n", "351"), ("left", "1")]));
        assert_eq!(of(&[Some(350), Some(351), Some(352)], 2), fill("stats.chapter.last", &[("n", "352")]));
        assert_eq!(of(&[None, Some(1), Some(2)], 0), plural("stats.chapter.before", 2));
        assert_eq!(of(&[None, None], 0), fill("stats.chapter", &[("n", "1"), ("all", "2")]));
    }

    #[test]
    fn a_drag_changes_the_minutes_smoothly() {
        assert_eq!((dragged(30., 0.), dragged(30., -4000.), dragged(30., 4000.)), (30., 5., 240.));
        assert!(dragged(30., 100.) > 45. && dragged(30., 100.) < 60.);
        assert_eq!((snapped(59.6), snapped(63.), snapped(17.4)), (60., 65., 17.));
    }

    #[test]
    fn the_last_days_end_today_while_a_book_is_read() {
        let dates = |days: &[Day]| columns(read_days(days), true, None, 20261222).iter().map(|day| day.date).collect::<Vec<_>>();
        assert_eq!(dates(&read(&[(20261219, 60.), (20261220, 60.)])), [20261219, 20261220, 20261221, 20261222]);
        // Finished long ago: its own last days.
        assert_eq!(dates(&read(&[(20261130, 60.), (20261201, 60.)])), [20261130, 20261201]);
        let long: Vec<(u32, f64)> = (1..=22).map(|day| (20261200 + day, 60.)).collect();
        assert_eq!((dates(&read(&long)).len(), dates(&read(&long))[0]), (8, 20261215));
        // Nine or ten days are all shown when there are no more.
        assert_eq!([9, 10, 11].map(|count| dates(&read(&long[22 - count..])).len()), [9, 10, 8]);
        assert!(dates(&read(&[])).is_empty());
        // A finished book ends with its last page, and a look into it is no reading, however long it was.
        let looked_into = read(&[(20261219, 600.), (20261220, 0.), (20261222, 12.)]);
        assert_eq!(columns(read_days(&looked_into), false, None, 20261222).len(), 1);
        let looked_into = read(&[(20261219, 600.), (20261220, 0.), (20261222, 900.)]);
        assert_eq!((days_until(&looked_into, Some(20261219)).len(), days_until(&looked_into, None).len()), (1, 0));
        // Two days with a new book, and what comes: ninety minutes by thirty.
        let young = columns(&read(&[(20261221, 600.), (20261222, 600.)]), true, Some((90., 30.)), 20261222);
        let seen: Vec<_> = young.iter().map(|day| (day.date, day.ahead)).collect();
        assert_eq!(seen, [(20261221, false), (20261222, false), (20261223, true), (20261224, true), (20261225, true)]);
        // Not begun: the first day is today.
        assert_eq!(columns(&read(&[]), false, Some((900., 30.)), 20261222)[0].date, 20261222);
    }

    /// The date in the largest letters, the small chart under it and the large one beside it tell of the same day.
    #[test]
    fn a_book_ends_on_one_day_everywhere() {
        let today = 20261224;
        for (left, pace) in [(9, 3), (100, 23), (8, 60), (1, 5), (180, 30), (16, 5)] {
            let book = Book { minutes_left: left, state: State::Reading, ..Book::default() };
            let end = Forecast::of(&book, &with_pace(pace), None, (0, 60), today).unwrap().day;
            for days in [read(&[]), read(&[(today, 600.)]), read(&[(20261223, 600.)])] {
                let all = columns(&days, true, Some((left as f32, pace as f32)), today);
                let last = all.last().unwrap();
                assert!(last.ahead && last.date == end, "{left} minutes by {pace}: {} and {end}", last.date);
                assert_eq!(all.iter().filter(|day| day.ahead).count(), scene::days_left(left, pace as f32) as usize);
            }
        }
    }
}
