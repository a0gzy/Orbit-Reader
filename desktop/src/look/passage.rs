//! From one screen to another. There is one night, and what shines and moves in it is the same on every screen: the open book, the lamp,
//! the land with its horizon, the bar of the window. When one screen gives way to another these go the way themselves, from their place on
//! the one to their place on the other. Everything else goes first and comes last: two screens are never seen at once.
//!
//! | file | |
//! |---|---|
//! | `course` | where everything is at a moment of the way |
//! | `ways` | when what happens |
//! | `leaf` | the cover that opens |
//! | `band` | the ring of the library that becomes the chapters on the horizon of the reader |
//!
//! Every way can turn round, or lead to a third screen, anywhere: a screen leaves behind how all of it was seen last (`Seen`), and the next
//! one goes on from there.
//!
//! ```ignore
//! self.passage.follow(Shared { seat, ground, bend }, cx);        // in every `render`: where the shared things are on this screen
//! step(window, &mut [&mut self.passage, ...]);
//! let seen = self.passage.comes();                              // how much is seen of what belongs to this screen alone
//! if !self.passage.has(Along::Cover, cx) { .. }                 // the screen draws it itself
//! .children(self.passage.flying(own, window, cx))               // over everything
//! ```
mod band;
mod course;
mod leaf;
mod ways;

use super::*;
use crate::ui::{Mix, Moves};
pub use band::{Band, Bend, OVER};
use course::Course;
use leaf::{Leaf, Look};
use std::{cell::RefCell, ops::Deref};
use ways::{Way, part, soft};

/// The cover of a book somewhere in the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seat {
    pub book: usize,
    /// Left, top, width and height of the closed book.
    pub place: [f32; 4],
    /// How far the book is open, 0 to 1.
    pub open: f32,
    /// How much of its picture is seen: a light one is turned down.
    pub light: f32,
    /// How it lies when it is open; only the reader knows that.
    pub lying: Option<Lying>,
}

/// An open book: its right page, whether there is a left one, and its paper at the upper edge of the window and at its foot.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lying {
    pub page: [f32; 4],
    pub two: bool,
    pub paper: [Hsla; 2],
}

/// The lamp somewhere in the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lamp {
    /// The part of the open book that it stands for, 0 to 1; other lamps stand for something else.
    pub share: Option<f32>,
    pub at: (f32, f32),
    pub r: f32,
    /// The light on the air around it: two circles, each with its radius and its strength.
    pub air: [(f32, f32); 2],
    pub told: Option<Told>,
}

/// The number at the lamp, percent of the book: the middle of the words from there, their size.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Told {
    pub beside: (f32, f32),
    pub size: f32,
}

impl Mix for Lamp {
    fn mix(self, to: Self, share: f32) -> Self {
        let told = self.told.zip(to.told);
        let told = told.map(|(a, b)| Told { beside: a.beside.mix(b.beside, share), size: a.size.mix(b.size, share) });
        let of_book = self.share.zip(to.share).map(|(from, to)| from.mix(to, share)).or(to.share);
        let air = std::array::from_fn(|i| self.air[i].mix(to.air[i], share));
        // A number that only one of them has goes and comes with its screen.
        Self { share: of_book, at: self.at.mix(to.at, share), r: self.r.mix(to.r, share), air, told }
    }
}

/// What a screen says before it is drawn: where the shared things stand on it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shared {
    pub seat: Option<Seat>,
    /// The line where the land begins; one below the window where there is none.
    pub ground: Bow,
    /// The open book as a band: 0 for the ring of the library, 1 for the strip of the reader.
    pub band: Option<f32>,
}

/// What it says while it is drawn.
pub struct Own {
    pub lamp: Option<Lamp>,
    /// Its colours.
    pub night: Night,
    /// The horizon, where there is one.
    pub edge: Option<Skyline>,
    /// The chapters, where they are known, and what stands on them.
    pub band: Option<Band>,
    pub over: Option<AnyElement>,
}

