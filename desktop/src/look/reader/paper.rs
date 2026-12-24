//! The papers: that of the window (`window`), the night of the open book, or its light on a grey page, on a bright one, on a warm one. All
//! colours of the screen come from here as one value, by the roles of `look::Night`, so the whole window follows another paper and another
//! book in one movement.
mod window;

use super::*;
/// Which one was chosen, as the settings keep it.
pub use crate::prefs::Paper as Sort;
use std::ops::Deref;

/// The one paper that has the same colour with every book.
const CREAM: u32 = 0xF4E3C1;

impl Sort {
    pub const ALL: [Self; 5] = [Self::Window, Self::Night, Self::Dusk, Self::Day, Self::Warm];

    pub fn name(self) -> SharedString {
        t(match self {
            Self::Window => "reader.paper.window",
            Self::Night => "reader.paper.night",
            Self::Dusk => "reader.paper.dusk",
            Self::Day => "reader.paper.day",
            Self::Warm => "reader.paper.warm",
        })
    }

    fn is_light(self) -> bool {
        matches!(self, Self::Day | Self::Warm) || self == Self::Window && palette::is_light()
    }

    /// This paper while a book is the light of the window.
    pub fn paper(self, book: usize) -> Paper {
        let own = palette::nightly(book);
        match self {
            Self::Window => Paper::of_window(palette::colours(book)),
            Self::Night => Paper::dark(own),
            Self::Dusk => Paper::dusk(own),
            Self::Day => Paper::light(own, own.paper.mix(white(), 0.4)),
            Self::Warm => Paper::light(own, rgb(CREAM).into()),
        }
    }

    /// Ground and letter of the round sample in the bar. On a dark page the bright ones are turned down, or they would outshine it.
    fn sample(self, beside: Self, book: usize) -> (Hsla, Hsla) {
        let (own, paper) = (palette::nightly(book), self.paper(book));
        let turned = if self.is_light() && !beside.is_light() { 0.3 } else { 0. };
        (paper.sky[0].mix(own.room, turned), paper.print)
    }
}

/// Everything takes its colours from here. The roles mean on every paper what they mean at night: `print` letters of the
/// book, `title` large words, `text` words of the first order, `hush` of the second, `quiet` of the third, `shelf` the ground of the bar
/// and of the layers, `well` something chosen, `floor` a hollow for typing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Paper {
    night: Night,
    /// Chapters that are read: the first one, and the one beside the lamp.
    pub read: [Hsla; 2],
    /// What is left of the chapter under the lamp.
    pub left: Hsla,
    /// Chapters that are not read; the parts of the book take turns.
    pub rest: [Hsla; 2],
    /// A read and an unread one under the mouse.
    pub under: [Hsla; 2],
    /// Numbers on what is read, on what is not, and on a read one under the mouse.
    pub numbers: [Hsla; 3],
    /// Over the pictures of the book.
    pub veil: Hsla,
}

impl Deref for Paper {
    type Target = Night;

    fn deref(&self) -> &Night {
        &self.night
    }
}

impl Mix for Paper {
    fn mix(self, to: Self, share: f32) -> Self {
        let both = |a: [Hsla; 2], b: [Hsla; 2]| [a[0].mix(b[0], share), a[1].mix(b[1], share)];
        Self {
            night: self.night.mix(to.night, share),
            read: both(self.read, to.read),
            left: self.left.mix(to.left, share),
            rest: both(self.rest, to.rest),
            under: both(self.under, to.under),
            numbers: std::array::from_fn(|i| self.numbers[i].mix(to.numbers[i], share)),
            veil: self.veil.mix(to.veil, share),
        }
    }
}

impl Paper {
    /// The paper of the window in exactly these colours: while a book flies, the reader is still the room one comes from.
    pub fn like(room: Night, book: usize) -> Self {
        Self { night: room, ..Self::of_window(palette::colours(book)) }
    }

