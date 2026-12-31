//! The themes: a row of small windows, each of them the library of this person in another light. Then day or night, and the black ground; at the
//! foot the language. As long as the light is that of the book, the covers of the shelf stand on the horizon: a press makes another one the light.
use super::{parts::quiet, *};
use crate::{
    prefs::{Day, Light, Theme, Tongue},
    ui::text::Language,
};

/// The lights with their names, in the order of `reference/THEMES.md`.
const LIGHTS: [(Light, &str); 8] = [
    (Light::Book, "settings.light.book"),
    (Light::Sea, "settings.light.sea"),
    (Light::Forest, "settings.light.forest"),
    (Light::Dusk, "settings.light.dusk"),
    (Light::Lilac, "settings.light.lilac"),
    (Light::Ember, "settings.light.ember"),
    (Light::Moon, "settings.light.moon"),
    (Light::Pearl, "settings.light.pearl"),
];
const DAYS: [(&str, Day); 3] = [("settings.day.dark", Day::Dark), ("settings.day.light", Day::Light), ("settings.day.system", Day::System)];
/// The earth with its circles.
const GLOBE: &str = "M3.5 12A8.5 8.5 0 1 1 20.5 12A8.5 8.5 0 1 1 3.5 12ZM3.5 12H20.5M12 3.5A13 13 0 0 1 12 20.5A13 13 0 0 1 12 3.5Z";
/// Size of a window in the row, and how much larger it may be where there is room for it.
const CARD: (f32, f32) = (164., 226.);
const LARGER: f32 = 1.12;
const BETWEEN: f32 = 20.;
/// In the window: the middle of the sky and the size of the moon there, the cover, where the horizon meets both edges, how much higher
/// its middle is, the ground on which the spines stand.
const SKY: (f32, f32, f32) = (82., 78., 46.);
const COVER: (f32, f32) = (44., 66.);
const LOW: f32 = 152.;
const RISE: f32 = 9.;
const FOOT: f32 = 210.;
/// Books that stand there.
const MOST: usize = 10;

/// From one cover on the horizon to the next, how far it rises under the mouse, how far it stands in the ground.
const PITCH: f32 = 58.;
const RAISED: f32 = 9.;
const SUNK: f32 = 2.;

/// A spine in the small window: left edge, height, its two tones.
type Spine = (f32, f32, [Hsla; 2]);

/// What one of them shows: its night, the place of the lamp in degrees, the books on the ground.
#[derive(PartialEq, Clone)]
struct Scene {
    c: Night,
    lamp: f32,
    spines: Vec<Spine>,
    empty: bool,
    /// How much larger than in the sketch.
    scale: f32,
}

/// The row in this window: how large its windows are, and the way from one to the next. It ends at the margin.
fn row(room: Room) -> (f32, f32) {
    let wide = room.w - MARGIN - LEFT;
    let count = LIGHTS.len() as f32;
    let scale = ((wide - (count - 1.) * BETWEEN) / (count * CARD.0)).min(LARGER);
    (scale, (wide - CARD.0 * scale) / (count - 1.))
}

pub struct Windows {
    kept: [Kept<Scene>; LIGHTS.len()],
    /// The lamp goes round when the mouse comes, and the window rises a little.
    runs: [Ease; LIGHTS.len()],
    lifts: [Ease; LIGHTS.len()],
    /// How far the covers have come up over the horizon, and the one under the mouse, with its way up.
    stand: Ease,
    raised: Vec<Ease>,
    over: Option<usize>,
}

impl Default for Windows {
    fn default() -> Self {
        Self {
            kept: Default::default(),
            runs: std::array::from_fn(|_| Ease::new(1.).time(Duration::from_millis(1100)).curve(curve::both)),
            lifts: std::array::from_fn(|_| Ease::new(0.).time(Duration::from_millis(180))),
            stand: Ease::new(0.).time(Duration::from_millis(520)).curve(weighty),
            raised: Vec::new(),
            over: None,
        }
    }
}

