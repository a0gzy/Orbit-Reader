//! The words in the middle of the ring and in its corners. The middle always tells about the one thing that is meant: the period,
//! or whatever lies under the mouse anywhere on the page.
use super::{brush, scene::main_book, *};

/// What the middle says, from the top down.
#[derive(Default)]
struct Told {
    /// Small and quiet: the weekday of a day.
    above: SharedString,
    /// What it is about.
    name: SharedString,
    /// The number with its units, or words where there is none.
    figures: Vec<(SharedString, SharedString)>,
    none: SharedString,
    /// The book that belongs to it, in its colour.
    book: Option<(SharedString, Hsla)>,
    lines: Vec<SharedString>,
    /// The day whose week is drawn under it.
    week: Option<u32>,
    /// The last line leads somewhere.
    way: bool,
}

pub(super) fn minutes(seconds: f64) -> u32 {
    (seconds / 60. + 1e-3) as u32
}

/// "10 days" as a number with its unit.
fn counted(words: SharedString) -> Vec<(SharedString, SharedString)> {
    // From the end: a thousand has a space inside.
    let (number, unit) = words.rsplit_once(char::is_whitespace).unwrap_or((&words, ""));
    vec![(number.to_owned().into(), unit.to_owned().into())]
}

impl Stats {
    fn name_of(&self, book: usize, cx: &App) -> SharedString {
        self.kit.model.read(cx).shelf().books.get(book).map(|book| book.short.clone()).unwrap_or_default()
    }

    /// The name of a book in a colour that shines.
    fn shining(&self, book: usize, cx: &App) -> (SharedString, Hsla) {
        let ink = self.around.inks.get(book).copied().unwrap_or(self.colours.at.act);
        (self.name_of(book, cx), ink.mix(self.colours.at.text, 0.45))
    }

    /// What was read, or that nothing was.
    fn sum_told(&self, sum: &Sum, name: SharedString, lines: Vec<SharedString>) -> Told {
        if sum.seconds < 59.95 {
            return Told { name, none: t("ui.not.read"), ..Told::default() };
        }
        Told { name, figures: numbers::figures(minutes(sum.seconds)), lines, ..Told::default() }
    }

    fn amount(sum: &Sum) -> SharedString {
        words::amount(sum.words)
    }

    fn over_days(sum: &Sum) -> SharedString {
        words::over_days(sum.active())
    }

    fn told_in_the_middle(&self, cx: &App) -> Told {
        let today = self.today;
        let Some((light, sum)) = self.told.as_ref().filter(|_| self.under.is_some()) else { return self.whole_told(cx) };
        let share = || {
            // Of everything that the period has, with the chosen book.
            fill("ui.share", &[("share", &numbers::share((sum.seconds / self.whole.seconds.max(1.)) as f32))])
        };
        let hours = |from: u32, count: u32| words::hours(from, (from + count - 1) % 24 + 1);
        match (self.under, light.days) {
            (Some(Under::Book(book)), _) => {
                let told = self.sum_told(sum, SharedString::default(), vec![Self::over_days(sum)]);
                Told { book: Some(self.shining(book, cx)), ..told }
            }
            (Some(Under::Device(device)), _) => {
                self.sum_told(sum, pick("stats.devices.on", device as usize).replace('_', "\u{a0}").into(), vec![share()])
            }
            (Some(Under::Row | Under::Record), Some((from, to))) => {
                let count = plural("ui.days", numbers::between(from, to) as u64 + 1);
                let lines = vec![numbers::span(minutes(sum.seconds))];
                Told { name: numbers::range(from, to, today), figures: counted(count), lines, ..Told::default() }
            }
            (Some(Under::Shade(shade)), _) => {
                let count = plural("ui.days", light.some.as_ref().map_or(0, |days| days.len()) as u64);
                Told { name: words::shade(shade, self.around.bounds), figures: counted(count), ..Told::default() }
            }
            (Some(Under::Active), _) => {
                let each = numbers::span(minutes(sum.seconds / f64::from(sum.active().max(1))));
                let lines = vec![fill("stats.such.days", &[("span", &each)])];
                Told { figures: counted(plural("ui.days", sum.active() as u64)), lines, ..Told::default() }
            }
            (_, Some((day, last))) if day == last && light.is_of_days() => {
                let name = numbers::day_month_year(day, today);
                let told = self.sum_told(sum, name, Vec::new());
                let book = main_book(&sum.books).map(|book| self.shining(book, cx));
                Told { above: pick("ui.weekdays", numbers::weekday(day)), book, week: Some(day), ..told }
            }
            _ if light.hours.is_some() => {
                let (from, count) = light.hours.unwrap_or((0, 24));
                self.sum_told(sum, hours(from, count), vec![share(), Self::over_days(sum)])
            }
            (_, Some((from, to))) => {
                let month = from / 100 == to / 100 && from % 100 == 1 && words::next_month(from) == numbers::shift(to, 1);
                let name = if month { numbers::month_title(from) } else { numbers::range(from, to, today) };
                self.sum_told(sum, name, vec![Self::amount(sum), Self::over_days(sum)])
            }
            _ => self.whole_told(cx),
        }
    }

