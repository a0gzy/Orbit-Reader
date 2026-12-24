//! A small plate that tells about the thing under the mouse: a day, a week, an hour. There is one, and it goes from thing to
//! thing instead of vanishing and coming again.
use super::brush::Rect;
use crate::{
    look::{Night, say, sheet},
    ui::prelude::*,
};
use std::time::Duration;

#[derive(Clone, PartialEq, Default)]
pub struct Told {
    pub title: SharedString,
    pub amount: SharedString,
    /// Colour, name and time of every book.
    pub rows: Vec<(Hsla, SharedString, SharedString)>,
    /// A quiet last line.
    pub note: SharedString,
}

/// Where the thing is that a plate tells about, in the units of the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Thing {
    /// The plate stands over it; beside it when that would take it higher than `ceiling`.
    Under { at: Rect, ceiling: f32 },
    /// The plate stands under it.
    Over(Rect),
}

/// Room inside of its edges, the widest one, height of a book, distance from the thing.
const PAD: f32 = 14.;
const WIDEST: f32 = 300.;
const ROW: f32 = 21.;
const AWAY: f32 = 10.;

pub struct Plate {
    told: Told,
    size: (f32, f32),
    /// Its left upper corner.
    x: Glide,
    y: Glide,
    there: Ease,
}

impl Told {
    /// Room before the books.
    fn gap(&self) -> f32 {
        if self.rows.is_empty() { 0. } else { 6. }
    }

    /// The size of the plate that says this.
    fn size(&self, cx: &App) -> (f32, f32) {
        let sans = |weight: f32, size: f32, text: &str| Face::Sans.width(weight, text, cx) * size;
        let row = |(_, name, time): &(Hsla, SharedString, SharedString)| 18. + sans(600., 14., name) + 18. + sans(700., 14., time);
        let single = [sans(700., 15., &self.title), sans(500., 14., &self.note), Face::Narrow.width(900., &self.amount, cx) * 28.];
        let wide = self.rows.iter().map(row).chain(single).fold(0., f32::max) + 2. * PAD + 2.;
        let line = |text: &SharedString, high: f32| if text.is_empty() { 0. } else { high };
        let high = 42. + line(&self.amount, 30.) + self.rows.len() as f32 * ROW + self.gap() + line(&self.note, 20.);
        (wide.min(WIDEST), high)
    }
}

/// The left upper corner of a plate of this size between two edges.
fn corner(thing: Thing, (wide, high): (f32, f32), (first, last): (f32, f32)) -> (f32, f32) {
    let inside = |x: f32| x.min(last - wide).max(first);
    match thing {
        Thing::Over([x, y, w, h]) => (inside(x + (w - wide) / 2.), y + h + AWAY),
        Thing::Under { at: [x, y, w, _], ceiling } => {
            let above = y - AWAY - high;
            if above >= ceiling {
                return (inside(x + (w - wide) / 2.), above);
            }
            let right = x + w + AWAY;
            (if right + wide <= last { right } else { x - AWAY - wide }, ceiling)
        }
    }
}

impl Plate {
    pub fn new() -> Self {
        let there = Ease::new(0.).time(Duration::from_millis(120));
        Self { told: Told::default(), size: (0., 0.), x: Glide::new(0., 24.), y: Glide::new(0., 24.), there }
    }

    /// Tells about a thing; the plate stays between these two edges.
    pub fn tell(&mut self, told: Told, thing: Thing, edges: (f32, f32), cx: &App) {
        self.size = told.size(cx);
        self.told = told;
        let (x, y) = corner(thing, self.size, edges);
        if self.there.at > 0. {
            self.x.to(x);
            self.y.to(y);
        } else {
            self.x.set(x);
            self.y.set(y);
        }
        self.there.to(1.);
    }

    pub fn hide(&mut self) {
        self.there.to(0.);
    }

    pub fn moving(&mut self) -> [&mut dyn Moves; 3] {
        [&mut self.x, &mut self.y, &mut self.there]
    }

    pub fn show(&self, c: &Night) -> Option<impl IntoElement + use<>> {
        let share = self.there.at;
        if share <= 0. {
            return None;
        }
        let Told { title, amount, rows, note } = &self.told;
        let row = |(colour, name, time): &(Hsla, SharedString, SharedString)| {
            div()
                .h(px(ROW))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().size(px(10.)).flex_none().bg(*colour))
                .child(say(600., 14., 18., name.clone()).flex_1().truncate())
                .child(say(700., 14., 18., time.clone()).flex_none().pl(px(10.)).text_color(c.text))
        };
        Some(
            sheet(c)
                .absolute()
                .left(px(self.x.at))
                .top(px(self.y.at))
                .w(px(self.size.0))
                .px(px(PAD - 1.))
                .py(px(10.))
                .opacity(share)
                .text_color(c.quiet)
                .child(say(700., 15., 20., title.clone()).truncate())
                .children(
                    (!amount.is_empty())
                        .then(|| words(Face::Narrow, 900., 28., 30., amount.clone()).text_color(c.text).whitespace_nowrap()),
                )
                .children((!rows.is_empty()).then(|| div().pt(px(self.told.gap())).children(rows.iter().map(row))))
                .children((!note.is_empty()).then(|| say(500., 14., 20., note.clone()).truncate())),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plate_leaves_its_thing_free() {
        let (size, edges) = ((200., 100.), (8., 1432.));
        let under = |x: f32, y: f32| corner(Thing::Under { at: [x, y, 20., 300.], ceiling: 190. }, size, edges);
        assert_eq!(under(700., 330.), (610., 220.));
        // Too high for a plate over it: beside, and on the other side at the edge of the window.
        assert_eq!((under(700., 250.), under(1300., 250.)), ((730., 190.), (1090., 190.)));
        assert_eq!(under(20., 400.).0, 8.);
        assert_eq!(corner(Thing::Over([700., 500., 100., 20.]), size, edges), (650., 530.));
    }
}