/// The line of the horizon: it is brightest at a place, and falls off to both sides of the window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Skyline {
    pub x: f32,
    pub bright: Hsla,
    pub dark: Hsla,
}

impl Skyline {
    /// The same light from one side to the other.
    pub fn even(light: Hsla) -> Self {
        Self { x: room().w / 2., bright: light, dark: light }
    }

    pub fn draw(&self, land: &Bow, out: &mut Drawing) {
        let side = |from: Hsla, to: Hsla| linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.));
        let (from, to) = (-4., room().w + 4.);
        out.line(&land.piece(from, self.x), 1.3, side(self.dark, self.bright)).line(
            &land.piece(self.x, to),
            1.3,
            side(self.bright, self.dark),
        );
    }
}

impl Mix for Skyline {
    fn mix(self, to: Self, share: f32) -> Self {
        Self { x: self.x.mix(to.x, share), bright: self.bright.mix(to.bright, share), dark: self.dark.mix(to.dark, share) }
    }
}

/// The things that go from screen to screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Along {
    Cover,
    Lamp,
    /// The number beside the lamp.
    Told,
    /// The ring of the open book, or its chapters on the horizon.
    Band,
    /// The line of the horizon.
    Skyline,
}

/// All of it as it was seen last.
#[derive(Clone)]
pub struct Seen {
    seat: Option<Seat>,
    /// It is another book than the one that the lamp stands for.
    strange: bool,
    lamp: Option<Lamp>,
    night: Night,
    ground: Bow,
    edge: Option<Skyline>,
    /// How far the band was pulled to both sides, and how far it had come down; how far it was under its place.
    bend: Option<(f32, f32)>,
    sunk: f32,
    band: Option<Band>,
    /// The band was on its way: no screen has it in its picture.
    loose: bool,
    /// How much was seen of the cover and of the band. A screen that has just begun to come shows nothing of them yet.
    clear: (f32, f32),
    /// How much was seen of the bar of the window.
    bar: f32,
}

/// Over both screens, under every layer.
const STEADY: usize = 5;
/// Seconds that the lamp of the bar takes to another place.
const LAMP: f32 = 0.3;
/// Seconds after which nothing is seen any more of the old screen; `app` lays the sky of the new one over it.
pub const VEIL: f32 = 0.15;

thread_local! {
    static SEEN: RefCell<Option<Seen>> = const { RefCell::new(None) };
}

/// Somebody reads a book that stands elsewhere than the open one: it starts from there.
pub fn starts(from: Seat) {
    SEEN.with_borrow_mut(|seen| {
        if let Some(seen) = seen {
            seen.strange = seen.seat.is_none_or(|seat| seat.book != from.book);
            (seen.seat, seen.clear.0) = (Some(from), 1.);
        }
    });
}

/// The book whose cover goes along to the next screen.
pub fn taken() -> Option<usize> {
    SEEN.with_borrow(|seen| seen.as_ref()?.seat.map(|seat| seat.book))
}

/// Where the land lies on a screen that shows none: just below the window.
pub fn no_ground() -> Bow {
    let room = room();
    Bow::new(0., room.w, room.h + 50., 34.)
}

pub struct Passage {
    pub kit: Kit,
    /// This screen is the one before somebody's eyes.
    here: bool,
    /// It goes on with another book, as if somebody came to it once more.
    again: bool,
    /// The screen one came from.
    came: Option<Screen>,
    course: Course,
    /// Frames since anything is seen of what belongs to this screen alone.
    frames: usize,
    /// How much is seen of the bar of the window.
    bar: f32,
}

/// Where everything is at this moment.
impl Deref for Passage {
    type Target = Course;

    fn deref(&self) -> &Course {
        &self.course
    }
}

impl Passage {
    pub fn new(kit: &Kit) -> Self {
        let course = Course::new(kit.screen == Screen::Reader);
        Self { kit: kit.clone(), here: false, again: false, came: None, course, frames: 0, bar: 1. }
    }

