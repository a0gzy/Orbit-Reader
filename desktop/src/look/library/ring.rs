//! The ring in the hands of the reader: the dot that is pulled along it, the ticks that rise under the mouse, the wheel, and what
//! stands beside it.
use super::*;
use orbit::Label;

/// The type of the percent: its size, and how high its figures are. The line begins this much over them.
const PERCENT: f32 = 42.;
const HIGH: f32 = 28.;
const OVER: f32 = 3.;
/// The line of the chapter under it.
const UNDER: f32 = 21.;

impl Library {
    /// The wheel over the orbit, and the keys up and down.
    pub(super) fn step_chapter(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(book) = self.book().filter(|book| book.here() && !book.chapters.is_empty()) else { return };
        let from = self.away.map_or(book.place, |away| away.place(&book.measure));
        let away = Away::at(&book.sections, orbit::walked(from, &book.sections, forward));
        self.away = Some(away);
        self.wave.0 = away.share;
        self.settle_dot(cx);
        cx.notify();
    }

    pub(super) fn go_home(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.away.take().is_some();
        if was {
            self.held = None;
            self.settle_dot(cx);
            cx.notify();
        }
        was
    }

    /// Everything that the mouse does on the ring.
    pub(super) fn on_ring(&mut self, s: Scrub, cx: &mut Context<Self>) {
        let sky = Sky::of(room());
        // Another book is on its way here in the hand.
        if self.carried.is_some() {
            return;
        }
        let Some(book) = self.book().filter(|book| book.here()) else { return };
        let chapters = book.sections.clone();
        let under = polar(s.w / 2., s.h / 2., s.x, s.y).1 / 360.;
        let dot = self.dot.at / 100.;
        match s.phase {
            Phase::Hover | Phase::Up => {
                self.held = None;
                self.wave.0 = under;
                self.wave.1.to(1.);
                let near = orbit::apart(under, dot).abs() * sky.way() < 16.;
                self.grip.to(if near { 1. } else { 0. });
            }
            Phase::Leave => {
                self.held = None;
                self.wave.1.to(0.);
                self.grip.to(0.);
            }
            Phase::Down => {
                let beside = orbit::apart(under, dot);
                if beside.abs() * sky.way() < 16. {
                    // Taken by the dot itself: it stays under the hand as it was gripped.
                    self.held = Some(beside);
                } else if orbit::apart(under, book.read() / 100.).abs() * sky.way() < 10. {
                    // The ring that marks the place of the reader.
                    self.go_home(cx);
                    self.held = Some(0.);
                } else {
                    self.held = Some(0.);
                    self.away = Some(Away::near(&chapters, under, sky.way()));
                    self.settle_dot(cx);
                }
                self.grip.to(1.);
            }
            Phase::Move => {
                let to = under + self.held.unwrap_or(0.);
                let before = self.away.map_or(dot, |away| away.share);
                // Over the top the book neither begins anew nor ends.
                let to = match to - before {
                    ..-0.5 => 1.,
                    0.5.. => 0.,
                    _ => to.clamp(0., 1.),
                };
                let home = book.read() / 100.;
                // Its own place holds the dot too: brought back there it is as if nobody had moved it.
                let away = ((to - home).abs() * sky.way() > 6.).then(|| Away::near(&chapters, to, sky.way()));
                self.away = away;
                self.settle_dot(cx);
                let goal = away.map_or(home, |away| away.share);
                // The dot sticks to the hand. After a press somewhere else it is still on its way there and catches up quickly.
                let near = self.dot.at.mix(goal * 100., 0.45);
                self.dot.at = if (goal * 100. - near).abs() < 1.5 { goal * 100. } else { near };
                self.wave.0 = goal;
                self.wave.1.to(1.);
            }
        }
        cx.notify();
    }

    /// What the ring tells in this moment: how far the open book is read, or how much of it has come here.
    pub(super) fn reached(&self, cx: &App) -> f32 {
        if let Some((done, all)) = self.kit.model.read(cx).moving_in().filter(|_| self.is_empty()) {
            return 100. * done as f32 / all.max(1) as f32;
        }
        let book = self.shelf.chosen();
        self.coming.share(book).map_or_else(|| self.book().map_or(0., Book::read), |share| share * 100.)
    }

    /// Whether the ring tells anything: the book is here, or on its way.
    pub(super) fn tells(&self) -> bool {
        self.coming.share(self.shelf.chosen()).is_some() || self.book().is_some_and(Book::here)
    }

