//! The hand at the shelf: a book rises under the mouse, comes out with a press, with the arrow keys or pulled by the mouse, and is
//! carried up into the sky.
use super::*;

/// A press on a spine: pulled upwards the book comes out with the hand, pushed down it goes back.
pub struct Hand {
    pub key: Key,
    pub from: Point<Pixels>,
    /// Where the shelf stood at the press.
    pub shelf: f32,
    pub means: Means,
}

/// What a hand wants that has pressed on a book.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Means {
    /// It has not moved far enough.
    Nothing,
    /// It pulls the shelf sideways.
    Shelf,
    /// It takes the book out, or puts the one that is out back.
    Out,
    Back,
}

impl Means {
    pub fn is_book(self) -> bool {
        matches!(self, Means::Out | Means::Back)
    }

    /// The hand is now this much higher than its press and this far beside it. `is_out`: the book is pulled out already; `fits`: the
    /// whole shelf is seen, and nobody has to pull it.
    fn after(self, up: f32, aside: f32, is_out: bool, fits: bool) -> Self {
        /// So far a hand goes before it is clear what it wants.
        const CLEAR: f32 = 10.;
        /// Upwards means the book, also when the way leads far aside: the sky is in the middle, and most books stand beside it.
        const UPWARDS: f32 = 0.35;
        /// A shelf that is on its way gives the book away after all when the hand is so far over its press.
        const AFTER_ALL: f32 = 40.;
        if self.is_book() || up.hypot(aside) < CLEAR {
            return self;
        }
        let upwards = up > UPWARDS * aside;
        match self {
            Means::Nothing if upwards => Means::Out,
            // A book that stands in the shelf cannot go down.
            Means::Nothing if is_out && -up > aside => Means::Back,
            Means::Shelf if upwards && (fits || up > AFTER_ALL) || fits && up > AFTER_ALL => Means::Out,
            _ => Means::Shelf,
        }
    }
}

/// So far the hand goes to pull a book out completely; after a third of it the book comes by itself. Still higher it leaves the shelf
/// and goes where the hand goes.
const REACH: f32 = 90.;
const OFF: f32 = 130.;
/// A hand that goes aside takes the book along when it is at least so high.
const HIGH: f32 = 40.;

/// How far a book under the mouse rises, how far one that is pulled out stands over the ground.
const LIFT: f32 = 12.;
pub const PULLED: f32 = 26.;

impl Library {
    /// Pulls a book out of the shelf, or puts the one that is out back.
    pub(super) fn pull(&mut self, key: Option<Key>, cx: &mut Context<Self>) {
        self.forget_wish(key.map(|key| key.0));
        self.pulled = key;
        self.arrange(Some(PULL), cx);
        if let Some(key) = key {
            self.reveal(key);
            self.tell_once(cx);
        }
    }

    /// Nobody can guess that a book can be carried into the sky: with the first one that is pulled out a word says it.
    pub(super) fn tell_once(&mut self, cx: &mut Context<Self>) {
        if self.kit.model.read(cx).recall::<bool>(TOLD).is_none() {
            self.kit.model.update(cx, |model, _| model.remember(TOLD, &true));
            self.carry.say(t("library.carry"), cx, |this| &mut this.carry);
        }
    }

    /// The hand moves with a book: it comes out or goes back as far as the hand goes, and higher up it leaves the shelf.
    pub(super) fn pull_by_hand(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(Hand { key, from, shelf, means }) = self.hand else { return };
        let (up, aside) = (design(from.y - to.y), design(to.x - from.x));
        let mouse = (design(to.x), design(to.y));
        if let Some(carried) = &mut self.carried {
            carried.at = mouse;
            return cx.notify();
        }
        let is_out = self.pulled == Some(key);
        let wants = means.after(up, aside.abs(), is_out, !self.row.scrolls);
        if !wants.is_book() {
            self.hand = Some(Hand { key, from, shelf, means: wants });
            return;
        }
        if !means.is_book() {
            // The shelf may have gone a little way with the hand: it glides back, and the book is what the hand has.
            self.scroll.release();
            self.scroll.to(shelf);
            self.hand = Some(Hand { key, from, shelf, means: wants });
            if wants == Means::Out && is_out {
                self.carry(key, mouse, aside);
            } else {
                self.forget_wish((wants == Means::Out).then_some(key.0));
                self.pulled = (wants == Means::Out).then_some(key);
                self.arrange(Some(PULL), cx);
            }
            return cx.notify();
        }
        self.row.hold(if wants == Means::Out { up } else { -up } / REACH);
        if wants == Means::Out && (up > OFF || up > HIGH && up.hypot(aside) > OFF) {
            self.carry(key, mouse, aside);
        }
        cx.notify();
    }

    /// The book leaves the shelf and goes where the hand goes. It stood still while the hand went aside: now it comes into the hand.
    fn carry(&mut self, key: Key, mouse: (f32, f32), aside: f32) {
        let Some(seat) = self.seat(key.0) else { return };
        let beside = (seat.x - mouse.0, seat.y - mouse.1);
        let mut grip = Ease::new(beside).time(Duration::from_millis(220));
        grip.to((beside.0 + aside, beside.1));
        self.carried = Some(Carried { key, at: mouse, grip, from: mouse.1 });
        self.wave.1.to(0.);
    }