    // ---- Coming and going -------------------------------------------------------------------------------------------

    /// Somebody is at another screen: this one is drawn while it goes, or to be ready.
    pub fn is_left(&self, cx: &App) -> bool {
        !self.kit.is_shown(cx)
    }

    /// Somebody comes to this screen with this very frame.
    pub fn is_new(&self, cx: &App) -> bool {
        self.kit.is_shown(cx) && (!self.here || self.again)
    }

    /// This screen goes on with another book, whose cover stands in its own picture: it flies from there and opens as for somebody who comes
    /// from another screen. The lamp goes along; the ring belongs to the last book and stays with it.
    pub fn goes_on(&mut self, from: Seat) {
        starts(from);
        SEEN.with_borrow_mut(|seen| seen.iter_mut().for_each(|seen| seen.bend = None));
        self.again = true;
    }

    /// The paper that this screen had with the last book, and how much is still seen of that picture.
    pub fn before(&self) -> Option<(reader::paper::Paper, f32)> {
        let from = self.from.as_ref().filter(|_| self.came.is_none())?;
        Some((from.band.as_ref()?.paper, 1. - self.veiled()))
    }

    /// Whether this screen is just being left: it is drawn once more, as it is in this moment, but without what goes on to the next one.
    /// For an observer of `Kit::app`.
    pub fn leaves(&mut self, cx: &App) -> bool {
        let leaves = self.here && !self.kit.is_shown(cx);
        if leaves {
            (self.here, self.again) = (false, false);
            self.course.stop();
        }
        leaves
    }

    /// Where the shared things stand on this screen: to be said in every `render`, before the `step`. When somebody comes they start from where
    /// they were seen last.
    pub fn follow(&mut self, own: Shared, cx: &App) {
        if !self.is_new(cx) {
            self.course.own = Some(own);
            return;
        }
        let (again, app) = (std::mem::take(&mut self.again), self.kit.app.read(cx));
        // With another book nobody comes from anywhere, and nothing of its picture was there yet.
        let (came, kept) = if again { (None, 0.) } else { (app.leaves(), self.comes() * app.returns()) };
        (self.here, self.came, self.frames) = (true, came, 0);
        let from = SEEN.with_borrow(Clone::clone).filter(|_| again || came.is_some());
        self.course.begin(from, own, kept);
    }

    /// The book stays closed until its text is there.
    pub fn wait(&mut self, waits: bool) {
        self.course.waits = waits;
    }

    // ---- What is seen in this frame ---------------------------------------------------------------------------------

    /// Whether a part of what belongs to this screen alone is drawn already. Letters, charts and spines are made anew when a screen comes; all
    /// of them in the same frame are a slow one in the middle of a movement. So the parts wake up one after the other, a frame apart, while
    /// they are hardly seen.
    pub fn wakes(&self, frame: usize) -> bool {
        self.comes() > 0. && (!self.is_moving() || self.is_back() || self.frames >= frame)
    }

    /// Whether a thing is not drawn by this screen itself: it is on its way, or went on to another screen.
    pub fn has(&self, thing: Along, cx: &App) -> bool {
        if !self.here {
            let (own, next) = (self.kit.screen, self.kit.app.read(cx).screen());
            let along = matches!((own, next), (Screen::Library, Screen::Reader) | (Screen::Reader, Screen::Library));
            return match thing {
                // One that was opened from the shelf goes alone: the book in the sky stays there.
                Along::Cover => self.own.and_then(|own| own.seat).is_none_or(|own| taken() == Some(own.book)),
                Along::Lamp | Along::Skyline => true,
                Along::Told | Along::Band => along,
            };
        }
        let Some(from) = &self.from else { return false };
        match thing {
            Along::Cover => self.flies(),
            Along::Lamp => from.lamp.is_some(),
            Along::Told => from.lamp.is_some_and(|lamp| lamp.told.is_some()) && self.own.is_some_and(|own| own.band.is_some()),
            Along::Band => self.bends(),
            Along::Skyline => true,
        }
    }

