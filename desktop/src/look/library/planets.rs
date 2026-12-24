//! Covers on their orbits: the open book in the middle, its neighbours on the outer one. When another book is chosen all of
//! them travel at once: two that change places go around each other, new ones rise behind the horizon or come from above. A book
//! that comes from the shelf, and the one that goes back there, fly on their own: see `flight`.
use super::*;

/// A place of the sky: distance from the middle as a part of the outer radius, and the angle.
type Spot = (f32, f32);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Seat {
    Middle,
    /// On the outer orbit, counted from above.
    Slot(usize),
    /// Out of sight: above the window or under the horizon.
    Above,
    Below,
}

/// The angles under which a cover leaves the middle upwards and downwards, or comes to it: two that change places go around each
/// other.
const OVER: f32 = 20.;
const UNDER: f32 = 172.;

/// Whether the chosen book goes upwards when another one takes its place.
pub fn goes_up(line: &[usize], chosen: usize, next: usize, count: usize) -> bool {
    seats(line, next, count).iter().any(|&(book, seat)| book == chosen && spot(seat, count).1 < 90.)
}

/// So many neighbours are seen at the same time.
pub fn slots(room: Room) -> usize {
    if room.high() >= 220. { 3 } else { 2 }
}

fn spot(seat: Seat, count: usize) -> Spot {
    match seat {
        Seat::Middle => (0., 90.),
        Seat::Slot(i) if count == 2 => (1., [73., 111.][i.min(1)]),
        Seat::Slot(i) => (1., [56., 90., 124.][i.min(2)]),
        Seat::Above => (1., 24.),
        Seat::Below => (1., 156.),
    }
}

/// Where a neighbour stands when nothing moves.
pub fn rest(slot: usize, count: usize, sky: &Sky) -> (f32, f32) {
    let (far, deg) = spot(Seat::Slot(slot), count);
    pt(sky.x, sky.y, far * sky.outer, deg)
}

/// Whether a point of the sky lies on a cover.
pub fn is_on(shown: &Shown, sky: &Sky, (x, y): (f32, f32)) -> bool {
    let (w, h) = PLANET.mix(sky.cover, grown(shown.far));
    (x - shown.x).abs() < w / 2. && (y - shown.y).abs() < h / 2.
}

/// How much of its size in the middle a cover has at this distance: on the way it is small, so two of them pass each other.
pub fn grown(far: f32) -> f32 {
    (1. - far).max(0.).powf(1.75)
}

#[derive(Clone)]
struct Body {
    book: usize,
    from: Spot,
    /// The angle under which it leaves the middle or comes to it.
    to: Spot,
    seat: Seat,
    /// Out of sight at the start.
    new: bool,
    /// It went down to the shelf and appears among the neighbours when it has arrived there.
    late: bool,
}

/// Size of a neighbour.
pub const PLANET: (f32, f32) = (100., 150.);

pub struct Planets {
    bodies: Vec<Body>,
    /// The neighbours before the movement: their words go first.
    left: Vec<(usize, usize)>,
    way: Ease,
    count: usize,
    hold: Hold,
}

/// A movement to another book can be done by hand.
enum Hold {
    No,
    /// The hand moves the covers; they were there before.
    Held(Vec<Body>),
    /// It let go too early: everything goes back.
    Back(Vec<Body>),
}

/// A cover as it is drawn in this frame.
pub struct Shown {
    pub book: usize,
    pub x: f32,
    pub y: f32,
    /// 0 in the middle, 1 on the outer orbit.
    pub far: f32,
    pub light: f32,
    pub chosen: bool,
}

impl Moves for Planets {
    fn step(&mut self) -> bool {
        if matches!(self.hold, Hold::Held(_)) {
            return false;
        }
        let moving = self.way.step();
        if !self.way.moving() {
            if let Hold::Back(bodies) = std::mem::replace(&mut self.hold, Hold::No) {
                self.bodies = bodies;
                self.way.set(1.);
            }
            self.bodies.retain(|body| !matches!(body.seat, Seat::Above | Seat::Below));
        }
        moving
    }
}

