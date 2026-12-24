//! The hand on the horizon: what it points at there, the lamp that it pulls, clicks, the wheel. How the chapters lie is in `horizon`, what
//! is seen of it all in `drawn`.
use super::{
    horizon::{Book, Horizon, LIES, Over, RISE, ROLL, SIDE},
    lens, *,
};

/// How far the mouse may be over the line and under it.
const OVER: f32 = 46.;
const BELOW: f32 = 12.;
/// How near the mouse has to be to the lamp to take it, and to a flag to mean it.
const GRIP: f32 = 9.;
const FLAG_NEAR: f32 = 7.;
/// A press that moved less than this is a click.
const STILL: f32 = 3.;
/// So far from the lamp the way back finds room beside its percent.
pub const BACK: f32 = 140.;
/// A flag that would stand behind the lamp stands so far beside it. Half of its foot.
const BESIDE: f32 = 14.;
const FOOT: f32 = 3.6;

/// Goes from one chapter over to another one.
pub struct Moved {
    was: usize,
    now: usize,
    share: Ease,
}

impl Moved {
    fn new(now: usize) -> Self {
        Self { was: now, now, share: Ease::new(1.).time(Duration::from_millis(320)).curve(curve::both) }
    }

    fn to(&mut self, now: usize) {
        if now != self.now {
            self.was = std::mem::replace(&mut self.now, now);
            self.share.set(0.);
            self.share.to(1.);
        }
    }

    fn set(&mut self, now: usize) {
        (self.was, self.now) = (now, now);
        self.share.set(1.);
    }

    /// How much a chapter stands up, 0 to 1.
    pub fn weight(&self, chapter: usize) -> f32 {
        let new = if chapter == self.now { self.share.at } else { 0. };
        new + if chapter == self.was { 1. - self.share.at } else { 0. }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Chapter(usize),
    Mark(usize),
    /// The lamp, the ring at the place before a jump, the light where another device is.
    Here,
    Back,
    There,
    /// Exactly the place under the hand.
    Place,
}

/// What the mouse points at: where it is seen along the book, and its part of the book.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Aim {
    pub what: What,
    pub s: f32,
    pub share: f32,
}

/// The mouse at the horizon: its way along it, and how high it is over the line.
#[derive(Clone, Copy)]
struct Mouse {
    s: f32,
    up: f32,
}

/// What became of the last press.
#[derive(Clone, Copy, PartialEq)]
enum Press {
    /// Not moved yet: a click on that thing.
    Click { from: f32, on: Aim },
    /// The lamp goes with the hand.
    Pulls,
    /// Escape was pressed: nothing more until the release.
    Dropped,
}

pub struct Flag {
    pub place: Place,
    pub share: f32,
    pub grown: Ease,
    /// How far it makes way for the lamp; nothing until somebody has looked where that is.
    aside: Option<Glide>,
}

impl Flag {
    /// Where its foot stands, and how high.
    pub fn stand(&self, book: &Book) -> (f32, f32) {
        let (s, aside) = (book.s(self.share), self.aside.as_ref().map_or(0., |aside| aside.at));
        (s + aside, if aside == 0. { book.highs[book.spot(self.share).0] } else { book.high_at(s + aside, FOOT) })
    }
}

pub struct Arc {
    /// Part of the book where the lamp stands: it runs to the new place after a jump.
    pub lamp: Ease,
    /// The part of the book that stays in its place while the glass goes over it: that of the lamp, also while the hand has the lamp. And
    /// where that was seen last.
    pin: Ease,
    pinned: f32,
    pub now: Moved,
    /// Middle of the glass; 1 with the mouse over the chapters.
    glass: f32,
    pub power: Ease,
    mouse: Option<Mouse>,
    press: Option<Press>,
    /// Where it was let go: what the label says is on the page now, it comes back when the mouse goes on.
    landed: Option<f32>,
    /// The lamp flies to the hand that takes it.
    fly: Ease,
    pub label: Ease,
    /// Middle of the label, and what it said last: it stays while it fades.
    pub tag: Glide,
    pub said: Option<Aim>,
    pub marks: Rc<[Mark]>,
    pub flags: Vec<Flag>,
    wheel: Wheel,
}