impl Moves for Windows {
    fn step(&mut self) -> bool {
        let all = self.runs.iter_mut().chain(&mut self.lifts).chain(&mut self.raised).chain([&mut self.stand]);
        all.fold(false, |more, ease| ease.step() | more)
    }
}

/// The library in small: the moon with the ring around it, the horizon, the books that stand on the ground.
fn draw(scene: &Scene) -> Drawing {
    let (c, s) = (&scene.c, scene.scale);
    let ((x, y, r), (w, h), (low, rise)) = ((SKY.0 * s, SKY.1 * s, SKY.2 * s), (CARD.0 * s, CARD.1 * s), (LOW * s, RISE * s));
    let mut out = Drawing::new();
    c.disc(&mut out, x, y, r);
    out.line(&circle(x, y, r), 1., c.line.opacity(0.45));
    // The ground goes to the round corners of the window.
    let (bow, corner) = (Bow::new(1., w - 1., low, rise), 15.);
    let edge = bow.piece(1., w - 1.);
    let (side, foot) = (h - corner, h - 1.);
    let ground = format!("{edge}V{side}A{corner} {corner} 0 0 1 {} {foot}H{corner}A{corner} {corner} 0 0 1 1 {side}Z", w - corner);
    out.fill(&ground, down(c.land[0], c.land[1])).line(&edge, 1., c.soft.opacity(0.45));
    for (left, high, tone) in &scene.spines {
        let (left, right, foot, top) = (left * s, (left + SPINE) * s, FOOT * s, (FOOT - high) * s);
        out.fill(&format!("M{left} {foot}V{top}H{right}V{foot}Z"), down(tone[0], tone[1]));
    }
    if scene.empty {
        // Nobody has a book yet: a blank one hangs there.
        let (wide, high) = (COVER.0 * s, COVER.1 * s);
        let (left, top) = (x - wide / 2., y - high / 2.);
        out.fill(&format!("M{left} {top}H{}V{}H{left}Z", left + wide, top + high), down(c.title, c.title.mix(c.lamp, 0.4)));
    }
    let lamp = pt(x, y, r, scene.lamp);
    out.round(&arc(x, y, r, 0., scene.lamp.max(0.5)), 2.2, c.lamp).dot(lamp, 7.5, c.lamp.opacity(0.25)).dot(lamp, 3.6, c.lamp);
    out
}

/// Width of a spine.
const SPINE: f32 = 9.;

/// The books of a shelf as they stand in the small window: series apart, all of them in the middle.
fn spines(shelf: &crate::model::Shelf) -> Vec<Spine> {
    let there = shelf.books.iter().enumerate().filter(|(i, book)| *i != shelf.current && book.state != State::Gone).take(MOST);
    let (mut spines, mut x, mut before): (Vec<Spine>, f32, Option<&Book>) = (Vec::new(), 0., None);
    for (i, book) in there {
        if let Some(before) = before {
            x += SPINE + if before.series == book.series { 1.5 } else { 7. };
        }
        let high = 34. + (palette::hash(&book.title) % 5) as f32 * 2.;
        // In the light of the small moon they are brighter than those of the shelf: here nobody reads their names.
        let (own, n) = (palette::own(i), palette::tone(book));
        spines.push((x, high, [own.dim[n][0].mix(own.lit[0], 0.55), own.dim[n][1].mix(own.lit[1], 0.35)]));
        before = Some(book);
    }
    let shift = (CARD.0 - x - SPINE) / 2.;
    spines.iter_mut().for_each(|spine| spine.0 = (spine.0 + shift).round());
    spines
}

/// The books that have room on the horizon: as many as `most`, those around the chosen one.
fn near(shelf: &crate::model::Shelf, chosen: usize, most: usize) -> Vec<usize> {
    let there: Vec<usize> = (0..shelf.books.len()).filter(|&i| shelf.books[i].state != State::Gone).collect();
    let at = there.iter().position(|&i| i == chosen).unwrap_or(0);
    let from = at.saturating_sub(most / 2).min(there.len().saturating_sub(most));
    there.into_iter().skip(from).take(most).collect()
}