    /// The colours of the room one came from.
    pub fn room(&self) -> Option<Night> {
        self.from.as_ref().map(|from| from.night)
    }

    // ---- What goes the way ------------------------------------------------------------------------------------------

    /// Everything that is on its way, over both screens; and it is written down how all of it is seen now, for the screen that comes next.
    pub fn flying(&self, mut own: Own, window: &Window, cx: &mut App) -> Option<AnyElement> {
        if !self.here {
            return None;
        }
        let (stand, bend) = (self.own?, self.bend());
        let from = self.from.as_ref();
        // The chapters are those of this screen, or those that the reader left behind.
        own.band = own.band.or_else(|| {
            let mut band = from?.band.clone().filter(|_| self.bends())?;
            // White paper is no thing for a dark room: it takes the colours of the window at once.
            band.paper = band.paper.mix(reader::paper::Paper::like(own.night, stand.seat.map_or(0, |seat| seat.book)), self.veiled());
            Some(band)
        });
        // Another book may be read as far as another place: on its way the lamp goes through the book too.
        let share = from.and_then(|from| from.lamp?.share).zip(own.lamp.and_then(|lamp| lamp.share));
        if let (Some(band), Some((from, to)), true) = (&mut own.band, share, self.bends()) {
            band.share = from.mix(to, self.done(Way::lamp));
        }
        SEEN.set(self.course.seen(&own, self.bar));
        let (lamp, seat, clear) = (self.course.lamp(&own, &bend), self.seat(), self.clear());
        let shines = |from: &Seen| from.night.lamp.mix(own.night.lamp, self.veiled());
        let mut parts: Vec<AnyElement> = Vec::new();
        if let Some(line) = self.skyline(own.edge).filter(|_| from.is_some()) {
            let mut drawn = Drawing::new();
            line.draw(&self.ground(), &mut drawn);
            parts.push(Rc::new(drawn).show().into_any_element());
        }
        if let Some(from) = from {
            // The ring and its lamp have the colours of the library, wherever they are.
            let ring = own.band.as_ref().filter(|_| self.bends()).map(|band| {
                let line = from.night.line.mix(own.night.line, self.veiled());
                let band = band.show(bend, (shines(from), line.opacity(0.4)), None, 1.);
                div().absolute().size_full().opacity(clear.1).child(band).children(own.over).into_any_element()
            });
            // A ring in the air that leads nowhere any more goes out where it is, with its number.
            let loose = from.band.as_ref().zip(from.bend).filter(|_| from.loose && !self.bends() && self.veiled() < 1.);
            parts.extend(loose.map(|(band, (wide, low))| {
                let bend = Bend { wide, low, sunk: from.sunk, ..bend };
                let ring = (shines(from), from.night.line.opacity(0.4));
                let told = from.lamp.zip(lamp).map(|(told, (lamp, _))| number(&Lamp { at: lamp.at, ..told }, shines(from)));
                let all = div().absolute().size_full().opacity((1. - self.veiled()) * from.clear.1);
                all.child(band.show(bend, ring, None, 1.)).children(told.flatten()).into_any_element()
            }));
            // The cover flies before it. Its inside is a page, and lies under the horizon of the reader like all pages.
            let (before, after) = if self.opened().turned < 0.5 { (ring, None) } else { (None, ring) };
            parts.extend(before);
            // The lamp flies before the book that it stands for, and behind another one that comes up from the shelf.
            let mut lamp = lamp.filter(|_| from.lamp.is_some());
            if let Some((lamp, seen)) = lamp.take_if(|_| from.strange) {
                parts.push(light(&lamp, shines(from)).opacity(seen).into_any_element());
            }
            match seat.filter(|_| self.flies()) {
                Some(seat) => {
                    let cover = self.cover(&seat, from, window, cx);
                    parts.push(if clear.0 < 1. {
                        div().absolute().size_full().opacity(clear.0).child(cover).into_any_element()
                    } else {
                        cover
                    });
                }
                // The next screen has no place for it: it goes out where it is.
                None => {
                    let left = from.seat.filter(|seat| seat.open <= 0. && self.veiled() < 1.);
                    let light = (1. - self.veiled()) * from.clear.0;
                    parts.extend(left.map(|seat| {
                        let [x, y, w, h] = seat.place;
                        let body = picture(&self.kit, seat.book, (w, h), (w, h), seat.light, window, cx);
                        at(x, y).opacity(light).child(body).into_any_element()
                    }));
                }
            }
            parts.extend(after);
            if let Some((lamp, seen)) = lamp {
                parts.push(light(&lamp, shines(from)).opacity(seen).into_any_element());
            }
        }
        (!parts.is_empty())
            .then(|| deferred(div().absolute().size_full().top_0().left_0().children(parts)).with_priority(STEADY).into_any_element())
    }

