//! Sentences of the statistics: what a period is called, what a column says, when a book ends. The same words as in the mobile
//! app where both say the same thing.
use crate::{
    model::{Period, Report, Span},
    ui::{
        fill, numbers,
        numbers::{day_month, day_month_year, day_of, parts, shift, span, spoken, weekday},
        pick, plural, plural_with, sentence, t,
    },
};
use gpui::SharedString;

/// Seconds in full minutes, like everywhere in the program.
pub fn minutes(seconds: f32) -> u32 {
    ((seconds + 0.05) / 60.) as u32
}

/// What is drawn of some seconds. A time without a minute says that nobody read, so it is an empty one in every picture: in the ring, in the
/// columns, in the bands. The sums of longer times still count its seconds.
pub fn drawn(seconds: f32) -> f32 {
    if minutes(seconds) > 0 { seconds } else { 0. }
}

/// The first day of the month after this day.
pub fn next_month(date: u32) -> u32 {
    let (year, month, _) = parts(date);
    if month == 12 { (year + 1) * 10_000 + 101 } else { year * 10_000 + (month as u32 + 1) * 100 + 1 }
}

/// Under a column.
pub fn column(over: Span, key: u32) -> SharedString {
    match over {
        Span::Day => key.to_string().into(),
        Span::Week => fill("stats.column.day", &[("weekday", &pick("ui.weekdays.short", weekday(key))), ("day", &(key % 100).to_string())]),
        Span::Month => (key % 100).to_string().into(),
        // Every January says which year begins.
        Span::All if key % 100 == 1 => (key / 100).to_string().into(),
        Span::Year | Span::All => pick("ui.months.short", (key % 100).max(1) as usize - 1),
    }
}

/// Over a column, where there is room: minutes of an hour, time of a day, hours of a month.
pub fn value(over: Span, seconds: f64, whole: u32) -> Option<SharedString> {
    match over {
        _ if whole == 0 => None,
        Span::Day => Some(whole.to_string().into()),
        Span::Week => Some(span(whole)),
        Span::Month => None,
        Span::Year | Span::All => {
            let hours = seconds as f32 / 3600.;
            let hours = if hours < 9.95 { numbers::decimal(hours) } else { (hours.round() as u32).to_string().into() };
            Some(fill("ui.h", &[("h", &hours)]))
        }
    }
}

/// Over a piece of the ribbon: its time, with a name where the columns do not tell it.
pub fn strip(name: Option<SharedString>, minutes: u32) -> SharedString {
    let time = span(minutes);
    match name {
        _ if minutes == 0 => SharedString::default(),
        Some(name) => fill("stats.strip", &[("name", &name), ("time", &time)]),
        None => time,
    }
}

fn month(date: u32) -> usize {
    parts(date).1 - 1
}

fn this_year(date: u32, today: u32) -> bool {
    date / 10_000 == today / 10_000
}

/// "May – June 2026", "November 2026 – January 2027", or one month alone.
pub fn months(from: u32, to: u32) -> SharedString {
    if from / 100 == to / 100 {
        return numbers::month_title(from);
    }
    if from / 10_000 == to / 10_000 {
        let [first, last] = [from, to].map(|date| pick("ui.months", month(date)));
        return sentence(&fill("ui.range.year", &[("from", &first), ("to", &last), ("year", &(to / 10_000).to_string())]));
    }
    sentence(&fill("ui.range", &[("from", &numbers::month_year(from)), ("to", &numbers::month_year(to))]))
}

/// The month, with its year when it is another one: "November 2025".
fn month_of(date: u32, today: u32) -> SharedString {
    if this_year(date, today) { pick("ui.months", month(date)) } else { numbers::month_year(date) }
}

/// Goes on where the big figure ends: "of reading in 22 days of December". `begun`: the first day on which reading was written down.
pub fn title(period: Period, report: &Report, begun: u32, today: u32) -> SharedString {
    let days = report.days as u64;
    let year = (period.date / 10_000).to_string();
    match period.span {
        // The days before that one were not empty, nobody has counted them.
        Span::Week | Span::Month | Span::Year if report.to >= today && begun > report.from => {
            fill("stats.of.since", &[("day", &day_month_year(begun, today))])
        }
        Span::Day => {
            let day = day_month_year(period.date, today);
            match numbers::between(period.date, today) {
                0 => fill("stats.of.today", &[("day", &day)]),
                1 => fill("stats.of.yesterday", &[("day", &day)]),
                _ => fill("stats.of.day", &[("weekday", &pick("stats.on", weekday(period.date))), ("day", &day)]),
            }
        }
        Span::Week if report.to >= today => plural("stats.of.this.week", days),
        Span::Week => fill("stats.of.week", &[("days", &numbers::range(report.from, report.to, today))]),
        Span::Month if report.to >= today => plural_with("stats.of.this.month", days, &[("month", &pick("ui.months.of", month(today)))]),
        Span::Month => fill("stats.of.month", &[("month", &month_of(period.date, today))]),
        Span::Year if report.to >= today => plural_with("stats.of.this.year", days, &[("year", &year)]),
        Span::Year => fill("stats.of.year", &[("year", &year)]),
        // Hours of an older program have no days: nobody knows when they began.
        Span::All if undated(report) > 0 && report.active_days > 0 => t("stats.of.ever"),
        Span::All if undated(report) > 0 => fill("stats.of.ever.since", &[("day", &day_month_year(begun, today))]),
        Span::All => fill("stats.of.all", &[("day", &day_month_year(report.from, today))]),
    }
}

