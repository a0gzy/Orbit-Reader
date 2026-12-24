//! The ring of a year, only its geometry and its paint: every week is a step around the circle, its days go outwards from Monday
//! to Sunday; inside of it stand the hours of the day, midnight on top; outside runs an orbit with a lamp on it. Radii are those
//! of the sketch, `k` makes them larger or smaller. Under the mouse the ring opens like the chapters of a book do: the weeks near it
//! grow wider at the cost of those around them.
use super::brush::Brush;
use crate::{
    look::Night,
    ui::{numbers, prelude::*},
};
use std::{cell::RefCell, ops::Range};

const INNER: f32 = 214.;
const DAY: f32 = 13.4;
const OUTER: f32 = INNER + 7. * DAY;
/// The orbit: the arc of the period lies on it, and the lamp runs along it.
pub const ORBIT: f32 = OUTER + 9.;
/// The arc of the days in a row, between them and the hours.
pub const ROW: f32 = 209.5;
/// The hours: their numbers, the ground under them, the circle they stand on.
const NUMBERS: f32 = 195.;
const DISC: f32 = 206.;
pub const HUB: f32 = 112.;
const WEDGE: f32 = 116.;
const LONGEST: f32 = 62.;
/// From the orbit to the middle of the names of the months and to the edge of everything, in units of the window.
const NAMES: f32 = 16.;
const AROUND: f32 = 25.;
/// Free angle on each side of the top, where the names of the weekdays stand.
const GAP: f32 = 7.;
/// Weeks on each side that make room for the one under the glass, and how much wider it becomes.
const REACH: f32 = 4.5;
const POWER: f32 = 1.7;

/// The days of one year as cells. Cell 0 is the Monday of the week with the first of January.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Year {
    pub year: u32,
    before: usize,
    days: usize,
}

impl Year {
    pub fn of(date: u32) -> Self {
        let year = date / 10_000;
        let first = year * 10_000 + 101;
        Self { year, before: numbers::weekday(first), days: numbers::between(first, first + 10_000).max(365) as usize }
    }

    pub fn first(self) -> u32 {
        self.year * 10_000 + 101
    }

    pub fn weeks(self) -> usize {
        (self.before + self.days).div_ceil(7)
    }

    /// The cells that are days of this year.
    pub fn cells(self) -> Range<usize> {
        self.before..self.before + self.days
    }

    pub fn cell(self, date: u32) -> Option<usize> {
        (date / 10_000 == self.year).then(|| self.before + numbers::between(self.first(), date) as usize)
    }

    /// The same for any date: those outside go to the nearest end.
    pub fn nearest(self, date: u32) -> usize {
        self.cell(date).unwrap_or(if date < self.first() { self.before } else { self.before + self.days - 1 })
    }

    pub fn date(self, cell: usize) -> Option<u32> {
        self.cells().contains(&cell).then(|| numbers::shift(self.first(), (cell - self.before) as i32))
    }

    /// The cells of a month, 1 to 12.
    pub fn month(self, month: usize) -> Range<usize> {
        let first = self.year * 10_000 + month as u32 * 100 + 1;
        let next = if month == 12 { first + 8900 } else { first + 100 };
        let from = self.nearest(first);
        from..from + numbers::between(first, next) as usize
    }
}

/// What lies at a point of the ring.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Day(usize),
    /// Outside of the days, where the orbit and the names of the months are: a day in the middle of this week.
    Rim(usize),
    Hour(u32),
    Hub,
}

/// The magnifying glass on the ring: the place along it in weeks, and how far it is open, 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Glass {
    pub focus: f32,
    pub open: f32,
}