    /// The period, or the chosen book in it; and where a press on the middle leads.
    fn whole_told(&self, cx: &App) -> Told {
        let sum = &self.whole;
        let mut told = if self.days_read == 0 {
            Told { name: t("stats.begin"), lines: vec![t("stats.begin.then")], ..Told::default() }
        } else {
            self.sum_told(sum, SharedString::default(), vec![Self::amount(sum), Self::over_days(sum)])
        };
        if let Some(book) = self.chosen() {
            told.book = Some(self.shining(book, cx));
            told.lines = vec![Self::over_days(sum)];
        }
        if let Some(larger) = self.larger().filter(|_| self.under == Some(Under::Hub)) {
            told.lines.truncate(1);
            told.lines.push(words::inside(&words::whole(larger, self.today)));
            told.way = true;
        }
        told
    }

    /// The small ring has room for one number and one line: the year, or the day in it.
    fn told_in_the_small(&self) -> Told {
        let day = match (&self.told, self.under) {
            (Some((light, sum)), Some(_)) => light.days.filter(|(from, to)| from == to && light.is_of_days()).map(|(day, _)| (day, sum)),
            _ => None,
        };
        if let Some((day, sum)) = day {
            let line = format!("{}, {}", pick("ui.weekdays.short", numbers::weekday(day)), numbers::day_month(day));
            return Told { lines: vec![line.into()], ..self.sum_told(sum, SharedString::default(), Vec::new()) };
        }
        if let (Some(Under::Hours(from, count)), Some((_, sum))) = (self.under, &self.told) {
            let told = self.sum_told(sum, SharedString::default(), vec![words::hours(from, (from + count - 1) % 24 + 1)]);
            // An hour of a single day has the number that stands over its column.
            return if self.said.0 > 0 {
                Told { figures: numbers::figures(self.said.0), none: SharedString::default(), ..told }
            } else {
                told
            };
        }
        if let (Some(Under::Month(month)), Some((_, sum))) = (self.under, &self.told) {
            let name = pick("ui.months", (month % 100) as usize - 1);
            return self.sum_told(sum, SharedString::default(), vec![name]);
        }
        let way = self.under == Some(Under::Hub);
        let year = fill("stats.year", &[("year", &self.around.year.year.to_string())]);
        if minutes(self.around.seconds()) == 0 {
            return Told { none: self.around.year.year.to_string().into(), way, ..Told::default() };
        }
        let figures = numbers::figures(minutes(self.around.seconds()));
        // Hours of a year: its minutes say nothing in this place.
        let figures = figures.into_iter().take(1).collect();
        Told { figures, lines: vec![year], way, ..Told::default() }
    }