    fn dark(own: Colours) -> Self {
        let mut night = Night::from(own);
        // The sky behind a page is calmer than that behind a cover: nothing in it is brighter than the ground of the letters.
        night.sky = [own.floor.mix(own.page, 0.62), own.page.mix(own.beam, 0.24)];
        Self {
            night,
            read: [own.core, own.rim.mix(own.core, 0.1)],
            left: own.beam.mix(own.core, 0.45),
            rest: [own.well.mix(own.act, 0.3), own.well.mix(own.shelf, 0.2)],
            under: [own.rim.mix(own.lamp, 0.7), own.act.mix(own.name, 0.16)],
            numbers: [own.title.mix(white(), 0.3), own.text, own.ink],
            veil: own.room.opacity(0.18),
        }
    }

    /// A grey evening: the same hue half-way to the colour of quiet words.
    fn dusk(own: Colours) -> Self {
        let grey = |share: f32| own.room.mix(own.quiet, share);
        let bright = |colour: Hsla, share: f32| colour.mix(white(), share);
        let mine = Colours {
            room: grey(0.3),
            floor: grey(0.12),
            shelf: grey(0.2),
            well: grey(0.36),
            text: bright(own.text, 0.45),
            hush: bright(own.text, 0.1),
            quiet: own.text.mix(own.quiet, 0.3),
            print: bright(own.print, 0.4),
            title: bright(own.title, 0.35),
            soft: bright(own.soft, 0.3),
            ..own
        };
        let mut night = Night::from(mine);
        night.sky = [grey(0.36), grey(0.42)];
        night.land = [grey(0.27), grey(0.31)];
        night.glow = own.rim.mix(own.quiet, 0.35);
        Self {
            night,
            read: [own.rim, own.lamp.mix(own.rim, 0.4)],
            left: own.rim.mix(own.core, 0.08),
            rest: [grey(0.7), grey(0.6)],
            under: [own.lamp, grey(0.95)],
            numbers: [own.ink, own.floor, own.ink],
            veil: own.room.opacity(0.1),
        }
    }

    /// Dark letters. The lamp is turned down until it stands out from the page, everything else is a shade of the paper.
    fn light(own: Colours, page: Hsla) -> Self {
        let shade = |share: f32| page.mix(own.quiet, share);
        let land = [shade(0.13), shade(0.08)];
        // The percent under the chapters stands on the land in the colour of the lamp, and is read there.
        let lamp = |more: i32| own.rim.mix(own.lamp, 0.1).mix(own.core, 0.05 * more as f32);
        let lamp = (0..20).map(lamp).find(|lamp| land.iter().all(|land| palette::contrast(*lamp, *land) >= 4.5)).unwrap_or(own.core);
        let mine = Colours {
            room: page,
            floor: shade(0.16),
            shelf: page.mix(white(), 0.6),
            well: shade(0.26),
            text: own.room.mix(own.well, 0.35),
            hush: own.well.mix(own.room, 0.2),
            quiet: own.well.mix(own.quiet, 0.36),
            print: own.ink.mix(own.room, 0.35),
            title: own.core.mix(own.ink, 0.35),
            soft: own.core,
            lamp,
            name2: own.rim.mix(own.core, 0.1),
            ink: white(),
            // What shines on paper is the lamp itself, thinly: the sun behind a finished book. The light of the night would be a dark hole.
            beam: page.mix(own.lamp, 0.14),
            core: page.mix(own.lamp, 0.42),
            ..own
        };
        let mut night = Night::from(mine);
        night.sky = [page.mix(white(), 0.12), page];
        night.glow = own.lamp.mix(page, 0.3);
        night.land = land;
        Self {
            night,
            read: [own.rim.mix(page, 0.38), own.rim],
            left: own.rim.mix(page, 0.55),
            rest: [shade(0.46), shade(0.34)],
            under: [own.rim.mix(own.core, 0.35), own.quiet],
            numbers: [own.ink, own.room, white()],
            veil: transparent_black(),
        }
    }

