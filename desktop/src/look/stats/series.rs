//! A series on its way: the volumes beside each other, each as high as it takes to read and as bright as it is read. It stands in the place
//! of the last days for a finished book whose days nobody has written down.
use super::{brush::figures, side::steps, *};
use crate::model::Shelf;

/// So many volumes stand beside each other at most. The sentence under them counts the whole series.
const MOST: usize = 12;

/// A volume as a column.
#[derive(Clone, PartialEq, Debug)]
struct Volume {
    book: usize,
    /// Its number in the series.
    number: SharedString,
    /// Minutes that it takes, and the part of them that is read, 0 to 1.
    minutes: f32,
    read: f32,
    /// Its text is on this computer. Of the others nobody knows how long they are.
    here: bool,
}

/// The volumes around this one, in the order of the series; none when it stands alone.
fn volumes(shelf: &Shelf, book: usize) -> Vec<Volume> {
    let series = shelf.series(book);
    if series.len() < 2 {
        return Vec::new();
    }
    let at = series.iter().position(|&other| other == book).unwrap_or(0);
    let from = at.saturating_sub(MOST / 2).min(series.len().saturating_sub(MOST));
    let known: Vec<f32> = series.iter().map(|&i| shelf.books[i].minutes as f32).filter(|minutes| *minutes > 0.).collect();
    let mean = known.iter().sum::<f32>() / known.len().max(1) as f32;
    let volume = |&book: &usize| {
        let of = &shelf.books[book];
        let minutes = if of.here() && of.minutes > 0 { of.minutes as f32 } else { mean };
        let number = of.number.map(numbers::decimal).unwrap_or_default();
        Volume { book, number, minutes, read: if of.here() { of.read() / 100. } else { 0. }, here: of.here() }
    };
    series.iter().skip(from).take(MOST).map(volume).collect()
}

/// One sentence about the whole series of a book, or about the volume under the mouse.
fn said(shelf: &Shelf, book: usize, under: Option<usize>) -> SharedString {
    if let Some(book) = under.and_then(|book| shelf.books.get(book)) {
        let name = if is_volume(book) { "ui.volume" } else { "ui.book" };
        let name = book.number.map_or_else(|| book.short.clone(), |number| sentence(&fill(name, &[("n", &numbers::decimal(number))])));
        let left = book.here() && book.minutes_left > 0;
        let time = if left { numbers::rough_span(book.minutes_left) } else { SharedString::default() };
        let key = if left { "stats.series.book.left" } else { "stats.series.book" };
        return fill(key, &[("book", &name), ("state", &state_words(book)), ("time", &time)]);
    }
    let series = shelf.series(book);
    let volumes = || series.iter().map(|&i| &shelf.books[i]);
    let read = volumes().filter(|book| book.state == State::Finished).count();
    let left: u32 = volumes().map(|book| book.minutes_left).sum();
    if left == 0 && read == series.len() {
        return t("stats.series.done");
    }
    let (read, all) = (read.to_string(), series.len().to_string());
    if left == 0 {
        return fill("stats.series.read", &[("read", &read), ("all", &all)]);
    }
    fill("stats.series.left", &[("read", &read), ("all", &all), ("span", &numbers::rough_span(left))])
}