impl Arc {
    pub fn new(share: f32, chapter: usize) -> Self {
        Self {
            lamp: Ease::new(share),
            pin: Ease::new(share),
            pinned: 0.,
            now: Moved::new(chapter),
            glass: 0.,
            power: Ease::new(0.).time(Duration::from_millis(200)),
            mouse: None,
            press: None,
            landed: None,
            fly: Ease::new(0.).time(Duration::from_millis(130)),
            label: Ease::new(0.).time(Duration::from_millis(140)),
            tag: Glide::new(0., 24.),
            said: None,
            marks: Rc::new([]),
            flags: Vec::new(),
            wheel: Wheel::default(),
        }
    }

    /// The chapters as they stand now.
    fn book(&self, rows: Rc<[Row]>, w: f32) -> Book {
        let over = Over { mouse: self.mouse.map_or(self.glass, |mouse| mouse.s), glass: self.glass, power: self.power.at };
        Book::new(rows, w, over, self.pin.at, |chapter| self.now.weight(chapter))
    }

    /// The flags that would stand behind the lamp, or behind the ring at the place before a jump, make way for them.
    fn make_way(&mut self, book: &Book, ring: Option<f32>) {
        let lamp = book.s(self.lamp.target());
        for flag in &mut self.flags {
            let (s, own) = (book.s(flag.share), book.piece(book.spot(flag.share).0));
            let past = ring.map_or(s, |ring| beside(s, book.s(ring), own));
            let to = beside(past, lamp, own) - s;
            flag.aside.get_or_insert_with(|| Glide::new(to, 16.)).to(to);
        }
    }

    pub fn is_held(&self) -> bool {
        self.press == Some(Press::Pulls) && self.mouse.is_some()
    }

    pub fn moving(&mut self) -> Vec<&mut dyn Moves> {
        let mut all: Vec<&mut dyn Moves> =
            vec![&mut self.lamp, &mut self.pin, &mut self.now.share, &mut self.power, &mut self.fly, &mut self.label, &mut self.tag];
        for flag in &mut self.flags {
            all.push(&mut flag.grown);
            all.extend(flag.aside.as_mut().map(|aside| aside as &mut dyn Moves));
        }
        all
    }

    /// The reader is there now. `fresh` for another book: nothing runs through it from the place in the old one.
    pub fn follow(&mut self, share: f32, chapter: usize, fresh: bool) {
        if fresh {
            self.lamp.set(share);
            self.pin.set(share);
            self.now.set(chapter);
        }
        self.run(share);
        self.now.to(chapter);
    }

    /// The lamp goes from where it is to this part of the book: with the page to the next one, a little longer through the whole book.
    fn run(&mut self, share: f32) {
        if self.lamp.target() != share {
            let far = (share - self.lamp.at).abs();
            let time = Duration::from_millis((250. + 330. * far.min(0.5).sqrt()) as u64);
            for ease in [&mut self.lamp, &mut self.pin] {
                *ease = Ease::new(ease.at).time(time).curve(curve::both);
                ease.to(share);
            }
        }
    }

    /// Somebody comes to the book: the lamp is where he left it. It comes along from the other screen, with its number.
    pub fn stand(&mut self) {
        for ease in [&mut self.lamp, &mut self.pin] {
            ease.set(ease.target());
        }
    }

    /// The bookmarks of the book: a new one comes down onto its chapter, a removed one goes up.
    fn follow_marks(&mut self, marks: Rc<[Mark]>, fresh: bool) {
        self.flags.retain(|flag| flag.grown.target() > 0. || flag.grown.moving());
        if Rc::ptr_eq(&marks, &self.marks) && !fresh {
            return;
        }
        if fresh {
            self.flags.clear();
        }
        for flag in &mut self.flags {
            if !marks.iter().any(|mark| mark.place == flag.place) {
                flag.grown.to(0.);
            }
        }
        for mark in marks.iter() {
            match self.flags.iter_mut().find(|flag| flag.place == mark.place) {
                Some(flag) => flag.grown.to(1.),
                None => {
                    let mut grown = Ease::new(if fresh { 1. } else { 0. }).time(Duration::from_millis(260));
                    grown.to(1.);
                    self.flags.push(Flag { place: mark.place, share: mark.share, grown, aside: None });
                }
            }
        }
        self.marks = marks;
    }

    pub fn leave(&mut self) {
        (self.mouse, self.landed) = (None, None);
        self.power.to(0.);
        self.label.to(0.);
    }

