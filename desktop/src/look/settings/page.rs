//! How the text of a book is set: the choices on the left, on the right the living piece of page, on the ground the papers.
use super::{
    parts::{gap, line},
    *,
};
use crate::prefs::{Columns, Page, PageMargin, Paper as Sort, Spacing, Turn};

const COLUMNS: [(&str, Columns); 3] = [("settings.auto", Columns::Auto), ("settings.one", Columns::One), ("settings.two", Columns::Two)];
const TURNS: [(&str, Turn); 3] = [("settings.slide", Turn::Slide), ("settings.fade", Turn::Fade), ("settings.still", Turn::Still)];
const PAPERS: [(Sort, &str); 5] = [
    (Sort::Window, "reader.paper.window"),
    (Sort::Night, "reader.paper.night"),
    (Sort::Dusk, "reader.paper.dusk"),
    (Sort::Day, "reader.paper.day"),
    (Sort::Warm, "reader.paper.warm"),
];
/// Sizes of the letters.
const SIZES: (f32, f32) = (14., 32.);
/// A face in the row, and in the list of those of Windows.
const CHIP: (f32, f32) = (88., 84.);
const ROW: f32 = 38.;
/// The face of Windows that is offered as long as none was chosen.
const FIRST: &str = "Georgia";

/// A value of a slider.
fn along((from, to): (f32, f32), value: f32) -> f32 {
    ((value - from) / (to - from)).clamp(0., 1.)
}

/// Words in any face that there is.
fn written(family: &str, size: f32, high: f32, words: SharedString, cx: &App) -> Div {
    Page { face: family.to_owned(), ..Page::default() }.written(size, high, words, cx)
}

impl Settings {
    fn set_page(cx: &mut App, set: impl FnOnce(&mut Page)) {
        prefs::change(cx, |prefs| set(&mut prefs.page));
    }

    fn chip(id: &'static str, family: &str, name: SharedString, on: bool, c: &Night, cx: &App) -> Stateful<Div> {
        let (quiet, edge) = (c.quiet, if on { c.lamp } else { c.quiet.opacity(0.22) });
        div()
            .id(id)
            .relative()
            .w(px(CHIP.0))
            .h(px(CHIP.1))
            .flex_none()
            .rounded(px(12.))
            .border_2()
            .border_color(edge)
            .when(!on, |chip| chip.hover(move |s| s.bg(quiet.opacity(0.1))))
            .cursor_pointer()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .child(written(family, 31., 40., t("reader.letters"), cx).text_color(c.text))
            .child(say(600., 13., 17., name).max_w_full().px(px(4.)).truncate().text_color(if on { c.text } else { c.quiet }))
    }

    /// The faces that the program brings along, and one of this Windows, behind which stand all others.
    fn row_of_faces(&mut self, page: &Page, c: &Night, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let ours = [("spectral", Face::Serif, "Spectral"), ("literata", Face::Book, "Literata"), ("ysabeau", Face::Soft, "Ysabeau")];
        let stored = |face: Face| if face == Face::Serif { String::new() } else { face.family().to_string() };
        let mut row = div().flex().justify_between();
        let mut found = false;
        for (id, face, name) in ours {
            let family = stored(face);
            let on = page.face == family;
            found |= on;
            let chip = Self::chip(id, &face.family(), name.into(), on, c, cx);
            row = row.child(chip.on_click(move |_, _, cx| Self::set_page(cx, |page| page.face = family.clone())));
        }
        let family: SharedString = if found { FIRST.into() } else { page.face.clone().into() };
        let more = Self::chip("windows", &family, if found { t("settings.face.more") } else { family.clone() }, !found, c, cx);
        let sign = at(CHIP.0 - 24., 5.).text_color(c.quiet).child(glyph(CHEVRON, 15.));
        let more = more.child(sign).on_click(cx.listener(|this, _, window, cx| {
            this.layer.toggle(Open::Faces, Spot::Below, window, cx);
            cx.notify();
        }));
        let list = self.layer.show(window, cx).map(|(_, frame)| {
            let close = cx.listener(|this, _: &Close, window, cx| {
                this.tried = None;
                this.layer.close(window, cx);
                cx.notify();
            });
            // A list like a menu: the press that closes it does what it says as well.
            popover(frame, close).light().edge(Edge::End).gap(10.).child(self.faces_of_windows(page, c, cx))
        });
        row.child(div().relative().child(more).children(list))
    }

