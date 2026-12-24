//! Figures with a few words under them. Each lights the days it tells about, everywhere on the page, and a press leads there when there is
//! a way. They stand in the corners of the large ring, beside a small one, and as the records of all time beside the pile.
use super::{heart::minutes, *};

/// Height of the hours of the day under all time, and of the line with their names.
const HOURS: f32 = 58.;
const NAMES: f32 = 22.;

/// Where these hours stand: left, upper edge, width, height.
pub fn hours_at(rest: &Places) -> brush::Rect {
    [rest.right, rest.devices_at - 30. - NAMES - HOURS, rest.narrow, HOURS]
}

impl Stats {
    pub(super) fn noted(
        &self,
        under: Under,
        number: SharedString,
        lines: Vec<SharedString>,
        c: &Night,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let on = self.under == Some(under);
        let leads = on && self.lead(under) != Lead::Nowhere;
        let lines = lines.into_iter().map(|words| label(words).whitespace_nowrap());
        let note = div()
            .id(SharedString::from(format!("{under:?}")))
            .py(px(6.))
            .text_color(if on { c.text } else { c.quiet })
            .child(figure(29., 30., number).text_color(if on { c.title } else { c.text }))
            .children(lines);
        let note = self.pointing(note, under, cx);
        note.when(leads, |note| note.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| this.press(under, cx))))
    }

    /// The hours with the most reading.
    pub(super) fn peak_noted(&self, c: &Night, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (from, count, part) = self.whole.best_hours()?;
        let hours = numbers::hours(from, (from + count - 1) % 24 + 1);
        let (part, begun) = (numbers::share(part), numbers::day_month_year(self.around.begun, self.today));
        let of = match () {
            _ if self.chosen().is_some() => "stats.of.this.book",
            // The hours of an older program have no days, and no hour either.
            _ if self.is_piled() && words::undated(&self.report()) > 0 => "stats.of.reading.since",
            _ if self.is_large() || self.is_piled() => "stats.of.all.reading",
            _ => "stats.of.reading",
        };
        Some(self.noted(Under::Peak, hours, vec![fill(of, &[("share", &part), ("day", &begun)])], c, cx))
    }

    /// The longest day.
    pub(super) fn best_noted(&self, c: &Night, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (day, seconds) = self.whole.best_day()?;
        let lines = vec![t("stats.best.day"), numbers::day_month_year(day, self.today)];
        Some(self.noted(Under::Best, numbers::span(minutes(f64::from(seconds))), lines, c, cx))
    }

    /// The weekday with the most reading, when it stands out from the others.
    fn weekday_noted(&self, c: &Night, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let report = self.report();
        let (from, to) = (report.from.max(self.around.begun), report.to.min(self.today));
        let days = numbers::between(from, to) + 1;
        // Two weeks at least, or it is one day and no habit.
        let known = (0..days).map(|n| numbers::shift(from, n));
        let each = weekdays(known.map(|date| (date, self.whole.on(date))));
        let (best, seconds) = strongest(&each).filter(|_| days >= 14)?;
        let name = sentence(&pick("stats.weekdays.many", best));
        let mean = fill("stats.near.mean", &[("span", &numbers::span(minutes(f64::from(seconds))))]);
        Some(self.noted(Under::Weekday(best), name, vec![mean], c, cx))
    }

    /// What will stand somewhere as soon as there are some days with reading.
    fn promise(&self, words: SharedString, c: &Night) -> Div {
        say(500., 15., 21., words).text_color(c.quiet)
    }

    /// Beside the small ring: when one reads. The hours themselves are in the ring, and light up there.
    pub(super) fn when(&self, field: Div, rest: &Places, c: &Night, cx: &mut Context<Self>) -> Div {
        // One evening is no habit, and the longest of one day is no record.
        if self.is_young() {
            let words = self.promise(t("stats.when.soon"), c).mt(px(14.)).max_w(px(240.));
            return field.child(heading(t("stats.when"), c)).child(words);
        }
        let mut notes: Vec<_> = self.peak_noted(c, cx).into_iter().collect();
        notes.extend(self.weekday_noted(c, cx));
        notes.extend(self.best_noted(c, cx).filter(|_| self.whole.active() > 1));
        if notes.is_empty() {
            return field;
        }
        let notes = div().flex().flex_col().items_start().gap(px(16.)).children(notes);
        // A wide window has room for a usual week beside them.
        let half = rest.beside_wide / 2.;
        let usual = (rest.beside_wide >= 340. && self.usual.iter().any(|seconds| *seconds >= 60.))
            .then(|| self.usual_week((half, rest.beside_high - 60.), c, cx));
        let notes = notes.when(usual.is_some(), |notes| notes.w(px(half)).flex_none());
        field.child(heading(t("stats.when"), c)).child(div().mt(px(14.)).flex().child(notes).children(usual))
    }

    /// Mondays, Tuesdays: how long one reads on them, over the last weeks. A press-less chart, but each of them lights its days everywhere.
    fn usual_week(&self, (wide, high): (f32, f32), c: &Night, cx: &mut Context<Self>) -> Div {
        const HEAD: f32 = 62.;
        const NAMES: f32 = 24.;
        let (each, night) = (self.usual, *c);
        let most = each.iter().copied().fold(60., f32::max);
        let best = strongest(&each).map(|best| best.0);
        let under = if let Some(Under::Weekday(day)) = self.under { Some(day) } else { None };
        let (step, tall) = ((wide + 6.) / 7., (high - HEAD - NAMES - 24.).clamp(60., 200.));
        let row = painted(move |brush| {
            let c = &night;
            for (day, seconds) in each.into_iter().enumerate() {
                let (x, own, on) = (day as f32 * step, step - 6., under == Some(day));
                let column = (seconds / most * tall).max(2.);
                let colour = match () {
                    _ if on => c.peak().mix(c.text, 0.4),
                    _ if best == Some(day) => c.peak(),
                    _ => c.act,
                };
                brush.rect([x, 24. + tall - column, own, column], if seconds < 60. { c.well } else { colour });
                let ink = if on { c.text } else { c.quiet };
                let minutes = words::minutes(seconds);
                if minutes > 0 {
                    brush.words(&minutes.to_string().into(), x + own / 2., tall - column, TextAlign::Center, brush::figures(17., 22.), ink);
                }
                let name = pick("ui.weekdays.short", day);
                brush.words(&name, x + own / 2., 24. + tall + 5., TextAlign::Center, brush::small(600., 13., 17.), ink);
            }
        });
        let find = move |_: &Self, x: f32, _: f32, _: &App| Some((x / step).max(0.) as usize).filter(|day| *day < 7).map(Under::Weekday);
        div()
            .relative()
            .w(px(wide))
            .h(px(high))
            .flex_none()
            .pt(px(6.))
            .child(figure(29., 30., t("stats.usual")).text_color(c.text))
            .child(label(t("stats.usual.about")).text_color(c.quiet).whitespace_nowrap())
            .child(at(0., HEAD).w_full().h(px(24. + tall + NAMES)).child(row).child(self.area("usual", find, cx)))
    }

    /// Beside the pile of all books: the longest day, the longest row, the strongest month, and the hours of the day.
    pub(super) fn records(&self, places: &Places, c: &Night, cx: &mut Context<Self>) -> Option<Div> {
        let share = places::late(places.piled);
        if share <= 0. {
            return None;
        }
        if self.is_young() {
            let rest = Places::now(room(), 0., 1., self.bare);
            let words = self.promise(t("stats.records.soon"), c).mt(px(14.));
            let records = at(rest.right, rest.pile_at).w(px(rest.narrow)).child(heading(t("stats.records"), c)).child(words);
            return Some(at(0., 0.).size_0().opacity(share).child(records));
        }
        self.whole.best_day()?;
        let mut notes: Vec<_> = self.best_noted(c, cx).into_iter().collect();
        if let Some((from, to, count)) = self.whole.longest_row().filter(|row| row.2 > 2) {
            let lines = vec![t("stats.row.longest"), numbers::range(from, to, self.today)];
            notes.push(self.noted(Under::Record, plural("stats.row", count as u64), lines, c, cx));
        }
        if let Some((month, seconds)) = strongest_month(&self.whole) {
            let lines = vec![t("stats.best.month"), words::inside(&numbers::month_title(month * 100 + 1))];
            notes.push(self.noted(Under::Month(month), numbers::span(minutes(f64::from(seconds))), lines, c, cx));
        }
        // They stand where they will stay: the pile leaves this place to them.
        let rest = Places::now(room(), 0., 1., self.bare);
        let [x, y, wide, high] = hours_at(&rest);
        let records = div().mt(px(10.)).flex().flex_col().items_start().gap(px(10.)).children(notes);
        let peak = self.peak_noted(c, cx).map(|note| at(x, y - 66.).child(note));
        let (hours, hues) = self.around.hours_shown();
        let under = if let Some(Under::Hours(hour, 1)) = self.under { Some(hour as usize) } else { None };
        let step = wide / 24.;
        let c_ = *c;
        let row = painted(move |brush| {
            for (hour, (length, hue)) in hours.into_iter().zip(hues).enumerate() {
                let (x, tall) = (hour as f32 * step, length * high);
                brush.rect([x, high - 2., step - 3., 2.], c_.well);
                brush.rect([x, high - tall, step - 3., tall], hue);
            }
            for hour in (0..=24).step_by(6) {
                let align = [TextAlign::Left, TextAlign::Center, TextAlign::Right][(hour > 0) as usize + (hour == 24) as usize];
                let ink = if under == Some(hour) { c_.text } else { c_.quiet };
                brush.words(&hour.to_string().into(), hour as f32 * step - 1.5, high + 4., align, brush::small(600., 13., 17.), ink);
            }
        });
        let find = move |this: &Self, x: f32, _: f32, _: &App| {
            let hour = (x / step).max(0.) as usize;
            (hour < 24 && this.hours_drawn(None)[hour] > 0.).then_some(Under::Hours(hour as u32, 1))
        };
        Some(
            at(0., 0.)
                .size_0()
                .opacity(share)
                .child(at(rest.right, rest.pile_at).w(px(rest.narrow)).child(heading(t("stats.records"), c)).child(records))
                .children(peak)
                .child(at(x, y).w(px(wide)).h(px(high + NAMES)).child(row).child(self.area("hours", find, cx))),
        )
    }
}

