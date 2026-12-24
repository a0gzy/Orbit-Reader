//! The covers on their orbits in the hands of the reader: pressed they are chosen or opened, pulled they take all others with them
//! to the next book, and the wheel beside the ring walks along them.
use super::*;

/// A press on a cover: a click, or the beginning of a way to another book.
pub struct Pull {
    book: usize,
    chosen: bool,
    /// Where the mouse was pressed, and the middle of the cover from there.
    mouse: (f32, f32),
    grip: (f32, f32),
    /// The book that comes to the middle, once the hand has moved far enough.
    to: Option<usize>,
}

impl Library {
    /// The next or the last book of the orbit.
    pub(super) fn beside_chosen(&self, forward: bool) -> Option<usize> {
        let at = self.line.iter().position(|&book| book == self.shelf.chosen())?;
        self.line.get(if forward { at + 1 } else { at.checked_sub(1)? }).copied()
    }

    /// The wheel over the outer orbit walks from book to book.
    pub(super) fn along(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(book) = self.beside_chosen(forward) {
            self.light_up(book, false, cx);
        }
    }

    /// A cover is pressed: let go at once it is a click, pulled it takes all others with it to another book.
    pub(super) fn on_cover(&mut self, s: Scrub, window: &mut Window, cx: &mut Context<Self>) {
        const CLICK: f32 = 6.;
        /// So much of the way decides for the other book.
        const ENOUGH: f32 = 0.3;
        /// As the double click of Windows.
        const DOUBLE: Duration = Duration::from_millis(500);
        let (sky, mouse) = (Sky::of(room()), (s.x, s.y));
        match s.phase {
            Phase::Hover | Phase::Leave => {}
            Phase::Down => {
                self.pull = None;
                // The second press of a double click means the book that the first one chose, not what flies by just now.
                let near = |at: (f32, f32)| (at.0 - s.x).hypot(at.1 - s.y) < CLICK;
                if self.clicked.take().is_some_and(|(when, at)| since(when) < DOUBLE && near(at)) {
                    self.read_from_dot(window, cx);
                    return;
                }
                let shown = self.planets.shown(&sky);
                let on = |shown: &&Shown| planets::is_on(shown, &sky, mouse);
                // While the covers travel only the place in the middle means something: the book that comes there.
                let still = !self.planets.moving();
                let middle = Shown { book: self.shelf.chosen(), x: sky.x, y: sky.y, far: 0., light: 1., chosen: true };
                let found = if still { shown.iter().rev().find(on) } else { Some(&middle).filter(on) };
                self.pull = found.map(|shown| Pull {
                    book: shown.book,
                    chosen: shown.chosen,
                    mouse,
                    grip: (shown.x - s.x, shown.y - s.y),
                    to: None,
                });
            }
            Phase::Move => {
                let Some(pull) = &self.pull else { return };
                let (dx, dy) = (s.x - pull.mouse.0, s.y - pull.mouse.1);
                if pull.to.is_none() {
                    if dx.hypot(dy) < CLICK || self.planets.moving() {
                        return;
                    }
                    // The book in the middle goes where the hand pulls it, up or down, and makes room for the one that lets it.
                    let to = if pull.chosen {
                        let beside = [true, false].into_iter().filter_map(|forward| self.beside_chosen(forward));
                        beside.into_iter().find(|&to| planets::goes_up(&self.line, pull.book, to, slots(room())) == (dy < 0.))
                    } else {
                        Some(pull.book)
                    };
                    let Some(to) = to else { return };
                    let place = |book: usize| self.line.iter().position(|&other| other == book);
                    self.planets.take(&self.line, to, place(to) > place(self.shelf.chosen()), slots(room()), pull.book);
                    self.go_home(cx);
                    self.pull = self.pull.take().map(|pull| Pull { to: Some(to), ..pull });
                }
                if let Some(pull) = &self.pull {
                    self.planets.pull(pull.book, (s.x + pull.grip.0, s.y + pull.grip.1), &sky);
                }
                cx.notify();
            }
            Phase::Up => {
                let Some(pull) = self.pull.take() else { return };
                match pull.to {
                    None if pull.chosen => self.read_from_dot(window, cx),
                    None => {
                        self.clicked = Some((now(), mouse));
                        self.light_up(pull.book, false, cx);
                    }
                    Some(to) => {
                        let on = self.planets.share() > ENOUGH;
                        self.planets.let_go(on);
                        if on {
                            self.light_up(to, false, cx);
                        }
                    }
                }
                cx.notify();
            }
        }
    }

    /// The books that stand on the orbit: a longer series, or the shelf as it lies, so that the arrow keys lead from one to the
    /// next. The words of a search do not disturb the orbit: it is the whole shelf that lies around the open book.
    pub(super) fn line(&self, cx: &App) -> Vec<usize> {
        if self.is_empty() {
            return Vec::new();
        }
        let chosen = self.shelf.chosen();
        let series = self.books.series(chosen);
        if series.len() > 2 {
            return series;
        }
        let mut row = self.shelf.whole(cx);
        if row.contains(&chosen) {
            // A book with several tags stands on the shelf several times, on the orbit once.
            let mut seen = std::collections::HashSet::new();
            row.retain(|book| seen.insert(*book));
            return row;
        }
        let mut line = vec![chosen];
        line.extend(self.books.neighbours(chosen, 3));
        line
    }

    /// How much of the way to another book the hand has pulled the covers, or they still have to go back.
    pub(super) fn pulled_away(&self) -> f32 {
        if self.planets.is_held() || self.planets.is_back() { (self.planets.share() * 1.6).min(1.) } else { 0. }
    }