    /// The words in the middle: those of the small ring go before those of the large one come.
    pub(super) fn heart(&self, ring: Ring, grown: f32, c: &Night, cx: &App) -> Div {
        let large = grown >= 0.5;
        let share = if large { places::late(grown) } else { places::early(grown) };
        let told = if large { self.told_in_the_middle(cx) } else { self.told_in_the_small() };
        // Letters keep their size on the way: the ring grows around them. In a tall window the small ring is not so small.
        let k = if large { 1. } else { (Places::now(room(), 0., 0., false).reach / 177.).clamp(1., 1.4) };
        let wide = if large { 200. } else { 108. * k };
        let quiet = |words: SharedString, size: f32| say(500., size, size * 1.34, words).text_color(c.quiet).max_w_full().truncate();
        let small = if large { 16. } else { 13.5 * k };
        let long = told.figures.len() > 1;
        let compact = told.week.is_some() || !told.name.is_empty() || told.book.is_some();
        // A day says the most: everything of it has to lie inside of the circle of the hours.
        let day = told.week.is_some();
        let size = match (long, compact) {
            _ if day => 56.,
            (false, false) => 104.,
            (true, false) => 60.,
            (false, true) => 74.,
            (true, true) => 54.,
        };
        let size: f32 = if large { size } else { 35. * k };
        // Whatever is counted, the circle of the hours stays free.
        const UNIT: [f32; 2] = [0.52, 0.46];
        let unit_of = UNIT[large as usize];
        let width = |text: &str| Face::Narrow.width(900., text, cx);
        let all: f32 = told.figures.iter().map(|(number, unit)| width(number) + unit_of * width(unit) + 0.235).sum::<f32>() - 0.16;
        let size = size.min(wide * 0.93 / all.max(0.1));
        let line = size * if day { 0.82 } else { 0.86 };
        let warm = self.chosen().is_some() && self.told.is_none();
        let figure = |(i, (number, unit)): (usize, (SharedString, SharedString))| {
            let number = figure(size, line, number).text_color(if warm { c.title } else { c.text });
            // The unit stands on the same foot as its number.
            let unit_size = size * unit_of;
            let unit = figure(unit_size, line, unit).text_color(c.quiet).top(px((size - unit_size) * 0.3));
            div().flex().gap(px(size * 0.075)).when(i > 0, |next| next.ml(px(size * 0.16))).child(number).child(unit)
        };
        let figures = div().flex().justify_center().children(told.figures.into_iter().enumerate().map(figure));
        let last = told.lines.len().saturating_sub(1);
        let lines = told.lines.into_iter().enumerate().map(|(i, words)| {
            if told.way && i == last {
                let sign = sign_on(24., BEFORE, small * 1.15, 2.2);
                let words = say(600., small, small * 1.34, words).whitespace_nowrap();
                return div().flex().items_center().justify_center().text_color(c.lamp).child(sign).child(words).pr(px(small * 0.7));
            }
            quiet(words, small)
        });
        let words = div()
            .w(px(wide))
            .flex()
            .flex_col()
            .items_center()
            .text_center()
            .children((!told.above.is_empty()).then(|| say(500., 14., 18., told.above).text_color(c.quiet)))
            .children((!told.name.is_empty()).then(|| say(600., 16.5, 21., told.name).text_color(c.text).max_w_full().truncate()))
            .children(told.book.clone().filter(|_| !day).map(|(name, ink)| book_name(name, ink, wide, cx)))
            .when(large && compact && !day, |words| words.child(div().h(px(5.))))
            .child(figures)
            .children((!told.none.is_empty()).then(|| figure_words(told.none, large, c)))
            .child(div().h(px(if day || !large { 2. } else { 7. })))
            .children(told.book.filter(|_| day).map(|(name, ink)| book_name(name, ink, wide, cx)))
            .children(lines)
            .children(told.week.filter(|_| large).map(|day| self.week_strip(day, c)));
        at(ring.x - wide / 2., ring.y - 110.).w(px(wide)).h(px(220.)).flex().items_center().opacity(share).child(words)
    }

    /// The week of a day as small columns: what stands beside it.
    fn week_strip(&self, day: u32, c: &Night) -> Div {
        const HIGH: f32 = 25.;
        const STEP: f32 = 17.;
        let monday = numbers::shift(day, -(numbers::weekday(day) as i32));
        let days = self.around.days();
        let most = self.around.long;
        let columns: Vec<(f32, Hsla, bool)> = (0..7)
            .map(|n| {
                let date = numbers::shift(monday, n);
                let (seconds, book) = days.get(&date).copied().unwrap_or((0., usize::MAX));
                let tone = self.around.inks.get(book).copied().unwrap_or(c.act).mix(c.room, 0.12);
                let on = date == day;
                ((words::drawn(seconds) / most).min(1.) * HIGH, if on { c.text } else { tone }, on)
            })
            .collect();
        let c = *c;
        let strip = painted(move |brush| {
            for (n, (high, tone, on)) in columns.into_iter().enumerate() {
                let x = n as f32 * STEP + 2.5;
                let high = high.max(2.);
                brush.rect([x, HIGH - high, STEP - 5., high], if high <= 2. { c.well } else { tone });
                let letter = pick("stats.weekdays.letters", n);
                let ink = if on { c.text } else { c.quiet };
                let letters = brush::small(if on { 700. } else { 500. }, 12., 15.);
                brush.words(&letter, x + STEP / 2. - 2.5, HIGH + 1., TextAlign::Center, letters, ink);
            }
        });
        div().relative().mt(px(5.)).w(px(7. * STEP)).h(px(HIGH + 15.)).child(strip)
    }

