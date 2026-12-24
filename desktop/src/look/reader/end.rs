//! The end of a book closes its ring. The page is turned after the last one: the text goes out, the book closes and goes to the place where it
//! hangs in the library, and the strip of its chapters lets go of the horizon, bends up and becomes the ring around it; the lamp rides on its end
//! to the top. On the horizon, where the chapters lay, stand the days that were spent with the book, on the ground what they come to. On the outer
//! orbit waits the next volume: one press goes on with it, wherever it lies.
//!
//! It is all one movement (`End::way`), and every part has its own piece of it. A page back, by key, wheel or word, and it runs back to the last
//! page. Who goes to the library from here finds the book, its ring and its neighbour where they are.
use super::{
    drawn::standing,
    horizon::{Horizon, LIES, RISE, SIDE, STANDS},
    *,
};
use crate::{
    app::Topic,
    cloud::{Cloud, CloudEvent},
    look::{
        about::again,
        library::orbit::{self, Sky},
    },
    model::{Day, clock},
};
use std::f32::consts::{PI, TAU};

/// From the last page to the closed ring, and back.
const CLOSES: Duration = Duration::from_millis(1400);
const TURNS_BACK: Duration = Duration::from_millis(520);
/// The words end over the buttons, as in the library.
const WORDS: f32 = 374.;
const TITLE: [(f32, f32, usize); 7] =
    [(60., 62., 2), (50., 54., 3), (42., 46., 4), (36., 40., 4), (30., 34., 5), (26., 30., 6), (22., 26., 7)];
/// The next book on the outer orbit, and where it stands there: the angle at which it comes up, and its place.
const NEXT: (f32, f32) = (124., 186.);
const COMES: f32 = 26.;
const STANDS_AT: f32 = 90.;
/// The days on the horizon: the longest one, the widest column, so many columns at most, and so few days that they are no picture.
const HIGH: f32 = 104.;
const COLUMN: f32 = 30.;
const COLUMNS: usize = 190;
const FEW: usize = 3;

/// The part of a movement that lies between two shares of it, 0 to 1.
fn part(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0., 1.)
}

/// Some days in a row and what was read on them.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Column {
    from: u32,
    to: u32,
    seconds: f64,
}

/// A minute makes a day of reading, as in the statistics.
fn is_read(day: &Day) -> bool {
    day.read.seconds >= 60.
}

/// The days with a book, from the first to the last on which it was read for a minute. Nothing when much of it was read before days were
/// written down, `undated` seconds: a part of them would look like all of it.
fn columns(days: &[Day], undated: f64) -> Vec<Column> {
    let known: f64 = days.iter().map(|day| day.read.seconds).sum();
    let (first, last) = (days.iter().position(is_read), days.iter().rposition(is_read));
    let Some((first, last)) = first.zip(last).filter(|_| undated < known * 0.1) else { return Vec::new() };
    let days = &days[first..=last];
    let together = days.len().div_ceil(COLUMNS);
    let column =
        |days: &[Day]| Column { from: days[0].date, to: days[days.len() - 1].date, seconds: days.iter().map(|day| day.read.seconds).sum() };
    days.chunks(together).map(column).collect()
}

/// What stands on the ground: figures and what they count, only those that are known. The time only when most of the book was read where
/// somebody counted: otherwise "15 minutes" would be no truth about it.
fn sums(days: &[Day], undated: f64, book: &Book) -> Vec<(SharedString, SharedString)> {
    let split = |words: SharedString| match words.rsplit_once(char::is_whitespace) {
        Some((number, rest)) => (number.to_owned().into(), rest.to_owned().into()),
        None => (words, SharedString::default()),
    };
    let (counted, count) = (book.is_timed(), days.iter().filter(|day| is_read(day)).count());
    let mut sums = Vec::new();
    if counted {
        sums.push((numbers::span(book.spent), t("reader.end.read")));
    }
    if counted && count > 0 && undated < 60. {
        sums.push(split(plural("ui.days", count as u64)));
    }
    if sums.len() < 2 {
        sums.push(split(plural("ui.chapters", book.chapter_count() as u64)));
    }
    if book.words > 0 {
        sums.push((numbers::amount_short(book.words as u64), t("reader.end.words")));
    }
    sums
}

/// The strip of the chapters on its way to the ring: a line of some length that turns by some angle from one end to the other.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Bend {
    middle: (f32, f32),
    long: f32,
    turn: f32,
}

impl Bend {
    /// `share`: 0 on the horizon, 1 the ring.
    fn of(line: &Horizon, sky: &Sky, share: f32) -> Self {
        let r = (line.w * line.w / 4. + RISE * RISE) / (2. * RISE);
        let half = (line.w / 2. / r).asin();
        Self {
            middle: line.at(line.w / 2., LIES / 2.).mix((sky.x, sky.y + sky.r), share),
            long: (2. * r * half).mix(TAU * sky.r, share),
            turn: (-2. * half).mix(TAU, share),
        }
    }

    /// Where a part of the book is on it.
    fn at(&self, share: f32) -> (f32, f32) {
        let (away, bow) = ((share - 0.5) * self.long, self.turn / self.long);
        let angle = away * bow;
        if angle.abs() < 1e-4 {
            return (self.middle.0 + away, self.middle.1);
        }
        (self.middle.0 + angle.sin() / bow, self.middle.1 - (1. - angle.cos()) / bow)
    }