    /// Behind the page. While the book lies on the horizon, `seen` 1, there is a glow over it; when the lamp has set, most of it goes too.
    pub fn sky(&self, seen: f32) -> Background {
        let [top, foot] = self.heights(seen);
        down(top, foot)
    }

    /// The same as its two colours, at the upper edge of the window and at its foot.
    pub fn heights(&self, seen: f32) -> [Hsla; 2] {
        [self.sky[0], self.sky[0].mix(self.sky[1], 0.4.mix(1., seen))]
    }

    /// Something that can be pressed and lights up under the mouse.
    pub fn press(&self, id: impl Into<ElementId>) -> Stateful<Div> {
        let (under, pressed) = (self.quiet.opacity(0.14), self.quiet.opacity(0.24));
        div().id(id).flex().flex_none().items_center().cursor_pointer().hover(move |s| s.bg(under)).active(move |s| s.bg(pressed))
    }

    /// The one button that glows, for what the reader most likely wants.
    pub fn glowing(&self, id: impl Into<ElementId>, high: f32) -> Stateful<Div> {
        lamp_button(id, high, self)
    }

    /// A small round button with a sign.
    pub fn round(&self, id: impl Into<ElementId>, d: &'static str, size: f32) -> Stateful<Div> {
        self.press(id).justify_center().size(px(size)).rounded(px(size / 2.)).child(glyph(d, size * 0.56))
    }

    pub fn hint(&self, text: SharedString) -> impl Fn(&mut Window, &mut App) -> AnyView + use<> {
        hint(text, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::palette::contrast;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    /// Words need 4.5 to what is behind them, the letters of the book `print`; large ones and signs need 3.
    pub fn read_well(what: &str, p: &Paper, print: f32) {
        let mut pairs: Vec<(Hsla, Hsla, f32)> = p.sky.into_iter().map(|sky| (p.print, sky, print)).collect();
        pairs.extend(p.sky.map(|sky| (p.title, sky, 4.5)));
        pairs.extend(p.land.map(|land| (p.quiet, land, 4.5)));
        // The percent of the book, in large figures.
        pairs.extend(p.land.map(|land| (p.lamp, land, 3.)));
        pairs.extend([p.shelf, p.well].map(|ground| (p.text, ground, 4.5)));
        pairs.extend([(p.quiet, p.shelf, 4.5), (p.quiet, p.sky[0], 3.), (p.ink, p.lamp, 3.), (p.lamp, p.shelf, 3.)]);
        pairs.extend([(p.text, p.floor, 4.5), (p.numbers[0], p.read[1], 3.), (p.numbers[0], p.left, 3.5)]);
        pairs.extend([(p.numbers[1], p.under[1], 3.), (p.numbers[1], p.rest[0], 4.), (p.numbers[2], p.under[0], 4.5)]);
        // The chapters stand out from the sky behind them, and the read ones from the others.
        pairs.extend([(p.read[1], p.sky[1], 2.2), (p.rest[1], p.sky[1], 1.12)]);
        for (words, ground, least) in pairs {
            let found = contrast(words, ground);
            assert!(found >= least, "{what}: {words:?} on {ground:?} has {found:.2}, not {least}");
        }
    }

    #[test]
    fn everything_can_be_read_on_every_paper_of_every_book() {
        for (book, sort) in (0..12).flat_map(|book| Sort::ALL.map(|sort| (book, sort))) {
            read_well(&format!("{sort:?} of book {book}"), &sort.paper(book), if sort == Sort::Dusk { 5.5 } else { 7. });
        }
    }

    #[test]
    fn a_paper_goes_over_into_another_one() {
        let (night, day) = (Sort::Night.paper(0), Sort::Day.paper(6));
        assert!(night.mix(day, 0.) == night && night.mix(day, 1.) == day);
        let half = night.mix(day, 0.5);
        assert!(half.print != night.print && half.read[1] != day.read[1] && half.sky[0] != day.sky[0]);
    }
}
