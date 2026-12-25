//! Numbers, spans of time and dates in words, the same way in the whole program (and in the mobile app). The signs in a number are here, the
//! order of a date stands in the text files; `text/tests/numbers.<language>.json` says how all of it looks in every language.
//! A number never parts from its unit at the end of a line. Dates are those of the core: 20261222. Everywhere the clock has 24 hours, and a
//! week begins on Monday.
use super::text::{Language, fill, language, pick, sentence, t};
use gpui::SharedString;
use orbit_core::history::{date_of, day_number};

/// A thin space.
const THIN: char = '\u{202f}';

/// What stands between thousands, and what before the tenths.
fn signs() -> (char, char) {
    match language() {
        Language::Ru | Language::Es | Language::Fr => (THIN, ','),
        Language::De | Language::Pt => ('.', ','),
        Language::En | Language::Zh => (',', '.'),
    }
}

/// "14 200", also four digits are parted, so columns of numbers look the same.
pub fn grouped(n: u64) -> SharedString {
    let (thousands, _) = signs();
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(thousands);
        }
        out.push(c);
    }
    out.into()
}

/// How much of a book is read, from 0 to 100; 100 % only at the very end.
pub fn percent(percent: f32) -> SharedString {
    let whole = if percent >= 99.95 { 100 } else { percent.clamp(0., 99.) as u32 };
    fill("ui.percent", &[("n", &whole.to_string())])
}

/// A part of a whole, from 0 to 1: rounded; what is there but rounds to nothing is "less than one".
pub fn share(share: f32) -> SharedString {
    match (share * 100.).round() as u32 {
        0 if share > 0. => t("ui.percent.less"),
        n => fill("ui.percent", &[("n", &n.to_string())]),
    }
}

/// Numbers and units apart, for figures that draw the unit smaller. From 100 hours on minutes say nothing any more.
pub fn figures(minutes: u32) -> Vec<(SharedString, SharedString)> {
    let (h, m) = (minutes / 60, minutes % 60);
    let hours = (grouped(h as u64), t("ui.unit.h"));
    let rest = (SharedString::from(m.to_string()), t("ui.unit.m"));
    match (h, m) {
        (0, _) => vec![rest],
        (100.., _) | (_, 0) => vec![hours],
        _ => vec![hours, rest],
    }
}

/// Hours and minutes, short: "5 h 30 min" in Russian.
pub fn span(minutes: u32) -> SharedString {
    let (h, m) = (minutes / 60, (minutes % 60).to_string());
    let key = match (h, minutes % 60) {
        (0, _) => "ui.m",
        (100.., _) | (_, 0) => "ui.h",
        _ => "ui.hm",
    };
    fill(key, &[("h", &grouped(h as u64)), ("m", &m)])
}

/// The same for counted seconds: less than a minute is not nothing.
pub fn span_of_seconds(seconds: f64) -> SharedString {
    if seconds > 0. && seconds < 60. { t("ui.less.than.minute") } else { span((seconds.max(0.) / 60.) as u32) }
}

/// Full minutes of the parts of a whole that add up to its own. Each part alone would drop the seconds of its last minute, and all of them
/// together would be a minute or two short of the whole; these minutes go to the parts that dropped most. A part that is said somewhere else as
/// well (`keep`) has its own number here too.
pub fn shared(whole: u32, seconds: &[f64], keep: impl Fn(usize) -> bool) -> Vec<u32> {
    // Tenths of a second do not add up to a minute exactly.
    let mut parts: Vec<u32> = seconds.iter().map(|seconds| ((seconds + 0.05) / 60.) as u32).collect();
    let dropped = |i: usize| seconds[i] / 60. - f64::from(((seconds[i] + 0.05) / 60.) as u32);
    let mut order: Vec<usize> = (0..seconds.len()).filter(|&i| seconds[i] > 0. && !keep(i)).collect();
    order.sort_by(|&a, &b| dropped(b).total_cmp(&dropped(a)));
    let left = whole.saturating_sub(parts.iter().sum()) as usize;
    order.into_iter().take(left).for_each(|i| parts[i] += 1);
    parts
}

/// A forecast is not known to the minute.
pub fn rough_span(minutes: u32) -> SharedString {
    let step = match minutes {
        600.. => 60,
        120.. => 10,
        20.. => 5,
        _ => 1,
    };
    span((minutes + step / 2) / step * step)
}

/// One place after the comma and only when needed: "1,5".
pub fn decimal(value: f32) -> SharedString {
    decimals(value, 1)
}

/// The same with so many places at most.
pub fn decimals(value: f32, places: usize) -> SharedString {
    let unit = 10_f32.powi(places as i32);
    let text = format!("{:.places$}", (value * unit).round() / unit);
    let short = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    short.replace('.', signs().1.encode_utf8(&mut [0; 4])).into()
}