/// Seats for a line of books: as many before the chosen one as after it, as far as there are any.
fn seats(line: &[usize], chosen: usize, count: usize) -> Vec<(usize, Seat)> {
    let at = line.iter().position(|&book| book == chosen).unwrap_or(0);
    let from = at.saturating_sub(count / 2).min(line.len().saturating_sub(count + 1));
    let shown = line.iter().enumerate().skip(from).take(count + 1);
    shown
        .map(|(i, &book)| {
            let slot = i - from;
            (book, if i == at { Seat::Middle } else { Seat::Slot(if i < at { slot } else { slot - 1 }) })
        })
        .collect()
}

impl Planets {
    pub fn new() -> Self {
        Self { bodies: Vec::new(), left: Vec::new(), way: Self::travel(1.), count: 2, hold: Hold::No }
    }

    /// The movement of all covers, resting at this share of its way.
    fn travel(at: f32) -> Ease {
        Ease::new(at).time(Duration::from_millis(300)).curve(curve::both)
    }

    fn at(&self, body: &Body) -> Spot {
        body.from.mix(body.to, self.way.at)
    }

    /// Another book is chosen, or other books stand beside it. `forward`: it stood after the last one. `flies`: the book in the
    /// middle came from the shelf and the one before it goes there.
    pub fn turn(&mut self, line: &[usize], chosen: usize, forward: bool, count: usize, flies: bool) {
        let seats = seats(line, chosen, count);
        let same =
            self.count == count && self.bodies.iter().filter(|b| !matches!(b.seat, Seat::Above | Seat::Below)).count() == seats.len();
        if same && seats.iter().all(|(book, seat)| self.bodies.iter().any(|body| (body.book, body.seat) == (*book, *seat))) {
            return;
        }
        let first = self.bodies.is_empty();
        if self.way.at > 0.3 {
            self.left = self.neighbours();
        }
        let place = |book: usize| line.iter().position(|&other| other == book);
        let window = seats.first().and_then(|(book, _)| place(*book));
        // Where the last chosen book goes tells the others how to pass it.
        let was = self.bodies.iter().find(|body| body.seat == Seat::Middle).map(|body| body.book);
        let leaves = |book: usize| match (place(book), window) {
            (Some(at), Some(from)) if at < from => Seat::Above,
            (Some(_), _) => Seat::Below,
            (None, _) if forward => Seat::Above,
            (None, _) => Seat::Below,
        };
        let seat_of = |book: usize| seats.iter().find(|seat| seat.0 == book).map_or_else(|| leaves(book), |seat| seat.1);
        let upwards = was.is_none_or(|book| spot(seat_of(book), count).1 < 90.);
        let mut bodies = Vec::new();
        for body in &self.bodies {
            let seat = seat_of(body.book);
            let (mut from, mut to) = (self.at(body), spot(seat, count));
            if seat == Seat::Middle {
                to.1 = if upwards { UNDER } else { OVER };
            } else if from.0 < 0.02 {
                from.1 = if to.1 < 90. { OVER } else { UNDER };
            }
            let late = flies && Some(body.book) == was;
            if late {
                if !matches!(seat, Seat::Slot(_)) {
                    continue;
                }
                from = to;
            }
            bodies.push(Body { book: body.book, from, to, seat, new: false, late });
        }
        for &(book, seat) in &seats {
            if bodies.iter().any(|body| body.book == book) {
                continue;
            }
            // Books that follow come from below, books before from above.
            let above = match (place(book), was.and_then(place)) {
                (Some(new), Some(old)) => new < old,
                _ => !forward,
            };
            let mut to = spot(seat, count);
            if seat == Seat::Middle {
                to.1 = if above { OVER } else { UNDER };
            }
            bodies.push(Body { book, from: spot(if above { Seat::Above } else { Seat::Below }, count), to, seat, new: true, late: false });
        }
        (self.bodies, self.count, self.hold) = (bodies, count, Hold::No);
        self.way = if flies { Ease::new(0.).time(TURN).curve(weighty) } else { Self::travel(self.way.at) };
        if first {
            self.way.set(1.);
        } else {
            self.way.set(0.);
            self.way.to(1.);
        }
    }

