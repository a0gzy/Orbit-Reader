//! The program itself: its sign, its version, new ones, and whose work is inside.
use super::{
    super::night::{swatch, swatch_at},
    parts::quiet,
    *,
};
use crate::{model::clock, start, updates::VERSION};
use orbit_core::updates::releases_page;

/// Faces that the program carries, and who made them: a name, or the key of one.
const FACES: [(&str, &str); 6] = [
    ("Spectral", "Production Type"),
    ("Sofia Sans", "Lettersoup"),
    ("Literata", "TypeTogether"),
    ("Ysabeau Office", "Christian Thalmann"),
    // The studio is called so. Alone at the end of a line it reads like a number that went wrong.
    ("Unbounded", "settings.faces.nan"),
    ("Yeseva One", "Jovanny Lemonad"),
];
/// The licence of the faces, and all parts of the program with theirs: a line for each, made by `tools/licences.js`.
const OFL: &str = include_str!("ofl.txt");
const PARTS: &str = include_str!("licences.txt");
/// Height of a line in a list of the layer.
const ROW: f32 = 24.;

/// The page of the program: that of its versions without the last part.
fn home() -> String {
    let releases = releases_page();
    releases.split("/releases").next().unwrap_or(&releases).to_owned()
}

impl Settings {
    /// The sign of the program, large: a book on its orbit, in the light of the theme. The lamp goes its way again when the mouse comes.
    fn emblem(&self, size: f32, c: &Night, cx: &mut Context<Self>) -> Div {
        let theme = prefs(cx).theme;
        let sign = if self.round.moving() { swatch_at(theme, size, 130. * self.round.at) } else { swatch(theme, size) };
        let glow = halo((size / 2., size / 2.), size * 0.46, size * 0.7, c.glow.opacity(0.45));
        let area = div().id("emblem").absolute().inset_0().on_hover(cx.listener(|this, over: &bool, _, cx| {
            if *over && !this.round.moving() {
                this.round.set(0.);
                this.round.to(1.);
                cx.notify();
            }
        }));
        div().relative().size(px(size)).flex_none().child(glow).child(sign).child(area)
    }

    /// What there is to say about new versions, and what can be done.
    fn news(&self, c: &Night, cx: &mut Context<Self>) -> Div {
        let updates = self.kit.updates.clone();
        let (found, state) = (updates.read(cx).found(cx).cloned(), updates.read(cx).state(cx));
        let Some(release) = found else {
            let look =
                pill("look", t("settings.look.now"), c).on_click(move |_, _, cx| updates.update(cx, |updates, cx| updates.check(cx)));
            // The version stands above already: what is worth a sentence is what came of looking.
            let known = state == fill("model.update.version", &[("version", VERSION)]);
            let (at, today) = (prefs(cx).updates.checked_at, clock::now().date);
            let last = (at > 0).then(|| fill("settings.looked", &[("day", &numbers::when(clock::local(at).date, today))]));
            let words = if known { last } else { Some(state) };
            return div().flex().items_center().gap(px(16.)).child(look).children(words.map(|words| quiet(words, c)));
        };
        let (busy, ready, failed) = (updates.read(cx).downloading(), updates.read(cx).ready(), updates.read(cx).failed());
        let skip = updates.clone();
        let manual = updates.clone();
        let retry = updates.clone();
        let action = if busy {
            "settings.update.cancel"
        } else if ready {
            "settings.update.restart"
        } else {
            "settings.update.get"
        };
        let get = lamp_button("get", 42., c).px(px(22.)).child(say(700., 16., 20., t(action)));
        let notes = release.notes.trim();
        let notes = (!failed && !notes.is_empty()).then(|| {
            let text: String =
                notes.lines().take(4).map(|line| line.trim_start_matches(['#', '*', '-', ' '])).collect::<Vec<_>>().join("\n");
            quiet(text, c).mt(px(6.)).line_clamp(4)
        });
        div()
            .p(px(20.))
            .rounded(px(16.))
            .bg(c.shelf.opacity(0.7))
            .border_1()
            .border_color(c.lamp.opacity(0.5))
            .child(if failed { say(600., 17., 22., state) } else { title(24., 32., state) }.text_color(c.title))
            .children(notes)
            .child(
                div()
                    .mt(px(16.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.))
                    .child(get.on_click(move |_, window, cx| {
                        updates.update(cx, |updates, cx| {
                            if busy {
                                updates.cancel(cx);
                            } else if ready {
                                updates.restart(window, cx);
                            } else {
                                updates.download(cx);
                            }
                        })
                    }))
                    .when(failed, |row| {
                        row.child(
                            pill("retry-check", t("settings.look.now"), c)
                                .on_click(move |_, _, cx| retry.update(cx, |updates, cx| updates.check(cx))),
                        )
                        .child(pill("manual", "GitHub", c).on_click(move |_, _, cx| manual.update(cx, |updates, cx| updates.open(cx))))
                    })
                    .when(!busy, |row| {
                        row.child(
                            pill("skip", t("settings.update.skip"), c)
                                .on_click(move |_, _, cx| skip.update(cx, |updates, cx| updates.skip(cx))),
                        )
                    }),
            )
            .when(!prefs(cx).updates.check, |card| card.child(quiet(t("settings.update.how"), c).mt(px(14.))))
    }

