//! The course of one way: from what was seen last to what a screen shows at rest. It knows nothing of windows, screens and elements, only
//! where everything is at a moment.
use super::{
    Bend, Lying, Own, Seat, Seen, Shared, Sheet, VEIL,
    leaf::Leaf,
    no_ground,
    ways::{Opened, Way, between, hangs, part, soft},
};
use crate::{
    look::{Bow, Lamp, Skyline, library, reader},
    ui::{Ease, Mix, Moves, curve, room},
};
use std::{f32::consts::PI, time::Duration};

pub struct Course {
    /// What was seen when it began, as long as anything is on its way.
    pub from: Option<Seen>,
    pub own: Option<Shared>,
    /// This is the screen of the reader: it knows the chapters of the band.
    pub knows: bool,
    pub kind: Way,
    /// The whole way, a share of its time, and where on it all began; the book opens in a time of its own, and may have to wait for its text.
    way: Ease,
    begun: f32,
    pub open: Ease,
    pub waits: bool,
    /// How much was still seen of this screen when somebody came back to it.
    first: f32,
}

impl Default for Course {
    fn default() -> Self {
        Self {
            from: None,
            own: None,
            knows: false,
            kind: Way::Goes,
            way: Ease::new(1.),
            begun: 0.,
            open: Ease::new(0.),
            waits: false,
            first: 0.,
        }
    }
}

impl Course {
    pub fn new(knows: bool) -> Self {
        Self { knows, ..Self::default() }
    }

    /// `first`: how much is still seen of the screen that somebody comes back to.
    pub fn begin(&mut self, from: Option<Seen>, own: Shared, first: f32) {
        // Another book cannot become this one on the way: it goes with its screen.
        let flies = |from: &Seen| Some((from.seat?, own.seat?)).filter(|(from, to)| from.book == to.book);
        let both = from.as_ref().and_then(flies);
        self.kind = Way::of(both.as_ref().map(|both| &both.0), both.as_ref().map(|both| &both.1));
        let second = Duration::from_secs_f32;
        self.begun = both.as_ref().map_or(0., |(from, _)| self.kind.begins(from.open));
        self.way = Ease::new(if from.is_some() { self.begun } else { 1. }).curve(curve::even);
        self.way = self.way.clone().time(second(self.kind.seconds() * (1. - self.begun)));
        self.way.to(1.);
        let open = own.seat.map_or(0., |seat| seat.open);
        self.open = match both {
            // A book that is half open needs only a part of the time.
            Some((from, _)) => {
                let time = self.kind.turns() * (open - from.open).abs().max(0.05);
                Ease::new(from.open).time(second(time)).curve(curve::even)
            }
            None => Ease::new(open),
        };
        (self.own, self.from, self.first) = (Some(own), from, first);
    }

    /// Nothing goes on any more. What was half-way stays half-way.
    pub fn stop(&mut self) {
        (self.way, self.open) = (Ease::new(self.way.at), Ease::new(self.open.at));
    }

    pub fn is_moving(&self) -> bool {
        self.from.is_some()
    }

    /// Whether this is not only a book that waits for its text.
    pub fn is_going(&self) -> bool {
        self.way.moving()
    }

    /// Whether somebody has turned round and come back before this screen was gone.
    pub fn is_back(&self) -> bool {
        self.first > 0.02
    }

    fn still_opens(&self) -> bool {
        self.own.and_then(|own| own.seat).is_some_and(|seat| seat.open != self.open.at) && self.flies()
    }

    /// A book that shall open is there, or was half open already.
    fn is_near(&self) -> bool {
        let high = |seat: Option<Seat>| seat.map_or(0., |seat| seat.place[3]);
        self.open.at > 0. || high(self.seat()) >= Way::NEAR * high(self.own.and_then(|own| own.seat))
    }