    /// The cover on its way.
    fn cover(&self, seat: &Seat, from: &Seen, window: &Window, cx: &mut App) -> AnyElement {
        let ([x, y, w, h], opened) = (seat.place, self.opened());
        let to = self.own.and_then(|own| own.seat).unwrap_or(*seat);
        // The larger picture as soon as it is there. A seat may be narrower than a cover: a book that begins with its spine.
        let first = from.seat.map_or(h, |from| from.place[3]);
        let [small, large] = [first.min(to.place[3]), first.max(to.place[3])].map(|high| (high / 1.5, high));
        let big = art::cover(&self.kit, seat.book, large.0, large.1, window, cx);
        if self.open.at <= 0. {
            let made = if big.is_some() { large } else { small };
            let deep = shadow(24., 60., 0.65);
            return at(x, y)
                .child(picture(&self.kit, seat.book, made, (w, h), seat.light, window, cx).shadow(vec![deep]))
                .into_any_element();
        }
        let Some((leaf, lying)) = Leaf::of(seat, &opened).zip(seat.lying) else { return div().into_any_element() };
        let own = palette::own(seat.book);
        let day = day();
        let light = seat.light.mix(1. - (1. - seat.light) * 0.45, day);
        let look = Look {
            picture: big.or_else(|| art::cover(&self.kit, seat.book, small.0, small.1, window, cx)),
            light,
            ground: own.floor.mix(own.paper, day),
            line: own.text.opacity(0.2 * light).mix(own.room.opacity(0.16), day),
            paper: lying.paper,
        };
        // Where a left page is, the text comes on the inside of the cover when that lies there. A single page has nothing on its left.
        let gone = if lying.two { opened.left } else { soft(part(self.open.at, 0.46, 0.68)) };
        // The shadow of the closed book goes as it opens.
        let deep = (1. - opened.turned / 0.3).max(0.);
        let deep = (deep > 0.).then(|| at(x, y).w(px(w)).h(px(h)).shadow(vec![shadow(24., 60., 0.65 * deep)]));
        div().absolute().size_full().children(deep).child(leaf.show(look).opacity(1. - gone)).into_any_element()
    }

    /// The bar stands still while the screens under it change: until the new one is there it is drawn over both of them.
    pub fn steady(&self, bar: Div) -> AnyElement {
        if self.is_going() { deferred(bar).with_priority(STEADY).into_any_element() } else { bar.into_any_element() }
    }

    /// The reader hides the bar while somebody reads: how much of it is seen.
    pub fn bar(&mut self, seen: f32) {
        self.bar = seen;
    }

    /// Where the lamp of the bar is, when `of` tells the middle of every place.
    pub fn bar_lamp(&self, of: impl Fn(Screen) -> f32) -> f32 {
        let here = of(self.kit.screen);
        let from = self.came.filter(|_| self.is_moving());
        from.map_or(here, |came| of(came).mix(here, curve::out(part(self.spent(), 0., LAMP))))
    }