    pub(super) fn program(&mut self, c: &Night, cx: &mut Context<Self>) -> Div {
        let name = div()
            .child(ui::words(Face::Serif, 400., 36., 44., "Orbit Reader").text_color(c.title))
            .child(say(600., 17., 24., fill("settings.version", &[("version", VERSION)])).mt(px(2.)).text_color(c.quiet));
        let enabled = prefs(cx).updates.check;
        let check =
            self.toggle("check", ("settings.check", Some("settings.check.about")), enabled, c, |prefs, on| prefs.updates.check = on);
        let download = enabled.then(|| {
            self.toggle(
                "auto-download",
                ("settings.update.auto", Some("settings.update.how")),
                prefs(cx).updates.download,
                c,
                |prefs, on| prefs.updates.download = on,
            )
        });
        let page = pill("page", t("settings.page.github"), c).on_click(|_, _, _| start::browse(&home()));
        let size = if self.kit.updates.read(cx).found(cx).is_some() { 96. } else { 140. };
        div()
            .child(div().flex().items_center().gap(px(26.)).child(self.emblem(size, c, cx)).child(name))
            .child(div().mt(px(20.)).child(self.news(c, cx)))
            .child(div().mt(px(14.)).child(check))
            .children(download)
            .child(div().mt(px(10.)).flex().child(page))
    }

    /// Whose letters and parts these are.
    pub(super) fn thanks(&mut self, c: &Night, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let face = |(name, maker): (&'static str, &'static str)| {
            let own = [Face::Serif, Face::Sans, Face::Book, Face::Soft, Face::Wide, Face::Contrast]
                .into_iter()
                .find(|face| face.family() == name);
            let name = ui::words(own.unwrap_or(Face::Serif), 400., 20., 28., name).text_color(c.text);
            div().h(px(38.)).flex().items_center().justify_between().child(name).child(quiet(t(maker), c))
        };
        let open = |id: &'static str, key: &'static str, what: Open| {
            pill(id, t(key), c).on_click(cx.listener(move |this, _, window, cx| {
                this.scroll.set(0.);
                this.layer.open(what.clone(), Spot::Middle, window, cx);
                cx.notify();
            }))
        };
        let (ofl, parts) = (open("ofl", "settings.faces.licence", Open::Letters), open("parts", "settings.parts.list", Open::Parts));
        let list = self.layer.show(window, cx).map(|(what, frame)| {
            let close = cx.listener(|this, _: &Close, window, cx| {
                this.layer.close(window, cx);
                cx.notify();
            });
            popover(frame, close).veil(c.floor.opacity(0.6)).child(self.licence(&what, c, cx))
        });
        div()
            .child(figure(26., 30., t("settings.faces")).text_color(c.text))
            .child(quiet(t("settings.faces.about"), c).mt(px(4.)).mb(px(10.)))
            .children(FACES.map(face))
            .child(div().mt(px(10.)).flex().child(ofl))
            .child(figure(26., 30., t("settings.parts")).mt(px(34.)).text_color(c.text))
            .child(quiet(plural("settings.parts.about", PARTS.lines().count() as u64), c).mt(px(4.)))
            .child(div().mt(px(14.)).flex().child(parts))
            .children(list)
    }

    /// The text of a licence, or the list of all parts.
    fn licence(&self, what: &Open, c: &Night, cx: &mut Context<Self>) -> Div {
        let (key, text) = if *what == Open::Letters { ("settings.faces", OFL) } else { ("settings.parts", PARTS) };
        let (letters, colours) = (*what == Open::Letters, *c);
        let make = cx.processor(move |_: &mut Self, range: Range<usize>, _, _| {
            let c = &colours;
            let one = |(n, line): (usize, &'static str)| {
                let line = match line.split_once('\t').filter(|_| !letters) {
                    Some((name, licence)) => div()
                        .flex()
                        .justify_between()
                        .child(say(600., 15., ROW, name))
                        .child(say(500., 15., ROW, licence).text_color(c.quiet)),
                    None => say(500., 15., ROW, line).whitespace_nowrap(),
                };
                div().id(n).pr(px(18.)).child(line).into_any_element()
            };
            text.lines().enumerate().skip(range.start).take(range.len()).map(one).collect::<Vec<_>>()
        });
        let list = rows("licence", &self.scroll, text.lines().count(), ROW, make).bar(scroll_look(c)).w_full().h(px(room().h - 260.));
        // No line is cut through its letters: they go into the ground of the sheet above and below. The bar at the side stays as it is.
        let (clear, at, end) = (c.shelf.opacity(0.), self.scroll.at(), self.scroll.end());
        let edge = |from: Hsla, to: Hsla| div().absolute().left_0().w(px(750.)).h(px(26.)).bg(down(from, to));
        let list = div()
            .relative()
            .child(list)
            .when(at > 1., |list| list.child(edge(c.shelf, clear).top_0()))
            .when(at < end - 1., |list| list.child(edge(clear, c.shelf).bottom_0()));
        let close = cx.listener(|this, _, window, cx| {
            this.layer.close(window, cx);
            cx.notify();
        });
        sheet(c)
            .relative()
            .w(px(820.))
            .px(px(28.))
            .py(px(22.))
            .child(figure(28., 32., t(key)).text_color(c.title))
            .child(div().mt(px(14.)).child(list))
            .child(div().absolute().top(px(14.)).right(px(14.)).child(round_button("close", CROSS, 36., c).on_click(close)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    #[test]
    fn every_part_has_its_licence() {
        assert!(PARTS.lines().count() > 100);
        assert!(PARTS.lines().all(|line| line.split_once('\t').is_some_and(|(name, licence)| !name.is_empty() && !licence.is_empty())));
        assert!(OFL.contains("SIL OPEN FONT LICENSE") && FACES.iter().all(|(name, _)| OFL.contains(name)));
    }

    #[test]
    fn the_page_of_the_program_is_the_one_above_its_versions() {
        assert!(home().starts_with("https://github.com/") && releases_page().starts_with(&home()) && !home().contains("releases"));
    }
}