    fn line(&self) -> String {
        const STEPS: usize = 120;
        let corner = |n: usize| {
            let (x, y) = self.at(n as f32 / STEPS as f32);
            format!("{}{x} {y}", if n == 0 { 'M' } else { 'L' })
        };
        (0..=STEPS).map(corner).collect()
    }
}

/// A book on its way from its page, 0, to its place in the sky, 1: it closes before it leaves, and comes near before it opens.
fn between(page: Seat, sky: Seat, t: f32) -> Seat {
    let open = (1. - part(t, 0., 0.42)).powf(1.8);
    let place = page.place.mix(sky.place, curve::both(part(t, 0.14, 0.8)));
    Seat { place, open, light: page.light.mix(sky.light, t), lying: page.lying, ..sky }
}

/// Where the finished book hangs.
fn hung(book: usize) -> Seat {
    let sky = Sky::of(room());
    let (w, h) = sky.cover;
    Seat { book, place: [sky.x - w / 2., sky.y - h / 2., w, h], open: 0., light: palette::veil(book, true), lying: None }
}

/// Where the next one stands, `far` on its way along the outer orbit.
fn beside(book: usize, far: f32) -> Seat {
    let sky = Sky::of(room());
    let (x, y) = pt(sky.x, sky.y, sky.outer, COMES.mix(STANDS_AT, far));
    Seat { book, place: [x - NEXT.0 / 2., y - NEXT.1 / 2., NEXT.0, NEXT.1], open: 0., light: palette::veil(book, false), lying: None }
}

pub struct End {
    /// The last page was turned.
    on: bool,
    /// From the page, 0, to the closed ring, 1.
    way: Ease,
    /// The book that was read to its end before this one: it stays behind while the next one flies from the orbit to its first page.
    last: Option<usize>,
    /// One that is on its way here, and is opened then.
    wish: Option<usize>,
    /// The day under the mouse.
    day: Option<usize>,
}

impl Default for End {
    fn default() -> Self {
        Self { on: false, way: Ease::new(0.), last: None, wish: None, day: None }
    }
}

impl Moves for End {
    fn step(&mut self) -> bool {
        self.way.step()
    }
}

impl End {
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// How much is seen of the page and of all that belongs to it.
    pub fn page_seen(&self) -> f32 {
        1. - part(self.way.at, 0., 0.15)
    }

    /// Another book is open.
    pub fn forget(&mut self) {
        (self.on, self.wish, self.day) = (false, None, None);
        self.way.set(0.);
    }

    /// Somebody comes to this screen: it is at its end, or it is not. The book flies there as it stands in the library.
    pub fn arrives(&mut self) {
        self.way.set(self.way.target());
    }

    /// How far the strip is bent into the ring.
    fn bent(&self) -> f32 {
        curve::both(part(self.way.at, 0.05, 0.78))
    }

    fn go(&mut self, on: bool) {
        let time = if on { CLOSES } else { TURNS_BACK };
        self.on = on;
        self.way = Ease::new(self.way.at).time(time).curve(if on { curve::even } else { curve::both });
        self.way.to(if on { 1. } else { 0. });
    }
}

impl Reading {
    /// Nothing comes after this page: the book is read, and somebody may want the next one.
    pub fn finished(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.end.on || !self.kit.is_shown(cx) {
            return;
        }
        if self.layer.is_open() {
            self.close(window, cx);
        }
        self.end.go(true);
        self.wake(LONG, false, cx);
        cx.notify();
    }

    /// Back to the last page. True when there was an end to leave.
    pub fn leave_end(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.end.on;
        if was {
            self.end.go(false);
            (self.end.wish, self.end.day) = (None, None);
            self.wake(REST, false, cx);
            cx.notify();
        }
        was
    }

    /// On to what stands behind the story, notes or sources; when nothing does the end stays. Not while the ring still closes: that was another
    /// page turned in a hurry.
    pub fn go_behind(&mut self, cx: &mut Context<Self>) {
        if self.end.on && !self.end.way.moving() && self.kit.reader.read(cx).behind().is_some() {
            self.leave_end(cx);
            self.kit.reader.update(cx, |reader, cx| reader.go_behind(cx));
        }
    }

    /// The reader has changed: somewhere else in the book, or read by the light, it is not at its end any more.
    pub fn follow_end(&mut self, cx: &mut Context<Self>) {
        let reader = self.kit.reader.read(cx);
        // Shares are floats: the last letter of a long book may be a hair before its end.
        if self.end.on && (reader.left().share < 0.9999 || reader.auto().is_some()) {
            self.leave_end(cx);
        }
    }

    /// Where the book of this screen is: open on its page, in the sky at its end, or on the way.
    pub fn seat_now(&self) -> Option<Seat> {
        let page = self.seat()?;
        Some(if self.end.way.at > 0. { between(page, hung(page.book), self.end.way.at) } else { page })
    }