    /// Finds the place of the percent for this frame: ticks leave it free. It glides when it changes to the other side of the orbit.
    pub(super) fn place_percent(&mut self, sky: &Sky, cx: &App) {
        let last = self.told.take();
        if !self.tells() {
            return;
        }
        let words = Face::Narrow.width(900., &numbers::percent(self.dot.number()), cx) * PERCENT;
        let high = HIGH + if self.chapter_of_dot().is_some() { UNDER } else { 0. };
        let horizon = Horizon::of(room(), 0.);
        let label = Label::of(sky, self.dot.at / 100., (words, high), |x| horizon.y(x));
        if let Some(last) = last.filter(|last| last.left != label.left && !self.fresh) {
            // The way to the other side leads over the lamp and its light: it goes here and comes there.
            self.side = Some(last);
            self.slip.set(0.);
            self.slip.to(1.);
        }
        self.told = Some(label);
    }

    /// Where the percent is seen in this frame: for the first half of its way to the other side still on the one it leaves.
    fn label(&self) -> Option<Label> {
        self.side.filter(|_| self.slip.at < 0.5).or(self.told)
    }

    /// The number of the chapter under a dot that was taken away from the place of the reader.
    fn chapter_of_dot(&self) -> Option<u32> {
        let book = self.book()?;
        book.line(self.away?.place(&book.measure))?.heading.number
    }

    /// The lamp as it stands on the ring, for the way to another screen; None where there is none.
    pub(super) fn own_lamp(&self, sky: &Sky) -> Option<Lamp> {
        if self.grid.open.at > 0. || !self.tells() {
            return None;
        }
        let (at, (r, air)) = (sky.on_ring(self.dot.at / 100., 0.), orbit::lamp_of(self.grip.at));
        let begun = self.away.is_some() || self.book().is_some_and(|book| book.state != State::Unread);
        let told = self.label().filter(|_| begun).map(|label| {
            let (x, y) = (label.x + label.w / 2., label.y - OVER + 18.);
            Told { beside: (x - at.0, y - at.1), size: PERCENT }
        });
        Some(Lamp { share: Some(self.dot.number() / 100.), at, r, air, told })
    }

    /// Circles, ticks, the lit arc with the dot.
    pub(super) fn drawings(&mut self, sky: &Sky, c: &Night, cx: &App) -> Vec<AnyElement> {
        // On its way to the reader, or from there, the ring is drawn over both screens.
        let (ring, lamp) = (!self.passage.has(Along::Band, cx), !self.passage.has(Along::Lamp, cx));
        // Only the disc is brighter when the lamp catches: with another colour everything that is kept would be made anew in every frame.
        let (flare, mut lit) = (self.flare(), *c);
        if flare > 0.001 {
            lit.moon = [c.moon[0].mix(c.rim, 0.3 * flare), c.moon[1].mix(c.core, 0.45 * flare)];
        }
        let key = (*sky, self.book().is_none_or(Book::here), ring, lit);
        let disc = self.kept.disc.get(key, |(sky, here, ring, c)| orbit::disc(sky, *here, *ring, c));
        let mut out = vec![disc.show().into_any_element()];
        // The ticks of the last book go with its words, those of the new one come with them.
        let (old, new) = self.hero.lights();
        let (index, light) = match self.hero.before.filter(|_| old > 0.) {
            Some(before) => (before, old),
            None => (self.shelf.chosen(), new.min(1. - self.pulled_away())),
        };
        let books = self.books.clone();
        let (home, dot) = (self.home.at / 100., self.dot.at / 100.);
        if let Some(book) = books.books.get(index).filter(|book| book.here()) {
            let hidden = orbit::hidden(&book.sections, sky, dot);
            let covered = self.told.map_or_else(Vec::new, |label| orbit::covered(&book.sections, sky, &label));
            let key = (index, book.sections.len(), hidden, covered, *sky, *c);
            let ticks = self.kept.ticks.get(key, |(.., hidden, covered, sky, c)| orbit::ticks(&book.sections, sky, *hidden, covered, c));
            out.push(div().absolute().size_full().opacity(light).child(ticks.show()).into_any_element());
        }
        if let Some(book) = books.books.get(self.shelf.chosen()).filter(|_| self.tells()) {
            let rise = self.wave.1.at;
            if rise > 0. && book.here() {
                out.push(Rc::new(orbit::wave(&book.sections, sky, self.wave.0, rise, dot, c)).show().into_any_element());
            }
            // A book that has just come: its orbit is closed for a moment.
            let came = self.coming.glow(self.shelf.chosen());
            if came > 0. {
                out.push(Rc::new(orbit::whole(sky, came, c)).show().into_any_element());
            }
            if ring {
                out.push(Rc::new(orbit::trail(sky, home, dot, self.grip.at, lamp, c)).show().into_any_element());
            }
        }
        out
    }

