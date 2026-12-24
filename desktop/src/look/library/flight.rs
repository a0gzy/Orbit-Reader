//! Books in the air. The one that was opened leaves the shelf, rises and turns its cover to the front; the one before it comes down
//! and stands among the others with its spine. They bow to different sides, and the one that rises passes before the other. A hand can
//! also carry a book up itself: the light changes on the way, and let go in the sky it stays there.
use super::*;
use std::f32::consts::FRAC_PI_2;

/// A book wherever it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seat {
    /// Its middle, in the window.
    pub x: f32,
    pub y: f32,
    pub h: f32,
    /// How much is seen of its spine and of its cover: a box that turns shows both.
    pub back: f32,
    pub front: f32,
    /// The flap of its jacket beside the cover: it folds away as soon as the book leaves the shelf.
    pub flap: f32,
    /// 1 in the half-dark of the shelf, 0 in the light: its spine; and how much of its cover is seen.
    pub dim: f32,
    pub light: f32,
}

/// A book in the hand, high over the shelf.
pub struct Carried {
    pub key: Key,
    /// The mouse, and the middle of the book from there: at first it comes into the hand.
    pub at: (f32, f32),
    pub grip: Ease<(f32, f32)>,
    /// The height where it left the shelf.
    pub from: f32,
}

pub struct Flight {
    pub book: usize,
    /// Its place on the shelf when it goes there; None for the one that becomes the light.
    pub to: Option<Key>,
    from: Seat,
    /// To which side its way bows.
    side: f32,
    pub way: Ease,
}

/// How far a way bows to its side.
const BOW: f32 = 250.;