    /// Every face written in itself. The page tries the one under the mouse.
    fn faces_of_windows(&self, page: &Page, c: &Night, cx: &mut Context<Self>) -> Div {
        let (quiet, lamp) = (c.quiet, c.lamp);
        let one = |(n, family): (usize, &SharedString)| {
            let (on, tried, chosen) = (page.face == family.as_ref(), family.to_string(), family.to_string());
            div()
                .id(("face", n))
                .h(px(ROW))
                .px(px(14.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .justify_between()
                .cursor_pointer()
                .hover(move |s| s.bg(quiet.opacity(0.14)))
                .child(written(family, 20., 26., family.clone(), cx).whitespace_nowrap())
                .children(on.then(|| div().text_color(lamp).child(glyph(CHECK, 18.))))
                .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                    if *over {
                        this.tried = Some(tried.clone());
                    } else if this.tried.as_ref() == Some(&tried) {
                        this.tried = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.tried = None;
                    Self::set_page(cx, |page| page.face = chosen.clone());
                    this.layer.close(window, cx);
                    cx.notify();
                }))
        };
        let rows: Vec<_> = self.faces.iter().enumerate().map(one).collect();
        let none = rows.is_empty().then(|| parts::quiet(t("settings.face.none"), c).p(px(12.)));
        sheet(c).w(px(290.)).p(px(8.)).children(none).child(div().id("faces").max_h(px(14. * ROW)).overflow_y_scroll().children(rows))
    }

    pub(super) fn page_choices(&mut self, c: &Night, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let page = prefs(cx).page.clone();
        let number =
            |words: SharedString| div().w(px(52.)).flex_none().flex().justify_end().child(figure(24., 26., words).text_color(c.title));
        let size = self.slider("size", along(SIZES, page.size), 170., c, cx, |_, share, cx| {
            let size = (SIZES.0 + share * (SIZES.1 - SIZES.0)).round();
            Self::set_page(cx, |page| page.size = size);
        });
        let size = div().flex().items_center().gap(px(12.)).child(size).child(number(numbers::decimal(page.size)));
        let spacing = Spacing::ALL.map(|kind| {
            let (min, max) = kind.range();
            let share = (kind.tick(&page) - min) as f32 / (max - min) as f32;
            let slider = self.slider(kind.key(), share, 170., c, cx, move |_, share, cx| {
                Self::set_page(cx, |page| kind.set(page, min + (share * (max - min) as f32).round() as i32));
            });
            let control = div().flex().items_center().gap(px(12.)).child(slider).child(number(numbers::decimals(kind.value(&page), 2)));
            line(t(kind.key()), control, c)
        });
        let indent = self.toggle("indent", ("reader.indent", None), page.indent, c, |prefs, on| prefs.page.indent = on);
        let straight = self.toggle("justify", ("settings.justify", None), page.justify, c, |prefs, on| prefs.page.justify = on);
        let hyphens = self.toggle("hyphens", ("settings.hyphens", None), page.hyphens, c, |prefs, on| prefs.page.hyphens = on);
        let margins = PageMargin::ALL.map(|margin| {
            let (min, max) = margin.bounds();
            let value = margin.get(&page);
            let share = (value - min) as f32 / (max - min) as f32;
            let slider = self.slider(margin.key(), share, 148., c, cx, move |_, share, cx| {
                let value = min + (share * (max - min) as f32 / 4.).round() as u16 * 4;
                Self::set_page(cx, |page| margin.set(page, value));
            });
            let control = div().flex().items_center().gap(px(8.)).child(slider).child(number(value.to_string().into()));
            line(t(margin.key()), control, c)
        });
        let columns =
            self.choice("columns", page.columns, &COLUMNS, c, cx, |_, columns, cx| Self::set_page(cx, |page| page.columns = columns));
        // A press shows how it looks, also a second one on the same word.
        let turn = self.choice("turn", page.turn, &TURNS, c, cx, |this, turn, cx| {
            Self::set_page(cx, |page| page.turn = turn);
            this.turn_page(true, cx);
        });
        div()
            .child(self.row_of_faces(&page, c, window, cx))
            .child(line(t("settings.size"), size, c).mt(px(8.)))
            .children(spacing)
            .child(gap(c))
            .child(indent)
            .child(straight)
            .child(hyphens)
            .child(gap(c))
            .children(margins)
            .child(line(t("ui.pages"), columns, c))
            .child(line(t("settings.turn"), turn, c))
    }