/// The same in the least room. Of a few thousands a rounded one would be a third of them: they have one place after the comma. In Chinese large
/// numbers are counted in ten thousands, and in hundred millions.
pub fn amount_short(n: u64) -> SharedString {
    let (thousand, million) = if language() == Language::Zh { (10_000, 100_000_000) } else { (1000, 1_000_000) };
    let tenths = |unit: u64| decimal(((n + unit / 20) / (unit / 10)) as f32 / 10.);
    match n {
        _ if n < thousand => grouped(n),
        _ if n < 10 * thousand - thousand / 20 => fill("ui.thousand.short", &[("n", &tenths(thousand))]),
        _ if n < million - thousand / 2 => fill("ui.thousand.short", &[("n", &((n + thousand / 2) / thousand).to_string())]),
        _ => fill("ui.million.short", &[("n", &tenths(million))]),
    }
}

/// Small numbers as words, up to ten.
pub fn spoken(n: u32) -> SharedString {
    if n > 10 { grouped(n as u64) } else { pick("ui.spoken", n as usize) }
}

/// Year, month 1..=12, day 1..=31.
pub fn parts(date: u32) -> (u32, usize, u32) {
    (date / 10_000, (date / 100 % 100).clamp(1, 12) as usize, date % 100)
}

/// 0 for Monday .. 6 for Sunday.
pub fn weekday(date: u32) -> usize {
    // 1970-01-01 was a Thursday.
    (day_number(date).unwrap_or(0) + 3).rem_euclid(7) as usize
}

/// The date some days later or earlier.
pub fn shift(date: u32, days: i32) -> u32 {
    day_number(date).map_or(date, |day| date_of(day + days))
}

/// Days from one date to another.
pub fn between(from: u32, to: u32) -> i32 {
    day_number(to).unwrap_or(0) - day_number(from).unwrap_or(0)
}

/// A day of the month as it stands before its name: in some languages the first has an ending.
pub fn day_of(date: u32) -> SharedString {
    match parts(date).2 {
        1 => t("ui.day.first"),
        day => day.to_string().into(),
    }
}

/// Day and month: "22 December" in Russian.
pub fn day_month(date: u32) -> SharedString {
    fill("ui.date", &[("day", &day_of(date)), ("month", &pick("ui.months.of", parts(date).1 - 1))])
}

/// The same where there is little room: "22 Dec".
pub fn day_month_short(date: u32) -> SharedString {
    let (_, month, day) = parts(date);
    fill("ui.date.short", &[("day", &day.to_string()), ("month", &pick("ui.months.of.short", month - 1))])
}

/// With the year when it is another one than today.
pub fn day_month_year(date: u32, today: u32) -> SharedString {
    let (year, month, _) = parts(date);
    if year == parts(today).0 {
        return day_month(date);
    }
    fill("ui.date.year", &[("day", &day_of(date)), ("month", &pick("ui.months.of", month - 1)), ("year", &year.to_string())])
}

/// A day and a time of it.
pub fn day_time(date: u32, time: &str) -> SharedString {
    fill("ui.date.time", &[("date", &day_month(date)), ("time", time)])
}

pub fn full_day(date: u32) -> SharedString {
    fill("ui.date.week", &[("weekday", &pick("ui.weekdays", weekday(date))), ("date", &day_month(date))])
}

/// Month and year inside of a line.
pub fn month_year(date: u32) -> SharedString {
    let (year, month, _) = parts(date);
    fill("ui.month.year", &[("month", &pick("ui.months", month - 1)), ("year", &year.to_string())])
}

/// The same as a title.
pub fn month_title(date: u32) -> SharedString {
    sentence(&month_year(date))
}

/// Today, yesterday, tomorrow, otherwise the date.
pub fn when(date: u32, today: u32) -> SharedString {
    match between(date, today) {
        0 => t("ui.today"),
        1 => t("ui.yesterday"),
        -1 => t("ui.tomorrow"),
        _ => day_month_year(date, today),
    }
}

/// Two dates in as few words as possible.
pub fn range(from: u32, to: u32, today: u32) -> SharedString {
    let ((year, month, last), first) = (parts(to), parts(from));
    let this_year = year == parts(today).0;
    if from / 100 == to / 100 {
        let key = if this_year { "ui.range.days" } else { "ui.range.days.year" };
        let (a, b, month, year) = (first.2.to_string(), last.to_string(), pick("ui.months.of", month - 1), year.to_string());
        return fill(key, &[("a", &a), ("b", &b), ("month", &month), ("year", &year)]);
    }
    match (year == first.0, this_year) {
        (true, true) => fill("ui.range", &[("from", &day_month(from)), ("to", &day_month(to))]),
        (true, false) => fill("ui.range.year", &[("from", &day_month(from)), ("to", &day_month(to)), ("year", &year.to_string())]),
        (false, _) => fill("ui.range", &[("from", &day_month_year(from, 0)), ("to", &day_month_year(to, 0))]),
    }
}