impl Stats {
    /// `size`: width and height of the columns with what stands over and under them.
    pub(super) fn series(&self, field: Div, (wide, high): (f32, f32), share: f32, c: &Night, cx: &mut Context<Self>) -> Div {
        let shelf = self.kit.model.read(cx).shelf();
        let (lit, _) = self.side.words();
        let volumes: Rc<[Volume]> = volumes(&shelf, lit).into();
        if volumes.is_empty() {
            return field;
        }
        let (under, night) = (self.side.day, *c);
        let sentence = said(&shelf, lit, under.and_then(|i| volumes.get(i)).map(|volume| volume.book));
        // A few volumes are broad like books on the shelf, many are like days.
        let (step, own) = steps(wide, volumes.len(), 4);
        let columns = volumes.clone();
        let row = painted(move |brush| {
            let c = &night;
            let most = columns.iter().map(|volume| volume.minutes).fold(1., f32::max);
            for (i, volume) in columns.iter().enumerate() {
                let (x, on, now) = (i as f32 * step, under == Some(i), volume.book == lit);
                let tall = volume.minutes / most * (high - 50.) * share;
                let (top, read) = (high - 24. - tall, tall * volume.read);
                let ground = if volume.here { c.beam } else { c.empty() };
                brush.rect([x, top, own, tall - read], if on { ground.mix(c.core, 0.5) } else { ground });
                if volume.read < 1. {
                    brush.rect([x, top, own, 2.], c.rim.opacity(if volume.here { 1. } else { 0.5 }));
                }
                let bright = match () {
                    _ if on => c.lamp.mix(c.text, 0.25).into(),
                    _ if now => c.lamp.into(),
                    _ => linear_gradient(180., linear_color_stop(c.open, 0.), linear_color_stop(c.core, 1.)),
                };
                brush.rect([x, high - 24. - read, own, read], bright);
                let ink = match () {
                    _ if now => c.lamp,
                    _ if on => c.title,
                    _ => c.soft,
                };
                if volume.read > 0. {
                    let percent = numbers::percent(volume.read * 100.);
                    brush.words(
                        &percent,
                        x + own / 2.,
                        top - 26.,
                        TextAlign::Center,
                        // As large as they have room beside each other.
                        figures(
                            if own > 50. {
                                22.
                            } else if step > 34. {
                                16.
                            } else {
                                14.
                            },
                            26.,
                        ),
                        ink.opacity(share),
                    );
                }
                let ink = if now || on { c.text } else { c.quiet };
                brush.words(&volume.number, x + own / 2., high - 24., TextAlign::Center, figures(18., 24.), ink.opacity(share));
            }
        });
        let view = cx.entity();
        let hand = scrub("series", move |s, window, cx| {
            let i = (s.x / step).floor();
            let found =
                (s.phase != Phase::Leave && i >= 0. && (0. ..=high).contains(&s.y)).then_some(i as usize).filter(|i| *i < volumes.len());
            view.update(cx, |this, cx| {
                if s.phase == Phase::Leave && this.area != "series" {
                    return;
                }
                this.area = "series";
                if std::mem::replace(&mut this.side.day, found) != found {
                    cx.notify();
                }
                let book = found.map(|i| volumes[i].book);
                // What was read of it shines everywhere, as from every other place.
                this.point(book.map(Under::Book), cx);
                if s.phase == Phase::Up
                    && let Some(book) = book
                {
                    if this.books.iter().any(|share| share.book == book) {
                        this.choose(Some(Lens::Book(book)), cx);
                    } else {
                        // Nothing was read of it yet: its page tells what there is.
                        this.about.update(cx, |about, cx| about.open(book, window, cx));
                    }
                }
            });
        });
        let hand = hand.cursor(if under.is_some() { CursorStyle::PointingHand } else { CursorStyle::Arrow });
        field
            .child(heading(t("stats.series"), c).opacity(share))
            .child(at(0., 34.).w_full().h(px(high)).child(row).child(hand))
            .child(at(0., high + 41.).child(remark(sentence, c).opacity(share)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    fn shelf(states: &[(State, u32, f32)]) -> Shelf {
        let books = states.iter().enumerate().map(|(i, &(state, minutes, percent))| Book {
            series: Some("Sea".into()),
            number: Some(i as f32 + 1.),
            state,
            minutes,
            minutes_left: if state == State::Finished { 0 } else { (minutes as f32 * (1. - percent / 100.)) as u32 },
            percent,
            ..Book::default()
        });
        Shelf { books: books.collect(), ..Shelf::default() }
    }

    #[test]
    fn volumes_are_as_high_as_they_are_long_and_as_bright_as_they_are_read() {
        let shelf =
            shelf(&[(State::Finished, 800, 99.6), (State::Finished, 1600, 100.), (State::Reading, 1800, 49.), (State::Cloud, 0, 0.)]);
        let found = volumes(&shelf, 1);
        assert_eq!(
            found.iter().map(|volume| (volume.minutes, volume.read)).collect::<Vec<_>>(),
            [(800., 1.), (1600., 1.), (1800., 0.49), (1400., 0.)]
        );
        assert_eq!((found[3].here, found[2].number.as_ref()), (false, "3"));
        // The sentence is about all of them, or about one.
        assert!(said(&shelf, 1, None).contains(numbers::rough_span(918).as_ref()));
        assert!(said(&shelf, 1, Some(2)).contains(numbers::percent(49.).as_ref()));
    }

    #[test]
    fn a_book_alone_has_no_series_and_a_long_one_shows_its_neighbours() {
        assert!(volumes(&shelf(&[(State::Finished, 800, 100.)]), 0).is_empty());
        let long = shelf(&[(State::Finished, 600, 100.); 30]);
        let numbers = |at: usize| volumes(&long, at).iter().map(|volume| volume.book).collect::<Vec<_>>();
        assert_eq!((numbers(0)[0], numbers(15)[0], numbers(29)[0], numbers(15).len()), (0, 9, 18, MOST));
        assert_eq!(said(&long, 0, None), t("stats.series.done"));
        // Those that find no place are counted all the same.
        let begun: Vec<_> = (0..30).map(|i| if i < 4 { (State::Finished, 600, 100.) } else { (State::Unread, 600, 0.) }).collect();
        let told = said(&shelf(&begun), 2, None);
        assert!(told.contains("30") && told.contains(numbers::rough_span(26 * 600).as_ref()), "{told}");
    }
}
