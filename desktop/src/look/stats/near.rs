//! Between the small ring and the pile stands what the ring cannot say: beside a week and a month their notes (`notes`), beside a single
//! day, whose hours stand in the chart, the days around it and its diary.
use super::*;

/// Where the days around a day begin under their heading.
pub const AROUND_AT: f32 = 62.;

/// A stretch of reading: hours of a day beside each other with the same book.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Entry {
    pub from: u32,
    pub hours: u32,
    pub book: usize,
    pub seconds: f64,
    /// As it is said: all of them add up to the day.
    pub minutes: u32,
    pub words: usize,
}

/// What was read on a day, one stretch after the other, whatever it was read on.
pub fn diary(pieces: &[Piece], day: u32, of_day: &OfDay) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for piece in pieces.iter().filter(|piece| piece.date == day) {
        let Counters { seconds, words } = piece.read;
        match entries.iter_mut().find(|entry| entry.book == piece.book && piece.hour <= entry.from + entry.hours) {
            Some(entry) => {
                entry.hours = entry.hours.max(piece.hour + 1 - entry.from);
                (entry.seconds, entry.words) = (entry.seconds + seconds, entry.words + words);
            }
            None => entries.push(Entry { from: piece.hour, hours: 1, book: piece.book, seconds, minutes: 0, words }),
        }
    }
    entries.retain(|entry| entry.seconds >= 59.95);
    entries.iter_mut().for_each(|entry| entry.minutes = of_day.of(Some(entry.book), (entry.from, entry.hours)));
    entries
}

/// Height of the days around a day.
pub fn around_high(rest: &Places) -> f32 {
    (rest.beside_high * 0.22).min(110.)
}

impl Stats {
    pub(super) fn beside(&self, places: &Places, c: &Night, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let share = places::early(places.grown) * places::early(places.piled);
        if share <= 0. {
            return None;
        }
        // It keeps its place while the ring grows over it.
        let rest = Places::now(room(), 0., 0., false);
        let field = at(rest.beside_x, rest.beside_y).w(px(rest.beside_wide)).h(px(rest.beside_high)).opacity(share);
        Some(match &self.near {
            Some(month) => self.days_around(field, month, &rest, c, window, cx),
            None => self.when(field, &rest, c, cx),
        })
    }

    /// The days of the month around the one that is shown, and the hours of that day in words.
    fn days_around(&self, field: Div, month: &Report, rest: &Places, c: &Night, window: &Window, cx: &mut Context<Self>) -> Div {
        let (wide, high) = (rest.beside_wide, around_high(rest));
        let name = pick("ui.months.of", (self.period.date / 100 % 100) as usize - 1);
        // Only days that somebody knows of: before the first one nothing was written down.
        let days = numbers::between(month.from.max(self.around.begun), month.to.min(self.today)) + 1;
        let per_day = month.minutes.checked_div(days.max(1) as u32).filter(|minutes| *minutes > 0 && !self.is_young());
        let note = per_day.map(|minutes| fill("stats.near.mean", &[("span", &numbers::span(minutes))]));
        let first = month.from;
        let find = move |this: &Self, x: f32, y: f32, _: &App| {
            let i = (x / chart::slot(this.row.len(), wide).0).floor();
            let found = (0. ..this.row.passed() as f32).contains(&i) && (-6. ..=high + 20.).contains(&y);
            found.then(|| Under::Day(numbers::shift(first, i as i32)))
        };
        let under = match self.under {
            Some(Under::Day(day)) if day / 100 == first / 100 => Some((day - first) as usize),
            _ => None,
        };
        let row = painted(self.row.picture(*c, under, wide, high));
        field
            .child(heading(fill("stats.near", &[("month", &name)]), c))
            .children(note.map(|note| label(note).mt(px(6.)).text_color(c.quiet)))
            .child(at(0., AROUND_AT).w_full().h(px(high + 22.)).child(row).child(self.area("near", find, cx)))
            .children(self.diary(rest, AROUND_AT + high + 40., c, window, cx))
    }