impl Glass {
    /// Where a place along the ring is drawn; both ends of the year stay where they are.
    fn show(self, place: f32, weeks: f32) -> f32 {
        let (way, power) = (place - self.focus, POWER * self.open);
        // Near the ends there is less room on one side.
        let room = if way < 0. { REACH.min(self.focus) } else { REACH.min(weeks - self.focus) };
        if power <= 0. || way == 0. || room <= 0. || way.abs() >= room {
            return place;
        }
        let part = way.abs() / room;
        self.focus + way.signum() * room * (power + 1.) * part / (power * part + 1.)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ring {
    pub x: f32,
    pub y: f32,
    pub k: f32,
    pub year: Year,
    pub glass: Glass,
}

/// How far everything of a ring is from its middle, with the names of the months.
pub fn reach(k: f32) -> f32 {
    ORBIT * k + AROUND
}

impl Ring {
    /// The largest one that stays within `reach` of its middle.
    pub fn new((x, y): (f32, f32), reach: f32, year: Year, glass: Glass) -> Self {
        Self { x, y, k: (reach - AROUND) / ORBIT, year, glass }
    }

    pub fn reach(self) -> f32 {
        reach(self.k)
    }

    fn step(self) -> f32 {
        (360. - 2. * GAP) / self.year.weeks() as f32
    }

    /// The angle where a week is seen to begin; `week` may be a part of one.
    pub fn week(self, week: f32) -> f32 {
        GAP + self.glass.show(week, self.year.weeks() as f32) * self.step()
    }

    /// The middle of a month on the circle.
    fn month(self, month: usize) -> f32 {
        self.week((self.year.month(month).start as f32 + 15.) / 7.)
    }

    fn weekday(day: usize) -> f32 {
        INNER + (day as f32 + 0.5) * DAY
    }

    pub fn at(self, r: f32, deg: f32) -> (f32, f32) {
        pt(self.x, self.y, r * self.k, deg)
    }

    /// The middle of a day, for what stands beside it.
    pub fn middle(self, cell: usize) -> (f32, f32) {
        self.at(Self::weekday(cell % 7), self.week((cell / 7) as f32 + 0.5))
    }

    /// Weeks from the first one to the direction of a point. The glass stands where the hand is and leaves that place alone, so
    /// what is seen there and what lies there are the same.
    pub fn along(self, x: f32, y: f32) -> f32 {
        (polar(self.x, self.y, x, y).1 - GAP) / self.step()
    }

    /// The day in the direction of a point, however far it is: for a hand that pulls along the rim.
    pub fn day_along(self, x: f32, y: f32) -> usize {
        let week = self.along(x, y).clamp(0., self.year.weeks() as f32 - 0.01);
        let days = self.year.cells();
        (week as usize * 7 + 3).clamp(days.start, days.end - 1)
    }

    /// What is under the mouse.
    pub fn place(self, x: f32, y: f32) -> Option<Place> {
        let (far, deg) = polar(self.x, self.y, x, y);
        let (r, week) = (far / self.k, self.along(x, y));
        let on = (0. ..self.year.weeks() as f32).contains(&week);
        let days = self.year.cells();
        match r {
            _ if r < HUB => Some(Place::Hub),
            _ if r < DISC => Some(Place::Hour((deg / 15.) as u32 % 24)),
            _ if !on || far > self.reach() => None,
            _ if r >= OUTER + 2. => Some(Place::Rim((week as usize * 7 + 3).clamp(days.start, days.end - 1))),
            _ => Some(Place::Day(week as usize * 7 + (((r - INNER) / DAY).max(0.) as usize).min(6)))
                .filter(|place| matches!(place, Place::Day(cell) if days.contains(cell))),
        }
    }

    fn point(self, origin: Point<Pixels>, r: f32, deg: f32) -> Point<Pixels> {
        let (x, y) = self.at(r, deg);
        origin + point(px(x), px(y))
    }

    /// Adds a piece of a ring to a path, clockwise. Its arcs are curves with one point beside them: at these lengths nobody
    /// sees a difference, and a year of them is made in a moment.
    fn piece(self, path: &mut PathBuilder, origin: Point<Pixels>, (inner, outer): (f32, f32), (from, to): (f32, f32)) {
        let parts = ((to - from) / 20.).ceil().max(1.) as usize;
        let half = (to - from) / parts as f32 / 2.;
        let bend = 1. / half.to_radians().cos();
        path.move_to(self.point(origin, outer, from));
        for i in 0..parts {
            let at = from + 2. * half * i as f32;
            path.curve_to(self.point(origin, outer, at + 2. * half), self.point(origin, outer * bend, at + half));
        }
        path.line_to(self.point(origin, inner, to));
        for i in 0..parts {
            let at = to - 2. * half * i as f32;
            path.curve_to(self.point(origin, inner, at - 2. * half), self.point(origin, inner * bend, at - half));
        }
        path.close();
    }

    /// One day; `pad` is what stays free around it, in units of the window.
    fn cell(self, path: &mut PathBuilder, origin: Point<Pixels>, cell: usize, pad: f32) {
        let (week, r, pad) = ((cell / 7) as f32, INNER + (cell % 7) as f32 * DAY, pad / self.k);
        // The same width on both sides, however far from the middle.
        let side = (pad / (r + DAY / 2.)).to_degrees();
        self.piece(path, origin, (r + pad, r + DAY - pad), (self.week(week) + side, self.week(week + 1.) - side));
    }

    /// The edge of one day.
    pub fn outline(self, cell: usize, pad: f32, pen: f32, colour: Hsla, brush: &mut Brush) {
        let (origin, window) = brush.window();
        let mut path = PathBuilder::stroke(px(pen));
        self.cell(&mut path, origin, cell, pad);
        paint(path, colour, window);
    }

    /// An arc with round ends from one place along the year to another; nothing when it has no length.
    pub fn arc(self, r: f32, (from, to): (f32, f32), pen: f32, colour: Hsla, brush: &mut Brush) {
        self.bow(r, (self.week(from), self.week(to)), pen, colour, brush);
    }

    /// The same between two angles.
    pub fn bow(self, r: f32, (from, to): (f32, f32), pen: f32, colour: Hsla, brush: &mut Brush) {
        if to <= from || colour.a <= 0. {
            return;
        }
        let (origin, window) = brush.window();
        let round =
            StrokeOptions { line_width: f32::from(px(pen)), line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let mut path = PathBuilder::default().with_style(PathStyle::Stroke(round));
        path.move_to(self.point(origin, r, from));
        let parts = ((to - from) / 20.).ceil().max(1.) as usize;
        let half = (to - from) / parts as f32 / 2.;
        for i in 0..parts {
            let at = from + 2. * half * i as f32;
            path.curve_to(self.point(origin, r, at + 2. * half), self.point(origin, r / half.to_radians().cos(), at + half));
        }
        paint(path, colour, window);
    }

    /// A full circle: filled, or only its line.
    fn round(self, r: f32, ground: Option<Hsla>, line: Hsla, brush: &mut Brush) {
        let (origin, window) = brush.window();
        let r = r * self.k;
        let bounds = Bounds::centered_at(origin + point(px(self.x), px(self.y)), size(px(2. * r), px(2. * r)));
        let edge = px(1.).max(gpui::px(1.));
        window.paint_quad(quad(bounds, px(r), ground.unwrap_or(transparent_black()), edge, line, BorderStyle::Solid));
    }

    /// The orbit, the dark ground of the hours and the circle they stand on.
    pub fn ground(self, c: &Night, hub: Hsla, brush: &mut Brush) {
        self.round(ORBIT, None, c.line.opacity(0.22), brush);
        self.round(DISC, Some(c.floor.opacity(0.5)), transparent_black(), brush);
        self.round(HUB, None, hub, brush);
    }

    /// A lamp on a circle: a point of light in its glow.
    pub fn lamp(self, r: f32, week: f32, size_of: f32, c: &Night, brush: &mut Brush) {
        let (origin, window) = brush.window();
        let middle = self.point(origin, r, self.week(week));
        for (r, colour) in [(2.2 * size_of, c.lamp.opacity(0.22)), (size_of, c.lamp)] {
            window.paint_quad(gpui::fill(Bounds::centered_at(middle, size(px(2. * r), px(2. * r))), colour).corner_radii(px(r)));
        }
    }

    /// A piece of an hour, from one share of the longest one to another.
    pub fn hour(self, hour: usize, (from, to): (f32, f32), colour: Hsla, brush: &mut Brush) {
        if to - from <= 0.004 {
            return;
        }
        let (origin, window) = brush.window();
        let mut path = PathBuilder::fill();
        let angle = hour as f32 * 15.;
        let side = (0.9 / (WEDGE * self.k)).to_degrees();
        self.piece(&mut path, origin, (WEDGE + LONGEST * from, WEDGE + LONGEST * to), (angle + side, angle + 15. - side));
        paint(path, colour, window);
    }

    /// Where the name of a month stands.
    pub fn name_of(self, month: usize) -> (f32, f32) {
        pt(self.x, self.y, ORBIT * self.k + NAMES, self.month(month))
    }

    pub fn number_of(self, hour: usize) -> (f32, f32) {
        self.at(NUMBERS, hour as f32 * 15.)
    }

    /// The names of the weekdays stand in the gap at the top.
    pub fn name_of_weekday(self, day: usize) -> (f32, f32) {
        self.at(Self::weekday(day), 0.)
    }
}

fn paint(path: PathBuilder, colour: Hsla, window: &mut Window) {
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// How a day is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shown {
    Shade(Hsla),
    /// It comes soon: only its edge.
    Edge,
    /// Nothing is known of it: a small star keeps its place in the night.
    Star,
}

/// Where a week is drawn: the middle and the size of the ring, the corner of the element, the scale, both angles of the week.
type Stand = ((f32, f32, f32), Point<Pixels>, f32, (f32, f32));

/// Its paths there, with their colours.
type Drawn = (Stand, Vec<(Path, Hsla)>);

/// The days of a week by their colours, and those that come. Its paths are made anew only when it is seen in another place: under
/// the glass that moves over the ring these are nine weeks and not a year.
#[derive(Default)]
struct Week {
    days: Vec<(Hsla, Vec<usize>)>,
    edges: Vec<usize>,
    built: RefCell<Option<Drawn>>,
}

/// The days of a year, or some of them, in their colours.
pub struct Cells {
    year: Year,
    weeks: Vec<Week>,
    stars: Vec<usize>,
    line: Hsla,
}

impl Cells {
    /// `line`: the colour of edges and stars.
    pub fn new(year: Year, line: Hsla, days: impl Iterator<Item = (usize, Shown)>) -> Self {
        let mut weeks: Vec<Week> = Vec::new();
        weeks.resize_with(year.weeks(), Week::default);
        let mut stars = Vec::new();
        for (cell, shown) in days {
            let week = &mut weeks[cell / 7];
            match shown {
                Shown::Edge => week.edges.push(cell),
                Shown::Star => stars.push(cell),
                Shown::Shade(colour) => match week.days.iter_mut().find(|(known, _)| *known == colour) {
                    Some((_, cells)) => cells.push(cell),
                    None => week.days.push((colour, vec![cell])),
                },
            }
        }
        Self { year, weeks, stars, line }
    }

    /// Whether nothing would be seen of a change to the other ones.
    pub fn is_like(&self, other: &Self) -> bool {
        let weeks = || self.weeks.iter().zip(&other.weeks).all(|(a, b)| a.days == b.days && a.edges == b.edges);
        (self.year, self.line, &self.stars) == (other.year, other.line, &other.stars) && weeks()
    }

    /// In the place of a ring, which may show another year already.
    pub fn paint(&self, ring: Ring, alpha: f32, brush: &mut Brush) {
        if alpha <= 0. {
            return;
        }
        let (origin, window) = brush.window();
        let ring = Ring { year: self.year, ..ring };
        // A small ring has less room between its days.
        let pad = (ring.k * 1.05).clamp(0.6, 1.1);
        for (number, week) in self.weeks.iter().enumerate().filter(|(_, week)| !week.days.is_empty() || !week.edges.is_empty()) {
            let stand = ((ring.x, ring.y, ring.k), origin, scale(), (ring.week(number as f32), ring.week(number as f32 + 1.)));
            let mut built = week.built.borrow_mut();
            if built.as_ref().is_none_or(|built| built.0 != stand) {
                let shades = week.days.iter().filter_map(|(colour, cells)| {
                    let mut path = PathBuilder::fill();
                    cells.iter().for_each(|&cell| ring.cell(&mut path, origin, cell, pad));
                    Some((path.build().ok()?, *colour))
                });
                let mut paths: Vec<(Path, Hsla)> = shades.collect();
                if !week.edges.is_empty() {
                    let mut path = PathBuilder::stroke(px(1.));
                    week.edges.iter().for_each(|&cell| ring.cell(&mut path, origin, cell, pad + 0.5));
                    paths.extend(path.build().ok().map(|path| (path, self.line.opacity(0.3))));
                }
                *built = Some((stand, paths));
            }
            for (path, colour) in built.iter().flat_map(|built| &built.1) {
                window.paint_path(path.clone(), colour.opacity(alpha));
            }
        }
        // Round points are cheaper than paths.
        let r = 0.7 + 0.5 * ring.k;
        for &cell in &self.stars {
            let (x, y) = ring.middle(cell);
            let bounds = Bounds::centered_at(origin + point(px(x), px(y)), size(px(2. * r), px(2. * r)));
            window.paint_quad(gpui::fill(bounds, self.line.opacity(0.36 * alpha)).corner_radii(px(r)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(year: u32) -> Ring {
        Ring { x: 404., y: 478., k: 1., year: Year::of(year * 10_000 + 615), glass: Glass::default() }
    }

    #[test]
    fn a_year_has_a_cell_for_every_day() {
        let year = Year::of(20261222);
        // The first of January 2026 is a Thursday, the 22nd of December a Tuesday.
        assert_eq!((year.weeks(), year.cells(), year.cell(20261222)), (53, 3..368, Some(358)));
        assert_eq!((year.date(3), year.date(367), year.date(2), year.date(368)), (Some(20260101), Some(20261231), None, None));
        assert_eq!((year.month(1), year.month(12)), (3..34, 337..368));
        assert_eq!((year.nearest(20251230), year.nearest(20270102), year.cell(20270102)), (3, 367, None));
        // A leap year that begins on a Sunday needs one week more.
        assert_eq!((Year::of(20120101).weeks(), Year::of(20120101).cells()), (54, 6..372));
    }

    #[test]
    fn every_day_is_found_under_its_middle() {
        for year in [2026, 2028, 2012] {
            let ring = ring(year);
            for cell in ring.year.cells() {
                let (x, y) = ring.middle(cell);
                assert_eq!(ring.place(x, y), Some(Place::Day(cell)), "{year}");
            }
        }
    }

    #[test]
    fn hours_the_middle_and_the_rim_are_found() {
        let ring = ring(2026);
        let place = |r: f32, deg: f32| {
            let (x, y) = ring.at(r, deg);
            ring.place(x, y)
        };
        assert_eq!(
            (place(150., 1.), place(150., 359.), place(150., 187.)),
            (Some(Place::Hour(0)), Some(Place::Hour(23)), Some(Place::Hour(12)))
        );
        assert_eq!((place(50., 90.), place(OUTER + 40., 90.), place(OUTER - 5., 2.)), (Some(Place::Hub), None, None));
        let Some(Place::Rim(day)) = place(ORBIT, ring.month(3)) else { panic!("no rim") };
        assert_eq!(ring.year.date(day).unwrap() / 100, 202603);
        // The hand may leave the rim and even the year.
        let along = |r: f32, deg: f32| {
            let (x, y) = ring.at(r, deg);
            ring.year.date(ring.day_along(x, y)).unwrap()
        };
        assert_eq!((along(900., ring.month(3)) / 100, along(60., 1.), along(320., 359.)), (202603, 20260101, 20261231));
    }

    #[test]
    fn the_glass_opens_the_weeks_under_it() {
        let weeks = 53.;
        for focus in [0.4, 20.5, 52.8] {
            let glass = Glass { focus, open: 1. };
            // The place under the hand, both ends and everything far away stay where they are.
            for place in [focus, 0., weeks, (focus + 26.) % weeks] {
                assert!((glass.show(place, weeks) - place).abs() < 1e-3, "{focus}: {place}");
            }
            // Nothing changes its order.
            let seen: Vec<f32> = (0..=530).map(|i| glass.show(i as f32 / 10., weeks)).collect();
            assert!(seen.windows(2).all(|pair| pair[0] < pair[1]));
        }
        let glass = Glass { focus: 20.5, open: 1. };
        assert!(glass.show(21., weeks) - glass.show(20., weeks) > 1.9);
        assert_eq!(Glass { focus: 20.5, open: 0. }.show(21., weeks), 21.);
    }

    #[test]
    fn a_ring_stays_within_its_reach() {
        let ring = Ring::new((300., 300.), 178., Year::of(20261222), Glass::default());
        assert!((ring.reach() - 178.).abs() < 1e-3);
        let (x, _) = ring.name_of(4);
        assert!(x < 300. + 178.);
    }
}