    /// What comes after this book: the next one of its series, or another one that is being read. The first of them has the large button.
    fn after_this(&self, cx: &App) -> Option<(usize, bool)> {
        let (book, shelf) = (self.book?, self.kit.model.read(cx).shelf());
        let series = shelf.series(book);
        let next = series.iter().position(|&other| other == book).and_then(|at| series.get(at + 1)).copied();
        let other = || {
            let reads = |&i: &usize| i != book && shelf.books[i].state == State::Reading;
            (0..shelf.books.len()).filter(reads).max_by_key(|&i| shelf.books[i].read_at)
        };
        next.map(|next| (next, true)).or_else(|| Some((other()?, false)))
    }

    /// Enter does what the large button does.
    pub fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.end.on {
            match self.after_this(cx) {
                Some((next, true)) => self.go_on(next, window, cx),
                _ => self.kit.clone().go(Screen::Library, window, cx),
            }
        }
    }

    /// Reads another book, or brings it here first and opens it then; a second press stops that.
    fn go_on(&mut self, book: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (kit, shelf) = (self.kit.clone(), self.kit.model.read(cx).shelf());
        let Some(found) = shelf.books.get(book) else { return };
        if !found.here() {
            let cloud = kit.cloud.read(cx);
            if cloud.fetching(book).is_some() {
                self.end.wish = None;
                kit.cloud.update(cx, |cloud, cx| cloud.stop(book, cx));
            } else if cloud.asks_who(book, cx) {
                kit.settings(Topic::Dropbox, window, cx);
            } else {
                self.end.wish = Some(book);
                kit.fetch(book, cx);
            }
            return cx.notify();
        }
        let last = self.book;
        if kit.read(book, again(found), window, cx) {
            // As when somebody comes here with it: it flies from its orbit and opens, and the light runs to where it was left.
            self.passage.goes_on(beside(book, 1.));
            self.other_book(cx);
            self.end.last = last;
            self.go(false, true);
            self.wake(REST, false, cx);
            cx.notify();
        }
    }

    pub fn heed_cloud(&mut self, _: &Entity<Cloud>, event: &CloudEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(wish) = self.end.wish else { return };
        match event {
            CloudEvent::Here(book) if *book == wish => {
                self.end.wish = None;
                if self.end.on && self.kit.is_shown(cx) {
                    self.go_on(wish, window, cx);
                }
            }
            CloudEvent::Failed(why) if self.kit.cloud.read(cx).fetching(wish).is_none() => {
                self.end.wish = None;
                self.trouble.1.say(why.clone(), cx, |this| &mut this.trouble.1);
            }
            _ => {}
        }
    }

    // ---- What is seen of it ------------------------------------------------------------------------------------------

    /// Everything of the end but the cover, which flies over it. Also takes the mouse away from the page.
    pub fn end_scene(&mut self, line: &Horizon, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let (at_end, shelf) = (self.end.way.at, self.kit.model.read(cx).shelf());
        let book = self.book.filter(|_| at_end > 0.)?;
        let found = shelf.books.get(book)?;
        let (sky, model) = (Sky::of(room()), self.kit.model.read(cx));
        let days = model.book_days(book);
        let (days, undated) = (model.days_of(book, &days).to_vec(), days.undated.seconds);
        // The lamp arrives: its light swells and comes to rest.
        let flare = (part(at_end, 0.7, 1.) * PI).sin();
        let mut c: Night = *self.paper.at;
        c.moon = [c.moon[0].mix(c.rim, 0.3 * flare), c.moon[1].mix(c.core, 0.45 * flare)];
        let c = &c;
        let next = self.after_this(cx);
        let air = part(at_end, 0.3, 0.75) + 0.55 * flare;
        let glow = |r: f32, far: f32, share: f32| halo((sky.x, sky.y), r, far, c.glow.opacity((share * air).min(1.)));
        let disc = div()
            .absolute()
            .size_full()
            .opacity(curve::both(part(at_end, 0.46, 0.82)))
            .child(Rc::new(disc(&sky, next.is_some(), c)).show());
        let all = div().absolute().top_0().left_0().size_full();
        // A press on nothing means nothing, and the wheel leads back to the page.
        let (ring, lamp) = (!self.passage.has(Along::Band, cx), !self.passage.has(Along::Lamp, cx));
        let ring = ring.then(|| Rc::new(self.ring(line, &sky, lamp, c)).show());
        let area = div().id("end").absolute().size_full().occlude().on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
            let up = match event.delta {
                ScrollDelta::Lines(lines) => lines.y,
                ScrollDelta::Pixels(way) => f32::from(way.y),
            };
            if up > 0. {
                this.leave_end(cx);
            }
        }));
        let all = if self.end.on { all.child(area) } else { all };
        Some(
            all.child(glow(sky.r, 900., 0.7))
                .child(glow(sky.r, 170., 0.5))
                .child(disc)
                .children(ring)
                .children(self.days(&if found.is_timed() { columns(&days, undated) } else { Vec::new() }, line, c, cx))
                .children(next.map(|(next, follows)| self.next_book(next, follows, c, window, cx)))
                .child(self.end_words(book, found, c, cx))
                .child(self.end_buttons(next, c, cx))
                .child(self.ground_words(sums(&days, undated, found), c, cx)),
        )
    }

    /// The next book is on its way to its page already, and the finished one goes out in its ring.
    pub fn stays_behind(&self, window: &Window, cx: &mut App) -> Option<Div> {
        let (book, (paper, seen)) = (self.end.last?, self.passage.before().filter(|(_, seen)| *seen > 0.)?);
        let (sky, [x, y, w, h], light) = (Sky::of(room()), hung(book).place, palette::veil(book, true));
        let ring = Rc::new(orbit::trail(&sky, 1., 1., 0., false, &paper)).show();
        let cover = at(x, y).child(picture(&self.kit, book, sky.cover, (w, h), light, window, cx));
        let all = div().absolute().top_0().left_0().size_full().opacity(seen);
        Some(all.child(Rc::new(disc(&sky, false, &paper)).show()).child(ring).child(cover))
    }

    /// The lamp leaves the last chapter of the strip and rides on the end of the ring to its top; nothing before the last page was turned.
    pub fn end_lamp(&self, line: &Horizon) -> Option<Lamp> {
        let (sky, share) = (Sky::of(room()), self.end.bent());
        if self.end.way.at <= 0. {
            return None;
        }
        let (r, air) = orbit::lamp_of(0.);
        let ring = Lamp { share: Some(1.), at: sky.on_ring(1., 0.), r, air, told: None };
        if share >= 1. {
            return Some(ring);
        }
        // On the strip it stood on the last chapter.
        let (stood, first) = (line.at(line.w, STANDS + passage::OVER), Bend::of(line, &sky, 0.).at(1.));
        let (x, y) = Bend::of(line, &sky, share).at(1.);
        let at = (x + (stood.0 - first.0) * (1. - share), y + (stood.1 - first.1) * (1. - share));
        Some(Lamp { at, ..standing(1., stood).mix(ring, share) })
    }

    /// The strip bends up and closes. `lamp`: the lamp on its end is drawn too; on its way to another screen it lies over both of them.
    fn ring(&self, line: &Horizon, sky: &Sky, lamp: bool, c: &Night) -> Drawing {
        let (at_end, share, paper) = (self.end.way.at, self.end.bent(), &self.paper.at);
        if share >= 1. {
            return orbit::trail(sky, 1., 1., 0., lamp, c);
        }
        let (bend, seen, mut out) = (Bend::of(line, sky, share), part(at_end, 0., 0.08), Drawing::new());
        let path = bend.line();
        let stop = |colour: Hsla, at: f32| linear_color_stop(colour.mix(c.lamp, share).opacity(seen), at);
        out.line(&path, 16., c.lamp.opacity(0.07 * share)).line(&path, 9., c.lamp.opacity(0.1 * share));
        out.line(&path, LIES.mix(4., share), linear_gradient(90., stop(paper.read[0], 0.), stop(paper.read[1], 1.)));
        if let Some(lamp) = self.end_lamp(line).filter(|_| lamp) {
            lamp.air.iter().rev().for_each(|&(r, strong)| _ = out.dot(lamp.at, r, c.lamp.opacity(strong * seen)));
            out.dot(lamp.at, lamp.r, c.lamp.opacity(seen));
        }
        out
    }

    /// The finished book on its way to the sky and there.
    pub fn end_cover(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let page = self.seat()?;
        let seat = self.seat_now().filter(|_| self.end.way.at > 0. && !self.passage.has(Along::Cover, cx))?;
        let [x, y, w, h] = seat.place;
        let (small, large) = (Sky::of(room()).cover, (page.place[2], page.place[3]));
        let made = if h > small.1 + 1. && art::cover(&self.kit, seat.book, large.0, large.1, window, cx).is_some() { large } else { small };
        // As `passage` has it: a book that turns away gets narrower, and its inside lies in the shadow.
        let wide = w * (seat.open * PI / 2.).cos();
        let dark = at(0., 0.).size_full().rounded(px(3.)).bg(black().opacity(0.55 * seat.open));
        let deep = shadow(18., 44., 0.6 * (1. - seat.open));
        let book = picture(&self.kit, seat.book, made, (wide, h), seat.light, window, cx).child(dark).shadow(vec![deep]);
        let glow = self.paper.at.core;
        let shine = (seat.open * PI).sin();
        let light = (shine > 0.01).then(|| halo((x + wide / 2., y + h / 2.), h * 0.34, 640., glow.opacity(0.6 * shine)));
        // A press opens it again at its last page.
        let rests = self.end.on && self.end.way.at >= 1.;
        let press = cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| _ = this.leave_end(cx));
        let book = at(x, y).id("finished").child(book).when(rests, |book| book.cursor_pointer().on_click(press));
        Some(div().absolute().top_0().left_0().size_full().children(light).child(book).into_any_element())
    }

    /// Large covers take a moment to be made: when the end is near they are asked for.
    pub fn prepare_end(&self, window: &Window, cx: &mut App) {
        if self.end.on || self.kit.reader.read(cx).left().share < 0.985 {
            return;
        }
        let (Some(book), next) = (self.book, self.after_this(cx)) else { return };
        let (w, h) = Sky::of(room()).cover;
        let _ = art::cover(&self.kit, book, w, h, window, cx);
        if let Some((next, _)) = next {
            let _ = art::cover(&self.kit, next, NEXT.0, NEXT.1, window, cx);
            // It opens over the page, and is not made while it flies there.
            if let Some(Seat { place: [_, _, w, h], .. }) = self.seat() {
                let _ = art::cover(&self.kit, next, w, h, window, cx);
            }
        }
    }

    /// That it is finished, its name, its stars.
    fn end_words(&self, index: usize, book: &Book, c: &Night, cx: &App) -> Div {
        let sky = Sky::of(room());
        let width = sky.x - sky.r - 90. - MARGIN;
        let from = origin(book);
        let line = |n: usize, line: Div| {
            let seen = curve::out(part(self.end.way.at, 0.5 + 0.07 * n as f32, 0.8 + 0.07 * n as f32));
            line.relative().top(px(10. * (1. - seen))).opacity(seen)
        };
        let title = Face::Serif.fit(300., &book.short, width, &TITLE, cx).show(Face::Serif, 300.).text_color(c.title);
        at(MARGIN, 0.)
            .w(px(width))
            .h(px(WORDS + room().high() * 0.3))
            .flex()
            .flex_col()
            .justify_end()
            .child(line(0, say(700., 17., 22., t("ui.finished")).text_color(c.lamp)))
            .child(line(1, div().mt(px(10.)).ml(px(-2.)).child(title)))
            .children((!from.is_empty()).then(|| line(2, div().mt(px(16.)).child(say(600., 16., 22., from).text_color(c.soft).truncate()))))
            .child(line(2, div().mt(px(20.)).flex().child(rating(&self.kit, index, 30., c, cx))))
    }

    /// The large button leads to what comes next, the quiet ones to the beginning and to the library.
    fn end_buttons(&self, next: Option<(usize, bool)>, c: &Night, cx: &mut Context<Self>) -> Div {
        let (shelf, seen) = (self.kit.model.read(cx).shelf(), curve::both(part(self.end.way.at, 0.7, 0.95)));
        let quiet = |id: &'static str, words: SharedString| {
            let ground = c.quiet;
            div()
                .id(id)
                .h(px(44.))
                .px(px(16.))
                .rounded(px(22.))
                .flex()
                .items_center()
                .cursor_pointer()
                .hover(move |s| s.bg(ground.opacity(0.14)))
                .active(move |s| s.bg(ground.opacity(0.22)))
                .child(say(600., 16., 20., words).whitespace_nowrap())
        };
        let library = cx.listener(|this: &mut Self, _: &ClickEvent, window, cx| this.kit.clone().go(Screen::Library, window, cx));
        let again = quiet("again", t("ui.again")).on_click(cx.listener(|this, _, _, cx| {
            // From the first page; the way back to the last one stands on the horizon then.
            this.kit.reader.update(cx, |reader, cx| reader.follow(Place::default(), cx));
            this.wake(LONG, false, cx);
        }));
        let large = |words: SharedString, sign: &'static str| {
            let button = lamp_button("go", 52., c).px(px(28.)).gap(px(11.));
            button.child(say(800., 18., 22., words)).child(sign_on(24., sign, 21., 2.6))
        };
        let volume = next.filter(|(_, follows)| *follows).and_then(|(next, _)| Some((next, shelf.books.get(next)?)));
        let (first, second) = match volume {
            Some((index, book)) => {
                let comes = self.kit.cloud.read(cx).fetching(index);
                let part = super::part(book);
                let words = match (&part, book.here() || book.away == Some(Away::Folder)) {
                    (Some(part), true) => fill("reader.end.go", &[("part", part)]),
                    (None, true) => t("reader.end.go.next"),
                    (Some(part), false) => fill("reader.end.fetch", &[("part", part)]),
                    (None, false) => t("library.fetch.read"),
                };
                let coming = |share: f32| fill("library.comes.percent", &[("percent", &numbers::percent(share * 100.))]);
                // It keeps its width while its words change.
                let wide = |words: &str| (Face::Sans.width(800., words, cx) * 18.).ceil() + 88.;
                let width = if book.here() { wide(&words) } else { wide(&words).max(wide(&coming(1.))) };
                let button = match comes {
                    // It fills with the light of the lamp, and a press stops it.
                    Some(share) => {
                        let long = (width * share.clamp(0., 1.)).max(52.);
                        let filled = at(0., 0.).h_full().w(px(long)).rounded(px(26.)).bg(c.lamp.opacity(0.4));
                        large(coming(share), CROSS).relative().bg(c.well).text_color(c.text).hover(|s| s).child(filled)
                    }
                    None => large(words, if book.here() { ARROW } else { FETCH }),
                };
                let button = button.w(px(width));
                (button.on_click(cx.listener(move |this, _, window, cx| this.go_on(index, window, cx))), true)
            }
            None => (large(t("ui.to.library"), ARROW).on_click(library), false),
        };
        let quiet_library = second.then(|| {
            let library = cx.listener(|this: &mut Self, _: &ClickEvent, window, cx| this.kit.clone().go(Screen::Library, window, cx));
            quiet("shelf", t("ui.to.library")).on_click(library)
        });
        let first = div().flex().child(first);
        let rest = div().mt(px(10.)).ml(px(-16.)).flex().gap(px(6.)).child(again).children(quiet_library);
        at(MARGIN, WORDS + 24. + room().high() * 0.3).opacity(seen).child(first).child(rest)
    }

    /// The next volume, or another book that is being read, comes up on the outer orbit; its words stand under it.
    fn next_book(&self, index: usize, follows: bool, c: &Night, window: &Window, cx: &mut Context<Self>) -> Div {
        const WIDE: f32 = 252.;
        let shelf = self.kit.model.read(cx).shelf();
        let Some(book) = shelf.books.get(index) else { return div() };
        let (far, seen) = (weighty(part(self.end.way.at, 0.46, 0.96)), part(self.end.way.at, 0.46, 0.66));
        let seat = beside(index, far);
        let [x, y, w, h] = seat.place;
        let (group, lit) = ("next-book", c.title.opacity(0.75));
        let light = seat.light * if book.here() { 1. } else { 0.7 };
        let cover = picture(&self.kit, index, NEXT, (w, h), light, window, cx).rounded(px(4.)).shadow(vec![shadow(14., 34., 0.55)]).child(
            at(0., 0.).size_full().rounded(px(4.)).border(px(1.5)).border_color(lit).opacity(0.).group_hover(group, |s| s.opacity(1.)),
        );
        let head = match super::part(book) {
            Some(part) if follows => sentence(&part),
            _ => t(if follows { "reader.end.next" } else { "reader.end.also" }),
        };
        let small = |words: SharedString| say(600., 14., 18., words).text_color(c.quiet);
        let steps = [(22., 26., 2), (19., 23., 3), (17., 21., 4), (15., 18., 5)];
        let title = Face::Serif.fit(400., &book.short, WIDE - 8., &steps, cx).show(Face::Serif, 400.).text_center().text_color(c.text);
        let state = match self.kit.cloud.read(cx).fetching(index) {
            Some(share) => fill("library.comes.percent", &[("percent", &numbers::percent(share * 100.))]),
            None if book.state == State::Unread && book.minutes > 0 => {
                fill("reader.end.long", &[("time", &numbers::rough_span(book.minutes))])
            }
            None => sentence(&state_words(book)),
        };
        let words = div()
            .mt(px(14.))
            .w(px(WIDE))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .opacity(curve::both(part(self.end.way.at, 0.8, 1.)))
            .child(small(head))
            .child(title)
            .child(small(state));
        at(x + w / 2. - WIDE / 2., y).opacity(seen).child(
            div()
                .id("next")
                .group(group)
                .w(px(WIDE))
                .flex()
                .flex_col()
                .items_center()
                .cursor_pointer()
                .child(cover)
                .child(words)
                .on_click(cx.listener(move |this, _, window, cx| this.go_on(index, window, cx))),
        )
    }

    /// Hours, days and words on the ground, and beside them the way back to the last page.
    fn ground_words(&self, sums: Vec<(SharedString, SharedString)>, c: &Night, cx: &mut Context<Self>) -> Div {
        let seen = curve::both(part(self.end.way.at, 0.78, 1.));
        let sum = |(number, words): (SharedString, SharedString)| {
            div()
                .flex()
                .flex_none()
                .items_end()
                .gap(px(8.))
                .child(figure(32., 34., number).text_color(c.title))
                .child(say(600., 15., 20., words).mb(px(3.5)).whitespace_nowrap().text_color(c.quiet))
        };
        let y = room().bottom(835.);
        let back = pill("page", t("reader.end.back"), c).on_click(cx.listener(|this, _, _, cx| _ = this.leave_end(cx)));
        let more = self.kit.reader.read(cx).behind().map(|name| {
            let more = pill("behind", SharedString::default(), c).max_w(px(300.)).overflow_hidden();
            let words = say(600., 15., 18., fill("reader.end.more", &[("name", &name)])).min_w_0().truncate();
            more.child(words).child(glyph(AFTER, 16.)).on_click(cx.listener(|this, _, _, cx| this.go_behind(cx)))
        });
        let more = more.map(|more| at(room().w - MARGIN - 300., y).w(px(300.)).flex().justify_end().child(more));
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .opacity(seen)
            .child(at(0., y).w_full().flex().justify_center().gap(px(44.)).children(sums.into_iter().map(sum)))
            .child(at(MARGIN, y).child(back))
            .children(more)
    }

    /// The days with the book on the horizon, where its chapters were.
    fn days(&self, columns: &[Column], line: &Horizon, c: &Night, cx: &mut Context<Self>) -> Option<Div> {
        let n = columns.len();
        if n < FEW {
            return None;
        }
        let (at_end, count) = (self.end.way.at, n as f32);
        let step = (line.w / count).min(COLUMN);
        let (from, own) = ((line.w - step * count) / 2., (step - (step * 0.25).min(3.)).max(1.));
        let high = HIGH + room().high() * 0.3;
        let most = columns.iter().map(|day| day.seconds).fold(60., f64::max);
        // They come up one after the other, from the first to the last.
        let grown = |i: usize| curve::out(part(at_end, 0.5 + 0.32 * i as f32 / count, 0.68 + 0.32 * i as f32 / count));
        let tall = |i: usize| ((columns[i].seconds / most) as f32 * high).max(2.);
        let middle = |i: usize| from + step * (i as f32 + 0.5);
        let quads: Vec<_> = (0..n)
            .map(|i| {
                let (x, y) = line.at(middle(i), 0.);
                let (lit, last, read) = (self.end.day == Some(i), i + 1 == n, columns[i].seconds >= 60.);
                let (top, foot) = match () {
                    _ if !read => (c.well, c.well),
                    _ if lit => (c.title, c.title),
                    _ if last => (c.lamp, c.lamp.mix(c.core, 0.4)),
                    _ => (c.open, c.core),
                };
                let high = tall(i) * grown(i);
                (x - own / 2., y - high, own, high, down(top, foot))
            })
            .collect();
        let paint = move |bounds: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
            for (x, y, w, h, colour) in quads {
                window.paint_quad(gpui::fill(Bounds::new(bounds.origin + point(px(x), px(y)), size(px(w), px(h))), colour));
            }
        };
        let drawn = canvas(|_, _, _| (), paint).absolute().top_0().left_0().size_full();
        let today = clock::now().date;
        let day = |date: u32| numbers::day_month_year(date, today);
        let seen = curve::both(part(at_end, 0.8, 1.));
        let word = |s: f32, words: SharedString| {
            let (x, y) = line.at(s, 0.);
            at(x - 120., y + 9.).w(px(240.)).text_center().child(say(500., 14., 18., words).text_color(c.quiet)).opacity(seen)
        };
        let ends = [columns[0].from, columns[n - 1].to].map(day);
        let near = middle(n - 1) - middle(0) < 170.;
        let words = match near {
            true => vec![word(line.w / 2., fill("reader.end.from.to", &[("from", &ends[0]), ("to", &ends[1])]))],
            false => vec![word(middle(0), ends[0].clone()), word(middle(n - 1), ends[1].clone())],
        };
        let told = self.end.day.filter(|&day| day < n && at_end >= 1.).map(|i| {
            let column = columns[i];
            let date = if column.from == column.to { day(column.from) } else { numbers::range(column.from, column.to, today) };
            let time = if column.seconds > 0. { numbers::span_of_seconds(column.seconds) } else { t("ui.not.read") };
            let (x, y) = line.at(middle(i), 0.);
            let words = tag(c).child(say(600., 15., 20., format!("{date}, {time}")).whitespace_nowrap());
            at((x - 160.).clamp(24., room().w - 344.), y - tall(i) - 46.).w(px(320.)).flex().justify_center().child(words)
        });
        let view = cx.entity();
        let hand = scrub("days", move |s, _, cx| {
            let day =
                (s.phase != Phase::Leave).then(|| ((s.x - from) / step).floor()).filter(|i| *i >= 0. && *i < count).map(|i| i as usize);
            view.update(cx, |this, cx| {
                if this.end.day != day {
                    this.end.day = day;
                    cx.notify();
                }
            });
        });
        let top = line.at(line.w / 2., 0.).1 - high;
        let area = (at_end >= 1.).then(|| at(SIDE, top).w(px(line.w)).h(px(high + RISE)).child(hand.cursor(CursorStyle::Arrow)));
        Some(div().absolute().top_0().left_0().size_full().child(drawn).children(words).children(told).children(area))
    }
}