    /// The bookmark whose flag is meant.
    pub fn meant(&self, scene: &Scene) -> Option<&Mark> {
        scene.aim.and_then(|aim| if let What::Mark(n) = aim.what { self.marks.get(n) } else { None })
    }

    /// Some flag is on its way beside the lamp, or back.
    pub fn is_making_way(&self) -> bool {
        self.flags.iter().any(|flag| flag.aside.as_ref().is_some_and(Glide::moving))
    }

    /// What the mouse means: a flag, the lamp, the ring, another device, a chapter, or while the hand pulls just a place.
    fn aim(&self, book: &Book, back: Option<f32>, there: Option<f32>) -> Option<Aim> {
        let mouse = self.mouse?;
        let s = mouse.s.clamp(0., book.end() - 0.01);
        let chapter = lens::chapter_at(&book.edges, s);
        if !self.is_held() {
            let near = |at: f32, far: f32, over: f32| (mouse.up > over && (at - s).abs() <= far).then_some(at);
            // Flags and the ring rise with their chapters when the mouse comes: they are still meant where they were seen before.
            let stands = |mark: &Mark| {
                let flag = self.flags.iter().find(|flag| flag.place == mark.place);
                flag.map_or_else(|| book.s(mark.share), |flag| flag.stand(book).0)
            };
            let flag = |(n, mark): (usize, &Mark)| Some((n, near(stands(mark), FLAG_NEAR, LIES + 1.)?, mark.share));
            let flags = self.marks.iter().enumerate().filter_map(flag);
            let flag = flags.min_by(|a, b| (a.1 - s).abs().total_cmp(&(b.1 - s).abs()));
            // The lamp stands before the flags.
            let lamp = self.lamp.target();
            if let Some(at) = near(book.s(lamp), GRIP, book.high_at(book.s(lamp), ROLL) - 4.) {
                return Some(Aim { what: What::Here, s: at, share: lamp });
            } else if let Some((n, s, share)) = flag {
                return Some(Aim { what: What::Mark(n), s, share });
            } else if let Some((share, s)) = back.and_then(|share| Some((share, near(book.s(share), GRIP, LIES + 1.)?))) {
                return Some(Aim { what: What::Back, s, share });
            } else if let Some((share, s)) = there.and_then(|share| Some((share, near(book.s(share), GRIP, LIES + 1.)?))) {
                return Some(Aim { what: What::There, s, share });
            } else if !book.is_broad(chapter) {
                let middle = (book.edges[chapter] + book.edges[chapter + 1] - book.gap) / 2.;
                return Some(Aim { what: What::Chapter(chapter), s: middle, share: book.rows[chapter].share });
            }
        }
        Some(Aim { what: What::Place, s, share: book.share(chapter, lens::within(&book.edges, s)) })
    }
}

/// The horizon as it is drawn in one frame, and the words around it.
pub struct Scene {
    pub line: Horizon,
    /// How far under its place it lies now; on the way from the library it is still a part of the ring there.
    pub bend: Bend,
    pub book: Rc<Book>,
    pub aim: Option<Aim>,
    /// The lamp: its part of the book, where that is seen, how high it stands.
    pub share: f32,
    pub s: f32,
    pub high: f32,
    /// The middle of the way back, near its ring but beside the percent.
    pub back: Option<f32>,
}

impl Scene {
    /// The place in the window of a place along the book, so high over the line.
    pub fn at(&self, s: f32, high: f32) -> (f32, f32) {
        let share = || {
            let chapter = lens::chapter_at(&self.book.edges, s.clamp(0., self.book.end() - 0.01));
            self.book.share(chapter, lens::within(&self.book.edges, s))
        };
        self.bend.at(&self.line, (s, high), (if self.bend.is_strip() { 0. } else { share() }, 0.))
    }
}

impl Reading {
    /// Another book, or other bookmarks: the arc is told before it is drawn.
    pub fn follow_marks(&mut self, fresh: bool, cx: &App) {
        let marks = self.kit.reader.read(cx).marks();
        let known = &self.arc.marks;
        if !fresh && !Rc::ptr_eq(&marks, known) {
            self.struck.0 = marks.iter().map(|mark| mark.place).find(|place| known.iter().all(|mark| mark.place != *place));
            self.struck.1.set(1.);
            self.struck.1.to(0.);
        }
        self.arc.follow_marks(marks, fresh);
    }