    /// The hours of the day in words, as on the tablet: when, which book, how long. A row lights its hour everywhere.
    fn diary(&self, rest: &Places, from: f32, c: &Night, window: &Window, cx: &mut Context<Self>) -> Vec<Div> {
        const STEP: f32 = 50.;
        let shelf = self.kit.model.read(cx).shelf();
        let mut rows = self.diary.clone();
        let room = ((rest.beside_high - from) / STEP).max(1.) as usize;
        // The longest ones, in the order of the day.
        while rows.len() > room {
            let least = (0..rows.len()).min_by(|&a, &b| rows[a].seconds.total_cmp(&rows[b].seconds)).unwrap_or(0);
            rows.remove(least);
        }
        let row = |(n, entry): (usize, Entry)| {
            let Entry { from: hour, hours, book: index, minutes, words: count, .. } = entry;
            let book = shelf.books.get(index)?;
            let on = self.under == Some(Under::Hours(hour, hours));
            let part = pick("stats.day.parts", (hour / 6) as usize);
            let told = fill("stats.near.told", &[("time", &numbers::span(minutes)), ("words", &words::words(count))]);
            // The hours stand in a column of their own where the names of the books have room beside it.
            let wide = rest.beside_wide >= 290.;
            let clock = fill("stats.near.hours", &[("from", &hour.to_string()), ("to", &(hour + hours).to_string())]);
            let clock = figure(if wide { 20. } else { 17. }, 22., clock);
            let clock = clock.text_color(if on { c.title } else { c.text });
            let name = title(if wide { 16. } else { 15.5 }, 22., book.short.clone()).truncate();
            let told = say(500., 13.5, 17., told).text_color(c.quiet).truncate();
            let words = div().flex_1().min_w_0().child(name);
            let (time, words) = if wide {
                let time = div().w(px(54.)).flex_none().child(clock).child(say(500., 13., 17., part).text_color(c.quiet));
                (Some(time), words.child(told))
            } else {
                (
                    None,
                    words
                        .child(div().flex().items_center().gap(px(7.)).child(clock.line_height(px(17.)).flex_none()).child(told.min_w_0())),
                )
            };
            let row = div()
                .id(("hour", hour as usize * 100 + index))
                .size_full()
                .flex()
                .items_center()
                .gap(px(9.))
                .cursor_pointer()
                .children(time)
                .child(cover(&self.kit, index, 27., 40., window, cx))
                .child(words)
                .on_click(cx.listener(move |this, _, _, cx| this.choose(Some(Lens::Book(index)), cx)));
            Some(at(0., from + n as f32 * STEP).w_full().h(px(STEP - 6.)).child(self.pointing(row, Under::Hours(hour, hours), cx)))
        };
        rows.into_iter().enumerate().filter_map(row).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diary_tells_stretches_of_reading() {
        let piece = |date: u32, hour: u32, book: usize, device: Device, seconds: f64| Piece {
            date,
            hour,
            book,
            device,
            read: Counters { seconds, words: 100 },
        };
        let pieces = [
            piece(20261222, 21, 0, Device::Phone, 300.),
            piece(20261222, 21, 1, Device::Phone, 45.),
            piece(20261222, 21, 0, Device::Tablet, 120.),
            piece(20261223, 7, 1, Device::Phone, 60.),
            piece(20261223, 8, 1, Device::Phone, 300.),
            piece(20261223, 8, 0, Device::Phone, 240.),
            piece(20261223, 10, 1, Device::Phone, 60.),
        ];
        // Phone and tablet in the same hour are one line, and a glance into another book is none.
        let shelf = crate::model::Shelf::default();
        let told = |day: u32, whole: u32| diary(&pieces, day, &OfDay::new(&pieces, day, whole, Keeps { open: 9, shelf: &shelf }));
        assert_eq!(told(20261222, 7), [Entry { from: 21, hours: 1, book: 0, seconds: 420., minutes: 7, words: 200 }]);
        // Two hours with one book are one stretch; after a pause of an hour another one begins.
        let seen: Vec<_> = told(20261223, 11).iter().map(|entry| (entry.from, entry.hours, entry.book, entry.minutes)).collect();
        assert_eq!(seen, [(7, 2, 1, 6), (8, 1, 0, 4), (10, 1, 1, 1)]);
    }
}