/// The usual week of these eight: what is read on a Monday, a Tuesday, up to the last day of a period; nothing before there are two of them.
pub fn usual_week(pieces: &[Piece], lens: &Light, begun: u32, last: u32) -> [f32; 7] {
    let from = numbers::shift(last, -55).max(begun);
    let days = numbers::between(from, last) + 1;
    if days < 14 {
        return [0.; 7];
    }
    let read = Sum::of(pieces, &[&Light::days(from, last), lens]);
    weekdays((0..days).map(|n| numbers::shift(from, n)).map(|date| (date, read.on(date))))
}

/// Seconds that a Monday, a Tuesday has on average, from days with their seconds.
fn weekdays(days: impl Iterator<Item = (u32, f32)>) -> [f32; 7] {
    let (mut sum, mut count) = ([0.; 7], [0.; 7]);
    for (date, seconds) in days {
        let weekday = numbers::weekday(date);
        (sum[weekday], count[weekday]) = (sum[weekday] + seconds, count[weekday] + 1.);
    }
    std::array::from_fn(|n| if count[n] > 0. { sum[n] / count[n] } else { 0. })
}

/// The one that is well over the mean of the others.
fn strongest(each: &[f32; 7]) -> Option<(usize, f32)> {
    let best = (0..7).max_by(|&a, &b| each[a].total_cmp(&each[b]))?;
    let others = (each.iter().sum::<f32>() - each[best]) / 6.;
    (each[best] >= 60. && each[best] > others * 1.3).then_some((best, each[best]))
}