/// The disc that the ring is closed around, and the piece of the outer orbit on which the next book has come: from behind the bar down to it.
fn disc(sky: &Sky, has_next: bool, c: &Night) -> Drawing {
    let (ring, mut out) = (circle(sky.x, sky.y, sky.r), Drawing::new());
    if has_next {
        let from = ((sky.y - 44.) / sky.outer).clamp(-1., 1.).acos().to_degrees();
        let fade = linear_gradient(180., linear_color_stop(c.line.opacity(0.), 0.), linear_color_stop(c.line.opacity(0.45), 0.5));
        out.line(&arc(sky.x, sky.y, sky.outer, from, STANDS_AT), 1., fade);
    }
    out.fill(&ring, down(c.moon[0], c.moon[1])).line(&ring, 1., c.line.opacity(0.4));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Counters;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    const SKETCH: Room = Room { w: 1440., h: 900. };

    #[test]
    fn on_light_paper_the_sun_is_light() {
        for (book, sort) in (0..14).flat_map(|book| paper::Sort::ALL.map(|sort| (book, sort))) {
            let p = sort.paper(book);
            let [top, foot] = p.moon.map(|edge| palette::contrast(edge, p.sky[0]));
            // The ring and the lamp stand out from it, and by day it is never darker than a shade of the paper.
            assert!(palette::contrast(p.lamp, p.moon[1]) > 2.2, "{sort:?} of book {book}: the ring on {:?}", p.moon);
            assert!(p.day < 1. || top < 1.7 && foot < 1.3, "{sort:?} of book {book}: {top:.2} {foot:.2}");
        }
    }

    fn days(seconds: &[f64]) -> Vec<Day> {
        let day = |(i, &seconds): (usize, &f64)| Day { date: numbers::shift(20260328, i as i32), read: Counters { seconds, words: 10 } };
        seconds.iter().enumerate().map(day).collect()
    }

    /// The strip lies on the horizon first, then it is the ring of the library, and both ends meet at the top.
    #[test]
    fn the_strip_bends_into_the_ring() {
        for room in [SKETCH, Room { w: 1674., h: 900. }, Room { w: 1440., h: 1200. }] {
            let (line, sky) = (Horizon::new(room), Sky::of(room));
            let near = |a: (f32, f32), b: (f32, f32), far: f32| (a.0 - b.0).hypot(a.1 - b.1) < far;
            let (strip, ring) = (Bend::of(&line, &sky, 0.), Bend::of(&line, &sky, 1.));
            for step in 0..=20 {
                let share = step as f32 / 20.;
                assert!(near(strip.at(share), line.at(line.w * share, LIES / 2.), 1.5), "{share}: {:?}", strip.at(share));
                let (r, _) = polar(sky.x, sky.y, ring.at(share).0, ring.at(share).1);
                assert!((r - sky.r).abs() < 0.2, "{share}: {r}");
            }
            assert!(near(ring.at(0.), (sky.x, sky.y - sky.r), 0.3) && near(ring.at(1.), (sky.x, sky.y - sky.r), 0.3));
            // The lamp comes up on the right side, and nothing jumps or leaves the window on the way.
            assert!(ring.at(0.9).0 > sky.x);
            let mut last = strip;
            for step in 1..=60 {
                let bend = Bend::of(&line, &sky, step as f32 / 60.);
                for share in [0., 0.25, 0.5, 0.75, 1.] {
                    let ((x, y), before) = (bend.at(share), last.at(share));
                    assert!(
                        near((x, y), before, 48.) && (0. ..room.w).contains(&x) && (20. ..room.h).contains(&y),
                        "{step} {share}: {x} {y}"
                    );
                }
                last = bend;
            }
        }
    }

    #[test]
    fn a_book_closes_before_it_leaves() {
        let page = Seat { book: 0, place: [720., 80., 436., 654.], open: 1., light: 1., lying: None };
        let sky = hung(0);
        assert_eq!((between(page, sky, 0.), between(page, sky, 1.)), (Seat { light: 1., ..page }, sky));
        for step in 0..=20 {
            let seat = between(page, sky, step as f32 / 20.);
            assert!(seat.open < 0.35 || seat.place[2] > 400., "{seat:?}");
        }
    }

    #[test]
    fn hours_that_nobody_has_read_are_told_as_in_the_library() {
        let long = numbers::rough_span(1080);
        assert_eq!(fill("reader.end.long", &[("time", &long)]), fill("library.long.short", &[("span", &long)]));
    }

    #[test]
    fn only_days_that_are_known_are_shown() {
        // A look before it and one long after it are no reading.
        let shown = columns(&days(&[0., 600., 0., 1200., 30., 900., 0., 0., 20.]), 0.);
        assert_eq!((shown.len(), shown[0].from, shown[4].to, shown[1].seconds), (5, 20260329, 20260402, 0.));
        // Hours of the old program have no days: three known ones would look like all of it.
        assert!(
            columns(&days(&[600., 600., 600.]), 50_000.).is_empty()
                && columns(&days(&[]), 0.).is_empty()
                && columns(&days(&[20.]), 0.).is_empty()
        );
        assert_eq!(columns(&days(&[600., 600., 600.]), 100.).len(), 3);
        // Years of reading: some days share a column, and none is lost.
        let shown = columns(&days(&[60.; 900]), 0.);
        assert!(shown.len() <= COLUMNS && shown.iter().map(|column| column.seconds).sum::<f64>() == 54_000.);
        assert!(shown.windows(2).all(|pair| numbers::between(pair[0].to, pair[1].from) == 1));
    }

    #[test]
    fn what_is_not_known_is_not_said() {
        let chapters = crate::book::Chapter::list((0..43).map(|_| (Heading::default(), 6000, 1000)));
        // `spent`: minutes that were counted, and the words that were read in them.
        let said = |seconds: &[f64], undated: f64, (spent, counted): (u32, usize)| {
            let chapters = chapters.clone();
            let book =
                Book { words: 43_000, sections: chapters.clone(), chapters, state: State::Finished, spent, counted, ..Book::default() };
            let sums = sums(&days(seconds), undated, &book);
            sums.into_iter().map(|(number, _)| number.replace(['\u{a0}', '\u{202f}'], " ")).collect::<Vec<_>>()
        };
        let number = |text: &str| text.chars().filter(char::is_ascii_digit).collect::<String>();
        let known = said(&[3600., 0., 5400.], 0., (150, 43_000));
        assert_eq!((known.len(), number(&known[0]), known[1].as_str(), number(&known[2])), (3, "230".into(), "2", "43".into()));
        // Hours without days; a book of which nobody knows when it was read.
        let old = said(&[60.], 36_000., (601, 43_000));
        assert_eq!((old.len(), number(&old[0]), old[1].as_str()), (3, "101".into(), "43"));
        assert_eq!(said(&[], 0., (0, 0)).len(), 2);
        // A quarter of an hour in a book of three hours: it was read somewhere else.
        assert_eq!((said(&[900.], 0., (15, 3000)).len(), said(&[7200.], 0., (120, 30_000)).len()), (2, 3));
    }
}