    /// Whether the last sign of the bar stands there also on the screen one came from: then it does not go and come.
    pub fn keeps_sign(&self) -> bool {
        self.came.is_some_and(|came| came != Screen::Reader)
    }
}

/// The lamp with its number.
fn light(lamp: &Lamp, colour: Hsla) -> Div {
    let mut drawn = Drawing::new();
    lamp.air.iter().filter(|(_, strong)| *strong > 0.004).for_each(|&(r, strong)| _ = drawn.dot(lamp.at, r, colour.opacity(strong)));
    drawn.dot(lamp.at, lamp.r, colour);
    div().absolute().size_full().top_0().left_0().child(Rc::new(drawn).show()).children(number(lamp, colour))
}

fn number(lamp: &Lamp, colour: Hsla) -> Option<Div> {
    let (told, share) = lamp.told.zip(lamp.share)?;
    // Letters of every size are drawn anew: half a pixel is fine enough.
    let size = (told.size * 2.).round() / 2.;
    let (x, y) = (lamp.at.0 + told.beside.0, lamp.at.1 + told.beside.1);
    let words = figure(size, size, numbers::percent(share * 100.)).text_color(colour);
    Some(at(x - 100., y - size / 2.).w(px(200.)).flex().justify_center().child(words))
}

/// The paper of an open book in the window: where it lies, its colours at the upper edge of the window and at its foot, and how far it is the
/// whole window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sheet {
    pub place: [f32; 4],
    paper: [Hsla; 2],
    over: f32,
}

impl Sheet {
    /// The place on whole pixels of the screen: letters anywhere else would be drawn anew.
    pub fn whole(&self, window: &Window) -> [f32; 4] {
        let [x, y, w, h] = self.place;
        let whole = |v: f32| design(window.pixel_snap(px(v)));
        let (left, top) = (whole(x), whole(y));
        [left, top, whole(x + w) - left, whole(y + h) - top]
    }

    /// The sky around it, in the two colours that it has at the upper edge of the window and at its foot.
    pub fn around(&self, sky: [Hsla; 2], window: &Window) -> [Div; 4] {
        let ([x, y, w, h], room) = (self.whole(window), room());
        let colour = |y: f32| sky[0].mix(sky[1], (y / room.h).clamp(0., 1.));
        // They reach under the edge of the paper by a pixel.
        let piece = |x: f32, y: f32, w: f32, h: f32| at(x, y).w(px(w.max(0.))).h(px(h.max(0.))).bg(down(colour(y), colour(y + h.max(0.))));
        let (right, foot) = (x + w - 1., y + h - 1.);
        [
            piece(0., 0., room.w, y + 1.),
            piece(0., y + 1., x + 1., foot - y - 1.),
            piece(right, y + 1., room.w - right, foot - y - 1.),
            piece(0., foot, room.w, room.h - foot),
        ]
    }

    /// The paper itself, with what lies on it. That has the whole window as its place, and is seen as far as the paper reaches.
    pub fn show(&self, content: Option<Div>, window: &Window) -> Div {
        let [x, y, w, h] = self.whole(window);
        let paper = |y: f32| self.paper[0].mix(self.paper[1], (y / room().h).clamp(0., 1.));
        let content = content.map(|content| at(-x, -y).w(px(room().w)).h(px(room().h)).child(content));
        let deep = 1. - self.over;
        let shadows = if deep > 0. { vec![shadow(12., 44., 0.5 * deep)] } else { Vec::new() };
        let inside = at(0., 0.).size_full().overflow_hidden().bg(down(paper(y), paper(y + h))).children(content);
        at(x, y).w(px(w)).h(px(h)).shadow(shadows).child(inside)
    }
}

impl Moves for Passage {
    fn step(&mut self) -> bool {
        self.frames += (self.is_moving() && self.comes() > 0.) as usize;
        // On a screen that was left nothing goes on.
        self.here && self.course.step()
    }
}