    /// The hand takes hold of the movement to another book by one of the covers: from now on `pull` says how far it is.
    pub fn take(&mut self, line: &[usize], chosen: usize, forward: bool, count: usize, by: usize) {
        if self.way.moving() {
            return;
        }
        let before = self.bodies.clone();
        self.turn(line, chosen, forward, count, false);
        if by == chosen
            && let Some(at) = self.bodies.iter().position(|body| body.book == by)
        {
            // A neighbour comes straight to the middle, as a hand pulls it; the book there gives way on the other side.
            let deg = self.bodies[at].from.1;
            self.bodies[at].to.1 = deg;
            let gives_way = |body: &&mut Body| body.from.0 < 0.02;
            if let Some(last) = self.bodies.iter_mut().find(gives_way) {
                last.from.1 = if deg > 90. { OVER } else { UNDER };
            }
        }
        self.hold = Hold::Held(before);
    }

    /// The book in the middle, or on its way there.
    pub fn coming(&self) -> Option<usize> {
        self.bodies.iter().find(|body| body.seat == Seat::Middle).map(|body| body.book)
    }

    pub fn is_held(&self) -> bool {
        matches!(self.hold, Hold::Held(_))
    }

    /// Whether the covers go back to where the hand took them from.
    pub fn is_back(&self) -> bool {
        matches!(self.hold, Hold::Back(_))
    }

    /// Moves everything so far that this cover is as near to the hand as its way allows. Far jumps along the way are not made:
    /// the hand slides the cover like on a rail.
    pub fn pull(&mut self, book: usize, (x, y): (f32, f32), sky: &Sky) {
        const STEP: f32 = 0.01;
        let Some(body) = self.bodies.iter().find(|body| body.book == book).filter(|_| self.is_held()) else { return };
        let far = |share: f32| {
            let (far, deg) = body.from.mix(body.to, share);
            let at = pt(sky.x, sky.y, far * sky.outer, deg);
            (at.0 - x).powi(2) + (at.1 - y).powi(2)
        };
        let near = (-30..=30).map(|i| (self.way.at + i as f32 * STEP).clamp(0., 1.));
        if let Some(share) = near.min_by(|a, b| far(*a).total_cmp(&far(*b))) {
            self.way.at = share;
        }
    }

    /// The hand lets go: the movement goes on to its end, or everything goes back.
    pub fn let_go(&mut self, on: bool) {
        let Hold::Held(before) = std::mem::replace(&mut self.hold, Hold::No) else { return };
        let rest = if on { 1. - self.way.at } else { self.way.at };
        self.way = Ease::new(self.way.at).time(Duration::from_millis(100 + (200. * rest) as u64));
        self.way.to(if on { 1. } else { 0. });
        if !on {
            self.hold = Hold::Back(before);
        }
    }

    /// Books and their slots on the outer orbit.
    fn neighbours(&self) -> Vec<(usize, usize)> {
        let slot = |body: &Body| if let Seat::Slot(slot) = body.seat { Some((body.book, slot)) } else { None };
        self.bodies.iter().filter_map(slot).collect()
    }

    /// Whose words stand beside the orbit: book, slot, light. The old ones go before the new ones come; who stays where it is
    /// keeps its light.
    pub fn told(&self) -> Vec<(usize, usize, f32)> {
        let new = self.neighbours();
        if !self.way.moving() {
            return new.into_iter().map(|(book, slot)| (book, slot, 1.)).collect();
        }
        let (going, coming) = (1. - self.way.at * 4., (self.way.at - 0.6) / 0.4);
        let old = self.left.iter().filter(|old| going > 0. && !new.contains(old)).map(|&(book, slot)| (book, slot, going));
        let new = new.iter().map(|new| (new.0, new.1, if self.left.contains(new) { 1. } else { coming })).filter(|new| new.2 > 0.);
        old.chain(new).collect()
    }