fn soft(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// A box that turns: how much is seen of a side that was `a` wide and will be `b`. A side that stays only grows.
fn side(a: f32, b: f32, turned: f32) -> f32 {
    let (sin, cos) = (turned * FRAC_PI_2).sin_cos();
    if a > 0. && b > 0. { a.mix(b, turned) } else { a * cos + b * sin }
}

/// Straight from one seat to another, turning on the way: how all books go into the grid.
pub fn turned(from: Seat, to: Seat, share: f32) -> Seat {
    let turn = soft((share - 0.1) / 0.8);
    Seat {
        x: from.x.mix(to.x, share),
        y: from.y.mix(to.y, share),
        h: from.h.mix(to.h, share),
        back: side(from.back, to.back, turn),
        front: side(from.front, to.front, turn),
        flap: 0.,
        dim: from.dim.mix(to.dim, turn),
        light: from.light.mix(to.light, share),
    }
}

impl Seat {
    /// The cover alone, for the way to another screen; of a book that shows only its spine that spine.
    pub fn cover(self, book: usize) -> passage::Seat {
        let (left, wide) = if self.front > self.back { (self.back, self.front) } else { (0., self.back) };
        let place = [self.x - (self.back + self.front) / 2. + left, self.y - self.h / 2., wide, self.h];
        passage::Seat { book, place, open: 0., light: self.light, lying: None }
    }
}

impl Flight {
    pub fn new(book: usize, to: Option<Key>, from: Seat, side: f32) -> Self {
        let mut way = Ease::new(0.).time(TURN).curve(weighty);
        way.to(1.);
        Self { book, to, from, side, way }
    }

    /// It was in the hand and goes back to where it was pulled out.
    pub fn back(book: usize, to: Key, from: Seat) -> Self {
        let mut way = Ease::new(0.).time(PULL).curve(curve::out);
        way.to(1.);
        Self { book, to: Some(to), from, side: 0., way }
    }

    /// Where it is now on its way to a seat that may move itself.
    pub fn at(&self, goal: Seat) -> Seat {
        let (t, from, rises) = (self.way.at, self.from, self.to.is_none());
        // Whoever rises leaves the shelf upwards; whoever sinks comes into its place from above.
        let (low, high) = if rises { (from, goal) } else { (goal, from) };
        // From near by it goes nearly straight.
        let bow = self.side * BOW * ((low.y - high.y) / 300.).clamp(0., 1.);
        let bend = (low.x.mix(high.x, 0.12) + bow, high.y.mix(low.y, 0.2));
        let along = |a: f32, b: f32, c: f32| (1. - t) * (1. - t) * a + 2. * t * (1. - t) * b + t * t * c;
        // The cover comes to the front soon after the start, and goes away shortly before the end.
        let turned = if rises { soft(t / 0.7) } else { soft((t - 0.3) / 0.7) };
        Seat {
            x: along(from.x, bend.0, goal.x),
            y: along(from.y, bend.1, goal.y),
            h: from.h.mix(goal.h, t),
            back: side(from.back, goal.back, turned),
            front: side(from.front, goal.front, turned),
            flap: if rises { from.flap * (1. - t * 2.5).max(0.) } else { goal.flap * ((t - 0.4) / 0.6).max(0.) },
            dim: from.dim.mix(goal.dim, if rises { (t * 3.).min(1.) } else { soft((t - 0.5) * 2.) }),
            light: from.light.mix(goal.light, t),
        }
    }
}

impl Library {
    /// The seat of the open book.
    pub(super) fn in_the_sky(&self) -> Seat {
        let sky = Sky::of(room());
        let light = palette::veil(self.shelf.chosen(), true);
        Seat { x: sky.x, y: sky.y, h: sky.cover.1, back: 0., front: sky.cover.0, flap: 0., dim: 0., light }
    }

    /// Where a book of the shelf is in this moment.
    pub(super) fn on_shelf(&self, slot: &Slot) -> Seat {
        let (stand, spine) = (self.row.now(slot), &self.spines[slot.key.0]);
        let front = stand.front() * spine.cover();
        let left = MARGIN + stand.x - self.scroll.at();
        let y = floor() - spine.h / 2. - self.rise(slot.key, stand.out);
        let (lift, out) = (self.lift(slot.key), stand.out);
        let light = self.cover_seen(slot);
        Seat { x: left + (spine.w + front) / 2., y, h: spine.h, back: spine.w, front, flap: FLAP * out, dim: 1. - lift.max(out), light }
    }

    /// The seat of a book that the hand carries: the nearer it comes to the lamp, the more its cover turns to the front. And how near
    /// that is, 0 to 1.
    pub(super) fn in_hand(&self, carried: &Carried) -> (Seat, f32) {
        let (key, sky) = (carried.key, self.in_the_sky());
        let (x, y) = (carried.at.0 + carried.grip.at.0, carried.at.1 + carried.grip.at.1);
        let far = (x - sky.x).hypot(y - sky.y);
        let near = 1. - ((far - 60.) / 380.).clamp(0., 1.);
        let spine = &self.spines[key.0];
        let light = palette::veil(key.0, false);
        let out = Seat { x, y, h: spine.h, back: spine.w, front: spine.cover(), flap: 0., dim: 0., light };
        let seat = turned(out, Seat { x, y, light: palette::veil(key.0, true), ..sky }, near);
        (Seat { flap: FLAP * (1. - (carried.from - carried.at.1) / 50.).clamp(0., 1.), ..seat }, near)
    }

    /// Whether a book is on its way or in the hand: then it stands nowhere.
    pub(super) fn in_the_air(&self, book: usize) -> bool {
        self.flights.iter().any(|flight| flight.book == book) || self.carried.as_ref().is_some_and(|carried| carried.key.0 == book)
    }

    pub(super) fn flown(&self, flight: &Flight) -> Seat {
        let goal = match flight.to {
            None => Some(self.in_the_sky()),
            Some(key) => self.row.find(key).map(|slot| self.on_shelf(slot)),
        };
        goal.map_or(flight.from, |goal| flight.at(goal))
    }

    /// Where a book is now, wherever that may be. Far outside of the window it is nowhere.
    pub(super) fn seat(&self, book: usize) -> Option<Seat> {
        if let Some(flight) = self.flights.iter().find(|flight| flight.book == book) {
            return Some(self.flown(flight));
        }
        if let Some(carried) = self.carried.as_ref().filter(|carried| carried.key.0 == book) {
            return Some(self.in_hand(carried).0);
        }
        if self.shelf.chosen() == book {
            return Some(self.in_the_sky());
        }
        let slot = self.pulled.filter(|key| key.0 == book).and_then(|key| self.row.find(key));
        let slot = slot.or_else(|| self.row.slots.iter().find(|slot| slot.key.0 == book))?;
        Some(self.on_shelf(slot)).filter(|seat| (-100. ..room().w + 100.).contains(&seat.x))
    }

    /// The two books that change their places start from where they are.
    pub(super) fn take_off(&mut self, came: Option<Seat>, went: Option<Seat>, old: usize, new: usize) {
        self.flights.retain(|flight| flight.book != new && flight.book != old);
        let home = self.row.find((old, 0)).map(|slot| self.row.goal(slot).x + MARGIN - self.scroll.at());
        // The new one keeps to the side it comes from.
        let side = match (came, home) {
            (Some(came), Some(home)) if came.x < home => -1.,
            (Some(came), None) if came.x < room().w / 2. => -1.,
            _ => 1.,
        };
        if let Some(from) = went.filter(|_| home.is_some()) {
            self.flights.push(Flight::new(old, Some((old, 0)), from, -side));
        }
        self.flights.extend(came.map(|from| Flight::new(new, None, from, side)));
    }

    /// Spine and cover of a book side by side, as wide as they are seen now.
    pub(super) fn volume(&self, index: usize, seat: Seat, window: &Window, cx: &mut App) -> Div {
        let shelf = self.kit.model.read(cx).shelf();
        let empty = Book::default();
        let (book, own) = (shelf.books.get(index).unwrap_or(&empty), palette::own(index));
        let Some(spine) = self.spines.get(index).cloned() else { return div() };
        let Seat { h, back, front, flap, dim, light, .. } = seat;
        let sky = Sky::of(room());
        let big = art::cover(&self.kit, index, sky.cover.0, sky.cover.1, window, cx);
        let cover = big.or_else(|| art::cover(&self.kit, index, spine.cover(), spine.h, window, cx));
        let mut body = div().relative().w(px(back + front)).h(px(h));
        if back > 0.5 {
            let (tone, share) = (palette::tone(book), spine.strip / spine.h);
            let ghost = book.state == State::Cloud;
            let [top, foot] = if ghost { shelf::ghost_cloth(&own, tone, self.seen.land[0], 0.) } else { own.dim[tone] };
            let cloth = |colour: Hsla| own.lit[tone].mix(colour, dim);
            let cloth = linear_gradient(180., linear_color_stop(cloth(top), share), linear_color_stop(cloth(foot), 1.));
            let strip = art::strip(&self.kit, index, (spine.w, spine.strip, spine.cut), spine.falls, window, cx);
            let seen = shelf::lit().mix(if ghost { shelf::GHOST } else { shelf::dim() }, dim) * palette::veil(index, false);
            body = body
                .child(at(0., 0.).w(px(back)).h(px(h)).bg(cloth))
                .children(strip.map(|picture| over(picture, back, h * share).opacity(seen)));
            for (light, seen) in [(Light::Lit, 1. - dim), (if ghost { Light::Ghost } else { Light::Dim }, dim)] {
                let words = art::words(&self.kit, index, &spine, light, window, cx).filter(|_| seen > 0.);
                body = body.children(words.map(|picture| over(picture, back, h).opacity(seen)));
            }
        }
        if flap > 0.5 {
            let ground = linear_gradient(90., linear_color_stop(own.tag, 0.), linear_color_stop(own.tag.mix(own.act, 0.35), 1.));
            body = body.child(at(back + front, 0.).w(px(flap)).h(px(h)).bg(ground));
        }
        if front > 0.5 {
            let edge = at(0., 0.).size_full().border_1().border_color(own.text.opacity(0.2));
            body = body.child(
                at(back, 0.)
                    .w(px(front))
                    .h(px(h))
                    .bg(own.floor)
                    .children(cover.map(|picture| over(picture, front, h).opacity(light)))
                    .child(edge),
            );
        }
        body
    }

    /// Books on their way, over everything else.
    pub(super) fn flying(&self, window: &Window, cx: &mut App) -> Vec<Div> {
        // One that goes on to the reader is not here any more.
        let gone = passage::taken().filter(|_| self.passage.is_left(cx));
        let fly = |flight: &Flight| {
            let (seat, way) = (self.flown(flight), flight.way.at);
            let (deep, w) = ((5. * way * (1. - way)).min(1.) * 0.6, seat.back + seat.front);
            let body = self.volume(flight.book, seat, window, cx);
            at(seat.x - w / 2., seat.y - seat.h / 2.).child(body.shadow(vec![shadow(26., 60., deep)]))
        };
        let mut sorted: Vec<&Flight> = self.flights.iter().filter(|flight| gone != Some(flight.book)).collect();
        // The one that rises is nearer.
        sorted.sort_by_key(|flight| flight.to.is_none());
        let mut all: Vec<Div> = sorted.into_iter().map(fly).collect();
        all.extend(self.carried.as_ref().map(|carried| {
            let seat = self.in_hand(carried).0;
            let body = self.volume(carried.key.0, seat, window, cx);
            at(seat.x - (seat.back + seat.front) / 2., seat.y - seat.h / 2.).child(body.shadow(vec![shadow(26., 60., 0.6)]))
        }));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPINE: Seat = Seat { x: 300., y: 690., h: 240., back: 60., front: 0., flap: 0., dim: 1., light: 1. };
    const LAMP: Seat = Seat { x: 760., y: 266., h: 294., back: 0., front: 196., flap: 0., dim: 0., light: 1. };

    fn way(to: Option<Key>, from: Seat, goal: Seat, side: f32) -> Vec<Seat> {
        let mut flight = Flight::new(0, to, from, side);
        (0..=20)
            .map(|i| {
                flight.way.at = i as f32 / 20.;
                flight.at(goal)
            })
            .collect()
    }

    #[test]
    fn a_flight_begins_and_ends_in_its_seats() {
        for (to, from, goal) in [(None, SPINE, LAMP), (Some((1, 0)), LAMP, SPINE)] {
            let all = way(to, from, goal, 1.);
            for (seat, wanted) in [(all[0], from), (all[20], goal)] {
                let near = |a: f32, b: f32| (a - b).abs() < 0.01;
                assert!(near(seat.x, wanted.x) && near(seat.y, wanted.y) && near(seat.back, wanted.back) && near(seat.front, wanted.front));
            }
            // It is never thinner than its spine, and has its cover in front half-way up.
            assert!(all.iter().all(|seat| seat.back + seat.front >= 59.9));
        }
    }

    /// Neighbours on the shelf change places: one passes before the other, at a distance.
    #[test]
    fn two_books_go_around_each_other() {
        let beside = Seat { x: 364., ..SPINE };
        let (up, down) = (way(None, beside, LAMP, 1.), way(Some((1, 0)), LAMP, SPINE, -1.));
        let far = up.iter().zip(&down).map(|(a, b)| (a.x - b.x).hypot(a.y - b.y)).fold(f32::MAX, f32::min);
        assert!(far > 100., "{far}");
    }
}