    /// The percent beside the dot, with the chapter when the dot is away.
    pub(super) fn percent(&self, c: &Night, cx: &App) -> Option<Div> {
        if self.passage.has(Along::Told, cx) {
            return None;
        }
        /// More than the widest of them, so that nothing breaks.
        const BOX: f32 = 130.;
        let (book, label, way) = (self.book()?, self.label()?, self.slip.at);
        // A book that is not begun has none: it goes away with the last percent.
        let begun = book.state != State::Unread || self.away.is_some();
        let seen = if begun { 1. } else { (self.dot.at / 4.).min(1.) } * (1. - self.pulled_away()) * (2. * way - 1.).abs();
        if seen < 0.05 {
            return None;
        }
        let (x, y) = (label.x, (label.y - OVER).round());
        let words = figure(PERCENT, 36., numbers::percent(self.dot.number())).text_color(c.lamp);
        let under = self
            .chapter_of_dot()
            .map(|n| say(600., 14., 18., fill("library.chapter", &[("n", &n.to_string())])).text_color(c.quiet).whitespace_nowrap());
        let place = if label.left { at((x + label.w - BOX).round(), y).items_end() } else { at(x.round(), y).items_start() };
        Some(place.w(px(BOX)).flex().flex_col().opacity(seen).child(words).children(under))
    }

    /// Numbers at the long ticks: they wake up when the hand comes near the orbit.
    pub(super) fn numbers(&self, sky: &Sky, c: &Night) -> Option<Div> {
        let rise = self.wave.1.at;
        let book = self.book().filter(|book| book.here() && rise > 0.)?;
        let (dot, hand) = (self.dot.at / 100., self.wave.0);
        let free = |share: f32| {
            let far = |other: f32| orbit::apart(share, other).abs() * sky.way();
            far(dot) > 34. && far(hand) > 58.
        };
        let marks = orbit::round_chapters(&book.sections, sky).into_iter().filter(|(share, _)| free(*share)).filter_map(|(share, n)| {
            let (x, y) = sky.on_ring(share, 27.);
            // At the very top stands the bar of the window, and beside the dot its percent.
            let covered = self.told.is_some_and(|label| label.is_near((x, y), 16.));
            (y > BAR + 10. && !covered).then(|| at(x - 20., y - 7.).w(px(40.)).text_center().child(figure(17., 14., n.to_string())))
        });
        Some(div().absolute().size_full().text_color(c.quiet).opacity(rise).children(marks))
    }

    /// The chapter under the mouse.
    pub(super) fn tick_tag(&self, sky: &Sky, c: &Night) -> Option<Div> {
        let rise = self.wave.1.at;
        let book = self.book().filter(|book| book.here() && rise > 0. && self.held.is_none())?;
        let on_dot = self.grip.target() > 0. && self.away.is_none();
        // A lamp that was pulled away has its percent and its chapter beside it already, and the name of that stands on the left.
        if self.grip.target() > 0. && !on_dot {
            return None;
        }
        let at_chapter = if on_dot { book.section_now() } else { orbit::chapter_at(&book.sections, self.wave.0) };
        let chapter = book.sections.get(at_chapter)?;
        let time = numbers::span(book.section_minutes(at_chapter));
        // On the dot itself a quiet word tells what can be done with it.
        let about = match on_dot {
            true => t("library.pull"),
            false => fill("library.tick", &[("percent", &numbers::percent(chapter.at * 100.)), ("time", &time)]),
        };
        let (x, y) = sky.on_ring(self.wave.0, 34.);
        const WIDTH: f32 = 280.;
        let right = x >= sky.x;
        // Above the orbit there is only the bar: there the words stand below the mouse.
        // Beside the dot stands its percent: its words begin under that.
        let y = (y + if on_dot { 16. } else { -24. }).max(56.);
        let line = at(if right { x } else { x - WIDTH }, y).w(px(WIDTH)).flex().opacity(rise);
        let line = if right { line } else { line.justify_end() };
        Some(
            line.child(
                tag(c)
                    .flex_col()
                    .child(title(17., 22., chapter.heading.title()).truncate())
                    .child(say(600., 14., 18., about).text_color(c.quiet)),
            ),
        )
    }

    /// The ring that takes the mouse, and the disc in it that takes the wheel.
    pub(super) fn hands(&self, sky: &Sky, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.book().is_none_or(|book| !book.here()) {
            return Vec::new();
        }
        let side = 2. * sky.r + 60.;
        let view = cx.entity();
        let ring = scrub("ring", move |s, _, cx| view.update(cx, |this, cx| this.on_ring(s, cx)))
            // Only near the circle: the cover inside of it stays a thing of its own.
            .within({
                let r = sky.r;
                move |x, y| {
                    let far = polar(side / 2., side / 2., x, y).0 - r;
                    (-15. ..21.).contains(&far)
                }
            });
        let wheel = cx.listener(|this, event: &ScrollEvent, _, cx| {
            if let Some(forward) = this.notch(event) {
                this.step_chapter(forward, cx);
            }
        });
        let area = super::at(sky.x - side / 2., sky.y - side / 2.).w(px(side)).h(px(side));
        vec![area.id("wheel").on_scroll(wheel).child(ring).into_any_element()]
    }
}
