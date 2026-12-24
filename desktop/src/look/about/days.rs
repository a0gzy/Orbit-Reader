//! When a book was read: its days and hours in words, and a column for each of the last days. Only real reading counts: whoever looks into
//! a book that he finished in spring has not read it today.
use super::*;
use crate::model::Day;

/// So many days are drawn at most.
const DAYS: usize = 42;
/// Height of the columns.
const HIGH: f32 = 44.;

/// A minute makes a day of reading, as in the statistics.
fn is_read(day: &Day) -> bool {
    day.read.seconds >= 60.
}

/// The days that are drawn: the last ones up to the last with reading. Where most of them are empty only those with reading are left: a few
/// evenings over half a year are no dotted line.
fn shown(days: &[Day]) -> Vec<Day> {
    let Some(last) = days.iter().rposition(is_read) else { return Vec::new() };
    let row = &days[(last + 1).saturating_sub(DAYS)..=last];
    if row.iter().filter(|day| is_read(day)).count() * 3 >= row.len() {
        return row.to_vec();
    }
    let read: Vec<Day> = days[..=last].iter().filter(|day| is_read(day)).copied().collect();
    read[read.len().saturating_sub(DAYS)..].to_vec()
}

impl About {
    /// Days and hours with their columns, under a heading of their own. None for a book that lies elsewhere and was never read: there is
    /// nothing to say about it.
    pub(super) fn days(&self, index: usize, book: &Book, c: &Colours, cx: &mut Context<Self>) -> Option<Div> {
        let days = self.kit.model.read(cx).book_days(index);
        if !book.here() && days.minutes == 0 {
            return None;
        }
        let today = clock::now().date;
        let place = div().flex_none().child(figure(21., 24., t("about.reading")).text_color(c.name));
        let strong = |words: SharedString| say(700., 15., 21., words).mt(px(6.)).text_color(c.text);
        let quiet = |words: SharedString| say(500., 14., 20., words).text_color(c.quiet);
        let read = self.kit.model.read(cx).days_of(index, &days);
        let shown = shown(read);
        let Some(last) = shown.last().filter(|_| days.minutes > 0) else {
            // Hours of an older program have no days, and a place may come from a device that counted nothing.
            let begun = matches!(book.state, State::Reading | State::Finished);
            return Some(match days.minutes {
                0 if begun => place.child(quiet(t("about.days.unknown")).mt(px(6.))),
                0 => place.child(quiet(t("about.days.none")).mt(px(6.))),
                minutes => place.child(strong(numbers::span(minutes))).child(quiet(t("about.days.undated.how"))),
            });
        };
        let most = shown.iter().map(|day| day.read.seconds).fold(60., f64::max);
        let told = self.day.and_then(|i| shown.get(i)).filter(|day| day.read.seconds > 0.);
        let (first, second) = match told {
            Some(day) => (numbers::day_month_year(day.date, today), numbers::span_of_seconds(day.read.seconds)),
            None => (
                fill(
                    "about.days",
                    &[
                        ("days", &plural("ui.days", read.iter().filter(|day| is_read(day)).count() as u64)),
                        ("span", &numbers::span(days.minutes)),
                    ],
                ),
                fill("about.days.last", &[("when", &numbers::when(last.date, today))]),
            ),
        };
        let count = shown.len();
        let columns = shown.iter().enumerate().map(|(i, day)| {
            let share = (day.read.seconds / most) as f32;
            let colour = match () {
                _ if share <= 0. => c.well,
                _ if self.day == Some(i) => c.title,
                _ if i + 1 == count => c.lamp,
                _ => c.act,
            };
            div()
                .id(("day", i))
                .flex_1()
                .max_w(px(14.))
                .h_full()
                .flex()
                .items_end()
                .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                    if *on || this.day == Some(i) {
                        this.day = on.then_some(i);
                        cx.notify();
                    }
                }))
                .child(div().w_full().mr(px(if count > 24 { 1. } else { 2. })).h(px(2_f32.max(share * HIGH))).bg(colour))
        });
        let columns: Vec<_> = columns.collect();
        Some(place.child(strong(first)).child(quiet(second)).child(div().mt(px(10.)).h(px(HIGH)).flex().items_end().children(columns)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Counters;
    use std::prelude::v1::test;

    fn days(minutes: &[u32]) -> Vec<Day> {
        let day = |(i, &minutes): (usize, &u32)| Day {
            date: numbers::shift(20260301, i as i32),
            read: Counters { seconds: f64::from(minutes) * 60., words: 0 },
        };
        minutes.iter().enumerate().map(day).collect()
    }

    #[test]
    fn a_look_into_a_book_is_no_day_of_reading() {
        let mut spring = days(&[30; 45]);
        let before = shown(&spring);
        assert_eq!((before.len(), before[41].date), (DAYS, numbers::shift(20260301, 44)));
        // Half a year later somebody looks into it for twenty seconds.
        spring.extend(days(&[0; 245]).into_iter().skip(45));
        spring.last_mut().unwrap().read.seconds = 20.;
        assert_eq!(shown(&spring), before);
        assert!(shown(&days(&[0, 0])).is_empty() && shown(&[]).is_empty());
    }

    #[test]
    fn a_few_evenings_are_no_dotted_line() {
        let mut rare = vec![0; 200];
        for at in [3, 60, 120, 199] {
            rare[at] = 20;
        }
        assert_eq!(shown(&days(&rare)).len(), 4);
        // Every second day is a row that is worth seeing.
        let often: Vec<u32> = (0..40).map(|day| if day % 2 == 0 { 0 } else { 15 }).collect();
        assert_eq!(shown(&days(&often)).len(), 40);
    }
}