    /// Everything about the horizon in this frame; nothing for a book without chapters.
    pub fn scene(&mut self, cx: &App) -> Option<Scene> {
        let reader = self.kit.reader.read(cx);
        let (rows, back) = (reader.sections(), reader.back().map(|back| back.share));
        if rows.is_empty() {
            return None;
        }
        let line = Horizon::new(room());
        let bend = self.passage.bend();
        let bend = Bend { sunk: bend.sunk + self.calm.arc_down, ..bend };
        let book = Rc::new(self.arc.book(rows, line.w));
        self.arc.pinned = book.pin;
        self.arc.make_way(&book, back);
        let aim = self.arc.aim(&book, back, self.news.there().map(|found| found.share));
        if let Some(aim) = aim {
            let x = line.at(aim.s, 0.).0;
            // It comes up over the first thing, and goes from there to the next.
            if self.arc.label.at <= 0.05 || self.arc.is_held() {
                self.arc.tag.set(x);
            }
            self.arc.tag.to(x);
            self.arc.said = Some(aim);
        }
        let rest = self.arc.lamp.at;
        let share = match aim.filter(|_| self.arc.is_held()) {
            Some(aim) => rest.mix(aim.share, self.arc.fly.at),
            None => rest,
        };
        let share = share.clamp(0., 1.);
        let s = book.s(share);
        let back = back.filter(|_| !self.arc.is_held()).map(|share| way_back_at(book.s(share), s, line.w));
        Some(Scene { high: book.high_at(s, ROLL), line, bend, book, aim, share, s, back })
    }

    /// The part of the book that the hand holds while it pulls the lamp.
    pub fn held_at(&self, scene: &Scene) -> Option<f32> {
        scene.aim.filter(|_| self.arc.is_held()).map(|aim| aim.share)
    }

    fn on_arc(&mut self, s: Scrub, cx: &mut Context<Self>) {
        let line = Horizon::new(room());
        let x = s.x.clamp(0., line.w);
        let up = line.at(x, 0.).1 - Self::arc_top(&line) - s.y;
        if s.phase == Phase::Leave {
            self.arc.leave();
        } else {
            if self.arc.power.at <= 0.02 {
                self.arc.glass = x;
            }
            self.arc.glass = lens::follow(self.arc.glass, x, self.arc.pinned, line.w);
            self.arc.power.to(1.);
            self.arc.mouse = Some(Mouse { s: s.x, up });
        }
        match (s.phase, self.arc.press) {
            (Phase::Down, _) => {
                let on = self.scene(cx).and_then(|scene| scene.aim);
                self.arc.press = on.map(|on| Press::Click { from: s.x, on });
                self.arc.landed = None;
                self.arc.label.to(1.);
            }
            (Phase::Move, Some(Press::Click { from, .. })) if (s.x - from).abs() >= STILL => {
                self.arc.press = Some(Press::Pulls);
                self.arc.fly.set(0.);
                self.arc.fly.to(1.);
            }
            (Phase::Up, Some(press)) => self.let_go(press, s.x, cx),
            (Phase::Hover | Phase::Move, _) if self.arc.landed.is_none_or(|at| (at - s.x).abs() > GRIP) => {
                self.arc.landed = None;
                self.arc.label.to(1.);
            }
            _ => {}
        }
        cx.notify();
    }

    /// The button is released: to what was pressed, or to where the lamp was pulled.
    fn let_go(&mut self, press: Press, x: f32, cx: &mut Context<Self>) {
        let scene = self.scene(cx);
        self.arc.press = None;
        let aim = match press {
            Press::Click { on, .. } => Some(on),
            Press::Pulls => scene.as_ref().and_then(|scene| scene.aim),
            Press::Dropped => None,
        };
        let Some(aim) = aim.filter(|aim| aim.what != What::Here) else { return };
        if let (Press::Pulls, Some(scene)) = (press, &scene) {
            // From where it is seen it runs to the place that was meant.
            self.arc.lamp.set(scene.share);
        }
        self.arc.landed = Some(x);
        self.arc.label.to(0.);
        if aim.what == What::There {
            return self.go_there(cx);
        }
        let mark = if let What::Mark(n) = aim.what { self.arc.marks.get(n).map(|mark| mark.place) } else { None };
        self.kit.reader.update(cx, |reader, cx| match aim.what {
            What::Chapter(n) => reader.sections().get(n).map(|row| row.place).into_iter().for_each(|place| reader.go(place, cx)),
            What::Back => reader.go_back(cx),
            What::Mark(_) => mark.into_iter().for_each(|place| reader.go(place, cx)),
            _ => reader.go_share(aim.share, cx),
        });
    }