/// Minutes that were counted before reading had dates.
pub fn undated(report: &Report) -> u32 {
    minutes(report.undated.seconds as f32)
}

/// More or less than in the same part of the period before; nothing when nothing was read then. Of all time: how much of it has no days.
pub fn compared(period: Period, report: &Report, today: u32) -> Option<SharedString> {
    if period.span == Span::All {
        return match undated(report) {
            0 => None,
            _ if report.active_days == 0 => None,
            part => Some(fill("stats.undated", &[("span", &span(part))])),
        };
    }
    let before = minutes(report.previous.seconds as f32);
    // A day that has just begun is not worse than yesterday.
    if before == 0 || report.minutes == 0 {
        return None;
    }
    let goes_on = report.to >= today;
    let earlier = shift(report.from, -1);
    // Every "than" is a piece of its own, with the word that binds it, and "as much as" is a sentence for each: no language builds both alike.
    let (then, same) = match period.span {
        Span::Day if goes_on => ("stats.then.yesterday", "stats.same.yesterday"),
        Span::Day => ("stats.then.day", "stats.same.day"),
        Span::Week if goes_on => ("stats.then.this.week", "stats.same.this.week"),
        Span::Week => ("stats.then.week", "stats.same.week"),
        Span::Month if goes_on => ("stats.then.this.month", "stats.same.this.month"),
        Span::Month => ("stats.then.month", "stats.same.month"),
        Span::Year if goes_on => ("stats.then.this.year", "stats.same.this.year"),
        _ => ("stats.then.year", "stats.same.year"),
    };
    let month = pick(if goes_on { "ui.months.of" } else { "ui.months.in" }, month(earlier));
    let year = (earlier / 10_000).to_string();
    let filled = |key: &str| fill(key, &[("month", &month), ("year", &year)]);
    let (more, less) = (report.minutes.saturating_sub(before), before.saturating_sub(report.minutes));
    let key = match (more, less) {
        (0, 0) => return Some(filled(same)),
        (0, _) => "stats.less",
        _ => "stats.more",
    };
    Some(fill(key, &[("time", &span(more.max(less))), ("then", &filled(then))]))
}

/// Over the pile: "Books of December".
pub fn books(period: Period, today: u32) -> SharedString {
    match period.span {
        Span::Day if period.date == today => t("stats.books.day"),
        Span::Day => t("stats.books.day"),
        Span::Week => t("ui.books.week"),
        Span::Month => fill("stats.books.month", &[("month", &pick("ui.months.of", month(period.date)))]),
        Span::Year => t("stats.books.year"),
        Span::All => t("ui.books.all"),
    }
}

/// The way back to a longer period: "The whole December".
pub fn whole(period: Period, today: u32) -> SharedString {
    match period.span {
        Span::Day => sentence(&numbers::when(period.date, today)),
        Span::Week => t("stats.whole.week"),
        Span::Month => fill("stats.whole.month", &[("month", &pick("ui.months", month(period.date)))]),
        Span::Year => fill("stats.whole.year", &[("year", &(period.date / 10_000).to_string())]),
        Span::All => t("ui.span.all"),
    }
}

/// The same inside of a line: "the whole December".
pub fn whole_in(period: Period, today: u32) -> SharedString {
    match period.span {
        Span::Day => numbers::when(period.date, today),
        Span::Week => t("stats.whole.week.in"),
        Span::Month => fill("stats.whole.month.in", &[("month", &pick("ui.months", month(period.date)))]),
        Span::Year => fill("stats.whole.year.in", &[("year", &(period.date / 10_000).to_string())]),
        Span::All => t("ui.span.all.in"),
    }
}