/// Hours of the day: "21–22 h".
pub fn hours(from: u32, to: u32) -> SharedString {
    fill("ui.hours.range", &[("from", &from.to_string()), ("to", &to.to_string())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{plural, text::within};
    use serde_json::Value;
    use std::collections::BTreeMap;

    /// A table for every language, read by the program for Android too.
    const TABLES: [(Language, &str); 7] = [
        (Language::Ru, include_str!("../../../text/tests/numbers.ru.json")),
        (Language::En, include_str!("../../../text/tests/numbers.en.json")),
        (Language::De, include_str!("../../../text/tests/numbers.de.json")),
        (Language::Es, include_str!("../../../text/tests/numbers.es.json")),
        (Language::Fr, include_str!("../../../text/tests/numbers.fr.json")),
        (Language::Pt, include_str!("../../../text/tests/numbers.pt.json")),
        (Language::Zh, include_str!("../../../text/tests/numbers.zh.json")),
    ];

    fn say(name: &str, v: &[Value]) -> SharedString {
        let (n, share_of) = (v[0].as_u64().unwrap_or(0) as u32, v[0].as_f64().unwrap() as f32);
        match name {
            "grouped" => grouped(n.into()),
            "decimal" => decimal(share_of),
            "span" => span(n),
            "rough" => rough_span(n),
            "seconds" => span_of_seconds(n.into()),
            "percent" => percent(share_of),
            "share" => share(share_of),
            "days" => plural("ui.days", n.into()),
            "amount_short" => amount_short(n.into()),
            "day_month" => day_month(n),
            "day_month_short" => day_month_short(n),
            "day_time" => day_time(n, v[1].as_str().unwrap()),
            "full_day" => full_day(n),
            "month_title" => month_title(n),
            "month_year" => month_year(n),
            "when" => when(n, 20261222),
            "range" => range(n, v[1].as_u64().unwrap() as u32, 20261222),
            "hours" => hours(n, v[1].as_u64().unwrap() as u32),
            "spoken" => spoken(n),
            other => panic!("nobody says {other}"),
        }
    }

    #[test]
    fn numbers_and_dates_look_as_every_language_writes_them() {
        for (language, json) in TABLES {
            let table: BTreeMap<String, Vec<Vec<Value>>> = serde_json::from_str(json).unwrap();
            assert!(table.len() >= 16, "{language:?} has {}", table.len());
            for (name, rows) in &table {
                // A language that has no words yet has only its signs.
                if !language.is_there() && !["grouped", "decimal"].contains(&name.as_str()) {
                    continue;
                }
                for row in rows {
                    let (expected, given) = row.split_last().unwrap();
                    // The table is written with plain spaces, the program never breaks between a number and its unit.
                    let said = within(language, || say(name, given)).replace(['\u{a0}', THIN], " ");
                    assert_eq!(said, expected.as_str().unwrap(), "{language:?} {name} {given:?}");
                }
            }
        }
    }

    #[test]
    fn a_number_has_only_the_places_that_it_needs() {
        let of = |value: f32| (decimals(value, 2).to_string(), decimals(value, 0).to_string());
        assert_eq!([1.75, 1.7, 2., 20.].map(of), [("1,75", "2"), ("1,7", "2"), ("2", "2"), ("20", "20")].map(|(a, b)| (a.into(), b.into())));
        assert_eq!(within(Language::En, || decimals(1.75, 2)), "1.75");
    }

    #[test]
    fn parts_add_up_to_their_whole() {
        // 12:40 and 7:35 are 20:15.
        let none = |_| false;
        assert_eq!((shared(20, &[760., 455.], none), shared(20, &[760., 455.], |i| i == 0)), (vec![13, 7], vec![12, 8]));
        assert_eq!(shared(60, &[1190., 1190., 1220.], none), [20, 20, 20]);
        // One alone is the whole, and what was not read gets nothing.
        assert_eq!((shared(7, &[455.], |_| true), shared(20, &[760., 0., 455.], none)), (vec![7], vec![13, 0, 7]));
        assert_eq!((shared(0, &[20.], none), shared(5, &[], none).len(), shared(1, &[59.98], none)), (vec![0], 0, vec![1]));
    }

    #[test]
    fn numbers_keep_their_units() {
        assert!(!span(330).contains(' ') && !percent(34.).contains(' ') && !plural("ui.days", 5).contains(' '));
    }

    #[test]
    fn days_of_a_calendar() {
        assert_eq!(weekday(20261222), 1);
        assert_eq!(shift(20261231, 1), 20270101);
        assert_eq!(between(20260228, 20260301), 1);
        assert_eq!(figures(330).len(), 2);
    }
}