    /// Escape while the lamp is pulled: it goes back.
    pub fn drop_dot(&mut self, cx: &mut Context<Self>) -> bool {
        let held = self.arc.is_held();
        if held {
            let seen = self.scene(cx).map_or(0., |scene| scene.share);
            self.arc.press = Some(Press::Dropped);
            self.arc.leave();
            self.arc.lamp.set(seen);
            self.arc.run(self.kit.reader.read(cx).left().share);
            cx.notify();
        }
        held
    }

    /// The wheel over the chapters goes from one to the next.
    fn wheel_on_arc(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let way = match event.delta {
            ScrollDelta::Lines(lines) => self.arc.wheel.step(lines.x + lines.y, false, now()),
            ScrollDelta::Pixels(way) => self.arc.wheel.step(f32::from(way.x + way.y) / 40., true, now()),
        };
        if way != 0 {
            self.kit.reader.update(cx, |reader, cx| reader.go_chapter(way > 0, cx));
        }
    }

    /// Top of the area that takes the mouse.
    fn arc_top(line: &Horizon) -> f32 {
        line.at(line.w / 2., 0.).1 - OVER
    }

    /// The area that takes the mouse: a band along the horizon, everything beside it belongs to the page.
    pub fn arc_area(&self, scene: &Scene, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let on_lamp = matches!(scene.aim, Some(Aim { what: What::Here, .. }));
        // Where the arc will be: a hand that is quicker than it finds it there.
        let (line, view) = (Horizon::new(room()), cx.entity());
        let top = Self::arc_top(&line);
        let near = move |x: f32, y: f32| {
            let up = line.at(x.clamp(0., line.w), 0.).1 - top - y;
            (-BELOW..OVER).contains(&up)
        };
        let area = scrub("arc", move |s, _, cx| view.update(cx, |this, cx| this.on_arc(s, cx)))
            .within(near)
            .cursor(if on_lamp { CursorStyle::OpenHand } else { CursorStyle::PointingHand })
            .reach(10.);
        let scrolls = scene.aim.is_some();
        at(SIDE, top)
            .w(px(line.w))
            .h(px(RISE + OVER + BELOW))
            .when(scrolls, |band| {
                band.on_scroll(cx.listener(|this, event, _, cx| {
                    this.wheel_on_arc(event, cx);
                    cx.stop_propagation();
                }))
            })
            .child(area)
    }
}

/// Where a flag stands that would stand at `s`, with the lamp there: beside it, on its own chapter, which goes from here to there. If that
/// has room for it on both sides, then on the side where it is.
fn beside(s: f32, lamp: f32, (from, to): (f32, f32)) -> f32 {
    if (s - lamp).abs() >= BESIDE {
        return s;
    }
    let fits = |x: &f32| (from + FOOT..=to - FOOT).contains(x);
    let (own, other) = if s < lamp { (lamp - BESIDE, lamp + BESIDE) } else { (lamp + BESIDE, lamp - BESIDE) };
    [own, other].into_iter().find(fits).unwrap_or(if s < lamp { own.min(to - FOOT) } else { own.max(from + FOOT) })
}

/// The middle of the way back on a book of this length: under its ring, but beside the percent of the lamp, and not over the words in
/// the corners of the window.
fn way_back_at(ring: f32, lamp: f32, w: f32) -> f32 {
    const HALF: f32 = 84.;
    let beside = match () {
        _ if (ring - lamp).abs() >= BACK => ring,
        _ if ring < lamp => lamp - BACK,
        _ => lamp + BACK,
    };
    let near = beside.clamp(HALF, w - HALF);
    match () {
        _ if (near - lamp).abs() >= BACK => near,
        // Between the lamp and the corner is no room for it.
        _ if lamp + BACK <= w - HALF => lamp + BACK,
        _ => lamp - BACK,
    }
}