/// The day a book ends. Of the months that come next everybody knows the year; further away nobody knows more than the month.
pub fn finish(date: u32, today: u32) -> SharedString {
    match numbers::between(today, date) {
        0 => t("ui.today"),
        1 => t("ui.tomorrow"),
        2..FAR => day_month(date),
        _ => fill("stats.in.month", &[("month", &pick("ui.months.in", month(date))), ("year", &(date / 10_000).to_string())]),
    }
}

/// The same after "until".
pub fn until(date: u32, today: u32) -> SharedString {
    if numbers::between(today, date) < FAR {
        return finish(date, today);
    }
    fill("ui.month.year", &[("month", &pick("ui.months.of", month(date))), ("year", &(date / 10_000).to_string())])
}

/// So many days ahead a day is only a month.
const FAR: i32 = 300;

/// "30 minutes", in the form that stands after "by".
pub fn pace(minutes: u32) -> SharedString {
    match minutes {
        ..60 => plural("stats.minutes", minutes as u64),
        60 => t("stats.an.hour"),
        _ => span(minutes),
    }
}

/// "Eight days with this book".
pub fn days(count: u32) -> SharedString {
    sentence(&plural_with("stats.days", count as u64, &[("count", &spoken(count))]))
}

/// From one day to another, the month only once: "from 15 to 22 December".
pub fn from_to(from: u32, to: u32) -> SharedString {
    if from == to {
        return day_month(to);
    }
    if from / 100 == to / 100 {
        return fill("stats.from.to", &[("a", &day_of(from)), ("b", &day_of(to)), ("month", &pick("ui.months.of", month(to)))]);
    }
    fill("stats.from.to.dates", &[("from", &day_month(from)), ("to", &day_month(to))])
}

/// Words that were read: the exact number, with its word.
pub fn words(count: usize) -> SharedString {
    plural("ui.words", count as u64)
}

/// Many words in words: "390 thousand words".
pub fn amount(count: usize) -> SharedString {
    if count < 100_000 { words(count) } else { fill("stats.amount", &[("n", &numbers::amount_short(count as u64))]) }
}

/// "In 12 days", "in one day".
pub fn over_days(count: u32) -> SharedString {
    if count == 1 { t("stats.over.one") } else { plural("stats.over.days", count as u64) }
}

/// Between two shades: "45 min", "1 h", "1,5 h".
pub fn bound(minutes: u32) -> SharedString {
    if minutes < 60 {
        return fill("ui.m", &[("m", &minutes.to_string())]);
    }
    fill("ui.h", &[("h", &numbers::decimal(minutes as f32 / 60.))])
}

/// The same under a scale whose title says that these are minutes.
pub fn bound_short(minutes: u32) -> SharedString {
    minutes.to_string().into()
}

/// The days of one shade: "shorter than 30 min", "from 30 min to 45 min", "1 h and more".
pub fn shade(shade: usize, bounds: [u32; 3]) -> SharedString {
    match shade {
        0 | 1 => fill("stats.shade.short", &[("to", &bound(bounds[0]))]),
        4.. => fill("stats.shade.long", &[("from", &bound(bounds[2]))]),
        _ => {
            let (from, to) = (bounds[shade - 2], bounds[shade - 1]);
            // The unit once, when both have the same one.
            let from = if to < 60 { bound_short(from) } else { bound(from) };
            fill("stats.shade", &[("from", &from), ("to", &bound(to))])
        }
    }
}

/// Words of a printed page.
const WORDS: f32 = 250.;

/// How high the pages for so many words lie on each other.
pub fn millimetres(words: usize) -> f32 {
    words as f32 / WORDS * 0.05
}

/// From this height on paper is measured in metres.
const METRES: f32 = 995.;

pub fn is_in_metres(words: usize) -> bool {
    millimetres(words) >= METRES
}

/// Pages of a printed book for so many words, as on the tablet not more exact than one can know it: 250 words a page. And how
/// high they would lie on each other, a leaf being a tenth of a millimetre: "66 cm". None for the first few.
pub fn paper(words: usize) -> Option<(u64, SharedString)> {
    let pages = words as f32 / WORDS;
    let step = match pages {
        2000.0.. => 100.,
        200.0.. => 10.,
        _ => 5.,
    };
    let millimetres = millimetres(words);
    let (unit, number) = match millimetres {
        ..9.5 => ("stats.mm", (millimetres.round().max(1.) as u32).to_string().into()),
        ..METRES => ("stats.cm", ((millimetres / 10.).round() as u32).to_string().into()),
        _ => ("stats.metres", numbers::decimal(millimetres / 1000.)),
    };
    (pages >= 20.).then(|| (((pages / step).round() * step) as u64, fill(unit, &[("n", &number)])))
}

/// Why nothing stands before this day.
pub fn since(date: u32, today: u32) -> SharedString {
    fill("stats.since", &[("day", &day_month_year(date, today))])
}

