//! The paper that follows the window: whoever has not chosen another one reads on it. At night the page lies in the night of the window, on a
//! black ground it is black itself. By day it is light paper in the hue of the window, a little warmer than the bars around it: a page is
//! looked at for hours, and in the light of a blue book it would be cold. It is never white, and its ink is a little less than black.
use super::*;
use crate::prefs::{Day, Theme};

/// How much of the warm paper is in that of the day.
const WARM: f32 = 0.42;

impl Paper {
    /// `own` are the colours that the window has.
    pub(super) fn of_window(own: Colours) -> Self {
        match () {
            _ if own.room.l > 0.6 => Self::morning(own),
            _ if own.room.l > 0. => Self::dark(own),
            _ => {
                // Of the lamp only the light on the air right beside it is left.
                let mut paper = Self::dark(own);
                (paper.night.sky, paper.veil) = ([black(); 2], own.room.opacity(0.1));
                paper
            }
        }
    }

    fn morning(own: Colours) -> Self {
        let page = own.room.mix(rgb(CREAM).into(), WARM);
        let mine = Colours { print: own.text, hush: own.text.mix(own.quiet, 0.55), ..own };
        let mut night = Night::from(mine);
        // Over the horizon a breath of the lamp, as in the library.
        night.sky = [page, page.mix(own.beam, 0.45)];
        Self {
            night,
            read: [own.rim.mix(page, 0.45), own.rim],
            left: own.rim.mix(page, 0.62),
            rest: [own.well.mix(own.quiet, 0.24), own.well.mix(own.quiet, 0.1)],
            under: [own.lamp, own.well.mix(own.quiet, 0.45)],
            numbers: [own.text, own.text, own.ink],
            veil: transparent_black(),
        }
    }
}

impl Sort {
    /// The round sample of a paper: its ground and a letter on it. That of the window has two halves, its night and its day.
    pub fn disc(self, beside: Self, book: usize, theme: Theme, size: f32) -> Div {
        let (all, letter) = (div().relative().size(px(size)), size * 0.5 + 1.);
        let letter = |ink: Hsla| {
            let letter = ui::words(Face::Serif, 500., letter, letter * 1.3, t("ui.sample")).pt(px(1.)).text_color(ink);
            div().size(px(size)).flex().items_center().justify_center().child(letter)
        };
        if self != Self::Window {
            let (ground, ink) = self.sample(beside, book);
            return all.rounded(px(size / 2.)).bg(ground).child(letter(ink));
        }
        let (turned, r) = (if beside.is_light() { 0. } else { 0.3 }, size / 2.);
        let mut grounds = Drawing::new();
        let halves = [Day::Dark, Day::Light].map(|day| {
            let (paper, right) = (Paper::of_window(palette::with(Theme { day, ..theme }, book)), day == Day::Light);
            let ground = if right { paper.sky[0].mix(palette::nightly(book).room, turned) } else { paper.sky[0] };
            grounds.fill(&format!("M{r} 0A{r} {r} 0 0 {} {r} {size}Z", right as u8), ground);
            // Each half shows its own part of the same letter.
            let left = if right { r } else { 0. };
            at(left, 0.).w(px(r)).h(px(size)).overflow_hidden().child(at(-left, 0.).child(letter(paper.print)))
        });
        all.child(Rc::new(grounds).show()).children(halves)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{look::palette::contrast, prefs::Light};
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    fn themes() -> impl Iterator<Item = Theme> {
        [Light::Book, Light::Sea, Light::Forest, Light::Dusk, Light::Lilac, Light::Ember, Light::Moon, Light::Pearl]
            .into_iter()
            .flat_map(|light| [(Day::Dark, false), (Day::Dark, true), (Day::Light, false)].map(|(day, black)| Theme { day, light, black }))
    }

    #[test]
    fn the_page_of_the_window_can_be_read_in_every_theme() {
        for (book, theme) in (0..14).flat_map(|book| themes().map(move |theme| (book, theme))) {
            let p = Paper::of_window(palette::with(theme, book));
            super::super::tests::read_well(&format!("the window in {theme:?} with book {book}"), &p, 7.);
            if theme.day == Day::Light {
                // For hours: clear, but neither white nor black.
                let letters = contrast(p.print, p.sky[0]);
                assert!((11.5..14.).contains(&letters) && p.day == 1., "{theme:?}, book {book}: {letters:.2}");
                assert!(contrast(white(), p.sky[0]) > 1.12, "{theme:?}, book {book}: glares");
            } else if theme.black {
                assert!([p.sky[0], p.sky[1], p.land[0], p.land[1]].iter().all(|ground| ground.l == 0.));
            }
        }
    }

    #[test]
    fn at_night_it_is_the_night_of_the_open_book() {
        for book in 0..14 {
            assert_eq!(Sort::Window.paper(book), Sort::Night.paper(book));
            let day = palette::with(Theme { day: Day::Light, ..Theme::default() }, book);
            assert!(Paper::of_window(day).sky[0].l > 0.88);
        }
    }
}