    /// Turns the page in the way that is chosen now.
    pub(super) fn turn_page(&mut self, forward: bool, cx: &mut Context<Self>) {
        let page = prefs(cx).page.clone();
        self.piece.follow(&page, self.kit.chosen.get(), cx);
        self.piece.turn(forward, page.turn == Turn::Still, cx);
        cx.notify();
    }

    /// The hand on the page: a press beside its middle and the wheel turn it, as in the reader.
    pub(super) fn hand_on_page(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let [x, y, w, h] = piece::Piece::hand();
        let press = cx.listener(move |this: &mut Self, event: &ClickEvent, _, cx| {
            this.turn_page(design(event.position().x) > x + w * 0.35, cx);
        });
        let wheel = cx.listener(|this: &mut Self, event: &ScrollEvent, _, cx| {
            let (lines, precise) = match event.delta {
                ScrollDelta::Lines(lines) => (lines.y, false),
                ScrollDelta::Pixels(way) => (design(way.y) / 20., true),
            };
            match this.wheel.step(lines, precise, now()) {
                0 => {}
                way => this.turn_page(way > 0, cx),
            }
        });
        at(x, y).id("leaf").w(px(w)).h(px(h)).cursor_pointer().on_click(press).on_scroll(wheel)
    }

    /// The papers lie on the ground, as they do in the reader; at the other end is the way back to the usual page.
    pub(super) fn papers(&self, c: &Night, cx: &mut Context<Self>) -> Div {
        let (page, book, theme) = (prefs(cx).page.clone(), self.kit.chosen.get(), prefs(cx).theme);
        let one = |(sort, name): (Sort, &'static str)| {
            // In a dark window the light papers are turned down as long as the page is dark; by day nothing outshines it.
            let beside = if c.room.l > 0.5 { sort } else { page.paper };
            let (on, text, quiet) = (sort == page.paper, c.text, c.quiet);
            let sample = div().relative().size(px(36.)).flex_none().rounded(px(18.)).border_2().border_color(if on {
                c.lamp
            } else {
                quiet.opacity(0.35)
            });
            let sample = sample.child(at(-1., -1.).child(sort.disc(beside, book, theme, 34.)));
            div()
                .id(("paper", sort as usize))
                .flex()
                .items_center()
                .gap(px(9.))
                .cursor_pointer()
                .text_color(if on { text } else { quiet })
                .hover(move |s| s.text_color(text))
                .child(sample)
                .child(steady(on, t(name)))
                .on_click(move |_, _, cx| Self::set_page(cx, |page| page.paper = sort))
        };
        let usual = (!page.is_usual())
            .then(|| pill("usual", t("reader.usual.back"), c).on_click(|_, _, cx| Self::set_page(cx, |page| *page = page.usual())));
        div().flex().items_center().justify_between().child(div().flex().gap(px(26.)).children(PAPERS.map(one))).children(usual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    #[test]
    fn a_slider_ends_at_its_values() {
        assert_eq!((along(SIZES, 14.), along(SIZES, 32.), along(SIZES, 90.)), (0., 1., 1.));
        for kind in Spacing::ALL {
            let (min, max) = kind.range();
            let mut page = Page::default();
            for tick in min..=max {
                kind.set(&mut page, tick);
                assert_eq!(kind.tick(&page), tick);
                assert!(page.indent);
            }
        }
    }
}