/// "From 22 to 23".
pub fn hours(from: u32, to: u32) -> SharedString {
    fill("stats.hour", &[("from", &from.to_string()), ("to", &to.to_string())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Counters;

    #[test]
    fn a_month_ends_where_the_next_one_begins() {
        assert_eq!([20261130, 20261201, 20260215].map(next_month), [20261201, 20270101, 20260301]);
        // Tenths of a second do not add up exactly.
        assert_eq!([0., 59.96, 60., 119.9, 3600.].map(minutes), [0, 1, 1, 1, 60]);
    }

    #[test]
    fn columns_say_what_they_are() {
        assert_eq!((column(Span::Day, 7), column(Span::Month, 20261209)), ("7".into(), "9".into()));
        assert!(column(Span::Week, 20261222).ends_with("22"));
        // A new year is said in the place of January, but not in a chart that is one year.
        assert_eq!(column(Span::All, 202701), "2027");
        assert_ne!(column(Span::Year, 202701), "2027");
    }

    #[test]
    fn columns_say_how_long_they_are() {
        let of = |over, seconds: f64| value(over, seconds, minutes(seconds as f32)).unwrap_or_default().replace('\u{a0}', " ");
        assert_eq!((of(Span::Day, 1500.), of(Span::Month, 1500.), of(Span::Week, 20.)), ("25".into(), String::new(), String::new()));
        assert!(of(Span::Year, 2.6 * 3600.).starts_with("2,6 ") && of(Span::Year, 41.2 * 3600.).starts_with("41 "));
        assert_eq!((strip(None, 0), strip(Some("a".into()), 0)), ("".into(), "".into()));
        assert!(strip(Some("a".into()), 10).starts_with("a 10"));
    }

    #[test]
    fn words_lie_as_paper() {
        let of = |words| paper(words).map(|(pages, high)| (pages, high.replace('\u{a0}', " ")));
        assert_eq!(of(3000), None);
        assert!(of(10_000).is_some_and(|(pages, high)| pages == 40 && high.starts_with("2 ")));
        assert!(of(1_676_330).is_some_and(|(pages, high)| pages == 6700 && high.starts_with("34 ")));
        assert!(of(5_707_582).is_some_and(|(pages, high)| pages == 22_800 && high.starts_with("1,1 ")));
    }

    #[test]
    fn dates_are_said_once() {
        assert_eq!(months(20260501, 20260531), numbers::month_title(20260501));
        // One year, two years.
        assert_eq!(months(20260501, 20260601).matches("2026").count(), 1);
        assert!(months(20261101, 20270101).contains("2026") && months(20261101, 20270101).contains("2027"));
        assert!(!from_to(20261215, 20261222).contains(day_month(20261215).as_ref()));
        assert!(from_to(20261128, 20261205).contains(day_month(20261128).as_ref()));
        assert_eq!(from_to(20261222, 20261222), day_month(20261222));
        // A day in two weeks needs no year, one in two years does.
        assert_eq!(finish(20270107, 20261222), day_month(20270107));
        // Further away it is a month, in the form that its place in the sentence asks for.
        let far = [finish(20280925, 20261222), until(20280925, 20261222)];
        assert!(far.iter().all(|words| words.contains("2028") && !words.contains("25")) && far[0] != far[1]);
        assert_eq!(until(20270107, 20261222), day_month(20270107));
    }

    #[test]
    fn a_period_begins_with_the_first_day_that_was_written_down() {
        let report = |from, to, seconds: f64, undated: f64, active_days| Report {
            span: Span::Month,
            from,
            to,
            bars: Vec::new(),
            total: Counters { seconds, words: 0 },
            minutes: (seconds / 60.) as u32,
            words_per_minute: 0,
            previous: Counters::default(),
            has_earlier: false,
            has_later: false,
            active_days,
            days: 24,
            best_day: None,
            by_day: Vec::new(),
            hours: Vec::new(),
            week_hours: Vec::new(),
            books: Vec::new(),
            devices: Vec::new(),
            undated: Counters { seconds: undated, words: 0 },
        };
        let month = |begun| title(Period::new(Span::Month, 20261224), &report(20261201, 20261231, 600., 0., 1), begun, 20261224);
        assert_eq!(month(20261224), fill("stats.of.since", &[("day", &day_month(20261224))]));
        assert_eq!(month(20261201), plural_with("stats.of.this.month", 24, &[("month", &pick("ui.months.of", 11))]));
        // All hours come from an older program, then some have days.
        let all = |days| title(Period::new(Span::All, 0), &report(20261224, 20261224, 140_600., 140_000., days), 20261224, 20261224);
        assert!(all(0).contains("24") && all(1) == t("stats.of.ever"));
    }
}
