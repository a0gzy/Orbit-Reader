//! The books on the ground: spines in the half-dark that rise under the mouse into their colours. One can be pulled out with its cover
//! and the flap of its jacket. Those that stand where the light of the open book falls catch some of it.
use super::*;

/// The shadow under a book that does not stand on the ground.
const UNDER: f32 = 12.;
/// How much of its cover a book shows that is not here.
pub const GHOST: f32 = 0.4;
/// So much of its own colour the cloth of a book has that is not here: a shelf of such books is not a black one.
const HINT: f32 = 0.38;
/// So far to both sides of its middle the beam lights the books.
const REACHES: f32 = 210.;

/// How much of its cover a book shows in the half-dark. By day nothing is turned down.
pub fn dim() -> f32 {
    0.5.mix(0.95, day())
}

/// The same in the light.
pub fn lit() -> f32 {
    0.84.mix(1., day())
}

/// So much of this light a cover has that only stands there, on a small shelf: the open book stays the lamp.
fn half_lit() -> f32 {
    0.74.mix(1., day())
}

/// The cloth of a book that is not here, above and below. `edge`: how much light is on it. On paper it is only a breath of its colour, with
/// dark words on it.
pub fn ghost_cloth(own: &Colours, tone: usize, ground: Hsla, edge: f32) -> [Hsla; 2] {
    let breath = ground.mix(own.tag, 0.03 + 0.22 * edge);
    own.dim[tone].map(|colour| ground.mix(colour, HINT).mix(own.lit[tone], 0.8 * edge).mix(breath, day()))
}

impl Library {
    /// How much of the light of the open book falls on a place of the shelf, given in the window.
    pub(super) fn caught(&self, x: f32) -> f32 {
        let (middle, strength) = self.beam();
        let far = ((x - middle) / REACHES).abs().min(1.);
        (1. - far * far).powi(2) * strength
    }

    /// How much light is on a book of the shelf: all of it when it is pulled out, under the mouse or has just come, some where the beam falls.
    fn glow(&self, slot: &Slot) -> f32 {
        let (stand, spine) = (self.row.now(slot), &self.spines[slot.key.0]);
        // The beam reaches the nearer end of a book first; one with its cover is wide.
        let left = MARGIN + stand.x - self.scroll.at();
        let caught = self.caught(left + (spine.w + stand.face * (HINGE + spine.cover())) / 2.);
        stand.out.max(self.lift(slot.key)).max(0.6 * caught).max(self.coming.glow(slot.key.0)).min(1.)
    }

    /// How much of its cover a book shows on the shelf when that is turned to the front.
    pub(super) fn cover_seen(&self, slot: &Slot) -> f32 {
        let stand = self.row.now(slot);
        let rests = 1_f32.mix(half_lit().mix(1., self.glow(slot)), stand.face);
        lit().mix(1., self.lift(slot.key) * stand.out) * rests * palette::veil(slot.key.0, false)
    }

    /// One spine over its whole size: cloth, strip of the cover, words. `edge`: how much light is on one that is not here.
    fn spine(&self, index: usize, light: Light, edge: f32, c: &Night, window: &Window, cx: &mut App) -> Div {
        let shelf = self.kit.model.read(cx).shelf();
        let (spine, own) = (self.spines[index].clone(), palette::own(index));
        let tone = shelf.books.get(index).map_or(0, palette::tone);
        let (cloth, seen): (Background, f32) = match light {
            Light::Dim => {
                let [top, foot] = own.dim[tone];
                (linear_gradient(180., linear_color_stop(top, spine.strip / spine.h), linear_color_stop(foot, 1.)), dim())
            }
            Light::Lit => (own.lit[tone].into(), lit()),
            Light::Ghost => {
                let [top, foot] = ghost_cloth(&own, tone, c.land[0], edge);
                (linear_gradient(180., linear_color_stop(top, spine.strip / spine.h), linear_color_stop(foot, 1.)), GHOST.mix(lit(), edge))
            }
        };
        let mut pictures = |spine: &Arc<Spine>| {
            let strip = art::strip(&self.kit, index, (spine.w, spine.strip, spine.cut), spine.falls, window, cx);
            (strip, art::words(&self.kit, index, spine, light, window, cx))
        };
        let (mut strip, mut words) = pictures(&spine);
        if let Some(former) = self.former.get(index).filter(|_| strip.is_none() || words.is_none()) {
            let before = pictures(former);
            (strip, words) = (strip.or(before.0), words.or(before.1));
        }
        at(0., 0.)
            .w(px(spine.w))
            .h(px(spine.h))
            .bg(cloth)
            .children(strip.map(|picture| over(picture, spine.w, spine.strip).opacity(seen * palette::veil(index, false))))
            .children(words.map(|picture| over(picture, spine.w, spine.h)))
    }