impl Settings {
    /// The covers on the horizon. They come up when the light is that of a book, and go down behind the ground when it is not.
    pub(super) fn covers(&mut self, c: &Night, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let here = self.topic == Topic::Look && prefs(cx).theme.light == Light::Book;
        self.windows.stand.to(if here { 1. } else { 0. });
        let up = self.windows.stand.at;
        let (shelf, chosen, wide) = (self.kit.model.read(cx).shelf(), self.kit.chosen.get(), room().w - MARGIN - LEFT);
        let books = near(&shelf, chosen, ((wide + PITCH - COVER.0) / PITCH) as usize);
        if up <= 0. || books.len() < 2 {
            return None;
        }
        self.windows.raised.resize_with(books.len(), || Ease::new(0.).time(Duration::from_millis(160)));
        let line = horizon(room());
        let mut all = div().absolute().inset_0();
        for (n, &book) in books.iter().enumerate() {
            let is_light = book == chosen;
            self.windows.raised[n].to(if self.windows.over == Some(n) || is_light { 1. } else { 0. });
            let x = LEFT + n as f32 * PITCH;
            // One after the other, the first ones first.
            let come = curve::out((up * 1.5 - 0.5 * n as f32 / books.len() as f32).clamp(0., 1.));
            // Its higher lower corner stands on the line, or the ground would cover its name.
            let y =
                line.at(x).min(line.at(x + COVER.0)) - COVER.1 + SUNK - RAISED * self.windows.raised[n].at + (1. - come) * (COVER.1 + 20.);
            let picture = cover(&self.kit, book, COVER.0, COVER.1, window, cx).shadow(vec![shadow(4., 14., 0.5)]);
            let lamp = is_light.then(|| at(COVER.0 / 2. - 3., -15.).size(px(6.)).rounded(px(3.)).bg(c.lamp));
            let over = cx.listener(move |this: &mut Self, over: &bool, _, cx| {
                if *over {
                    this.windows.over = Some(n);
                } else if this.windows.over == Some(n) {
                    this.windows.over = None;
                }
                cx.notify();
            });
            let light = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.kit.chosen.set(book);
                cx.notify();
            });
            let cover = div().id(("cover", n)).relative().pb(px(12.)).cursor_pointer().child(picture).children(lamp);
            all = all.child(at(x, y.round()).child(cover.on_hover(over).on_click(light)));
        }
        Some(all)
    }

    /// The name of the cover under the mouse, over it.
    pub(super) fn cover_name(&self, c: &Night, cx: &App) -> Option<Div> {
        const WIDE: f32 = 280.;
        let n = self.windows.over.filter(|_| self.windows.stand.at >= 1.)?;
        let (shelf, wide) = (self.kit.model.read(cx).shelf(), room().w - MARGIN - LEFT);
        let book = *near(&shelf, self.kit.chosen.get(), ((wide + PITCH - COVER.0) / PITCH) as usize).get(n)?;
        let x = LEFT + n as f32 * PITCH + COVER.0 / 2.;
        let y = horizon(room()).at(x) - COVER.1 - RAISED - 58.;
        let words = tag(c).child(title(16., 21., shelf.books[book].short.clone()).truncate());
        Some(at((x - WIDE / 2.).clamp(12., room().w - WIDE - 12.), y).w(px(WIDE)).flex().justify_center().child(words))
    }

    fn windows(&mut self, theme: Theme, c: &Night, window: &Window, cx: &mut Context<Self>) -> Div {
        let (shelf, open) = (self.kit.model.read(cx).shelf(), self.kit.chosen.get());
        // Nobody would see a lamp that has not begun its way.
        let percent = shelf.books.get(open).map_or(34., |book| book.read().clamp(8., 100.));
        let spines = spines(&shelf);
        let chosen = LIGHTS.iter().position(|(light, _)| *light == theme.light).unwrap_or(0);
        let (scale, step) = row(room());
        let (w, h) = (CARD.0 * scale, CARD.1 * scale);
        let mut row = div().relative().w(px((LIGHTS.len() - 1) as f32 * step + w)).h(px(h + 40.));
        for (n, (light, name)) in LIGHTS.into_iter().enumerate() {
            let own = Night::from(palette::with(Theme { light, ..theme }, open));
            let lamp = (percent * 3.6 * self.windows.runs[n].at).min(359.9);
            let drawn =
                self.windows.kept[n].get(Scene { c: own, lamp, spines: spines.clone(), empty: shelf.books.is_empty(), scale }, draw);
            let (x, y, r) = (SKY.0 * scale, SKY.1 * scale, SKY.2 * scale);
            let book = (!shelf.books.is_empty()).then(|| {
                let (wide, high) = (COVER.0 * scale, COVER.1 * scale);
                let cover = cover(&self.kit, open, wide, high, window, cx).shadow(vec![shadow(4., 12., 0.5)]);
                at(x - wide / 2., y - high / 2.).child(cover)
            });
            let text = c.text;
            let words = say(600., 16., 20., t(name)).whitespace_nowrap().text_center();
            let card = div()
                .relative()
                .w(px(w))
                .h(px(h))
                .rounded(px(16.))
                .overflow_hidden()
                .bg(sky(&own))
                .border_1()
                .border_color(own.quiet.opacity(0.22))
                .child(halo((x, y), r, 46., own.glow.opacity(0.55)))
                .child(drawn.show())
                .children(book);
            let over = cx.listener(move |this: &mut Self, over: &bool, _, cx| {
                this.windows.lifts[n].to(if *over { 1. } else { 0. });
                if *over && !this.windows.runs[n].moving() {
                    this.windows.runs[n].set(0.);
                    this.windows.runs[n].to(1.);
                }
                cx.notify();
            });
            row = row.child(
                at(n as f32 * step, (-5. * self.windows.lifts[n].at).round())
                    .id(("light", n))
                    .cursor_pointer()
                    .text_color(if n == chosen { c.text } else { c.quiet })
                    .hover(move |s| s.text_color(text))
                    .child(card)
                    .child(words.mt(px(14.)))
                    .on_hover(over)
                    .on_click(move |_, _, cx| prefs::change(cx, |prefs| prefs.theme.light = light)),
            );
        }
        let (x, lift) = (self.glides.at("light", (chosen as f32 * step, 0.)).0, (-5. * self.windows.lifts[chosen].at).round());
        let ring = at(x - 6., lift - 6.).w(px(w + 12.)).h(px(h + 12.)).rounded(px(22.)).border_2().border_color(c.lamp);
        row.child(ring)
    }

    /// The light before or after the one that is chosen, for the keys.
    pub(super) fn next_light(&self, forward: bool, cx: &mut Context<Self>) {
        let now = LIGHTS.iter().position(|(light, _)| *light == prefs(cx).theme.light).unwrap_or(0);
        let next = if forward { now + 1 } else { now.wrapping_sub(1) };
        if let Some((light, _)) = LIGHTS.get(next) {
            prefs::change(cx, |prefs| prefs.theme.light = *light);
        }
    }

    pub(super) fn look(&mut self, c: &Night, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = prefs(cx).theme;
        let (shelf, open) = (self.kit.model.read(cx).shelf(), self.kit.chosen.get());
        let whose = match (theme.light, shelf.books.get(open)) {
            // One book alone does not stand on the horizon.
            (Light::Book, Some(book)) if near(&shelf, open, 2).len() < 2 => fill("settings.light.of.one", &[("title", &book.short)]),
            (Light::Book, Some(book)) => fill("settings.light.of.book", &[("title", &book.short)]),
            (Light::Book, None) => t("settings.light.of.none"),
            _ => t("settings.light.always"),
        };
        let night = theme.day != Day::Light;
        let day = self.choice("day", theme.day, &DAYS, c, cx, |_, day, cx| prefs::change(cx, |prefs| prefs.theme.day = day));
        let black =
            self.toggle("black", ("settings.black", Some("settings.black.about")), theme.black, c, |prefs, on| prefs.theme.black = on);
        // Only the night has a ground that can be black.
        let black = if night {
            black.into_any_element()
        } else {
            div().opacity(0.4).child(black).child(div().absolute().inset_0().occlude()).into_any_element()
        };
        div().child(self.windows(theme, c, window, cx)).child(quiet(whose, c).mt(px(6.))).child(
            div().mt(px(34.)).w(px(620.)).child(parts::line(t("settings.day"), day, c)).child(div().mt(px(4.)).relative().child(black)),
        )
    }

    /// The languages, each under its own name, with a sign for somebody who cannot read the rest. They lie on the ground as the papers of the page
    /// do. Another one is spoken at once, see `Orbit::speak`. The sentence beside them, which every group has there, goes when it has no room.
    pub(super) fn languages(&mut self, wide: f32, c: &Night, cx: &mut Context<Self>) -> Div {
        const GAP: f32 = 16.;
        // Whoever has a library from before the choice hears Russian, and that is what is chosen then.
        let now = prefs(cx).language.unwrap_or(Tongue::Own(Language::Ru));
        let own = Language::ALL.into_iter().filter(|language| language.is_offered() || now == Tongue::Own(*language));
        let all = own.map(|own| (own.name(), Tongue::Own(own)));
        let all: Vec<(SharedString, Tongue)> = std::iter::once((t("settings.day.system"), Tongue::System)).chain(all).collect();
        let (name, said) = (t("settings.language"), t("settings.at.once"));
        let long = |weight: f32, size: f32, words: &str| Face::Sans.width(weight, words, cx) * size;
        let row = parts::trough(&all, cx) + GAP + long(600., 16., &name) + 29.;
        let fits = long(600., 15., &said) + 2. * GAP + row <= wide;
        let said = fits.then(|| say(600., 15., 20., said).whitespace_nowrap().text_color(c.quiet));
        let choice = self.choice_of("language", now, &all, c, cx, |_, tongue, cx| {
            prefs::change(cx, |prefs| prefs.language = Some(tongue));
        });
        let name = div().flex().items_center().gap(px(9.)).child(glyph(GLOBE, 20.)).child(say(600., 16., 20., name).whitespace_nowrap());
        let row = div().flex().flex_none().items_center().gap(px(GAP)).child(name.text_color(c.text)).child(choice);
        div().h(px(40.)).flex().items_center().justify_between().child(div().children(said)).child(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Shelf;
    use std::prelude::v1::test;

    #[test]
    fn the_books_stand_in_the_middle_and_series_apart() {
        let book = |series: Option<&str>, title: &str| Book {
            title: title.to_owned().into(),
            series: series.map(|name| name.to_owned().into()),
            ..Book::default()
        };
        // The first one is open: it hangs in the sky.
        let books = vec![book(None, "a"), book(Some("s"), "b"), book(Some("s"), "c"), book(None, "d")];
        let found = spines(&Shelf { books, current: 0, words_per_minute: 200 });
        assert_eq!(found.len(), 3);
        assert!(found[2].0 - found[1].0 > found[1].0 - found[0].0 + 4., "{found:?}");
        let (left, right) = (found[0].0, CARD.0 - found[2].0 - SPINE);
        assert!((left - right).abs() <= 1., "{left} and {right}");
        assert!(spines(&Shelf::default()).is_empty());
        // Of a large shelf those around the chosen one stand on the horizon, and always as many as there is room for.
        let many = Shelf { books: (0..40).map(|n| book(None, &n.to_string())).collect(), current: 0, words_per_minute: 200 };
        assert_eq!((near(&many, 0, 10), near(&many, 20, 10)), ((0..10).collect(), (15..25).collect()));
        assert_eq!((near(&many, 39, 10), near(&many, 3, 100).len()), ((30..40).collect(), 40));
        // As many as there may be still have room.
        assert!(spines(&many)[0].0 > 0.);
    }
}