    /// The cover of this screen is on its way, and did not start on another one's.
    pub fn flies(&self) -> bool {
        let (from, own) = (self.from.as_ref().and_then(|from| from.seat), self.own.and_then(|own| own.seat));
        from.zip(own).is_some_and(|(from, own)| from.book == own.book)
    }

    /// How far a part of the way is done: 0 where all began, 1 at the end.
    pub fn done(&self, part: impl Fn(Way, f32) -> f32) -> f32 {
        let first = part(self.kind, self.begun);
        if first >= 1. { 1. } else { (part(self.kind, self.way.at) - first) / (1. - first) }
    }

    /// Seconds since then.
    pub fn spent(&self) -> f32 {
        (self.way.at - self.begun) * self.kind.seconds()
    }

    /// How much the new screen covers the old one, as `app` does it.
    pub fn veiled(&self) -> f32 {
        curve::out(part(self.spent(), 0., VEIL))
    }

    /// How much is seen of what belongs to this screen alone.
    pub fn comes(&self) -> f32 {
        match self.from {
            None => 1.,
            Some(_) if self.is_back() => self.first.mix(1., soft(part(self.way.at, 0., 0.6))),
            Some(_) => self.done(Way::comes),
        }
    }

    /// The same of the bar of the window, which stands there all the time; only the reader hides it.
    pub fn bar_seen(&self) -> f32 {
        self.from.as_ref().map_or(1., |from| from.bar.mix(1., soft(part(self.spent(), 0., VEIL))))
    }

    /// The land in this frame.
    pub fn ground(&self) -> Bow {
        let own = self.own.map_or_else(no_ground, |own| own.ground);
        self.from.as_ref().map_or(own, |from| from.ground.mix(own, self.done(Way::ground)))
    }

    /// How much higher the land lies than it will in the end; below 0 it is lower.
    pub fn risen(&self) -> f32 {
        let own = self.own.map_or_else(no_ground, |own| own.ground);
        if self.is_moving() { own.top() - self.ground().top() } else { 0. }
    }

    /// One horizon: that of the last screen becomes that of this one. Where one has none, the other's goes under the window.
    pub fn skyline(&self, own: Option<Skyline>) -> Option<Skyline> {
        let Some(from) = &self.from else { return own };
        from.edge.or(own).map(|edge| edge.mix(own.unwrap_or(edge), self.done(Way::ground)))
    }

    /// The ring of the library is on its way to be the strip of the reader, or back; or it only stays over both screens, because the reader is at
    /// the end of the book, where the ring is closed. The chapters are known to the reader, and to the screen after it.
    pub fn bends(&self) -> bool {
        let (from, own) = (self.from.as_ref().and_then(|from| from.bend), self.own.and_then(|own| own.band));
        let known = self.knows || self.from.as_ref().is_some_and(|from| from.band.is_some());
        known && from.zip(own).is_some_and(|(from, own)| own == 0. || from != (own, own))
    }

    /// The form of the band in this frame.
    pub fn bend(&self) -> Bend {
        let own = self.own.and_then(|own| own.band).unwrap_or(1.);
        let rest = Bend { ring: library::ring(room()), wide: own, low: own, sunk: 0. };
        let Some(from) = &self.from else { return rest };
        let before = from.bend.unwrap_or((own, own));
        let share = from.lamp.and_then(|lamp| lamp.share).unwrap_or(0.);
        let ways = [0, 1].map(|i| self.done(|way, t| <[f32; 2]>::from(way.bends(t, hangs(share)))[i]));
        // A strip whose land comes from below the window comes with it.
        let under = if from.bend.is_some() { from.sunk } else { (from.ground.top() - reader::ground(room()).top()).max(0.) };
        let sunk = under.mix(0., self.done(Way::ground));
        Bend { wide: before.0.mix(own, ways[0]), low: before.1.mix(own, ways[1]), sunk, ..rest }
    }