#[cfg(test)]
mod tests {
    use super::{super::horizon::tests::rows, *};
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    #[test]
    fn the_mouse_means_a_chapter_the_lamp_a_flag_or_a_place() {
        let rows = rows(34);
        let mut arc = Arc::new(rows[11].share, 11);
        let book = arc.book(rows, 1120.);
        let share = book.rows[20].share + 0.002;
        arc.marks = Rc::new([Mark { place: (20, 5).into(), share, words: "".into() }]);
        let mut aim = |s: f32, up: f32, held: bool| {
            (arc.mouse, arc.press) = (Some(Mouse { s, up }), held.then_some(Press::Pulls));
            arc.aim(&book, Some(book.rows[5].share), Some(book.rows[28].share)).map(|aim| aim.what)
        };
        let (lamp, flag, ring) = (book.s(book.rows[11].share), book.s(share), book.s(book.rows[5].share));
        assert_eq!(
            (aim(lamp + 2., 36., false), aim(flag, 14., false), aim(ring, 12., false)),
            (Some(What::Here), Some(What::Mark(0)), Some(What::Back))
        );
        assert_eq!(aim(book.s(book.rows[28].share) - 3., 14., false), Some(What::There));
        // The flag rose with its chapter: it is meant above it and where it was.
        let rises = book.highs[20] + 8.;
        assert_eq!((aim(flag + 2., rises, false), aim(flag - 2., LIES + 3., false)), (Some(What::Mark(0)), Some(What::Mark(0))));
        // Lower, on the chapters themselves, nothing stands before them.
        assert_eq!((aim(lamp + 12., 12., false), aim(flag, 3., false)), (Some(What::Chapter(11)), Some(What::Chapter(20))));
        // A hand that pulls the lamp means the book, not the things on the way.
        assert_eq!(
            (aim(flag, 14., true), aim(-50., 0., true), aim(5000., 0., true)),
            (Some(What::Place), Some(What::Place), Some(What::Place))
        );
    }

    #[test]
    fn a_flag_makes_way_for_the_lamp() {
        let wide = (0., 300.);
        assert_eq!([100., 85., 115., 95., 104.].map(|s| beside(s, 100., wide)), [114., 85., 115., 86., 114.]);
        // Near the edge of its chapter there is only one side.
        assert_eq!((beside(97., 100., (92., 130.)), beside(118., 110., (80., 120.))), (114., 96.));
        // On the chapter before that of the lamp, and among chapters with hardly any width.
        assert_eq!((beside(94., 100., (40., 91.)), beside(98., 100., (96., 99.))), (86., 86.));
        assert_eq!(beside(103., 100., (102., 105.)), 114.);
        let rows = rows(34);
        let mut arc = Arc::new(rows[11].share, 11);
        let mark = |share: f32| Mark { place: (11, (share * 1e6) as usize).into(), share, words: "".into() };
        arc.follow_marks(Rc::new([mark(rows[11].share), mark(rows[20].share)]), true);
        let book = arc.book(rows, 1120.);
        arc.make_way(&book, None);
        let lamp = book.s(arc.lamp.at);
        let stands: Vec<f32> = arc.flags.iter().map(|flag| flag.stand(&book).0).collect();
        assert_eq!(stands, [lamp + BESIDE, book.s(book.rows[20].share)]);
        assert_eq!(arc.flags[0].stand(&book).1, book.highs[11]);
        // It is meant where it is seen, and the lamp where that is.
        arc.mouse = Some(Mouse { s: lamp + BESIDE, up: 40. });
        assert_eq!(arc.aim(&book, None, None).map(|aim| aim.what), Some(What::Mark(0)));
        arc.mouse = Some(Mouse { s: lamp + 1., up: 40. });
        assert_eq!(arc.aim(&book, None, None).map(|aim| aim.what), Some(What::Here));
    }

    #[test]
    fn the_way_back_finds_room_also_at_the_ends() {
        assert_eq!(way_back_at(300., 700., 1120.), 300.);
        assert_eq!((way_back_at(300., 320., 1120.), way_back_at(340., 320., 1120.)), (180., 460.));
        // From the first pages into the first chapters, and the same at the end.
        assert_eq!((way_back_at(0., 45., 1120.), way_back_at(1120., 1075., 1120.)), (185., 935.));
        assert_eq!((way_back_at(0., 700., 1120.), way_back_at(1120., 200., 1120.)), (84., 1036.));
    }
}