    /// A book on the shelf, and what stands under it. `foil` gets the bright line between its cover and its cloth.
    fn slot(&mut self, slot: Slot, x: f32, c: &Night, foil: &mut Drawing, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (key, stand) = (slot.key, self.row.now(&slot));
        let (index, shelf) = (key.0, self.books.clone());
        let (Some(book), Some(spine)) = (shelf.books.get(index), self.spines.get(index).cloned()) else { return Vec::new() };
        let (width, zone) = (stand.width(&spine), self.zone());
        let id = |name: &'static str| (name, index * 64 + key.1);
        let mut all = Vec::new();
        let only = self.is_only_open();
        if stand.gap > 0. && !only {
            all.push(self.gap(book, x, spine.h, stand.gap * stand.here * self.risen(x), c, window, cx));
        }
        // Its neighbour is out: the next arrow key may ask for this one.
        let place = self.pulled.and_then(|key| self.row.find(key)?.at).zip(slot.at);
        if place.is_some_and(|(pulled, at)| pulled.abs_diff(at) == 1) {
            art::cover(&self.kit, index, spine.cover(), spine.h, window, cx);
        }
        let ghost = book.state == State::Cloud;
        let there = (1. - stand.gap) * stand.here;
        let flies = self.in_the_air(index);
        if there > 0. && !flies {
            all.push(self.standing(slot, x, there, ghost, c, foil, window, cx));
        } else {
            // It comes back in a moment, and shall not wait for its pictures then.
            self.spine(index, if ghost { Light::Ghost } else { Light::Dim }, 0., c, window, cx);
        }
        if slot.at.is_none() || only {
            return all;
        }
        let up = PULLED * stand.out;
        let area = at(x, zone - spine.h - up)
            .w(px(width))
            .h(px(spine.h + up))
            .id(id("book"))
            .cursor_pointer()
            .on_hover(cx.listener(move |this, on: &bool, _, cx| this.touch(key, *on, cx)))
            .on_mouse_down(MouseButton::Right, Self::opens_menu(index, cx));
        if stand.gap >= 0.5 {
            // The place of the open book: what a press on its cover in the sky does.
            all.push(
                area.on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    if !this.scroll.was_dragged() {
                        this.read(index, None, window, cx);
                    }
                }))
                .into_any_element(),
            );
        } else {
            let pressed = cx.listener(move |this, event: &MouseDownEvent, _, _| {
                let shelf = this.scroll.target();
                (this.hand, this.moved) = (Some(Hand { key, from: event.position, shelf, means: Means::Nothing }), false);
            });
            all.push(
                area.on_mouse_down(MouseButton::Left, pressed)
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if std::mem::take(&mut this.moved) || this.scroll.was_dragged() || event.click_count() > 2 {
                            return;
                        }
                        if this.pulled == Some(key) {
                            this.light_up(index, true, cx)
                        } else {
                            this.pull(Some(key), cx)
                        }
                        this.twice = Some((now(), event.position(), index));
                    }))
                    .into_any_element(),
            );
        }
        if stand.out > 0. && !flies {
            all.push(self.flap(key, book, x + spine.w + HINGE + spine.cover() * stand.front(), stand.out, cx).into_any_element());
        }
        // Between the book and the name of its group, where nothing else stands: beside its mark.
        if let Some((words, seen)) = self.carry.get().filter(|_| stand.out > 0. && !flies) {
            let words = say(600., 14., 20., words).whitespace_nowrap().text_color(c.text);
            let place = at(x + spine.w + HINGE, zone + 3.).w(px(spine.cover() + FLAP)).flex().justify_center();
            all.push(place.opacity(seen * stand.out).child(words).into_any_element());
        }
        // It comes with the book that lands.
        let landed = self.flights.iter().find(|flight| flight.book == index).map_or(1., |flight| ((flight.way.at - 0.75) * 4.).max(0.));
        if there * landed > 0. {
            let sign = at(x, zone).w(px(spine.w)).h(px(28.)).flex().items_center().justify_center().opacity(there * landed * self.risen(x));
            all.push(sign.child(self.mark_of(index, book, c)).into_any_element());
        }
        all
    }

    /// The book itself: dim among the others, in its full colours when it rises or stands in the light, with its cover as far as it is
    /// pulled out.
    #[allow(clippy::too_many_arguments)]
    fn standing(
        &self,
        slot: Slot,
        x: f32,
        there: f32,
        ghost: bool,
        c: &Night,
        foil: &mut Drawing,
        window: &Window,
        cx: &mut App,
    ) -> AnyElement {
        let (key, index, spine) = (slot.key, slot.key.0, self.spines[slot.key.0].clone());
        let stand = self.row.now(&slot);
        let (out, front) = (stand.out, stand.front());
        let (lift, up) = (self.lift(key), self.rise(key, out));
        let (top, width) = (self.zone() - spine.h - up, spine.w + front * (HINGE + spine.cover()));
        let (middle, lamp) = (x + spine.w.mix(width, stand.face) / 2., Sky::of(room()).x);
        let glow = self.glow(&slot);
        // The lamp hangs over the middle of the ground: it touches the upper edge of every book and the side that looks to it.
        let near = 1. - ((middle - lamp) / (room().w * 0.55)).abs().min(1.);
        let edge = (0.16 + 0.5 * near).mix(0.95, glow);
        let risen = self.risen(middle);
        // Whoever comes to the shelf comes up out of the ground, whoever leaves it sinks.
        let sunk = 44. * (1. - risen) + 30. * (1. - stand.here);
        let mut body = at(x, top + sunk).w(px(width)).h(px(spine.h)).opacity(there * risen);
        if ghost {
            body = body.child(self.spine(index, Light::Ghost, out.max(lift), c, window, cx));
            // On its way here it takes its colour from the ground upwards.
            if let Some(share) = self.coming.share(index) {
                let (high, lamp) = (spine.h * share, palette::own(index).lamp);
                let whole = self.spine(index, Light::Lit, 0., c, window, cx).top(px(high - spine.h));
                let light = down(lamp.opacity(0.), lamp.opacity(0.35));
                body = body
                    .child(at(0., spine.h - high).w(px(spine.w)).h(px(high)).overflow_hidden().child(whole))
                    .child(at(0., (spine.h - high - 26.).max(0.)).w(px(spine.w)).h(px((spine.h - high).min(26.))).bg(light))
                    .child(at(0., spine.h - high - 1.).w(px(spine.w)).h(px(2.)).bg(lamp));
            }
        } else {
            // By day every book stands in the light already: over itself it would only get paler.
            let by_day = day() >= 1.;
            if glow < 1. || by_day {
                body = body.child(self.spine(index, Light::Dim, 0., c, window, cx));
            }
            // In its full colours it comes up over the dim one. Its words are drawn before anybody asks for them.
            let bright = self.spine(index, Light::Lit, 0., c, window, cx);
            if glow > 0. && !by_day {
                body = body.child(bright.opacity(glow));
            }
            let ((left, right), end) = (spine.seam(), x + spine.w);
            let line = format!("M{x} {}L{end} {}V{}L{x} {}Z", top + left, top + right, top + right + FOIL, top + left + FOIL);
            // While the books come up it is not there yet.
            let there = if risen < 1. { 0. } else { there };
            foil.fill(&line, c.rim.opacity((0.35 + 0.4 * near).mix(0.9, glow) * there));
            if front == 0. {
                let side = if middle < lamp { spine.w - 2. } else { 0. };
                body = body.child(at(side, 0.).w(px(2.)).h_full().bg(down(c.rim.opacity(edge), c.rim.opacity(edge * 0.15))));
            }
            body = body.child(at(0., 0.).w(px(spine.w)).h(px(1.5)).bg(c.rim.opacity(edge)));
        }
        if front > 0. || lift > 0. {
            // The cover turns to the front while the book comes out. When the mouse has come it is made ready.
            let cover = art::cover(&self.kit, index, spine.cover(), spine.h, window, cx);
            if front > 0. {
                let (left, wide) = (spine.w + HINGE * front, spine.cover() * front);
                let turns = 0.35 + 0.65 * front;
                let seen = turns * if ghost { GHOST.mix(self.cover_seen(&slot), out.max(lift)) } else { self.cover_seen(&slot) };
                let ground = at(spine.w, 0.).w(px(width - spine.w)).h_full().bg(c.land[0]);
                let picture = |seen: f32| cover.clone().map(|picture| over(picture, wide, spine.h).opacity(seen));
                body = body.child(ground).children(picture(seen).map(|picture| picture.left(px(left))));
                if ghost {
                    body = body.child(self.outline(index, (left, wide), spine.h, picture(turns * self.cover_seen(&slot))));
                } else {
                    // The light goes on over the cover, and down the side that looks to the lamp.
                    let line = |x: f32, w: f32, h: f32| at(x, 0.).w(px(w)).h(px(h));
                    let shine = c.rim.opacity(edge * stand.face);
                    let side = if middle < lamp && out == 0. { left + wide - 2. } else { 0. };
                    body = body
                        .child(line(left, wide, 1.5).bg(shine))
                        .child(line(side, 2., spine.h).bg(down(c.rim.opacity(edge), c.rim.opacity(edge * 0.15))));
                }
            }
            if out == 1. {
                // The next press lets it fly: its picture for the sky shall be there.
                let sky = Sky::of(room());
                art::cover(&self.kit, index, sky.cover.0, sky.cover.1, window, cx);
            }
            if out == 1. && lift > 0. {
                let own = palette::own(index);
                let word = say(700., 15., 18., t("library.lift")).text_color(own.title);
                let pill = div().h(px(34.)).px(px(16.)).rounded(px(17.)).bg(own.floor.opacity(0.85)).flex().items_center().child(word);
                let place = at(spine.w + HINGE, spine.h / 2. - 17.).w(px(spine.cover())).flex().justify_center().opacity(lift);
                body = body.child(place.child(pill));
            }
        }
        if up > 0. {
            body = body.child(at(0., spine.h).w(px(width + FLAP * out)).h(px(up.min(UNDER))).bg(shade(0.4)));
        }
        body.into_any_element()
    }

    /// The dashed edge around the cover of a book that is not here, as around its spine. While it comes the cover fills with its picture from
    /// the ground upwards.
    fn outline(&self, index: usize, (left, wide): (f32, f32), high: f32, picture: Option<gpui::Img>) -> Div {
        let own = palette::own(index);
        let edge = if palette::is_light() { own.disc } else { own.well };
        let dashes = div().absolute().size_full().top_0().left_0().border(px(2.)).border_dashed().border_color(edge);
        let come = self.coming.share(index).map(|share| {
            let full = high * share;
            div()
                .absolute()
                .size_full()
                .child(at(0., high - full).w(px(wide)).h(px(full)).overflow_hidden().children(picture.map(|p| p.top(px(full - high)))))
                .child(at(0., high - full - 1.).w(px(wide)).h(px(2.)).bg(own.lamp))
        });
        at(left, 0.).w(px(wide)).h(px(high)).child(dashes).children(come)
    }

    /// The place that the open book left: the light falls into it, and a word says where the book is.
    #[allow(clippy::too_many_arguments)]
    fn gap(&self, book: &Book, x: f32, h: f32, seen: f32, c: &Night, window: &Window, cx: &mut App) -> AnyElement {
        let number = book.series.as_ref().and(book.number).map(numbers::decimal);
        // Under the mouse more of it.
        let open = self.shelf.chosen();
        let more = self.under.filter(|key| key.0 == open).map_or(0., |key| self.lift(key));
        let light = down(c.glow.opacity(0.1 + 0.3 * more), c.glow.mix(c.lamp, 0.12 + 0.2 * more).opacity(0.75));
        let word = art::turned_word(&self.kit, t("library.lifted"), 16., EMPTY, 90., colours(open).soft, window, cx);
        let foot = if number.is_some() { 44. } else { 14. };
        let number = number.map(|number| {
            let size = (EMPTY - 6.) / Face::Narrow.width(900., &number, cx).max(0.1);
            at(0., h - 14. - 24.).w_full().flex().justify_center().text_color(c.title).child(figure(size.min(28.), 28., number))
        });
        at(x, self.zone() - h)
            .w(px(EMPTY))
            .h(px(h))
            .bg(light)
            .opacity(seen)
            .children(word.map(|word| img(word).absolute().left_0().bottom(px(foot)).w(px(EMPTY)).h(px(90.))))
            .children(number)
            .into_any_element()
    }

    /// The flap of the jacket of a book that is pulled out: its name, how far it is read, read it, about it. It unfolds with the cover.
    fn flap(&self, key: Key, book: &Book, x: f32, out: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        /// Room for words on it.
        const WIDE: f32 = FLAP - 26.;
        let index = key.0;
        let (own, spine) = (palette::own(index), &self.spines[index]);
        let (comes, folder) = (self.coming.share(index).filter(|_| self.coming.comes(index)), in_folder(book));
        let note = match book.state {
            _ if book.fixed_pages() => plural("ui.page.count", book.chapters.len() as u64),
            State::Reading => fill("library.left", &[("span", &numbers::span(book.minutes_left))]),
            _ if comes.is_some() => t(if folder { "library.coming.folder" } else { "library.coming" }),
            _ if folder => t("library.unknown.folder"),
            _ if book.chapters.is_empty() => t(if is_volume(book) { "library.unknown.volume" } else { "library.unknown" }),
            _ => {
                // The hours are what somebody wants to know: without room for both the chapters go.
                let read = hours_read(book);
                let (long, short) = match read {
                    Some(_) => ("library.long.read", "library.long.read.short"),
                    None => ("library.long", "library.long.short"),
                };
                let (chapters, span) =
                    (plural("ui.chapters", book.chapter_count() as u64), read.unwrap_or_else(|| numbers::rough_span(book.minutes)));
                let [long, short] = [long, short].map(|key| fill(key, &[("chapters", &chapters), ("span", &span)]));
                if Face::Sans.width(600., &long, cx) * 14. <= WIDE { long } else { short }
            }
        };
        let (act, text) = (own.act, own.text);
        let act_words = match book.state {
            _ if comes.is_some() => t("library.stop.short"),
            State::Finished => t("ui.again"),
            State::Reading => t("ui.go.on"),
            _ if book.here() => t("ui.read"),
            _ => self.fetch_words(index, book),
        };
        // Two buttons in a row, or under each other when their words are long. The name takes what is left over them.
        let (press, more) = (Face::Sans.width(700., &act_words, cx) * 15. + 30., Face::Sans.width(600., &t("ui.about"), cx) * 14.);
        let in_row = press + 10. + more <= WIDE;
        let free = spine.h - 26. - 26. - 18. - 9. - 34. - if in_row { 0. } else { 28. } - 6.;
        let steps = [(22., 25.), (19., 22.), (17., 20.), (15., 18.)].map(|(size, line)| (size, line, ((free / line) as usize).clamp(1, 6)));
        let fitted = Face::Serif.fit(500., &book.short, WIDE, &steps, cx);
        let name = if fitted.lines.len() as f32 * fitted.line <= free {
            fitted.show(Face::Serif, 500.)
        } else {
            broken(Face::Serif, 500., steps[3], &book.short, WIDE, cx)
        };
        let name = name.text_color(own.title);
        let (here, stops, from) = (book.here(), comes.is_some(), again(book));
        let read = lamp_button("read", 34., &own).px(px(15.)).child(say(700., 15., 18., act_words)).on_click(cx.listener(
            move |this, _, window, cx| {
                cx.stop_propagation();
                match () {
                    _ if here => this.read(index, from, window, cx),
                    _ if stops => this.stop(index, cx),
                    _ => this.fetch(index, false, window, cx),
                }
            },
        ));
        let state = comes.map_or_else(|| sentence(&state_words(book)), |share| numbers::percent(share * 100.));
        let about = div()
            .id("about")
            .h(px(30.))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_color(own.quiet)
            .hover(move |s| s.text_color(text))
            .child(say(600., 14., 18., t("ui.about")))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.tell(index, window, cx);
            }));
        let up = self.rise(key, out);
        // It is as wide from the beginning as it will be, and comes out from under the cover.
        at(x, self.zone() - spine.h - up)
            .id("flap")
            .w(px(FLAP * out))
            .h(px(spine.h))
            .overflow_hidden()
            .occlude()
            .opacity(out)
            .bg(linear_gradient(90., linear_color_stop(own.tag, 0.), linear_color_stop(own.tag.mix(act, 0.35), 1.)))
            // Beside its buttons it is a part of the book: a press opens it, as on the cover.
            .cursor_pointer()
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.light_up(index, true, cx);
                this.twice = Some((now(), event.position(), index));
            }))
            .child(
                at(14., 0.)
                    .w(px(WIDE))
                    .h_full()
                    .py(px(13.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(name)
                    .child(div().flex_1())
                    .child(figure(27., 26., state).text_color(if stops { own.lamp } else { text }).truncate())
                    .child(say(600., 14., 18., note).text_color(own.quiet).w_full().truncate())
                    .child(div().mt(px(9.)).flex().map(|row| match in_row {
                        true => row.items_center().gap(px(10.)).child(read).child(about),
                        false => row.flex_col().items_start().mb(px(-6.)).child(read).child(about.pl(px(15.))),
                    })),
            )
    }

    /// The shelf with its groups.
    pub(super) fn ground(&mut self, c: &Night, window: &Window, cx: &mut Context<Self>) -> Div {
        // Counted from the left edge of the window: a long shelf goes on under both margins.
        let (from, zone) = (self.scroll.at() - MARGIN, self.zone());
        let mut foil = Drawing::new();
        let this = cx.entity();
        // The hand may leave the book while it pulls: these listeners belong to the window.
        let pulls = self.hand.as_ref().is_some_and(|hand| hand.means.is_book());
        let hand = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if pulls {
                    window.set_window_cursor_style(CursorStyle::ClosedHand);
                }
                let (that, twice) = (this.clone(), this.clone());
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    let second = phase == DispatchPhase::Capture && event.button == MouseButton::Left && event.click_count == 2;
                    if second && twice.update(cx, |this, cx| this.pressed_twice(event.position, window, cx)) {
                        cx.stop_propagation();
                    }
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let pressed = event.pressed_button == Some(MouseButton::Left);
                        this.update(cx, |this, cx| if pressed { this.pull_by_hand(event.position, cx) } else { this.let_go(cx) });
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        that.update(cx, |this, cx| this.let_go(cx));
                    }
                });
            },
        );
        let seen = |slot: &Slot| {
            let (stand, spine) = (self.row.now(slot), self.spines.get(slot.key.0)?);
            let x = stand.x - from;
            (x < room().w && x + stand.width(spine) > -4.).then_some((*slot, x))
        };
        let mut seen: Vec<(Slot, f32)> = self.row.slots.iter().filter_map(seen).collect();
        // The one that is out stands before its neighbours.
        seen.sort_by_key(|(slot, _)| Some(slot.key) == self.pulled);
        let books: Vec<AnyElement> = seen.into_iter().flat_map(|(slot, x)| self.slot(slot, x, c, &mut foil, window, cx)).collect();
        let only = self.is_only_open();
        let names: Vec<Div> = (self.row.labels.iter())
            .filter(|_| !only)
            .map(|label| (label, self.row.label(label)))
            .filter(|(_, [x, w, _])| x - from < room().w && x + w > from)
            .map(|(label, [x, w, seen])| {
                // The name of a group that began further left stays in sight as long as there is room for it.
                let long = Face::Narrow.width(900., &label.name, cx) * 20. + 4.;
                let left = x.max((from + MARGIN).min(x + w - long));
                let wide = |note: &SharedString| long + 10. + Face::Sans.width(600., note, cx) * 14.;
                let note = label.note.clone().filter(|note| wide(note) <= x + w - left);
                at(left - from, zone + 27.)
                    .w(px(x + w - left))
                    .h(px(22.))
                    .opacity(seen * self.risen(MARGIN + x - from))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(figure(20., 22., label.name.clone()).text_color(c.name).truncate())
                    .children(note.map(|note| say(600., 14., 22., note).flex_none().text_color(c.quiet)))
                    .when(label.line, |row| row.child(div().flex_1().h(px(1.5)).bg(c.line.opacity(0.18))))
            })
            .collect();
        let shelf = strip("shelf", &self.scroll, Axis::Horizontal, 180.)
            .size_full()
            .child(hand.absolute().size_0())
            .children(names)
            .children(books)
            .child(Rc::new(foil).show())
            .on_click(cx.listener(|this, _, _, cx| {
                // Beside the books: the one that is out goes back.
                if this.pulled.is_some() && !this.scroll.was_dragged() {
                    this.pull(None, cx);
                }
            }));
        at(0., floor() - zone)
            .w_full()
            .h(px(zone + 54.))
            .child(shelf)
            .child(at(MARGIN, 0.).w(px(Self::view())).h(px(zone + 5.)).child(bar(&self.scroll, Axis::Horizontal, scroll_look(c))))
            .children(self.nothing(c, cx))
            .children(only.then(|| {
                let found = !self.shelf.view().query.trim().is_empty();
                self.told_on_ground(if found { "library.only" } else { "library.only.kind" }, "library.only.how", c, cx)
            }))
    }

    /// The only book that is left to be shown hangs in the sky already.
    fn is_only_open(&self) -> bool {
        let open = self.shelf.chosen();
        let more = self.books.books.iter().enumerate().any(|(i, book)| i != open && book.state != State::Gone);
        more && !self.shelf.row.is_empty() && self.shelf.row.iter().all(|&book| book == open)
    }

    /// Words for a shelf that shows no book, and the way out.
    pub(super) fn nothing(&self, c: &Night, cx: &mut Context<Self>) -> Option<Div> {
        if !self.shelf.row.is_empty() || self.is_empty() {
            return None;
        }
        // The words are there, but a filter hides the books: that is another thing than nothing.
        let hidden = self.shelf.hidden(cx);
        if hidden > 0 {
            let show = pill("all", t("library.hidden.show"), c).mt(px(16.)).on_click(cx.listener(|this, _, _, cx| this.show_found(cx)));
            return Some(Self::on_ground(self.zone(), plural("library.hidden", hidden as u64), t("library.hidden.how"), show, c));
        }
        let liked = self.books.books.iter().any(|book| book.favorite);
        let (what, how) = match self.shelf.view() {
            view if !view.query.trim().is_empty() => ("library.nothing", "library.nothing.how"),
            view if view.group == Group::Favorites && !liked => ("ui.no.favorites", "ui.no.favorites.how"),
            _ => ("library.none", "library.none.how"),
        };
        Some(self.told_on_ground(what, how, c, cx))
    }

    /// Words in the middle of the ground, and the way back to all books.
    fn told_on_ground(&self, what: &str, how: &str, c: &Night, cx: &mut Context<Self>) -> Div {
        let all = pill("all", t("ui.show.all"), c).mt(px(16.)).on_click(cx.listener(|this, _, _, cx| this.show_all(cx)));
        // One of these sentences names a line of the menu of a book.
        Self::on_ground(self.zone(), t(what), fill(how, &[("button", &t("ui.favorite.on"))]), all, c)
    }

    fn on_ground(zone: f32, what: SharedString, how: SharedString, way: Stateful<Div>, c: &Night) -> Div {
        at(0., zone - 170.)
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .child(title(30., 38., what).text_color(c.title))
            .child(say(500., 16., 22., how).mt(px(4.)).text_color(c.quiet))
            .child(way)
    }

    /// What stands under a spine: stars or a tick, not begun, the place where the book lies, or the percent, also of one that is on its
    /// way here. The same signs stand in the filters.
    fn mark_of(&self, index: usize, book: &Book, c: &Night) -> AnyElement {
        if let Some(share) = self.coming.share(index).filter(|_| self.coming.comes(index)) {
            return figure(22., 22., numbers::percent(share * 100.)).text_color(c.lamp).into_any_element();
        }
        match (book.state, book.stars) {
            (State::Finished, 1..) => div()
                .flex()
                .items_center()
                .gap(px(3.))
                .text_color(c.soft)
                .child(figure(22., 22., book.stars.to_string()))
                .child(icon_on(24., STAR, 16., 1.2, c.soft, true))
                .into_any_element(),
            (State::Finished, _) => icon_on(24., CHECK, 20., 2.8, c.soft, false).into_any_element(),
            (State::Cloud | State::Gone, _) => icon_on(24., fetch::place_sign(book), 20., 2., c.quiet, false).into_any_element(),
            (State::Unread, _) => hollow(c).into_any_element(),
            (State::Reading, _) => figure(22., 22., numbers::percent(book.percent)).text_color(c.text).into_any_element(),
        }
    }
}

/// Not begun.
pub fn hollow(c: &Colours) -> Div {
    div().flex_none().size(px(11.)).rounded(px(5.5)).border(px(2.2)).border_color(c.quiet)
}