    /// The lamp in this frame, and how much of it is seen.
    pub fn lamp(&self, own: &Own, bend: &Bend) -> Option<(Lamp, f32)> {
        let Some(from) = self.from.as_ref() else { return own.lamp.map(|own| (own, 1.)) };
        match (from.lamp, own.lamp) {
            (Some(from), Some(to)) => {
                let lamp = from.mix(to, self.done(Way::lamp));
                // On the band it has its place.
                let at = own.band.as_ref().filter(|_| self.bends()).map_or(lamp.at, |band| band.lamp(bend));
                Some((Lamp { at, ..lamp }, 1.))
            }
            // This screen has none: it goes out where it was.
            (Some(from), None) => Some((from, 1. - self.veiled())),
            (None, own) => own.map(|own| (own, self.comes())),
        }
    }

    /// The book as it opens or closes.
    pub fn opened(&self) -> Opened {
        Opened::at(self.open.at)
    }

    /// Whether the text comes to light under a cover that opens, and how much is seen of the left page. Without a cover it comes like
    /// everything else.
    pub fn uncovers(&self) -> Option<f32> {
        (self.kind == Way::Opens && self.is_moving()).then(|| self.opened().left)
    }

    /// The colours of the window go from those of the room one came from to those of this screen: 0 the room, 1 this screen. The room stays as
    /// it is while the book flies.
    pub fn dawns(&self) -> f32 {
        match self.kind {
            _ if !self.is_moving() => 1.,
            Way::Opens => soft(part(self.open.at, 0.66, 1.)),
            _ => self.comes(),
        }
    }

    /// What lies on the land of this screen comes up with it, when there was none before.
    pub fn rides(&self) -> f32 {
        let own = self.own.map_or_else(no_ground, |own| own.ground);
        let below = self.from.as_ref().is_some_and(|from| from.ground.top() > own.top() + 40.);
        if below { 1. } else { self.comes() }
    }

    /// The light of the cover comes to its new place with it: 0 while it flies, 1 at rest.
    pub fn landed(&self) -> f32 {
        if self.flies() { soft(part(self.way.at, 0.4, 1.)) } else { self.comes() }
    }

    /// The lamp catches when the cover arrives: its light swells and comes to rest, 0 to 1 and back.
    pub fn flare(&self) -> f32 {
        if self.flies() { (part(self.way.at, 0.5, 1.) * PI).sin() } else { 0. }
    }

    pub fn seat(&self) -> Option<Seat> {
        let own = self.own?.seat?;
        let from = self.from.as_ref().and_then(|from| from.seat).filter(|from| from.book == own.book);
        Some(from.map_or(own, |from| between(&from, &own, self.done(Way::flight), self.open.at)))
    }

    /// The paper of a book that opens or closes, in the window: from the right page under the cover it grows to the whole. `None` when it is
    /// the window itself, or nothing of it is seen.
    pub fn sheet(&self) -> Option<Sheet> {
        let seat = self.seat().filter(|_| self.is_moving() && matches!(self.kind, Way::Opens | Way::Closes))?;
        let (lying, opened) = (seat.lying?, self.opened());
        if self.open.at <= 0. {
            return None;
        }
        let [x, y, w, h] = seat.place.mix(lying.page, opened.page);
        // The inside of the cover is the left page: the paper reaches as far as it does.
        let left = Leaf::of(&seat, &opened).filter(|leaf| lying.two && !leaf.is_front()).map_or(x, |leaf| leaf.at(1.).0);
        let whole = [0., 0., room().w, room().h];
        let place = [left, y, x + w - left, h].mix(whole, opened.window);
        let Lying { paper, .. } = lying;
        Some(Sheet { place, paper, over: opened.window })
    }

    /// How much is seen of the cover and of the band. What was hardly seen yet when it was sent on gets its light on the way.
    pub fn clear(&self) -> (f32, f32) {
        let light = |own: bool, before: f32| if own { before.mix(1., self.veiled()) } else { self.comes() };
        self.from.as_ref().map_or((1., 1.), |from| (light(self.flies(), from.clear.0), light(self.bends(), from.clear.1)))
    }