    /// The hand lets a book go: it goes on, or back to where it was.
    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) {
        let Some(Hand { key, means, .. }) = self.hand.take().filter(|hand| hand.means.is_book()) else { return };
        let out = means == Means::Out;
        self.moved = true;
        if let Some(carried) = self.carried.as_ref() {
            let (seat, near) = self.in_hand(carried);
            self.light.set(self.seen);
            if near > 0.15 || seat.y < Horizon::of(room(), 0.).y(seat.x) - 60. {
                self.light_up(key.0, true, cx);
            } else {
                self.flights.push(Flight::back(key.0, key, seat));
            }
            self.carried = None;
            self.recolour(cx);
            return;
        }
        if self.row.held() < 0.33 {
            self.pulled = (!out).then_some(key);
            self.arrange(Some(PULL), cx);
        } else {
            self.row.let_go();
        }
        if let Some(key) = self.pulled {
            self.reveal(key);
        }
        cx.notify();
    }

    /// The second press of a double click on a book of the shelf: it means the one of the first press, and by now another one may stand under
    /// the mouse.
    pub(super) fn pressed_twice(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        /// As the double click of Windows.
        const DOUBLE: Duration = Duration::from_millis(500);
        let near = |from: Point<Pixels>| design(from.x - at.x).hypot(design(from.y - at.y)) < 6.;
        let Some((_, _, book)) = self.twice.take().filter(|(when, from, _)| since(*when) < DOUBLE && near(*from)) else { return false };
        let at = self.books.books.get(book).and_then(again);
        self.read(book, at, window, cx);
        true
    }

    /// The arrow keys pull out one book after the other.
    pub(super) fn walk(&mut self, by: isize, cx: &mut Context<Self>) {
        if self.grid.on {
            return self.walk_grid(by, false, cx);
        }
        let mut seen = HashMap::<usize, usize>::new();
        let nth = |&book: &usize| {
            let nth = seen.entry(book).or_default();
            *nth += 1;
            (book, *nth - 1)
        };
        let keys: Vec<Key> = self.shelf.row.iter().map(nth).collect();
        let (open, last) = (self.shelf.chosen(), keys.len().saturating_sub(1));
        let here = self.pulled.and_then(|pulled| keys.iter().position(|key| *key == pulled)).or_else(|| self.shelf.place());
        let mut at = here.map_or(0, |at| at.saturating_add_signed(by).min(last));
        // The place of the open book is passed over; at the end of the shelf nothing moves.
        if keys.get(at).is_some_and(|key| key.0 == open) {
            at = if by.unsigned_abs() == 1 { at.saturating_add_signed(by) } else { at.saturating_add_signed(-by.signum()) }.min(last);
        }
        if let Some(&key) = keys.get(at).filter(|key| key.0 != open) {
            self.pull(Some(key), cx);
        }
    }

    /// Up and down: a chapter on the orbit, or a row of the grid.
    pub(super) fn climb(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.grid.on { self.walk_grid(if down { 1 } else { -1 }, true, cx) } else { self.step_chapter(down, cx) }
    }

    pub(super) fn touch(&mut self, key: Key, on: bool, cx: &mut Context<Self>) {
        if on {
            if let Some(before) = self.under.replace(key).filter(|before| *before != key) {
                self.sink(before);
            }
            self.lifts.entry(key).or_insert_with(|| Ease::new(0.).time(Duration::from_millis(170))).to(1.);
        } else if self.has_menu(key.0) {
            self.menu_of = Some(Held::Spine(key));
        } else {
            self.sink(key);
            if self.under == Some(key) {
                self.under = None;
            }
        }
        cx.notify();
    }

    pub(super) fn sink(&mut self, key: Key) {
        if let Some(lift) = self.lifts.get_mut(&key) {
            lift.to(0.);
        }
    }

    pub(super) fn lift(&self, key: Key) -> f32 {
        self.lifts.get(&key).map_or(0., |lift| lift.at)
    }

    /// How high a book stands over the ground.
    pub(super) fn rise(&self, key: Key, out: f32) -> f32 {
        PULLED * out + LIFT * self.lift(key) * (1. - out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Leads a hand along a way of points, in small steps, and tells what it means at the end.
    fn led(way: &[(f32, f32)], is_out: bool, fits: bool) -> Means {
        let (mut means, mut from) = (Means::Nothing, (0., 0.));
        for &to in way {
            for i in 1..=50 {
                let (aside, up) = from.mix(to, i as f32 / 50.);
                means = means.after(up, aside.abs(), is_out, fits);
            }
            from = to;
        }
        means
    }

    #[test]
    fn a_book_goes_into_the_sky_from_everywhere() {
        for fits in [true, false] {
            for degrees in [0_f32, 15., 25., 35., 45., 60., -45., -60.] {
                let (aside, up) = degrees.to_radians().sin_cos();
                assert_eq!(led(&[(400. * aside, 400. * up)], false, fits), Means::Out, "{degrees} degrees, fits {fits}");
            }
            // The hand slips at first.
            for slip in [3., 5., 8., 20.] {
                assert_eq!(led(&[(slip, 0.), (slip, 400.)], false, fits), Means::Out, "a slip of {slip}, fits {fits}");
            }
            // Sideways it pulls the shelf, and a book in the shelf cannot go down.
            assert_eq!((led(&[(400., 20.)], false, fits), led(&[(5., -80.)], false, fits)), (Means::Shelf, Means::Shelf));
            assert_eq!((led(&[(4., -80.)], true, fits), led(&[(4., 5.)], true, fits)), (Means::Back, Means::Nothing));
        }
        // A long pull of a long shelf is not a book, however much the hand rises on its way; where all books are seen it is one.
        assert_eq!((led(&[(400., 60.)], false, false), led(&[(400., 60.)], false, true)), (Means::Shelf, Means::Out));
    }
}