/// The month with the most reading and its seconds; none while there is only one.
fn strongest_month(sum: &Sum) -> Option<(u32, f32)> {
    let mut months: Vec<(u32, f32)> = Vec::new();
    for (date, day) in &sum.days {
        match months.last_mut().filter(|month| month.0 == date / 100) {
            Some(month) => month.1 += day.0,
            None => months.push((date / 100, day.0)),
        }
    }
    months.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).filter(|_| months.len() > 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weekday_has_to_stand_out() {
        // Four weeks from a Tuesday on, on Sundays twice as much as on other days.
        let days = (0..28).map(|n| numbers::shift(20261201, n));
        let each = weekdays(days.map(|date| (date, if numbers::weekday(date) == 6 { 3600. } else { 1800. })));
        assert_eq!((each[0], each[6], strongest(&each)), (1800., 3600., Some((6, 3600.))));
        assert_eq!((strongest(&[1800.; 7]), strongest(&[0.; 7])), (None, None));
    }

    #[test]
    fn the_strongest_month_is_one_of_several() {
        let of = |days: &[(u32, f32)]| {
            let days = days.iter().map(|&(date, seconds)| (date, (seconds, 0))).collect();
            strongest_month(&Sum { days, ..Sum::default() })
        };
        assert_eq!(of(&[(20261105, 600.), (20261106, 600.), (20261201, 900.)]), Some((202611, 1200.)));
        assert_eq!(of(&[(20261105, 600.)]), None);
    }
}