    /// All of it as it is seen now, for the screen that comes next. `bar`: how much of the bar of the window.
    pub fn seen(&self, own: &Own, bar: f32) -> Option<Seen> {
        let (stand, bend) = (self.own?, self.bend());
        let under = (stand.ground.top() - reader::ground(room()).top()) * bend.low;
        Some(Seen {
            seat: self.seat(),
            strange: false,
            lamp: self.lamp(own, &bend).filter(|(_, seen)| *seen > 0.5).map(|(lamp, _)| lamp),
            night: own.night,
            ground: self.ground(),
            edge: self.skyline(own.edge),
            sunk: if self.is_moving() { bend.sunk } else { under },
            bend: stand.band.map(|_| (bend.wide, bend.low)),
            band: own.band.clone(),
            loose: self.bends(),
            clear: self.clear(),
            bar: bar.min(self.bar_seen()),
        })
    }
}

impl Moves for Course {
    fn step(&mut self) -> bool {
        let mut more = self.way.step();
        // It opens when it is near, and closes at once.
        if self.still_opens() && (self.kind != Way::Opens || self.is_near() && !self.waits) {
            self.open.to(self.own.and_then(|own| own.seat).map_or(0., |seat| seat.open));
        }
        more |= self.open.step();
        if !self.way.moving() && !self.still_opens() {
            self.from = None;
        }
        more
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{Band, Told, night, reader::horizon};
    use std::{prelude::v1::test, rc::Rc};

    fn band(share: f32) -> Band {
        let (line, rows) = (horizon::Horizon::new(room()), horizon::tests::rows(34));
        let chapter = rows.partition_point(|row| row.share <= share) - 1;
        let book = Rc::new(horizon::Book::new(rows, line.w, Default::default(), share, |n| if n == chapter { 1. } else { 0. }));
        Band { line, tones: vec![0; 34].into(), book, share, paper: crate::prefs::Paper::Night.paper(0) }
    }

    fn lamp(share: Option<f32>, at: (f32, f32), size: f32) -> Lamp {
        let told = share.map(|_| Told { beside: (0., 40.), size });
        Lamp { share, at, r: 7., air: [(16., 0.2), (26., 0.07)], told }
    }

    /// What the four screens say about themselves at rest.
    fn screens() -> [(Shared, Own); 4] {
        let (share, night) = (0.34, night(0));
        let (ring, band) = (library::ring(room()), band(share));
        let strip = Bend { ring, wide: 1., low: 1., sunk: 0. };
        let lying = Some(Lying { page: [720., 58., 600., 675.], two: true, paper: night.sky });
        let seat = |place: [f32; 4], open: f32| Some(Seat { book: 0, place, open, light: 1., lying: lying.filter(|_| open > 0.) });
        let edge = Some(Skyline::even(night.line));
        let own = |lamp: Lamp, edge: Option<Skyline>, band: Option<Band>| Own { lamp: Some(lamp), night, edge, band, over: None };
        let on_ring = crate::ui::pt(ring.0, ring.1, ring.2, share * 360.);
        [
            (
                Shared { seat: seat([668., 113., 212., 318.], 0.), ground: library::ground(room()), band: Some(0.) },
                own(lamp(Some(share), on_ring, 42.), edge, None),
            ),
            (
                Shared { seat: seat([720., 80., 436., 654.], 1.), ground: reader::ground(room()), band: Some(1.) },
                own(lamp(Some(share), band.lamp(&strip), 23.), edge, Some(band)),
            ),
            (
                Shared { seat: seat([56., 64., 204., 306.], 0.), ground: no_ground(), band: None },
                own(lamp(None, (584., 558.), 0.), None, None),
            ),
            (Shared { seat: None, ground: reader::ground(room()), band: None }, own(lamp(None, (78., 241.), 0.), edge, None)),
        ]
    }

    /// Everything that is seen, as numbers.
    fn numbers(seen: &Seen, sees_band: bool) -> Vec<f32> {
        let mut all = vec![seen.ground.top(), seen.ground.at(0.)];
        all.extend(seen.seat.iter().flat_map(|seat| seat.place.into_iter().chain([seat.open * 100.])));
        all.extend(seen.lamp.iter().flat_map(|lamp| [lamp.at.0, lamp.at.1, lamp.r]));
        if sees_band {
            all.extend(seen.lamp.and_then(|lamp| lamp.told).map(|told| told.size));
            all.extend(seen.bend.iter().flat_map(|bend| [bend.0 * 100., bend.1 * 100.]));
            all.push(seen.sunk);
        }
        all
    }

    fn near(a: &[f32], b: &[f32], far: f32) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < far)
    }

    /// The band that a screen draws: its own, or the one that the reader has left.
    fn with_band(course: &Course, own: &Own) -> Own {
        let band = own.band.clone().or_else(|| course.from.as_ref()?.band.clone().filter(|_| course.bends()));
        Own { lamp: own.lamp, night: own.night, edge: own.edge, band, over: None }
    }

    fn at_rest((stand, own): &(Shared, Own)) -> Seen {
        let course = Course { own: Some(*stand), open: Ease::new(stand.seat.map_or(0., |seat| seat.open)), ..Course::default() };
        course.seen(own, 1.).unwrap()
    }

    /// Every way begins with what was seen and ends with what the other screen shows at rest.
    #[test]
    fn all_ways_begin_and_end_in_their_places() {
        let screens = screens();
        for (i, j) in (0..16).map(|n| (n / 4, n % 4)).filter(|(i, j)| i != j) {
            let (from, (stand, own)) = (at_rest(&screens[i]), &screens[j]);
            let mut course = Course::new(j == 1);
            course.begin(Some(from.clone()), *stand, 0.);
            let along = i < 2 && j < 2;
            assert_eq!(course.bends(), along);
            let first = course.seen(&with_band(&course, own), 1.).unwrap();
            // A screen without a cover cannot send one along, and one that has none shows none.
            let both = |seen: &Seen| Seen { seat: seen.seat.filter(|_| course.flies()), ..seen.clone() };
            let (a, b) = (numbers(&both(&first), along), numbers(&both(&from), along));
            assert!(near(&a, &b, 0.02), "{i} to {j} begins at {a:?}, not {b:?}");
            (course.way, course.open) = (Ease::new(1.), Ease::new(stand.seat.map_or(0., |seat| seat.open)));
            let (last, rest) = (course.seen(&with_band(&course, own), 1.).unwrap(), at_rest(&screens[j]));
            let (a, b) = (numbers(&last, along), numbers(&rest, along));
            assert!(near(&a, &b, 0.02), "{i} to {j} ends at {a:?}, not {b:?}");
            assert_eq!((course.comes(), course.dawns(), course.veiled()), (1., 1., 1.));
        }
    }

    /// Escape in the middle of any way, and at once again: nothing jumps.
    #[test]
    fn a_way_turns_round_where_it_is() {
        let screens = screens();
        for (i, j, t) in
            [(0, 1), (1, 0), (0, 2), (2, 1), (1, 2), (0, 3), (3, 1)].into_iter().flat_map(|(i, j)| [0.1, 0.3, 0.5, 0.8].map(|t| (i, j, t)))
        {
            let mut course = Course::new(j == 1);
            course.begin(Some(at_rest(&screens[i])), screens[j].0, 0.);
            course.way = Ease::new(t);
            if course.flies() {
                let (a, b) = (screens[i].0.seat.unwrap().open, screens[j].0.seat.unwrap().open);
                course.open = Ease::new(a.mix(b, ((t - 0.3) * 2.).clamp(0., 1.)));
            }
            let half = course.seen(&with_band(&course, &screens[j].1), 1.).unwrap();
            let mut back = Course::new(i == 1);
            back.begin(Some(half.clone()), screens[i].0, 0.);
            let along = i < 2 && j < 2;
            let first = back.seen(&with_band(&back, &screens[i].1), 1.).unwrap();
            let both = |seen: &Seen| Seen { seat: seen.seat.filter(|_| back.flies()), ..seen.clone() };
            let (a, b) = (numbers(&both(&half), along), numbers(&both(&first), along));
            assert!(near(&a, &b, 0.02), "{i} to {j} at {t}: {a:?}, then {b:?}");
        }
    }

    /// In no frame anything goes farther than a hand's breadth: it moves and does not jump.
    #[test]
    fn nothing_jumps_on_the_way() {
        let screens = screens();
        for (i, j) in [(0, 1), (1, 0), (0, 2), (2, 0), (2, 1), (1, 2), (0, 3), (3, 0)] {
            let mut course = Course::new(j == 1);
            course.begin(Some(at_rest(&screens[i])), screens[j].0, 0.);
            let along = i < 2 && j < 2;
            let mut last: Option<Vec<f32>> = None;
            let frames = (course.kind.seconds() * 60.) as usize;
            for frame in 0..=frames {
                course.way = Ease::new((frame as f32 / frames as f32).max(course.begun));
                let now = numbers(&course.seen(&with_band(&course, &screens[j].1), 1.).unwrap(), along);
                if let Some(last) = last.filter(|last| last.len() == now.len()) {
                    assert!(near(&last, &now, 90.), "{i} to {j}, frame {frame}: {last:?} {now:?}");
                }
                last = Some(now);
            }
        }
    }

    /// From the end of a book the next one comes out of the same picture: also there its pages are seen only under a cover that opens.
    #[test]
    fn pages_come_to_light_under_the_cover() {
        let screens = screens();
        let end = Shared { ground: reader::ground(room()), ..screens[0].0 };
        let beside = Seat { book: 1, place: [900., 180., 124., 186.], ..end.seat.unwrap() };
        let next = Shared { seat: screens[1].0.seat.map(|seat| Seat { book: 1, ..seat }), ..screens[1].0 };
        let mut course = Course::new(true);
        // The closed ring stays with the book that it belongs to.
        let last = Seen { bend: None, ..at_rest(&(end, with_band(&course, &screens[0].1))) };
        course.begin(Some(Seen { seat: Some(beside), strange: true, ..last.clone() }), next, 0.);
        assert!(course.kind == Way::Opens && course.flies() && !course.bends());
        // The lamp starts where it was, and the chapters of the next book lie in their place all the way.
        let first = course.seen(&with_band(&course, &screens[1].1), 1.).unwrap();
        assert_eq!((first.lamp.unwrap().at, course.bend().is_strip(), course.bend().sunk), (last.lamp.unwrap().at, true, 0.));
        for t in [0., 0.2, 0.5, 1.] {
            course.way = Ease::new(t);
            assert!(course.uncovers() == Some(0.) && course.sheet().is_none(), "at {t}");
        }
        course.open = Ease::new(0.5);
        assert!(course.sheet().is_some_and(|sheet| sheet.place[2] < room().w));
    }

    /// The book waits closed at its place for its text, and nothing asks for frames meanwhile.
    #[test]
    fn a_book_waits_for_its_text() {
        let screens = screens();
        let mut course = Course { waits: true, ..Course::new(true) };
        course.begin(Some(at_rest(&screens[0])), screens[1].0, 0.);
        assert!(course.step() && !course.is_near());
        course.way = Ease::new(1.);
        assert!(!course.step() && course.is_moving() && course.open.at == 0.);
        assert_eq!(course.seat().unwrap().place, screens[1].0.seat.unwrap().place);
        course.waits = false;
        assert!(course.step() && course.open.at > 0. && course.is_moving());
        course.open = Ease::new(1.);
        assert!(!course.step() && !course.is_moving());
    }
}