    /// The corners that a large ring leaves free: its records, each of which lights its days, and what the shades mean.
    pub(super) fn corners(&self, places: &Places, c: &Night, cx: &mut Context<Self>) -> Option<Div> {
        let share = places::late(places.grown);
        if share <= 0. || self.days_read == 0 {
            return None;
        }
        let streak = self.kit.model.read(cx).streak();
        // They stand where they will stay: the ring grows into them.
        let rest = Places::now(room(), 1., 0., false);
        let (left, top) = (rest.left, rest.ring_y - rest.reach);
        let (wide, high) = (rest.chart, 2. * rest.reach);
        let mut corners = Vec::new();
        // The days in a row while they go on, with the longest row under them; otherwise the longest row alone.
        let days = |count: u32| plural("stats.row", count as u64);
        let record = self.whole.longest_row().filter(|row| row.2 >= 3);
        if streak.current > 0 && self.lens.is_none() && !self.is_young() {
            let words = match (streak.current, streak.best) {
                (now, best) if now >= best => t("stats.row.best"),
                (_, best) => fill("stats.row.record", &[("days", &plural("ui.days", best as u64))]),
            };
            let mut lines = vec![words];
            lines.retain(|words| !words.is_empty());
            corners.push(at(0., 0.).child(self.noted(Under::Row, days(streak.current), lines, c, cx)));
        } else if let Some((_, _, count)) = record {
            corners.push(at(0., 0.).child(self.noted(Under::Record, days(count), vec![t("stats.row.longest")], c, cx)));
        }
        if !self.is_young() {
            corners.extend(self.peak_noted(c, cx).map(|note| div().absolute().right_0().top_0().text_right().child(note)));
            corners.extend(self.best_noted(c, cx).map(|note| div().absolute().left_0().bottom_0().child(note)));
        }
        corners.push(div().absolute().right_0().bottom(px(4.)).child(self.legend(c, cx)));
        Some(at(left, top).w(px(wide)).h(px(high)).opacity(share).children(corners))
    }

    /// Four shades, and under their borders the minutes that divide them.
    fn legend(&self, c: &Night, cx: &mut Context<Self>) -> Div {
        const WIDE: f32 = 32.;
        let lit = self.chosen().and_then(|book| self.around.inks.get(book).copied());
        // While every book has its own colour the shades are shown without any.
        let tone = lit.unwrap_or(c.quiet.mix(c.text, 0.3));
        let mut row = div().flex().justify_end();
        for shade in 1..=4_usize {
            let on = self.under == Some(Under::Shade(shade));
            let colour = match shade {
                4 => tone.mix(c.text, 0.6),
                _ => c.room.mix(tone, [0., 0.34, 0.56, 0.8][shade]),
            };
            let plain = div().w_full().h(px(12.)).rounded(px(2.)).bg(colour).when(on, |sample| sample.border_1().border_color(c.text));
            let sample = div().id(("shade", shade)).w(px(WIDE)).py(px(7.)).px(px(1.)).child(plain);
            row = row.child(self.pointing(sample, Under::Shade(shade), cx));
        }
        let bounds = self.around.bounds.into_iter().enumerate().map(|(i, bound)| {
            let words = say(600., 13., 16., words::bound_short(bound)).text_color(c.quiet).whitespace_nowrap();
            at((i as f32 + 1.) * WIDE - 25., 22.).w(px(50.)).text_center().child(words)
        });
        div()
            .relative()
            .w(px(4. * WIDE))
            .h(px(58.))
            .child(row)
            .children(bounds)
            .child(at(-60., 38.).w(px(4. * WIDE + 60.)).text_right().child(say(500., 13., 16., t("stats.shades")).text_color(c.quiet)))
    }
}

/// The name of a book in one line, as large as it can be there.
fn book_name(name: SharedString, ink: Hsla, wide: f32, cx: &App) -> Div {
    let own = Face::Serif.width(500., &name, cx);
    let size = [18., 16.5, 15.].into_iter().find(|size| own * size <= wide - 14.).unwrap_or(14.);
    words(Face::Serif, 500., size, 22., name).max_w(px(wide - 10.)).text_color(ink).truncate()
}

fn figure_words(words: SharedString, large: bool, c: &Night) -> Div {
    let size = if large { 34. } else { 21. };
    div().py(px(if large { 8. } else { 3. })).child(figure(size, size * 1.05, words).text_color(c.quiet))
}

/// Hours of the year, for the small ring.
impl year::Around {
    fn seconds(&self) -> f64 {
        self.days().values().map(|day| f64::from(day.0)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_is_a_number_with_its_unit() {
        assert_eq!(counted("12\u{a0}days".into()), [("12".into(), "days".into())]);
        assert_eq!(counted("6\u{202f}700\u{a0}pages".into()), [("6\u{202f}700".into(), "pages".into())]);
        assert_eq!(counted("12".into()), [("12".into(), "".into())]);
        assert_eq!((minutes(59.9), minutes(60.), minutes(3599.99999)), (0, 1, 60));
    }
}