    /// A cover on its orbit, on its way or at rest.
    pub(super) fn planet(&self, shown: &Shown, sky: &Sky, c: &Night, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let near = planets::grown(shown.far);
        let size = PLANET.mix(sky.cover, near);
        let big = shown.chosen || near > 0.01;
        let made = if big { sky.cover } else { PLANET };
        if !big {
            // It may be the next one in the middle: then its large picture is there at once.
            self.kit.pictures.update(cx, |pictures, cx| _ = pictures.get(shown.book, sky.cover.0, sky.cover.1, window, cx));
        }
        let (index, at_rest) = (shown.book, !self.planets.moving());
        let deep = 0.55 + 0.05 * near;
        // The cover of a book that has just come is made in a moment. Until then its place is empty: a dark plate there would be a flash.
        let comes = art::cover(&self.kit, index, made.0, made.1, window, cx).is_none() && !self.kit.pictures.read(cx).ready();
        let light = if comes { 0. } else { shown.light };
        super::at(shown.x - size.0 / 2., shown.y - size.1 / 2.)
            .id(("planet", index))
            .rounded(px(4.))
            .shadow(vec![shadow(14. + 4. * near, 34. + 10. * near, deep)])
            .when(light < 1., |planet| planet.opacity(light))
            // The neighbours stand a little in the dark: a white cover shall not outshine the open one at night.
            .child({
                let dark = if self.near == Some(index) { 1. } else { 1. - 0.24 * shown.far };
                picture(&self.kit, index, made, size, palette::veil(index, big) * dark, window, cx)
            })
            // Under the mouse the edge of the cover lights up.
            .when(at_rest && self.near == Some(index), |planet| {
                planet.child(super::at(0., 0.).size_full().rounded(px(4.)).border(px(1.5)).border_color(c.title.opacity(0.75)))
            })
            // On the open one a word says what a press does.
            .when(at_rest && shown.chosen && self.near == Some(index) && !self.coming.comes(index), |planet| {
                let word = say(700., 16., 20., self.button_words()).text_color(c.title);
                let pill = div().h(px(38.)).px(px(18.)).rounded(px(19.)).bg(c.floor.opacity(0.85)).flex().items_center().child(word);
                planet.child(super::at(0., size.1 / 2. - 19.).w_full().flex().justify_center().child(pill))
            })
            .when(at_rest, |planet| self.touched(planet, index, cx))
            .into_any_element()
    }

    /// What a cover on an orbit and the words beside it have in common.
    pub(super) fn touched(&self, part: Stateful<Div>, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        part.cursor_pointer()
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                if *on {
                    this.near = Some(index);
                } else if this.has_menu(index) {
                    this.menu_of = Some(Held::Near(index));
                } else if this.near == Some(index) {
                    this.near = None;
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.layer.open(Open::Menu(index), Spot::At(event.position), window, cx);
                }),
            )
    }

    /// Words beside a neighbour. They stand still and only fade while the covers travel.
    pub(super) fn beside(
        &self,
        (index, slot, light): (usize, usize, f32),
        sky: &Sky,
        c: &Night,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let book = self.books.books.get(index)?;
        let (x, y) = planets::rest(slot, slots(room()), sky);
        let left = x + PLANET.0 / 2. + 18.;
        let width = room().w - MARGIN - left;
        // Under four small lines there is still the state of the book, and below that the day of today.
        const LAST: (f32, f32, usize) = (14., 17., 4);
        let steps = [(20., 23., 2), (18., 21., 3), (16., 19., 4), LAST];
        let small = |text: SharedString| say(600., 14., 18., text).text_color(c.quiet);
        let (status, comes) = (self.state_of(index, book), self.coming.comes(index));
        let fitted = Face::Serif.fit(400., &book.short, width, &steps, cx);
        let name = match fitted.lines.len() <= LAST.2 {
            true => fitted.show(Face::Serif, 400.),
            false => broken(Face::Serif, 400., LAST, &book.short, width, cx),
        };
        let words = super::at(left, y - 78.)
            .id(("beside", index * 4 + slot))
            .w(px(width))
            .h(px(156.))
            .opacity(light)
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(3.));
        Some(
            self.touched(words, index, cx)
                .child(small(part(book).map_or_else(|| book.author.clone(), |part| sentence(&part))).truncate())
                .child(name.text_color(c.text))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_color(c.quiet)
                        .children((book.state == State::Cloud).then(|| glyph(fetch::place_sign(book), 18.)))
                        .child(match book.state {
                            State::Reading => figure(20., 20., status).text_color(c.name),
                            _ if comes => small(status).text_color(c.lamp),
                            _ => small(status),
                        }),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.light_up(index, false, cx))),
        )
    }

    /// The covers can be pressed and pulled, and the wheel beside the orbit walks along the outer one.
    pub(super) fn cover_hands(&self, sky: &Sky, shown: Vec<Shown>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (view, sky) = (cx.entity(), *sky);
        let covers = scrub("covers", move |s, window, cx| view.update(cx, |this, cx| this.on_cover(s, window, cx)))
            .within(move |x, y| shown.iter().any(|shown| planets::is_on(shown, &sky, (x, y))));
        let left = sky.x + sky.r + 40.;
        let wheel = cx.listener(|this, event: &ScrollEvent, _, cx| {
            if let Some(forward) = this.notch(event) {
                this.along(forward, cx);
            }
        });
        let outer = super::at(left, BAR).w(px(room().w - left)).h(px(430. + room().high() * 0.6)).id("outer").on_scroll(wheel);
        vec![outer.into_any_element(), covers.into_any_element()]
    }
}