    /// How far the movement is, 0 to 1.
    pub fn share(&self) -> f32 {
        self.way.at
    }

    pub fn moving(&self) -> bool {
        self.way.moving()
    }

    /// From below to above: the chosen one is drawn last.
    pub fn shown(&self, sky: &Sky) -> Vec<Shown> {
        let mut shown: Vec<Shown> = self
            .bodies
            .iter()
            .map(|body| {
                let (far, deg) = self.at(body);
                let (x, y) = pt(sky.x, sky.y, far * sky.outer, deg);
                // Only what goes out above has to fade, or comes from there: the horizon hides the others.
                let light = match (body.seat, body.new && body.from.1 < 90.) {
                    _ if body.late => ((self.way.at - 0.7) / 0.3).max(0.),
                    (Seat::Above, _) => (1. - self.way.at * 1.6).max(0.),
                    (_, true) => (self.way.at * 1.6 - 0.6).max(0.),
                    _ => 1.,
                };
                Shown { book: body.book, x, y, far, light, chosen: body.seat == Seat::Middle }
            })
            .collect();
        shown.sort_by(|a, b| a.chosen.cmp(&b.chosen).then(b.far.total_cmp(&a.far)));
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_sit_around_the_chosen_book() {
        let line = [3, 5, 7, 9, 11];
        let of = |chosen| seats(&line, chosen, 2);
        assert_eq!(of(3), [(3, Seat::Middle), (5, Seat::Slot(0)), (7, Seat::Slot(1))]);
        assert_eq!(of(7), [(5, Seat::Slot(0)), (7, Seat::Middle), (9, Seat::Slot(1))]);
        assert_eq!(of(11), [(7, Seat::Slot(0)), (9, Seat::Slot(1)), (11, Seat::Middle)]);
        assert_eq!((seats(&[4], 4, 2), seats(&[], 4, 2)), (vec![(4, Seat::Middle)], vec![]));
        assert_eq!(seats(&[4, 6], 6, 3), [(4, Seat::Slot(0)), (6, Seat::Middle)]);
    }

    /// Two covers never lie on each other while they change places, whichever way they go.
    #[test]
    fn covers_go_around_each_other() {
        let sky = Sky::of(Room { w: 1440., h: 900. });
        let line: Vec<usize> = (0..11).collect();
        for (from, to) in [(0, 1), (1, 0), (4, 5), (5, 4), (9, 10), (10, 9)] {
            let mut planets = Planets::new();
            planets.turn(&line, from, true, 2, false);
            assert!(!planets.moving() && planets.bodies.len() == 3);
            planets.turn(&line, to, to > from, 2, false);
            for i in 0..=20 {
                planets.way.at = i as f32 / 20.;
                let shown = planets.shown(&sky);
                let of = |book| shown.iter().find(|shown| shown.book == book).unwrap();
                let (a, b) = (of(from), of(to));
                let size = |far: f32| PLANET.mix(sky.cover, grown(far));
                let ((aw, ah), (bw, bh)) = (size(a.far), size(b.far));
                let gap = ((a.x - b.x).abs() - (aw + bw) / 2.).max((a.y - b.y).abs() - (ah + bh) / 2.);
                assert!(gap > -6., "{from} to {to}, {i}: {gap}");
            }
        }
    }

    #[test]
    fn a_hand_pulls_a_cover_to_the_middle_and_back() {
        let (sky, line) = (Sky::of(Room { w: 1440., h: 900. }), [0, 1, 2, 3, 4, 5]);
        let mut planets = Planets::new();
        planets.turn(&line, 2, true, 2, false);
        let place = |planets: &Planets, book| planets.shown(&sky).into_iter().find(|shown| shown.book == book).map(|s| (s.x, s.y));
        let rest = place(&planets, 3).unwrap();
        planets.take(&line, 3, true, 2, 3);
        assert!(planets.is_held() && !planets.step() && place(&planets, 3) == Some(rest));
        // Along its way the cover follows the hand to the middle.
        for i in 1..=60 {
            let share = i as f32 / 60.;
            planets.pull(3, rest.mix((sky.x, sky.y), share), &sky);
        }
        let (x, y) = place(&planets, 3).unwrap();
        assert!((x - sky.x).abs() < 6. && (y - sky.y).abs() < 6., "{x} {y}");
        planets.pull(3, rest, &sky);
        planets.let_go(false);
        assert!(planets.is_back());
        planets.way.set(0.);
        planets.step();
        assert_eq!((place(&planets, 3), planets.moving(), planets.bodies.len()), (Some(rest), false, 3));
        // Let go half way it goes on to the other book, and the same wish again finds everything in its place.
        planets.take(&line, 3, true, 2, 3);
        planets.way.at = 0.5;
        planets.let_go(true);
        planets.turn(&line, 3, true, 2, false);
        assert!(planets.moving() && planets.way.at == 0.5);
    }

    /// Also at the ends of the line, where two books change their places on the same side.
    #[test]
    fn every_neighbour_stays_under_the_hand() {
        let sky = Sky::of(Room { w: 1440., h: 900. });
        for (line, chosen, pulled) in
            [(vec![0, 1, 2], 1, 2), (vec![0, 1, 2], 0, 1), (vec![0, 1, 2], 1, 0), (vec![0, 1], 0, 1), (vec![0, 1, 2, 3], 3, 1)]
        {
            let mut planets = Planets::new();
            planets.turn(&line, chosen, true, 2, false);
            let place = |planets: &Planets| planets.shown(&sky).into_iter().find(|shown| shown.book == pulled).map(|s| (s.x, s.y)).unwrap();
            let rest = place(&planets);
            planets.take(&line, pulled, pulled > chosen, 2, pulled);
            for i in 0..=40 {
                let hand = rest.mix((sky.x, sky.y), i as f32 / 40.);
                planets.pull(pulled, hand, &sky);
                let (x, y) = place(&planets);
                assert!((x - hand.0).hypot(y - hand.1) < 6., "{line:?} {chosen} to {pulled}, {i}: {hand:?} but {x} {y}");
            }
        }
        // The book in the middle leaves upwards for the next one, downwards for the one before.
        let line = [0, 1, 2, 3, 4];
        assert_eq!(
            (goes_up(&line, 2, 3, 2), goes_up(&line, 2, 1, 2), goes_up(&line, 0, 1, 2), goes_up(&line, 4, 3, 2)),
            (true, false, true, false)
        );
        assert_eq!((goes_up(&line[..3], 1, 2, 2), goes_up(&line[..3], 1, 0, 2)), (false, true));
    }

    #[test]
    fn whoever_is_turned_back_half_way_starts_from_there() {
        let (sky, line) = (Sky::of(Room { w: 1440., h: 900. }), [0, 1, 2, 3, 4, 5]);
        let mut planets = Planets::new();
        planets.turn(&line, 2, true, 2, false);
        planets.turn(&line, 3, true, 2, false);
        planets.way.at = 0.5;
        let half = planets.shown(&sky).iter().map(|shown| (shown.book, shown.x)).collect::<Vec<_>>();
        planets.turn(&line, 2, false, 2, false);
        for (book, x) in half {
            let now = planets.shown(&sky).into_iter().find(|shown| shown.book == book).unwrap();
            assert!((now.x - x).abs() < 0.5, "book {book} jumps from {x} to {}", now.x);
        }
        assert_eq!(planets.told().iter().map(|told| (told.0, told.1)).collect::<Vec<_>>(), [(2, 0), (4, 1)]);
        // The same wish again changes nothing.
        planets.way.at = 0.25;
        planets.turn(&line, 2, false, 2, false);
        assert_eq!(planets.way.at, 0.25);
    }
}
