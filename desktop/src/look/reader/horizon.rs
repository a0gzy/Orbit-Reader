//! The horizon as arithmetic: where a chapter lies on it, how high it stands, and which part of the book is seen where.
use super::{lens, *};

/// Distance of the book from both edges of the window, height of its ends in the sketch, how much higher its middle is.
pub const SIDE: f32 = 160.;
const FOOT: f32 = 794.;
pub const RISE: f32 = 30.;
/// Heights of the chapters over the line: as they lie there, under the mouse, the one that is being read.
pub const LIES: f32 = 9.;
const RISES: f32 = 27.;
pub const STANDS: f32 = 31.;
/// Chapters nearer to the mouse than this rise with the one under it.
const WAVE: f32 = 104.;
/// A chapter as wide as this is no step but a way of its own: it stays low, and a click goes to its place.
const BROAD: f32 = 180.;
/// So wide is the one that is being read at least: its number has room.
const OPEN: f32 = 36.;
/// The way of the lamp from one height to another.
pub const ROLL: f32 = 9.;

/// The line of the horizon in a window of this size. `s` is a way along the book, from its left end, measured level.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Horizon {
    pub w: f32,
    x: f32,
    y: f32,
    r: f32,
}

impl Horizon {
    pub fn new(room: Room) -> Self {
        let w = room.w - 2. * SIDE;
        let r = (w * w / 4. + RISE * RISE) / (2. * RISE);
        Self { w, x: room.w / 2., y: room.bottom(FOOT) - RISE + r, r }
    }

    /// The same one lower.
    pub fn sunk(self, by: f32) -> Self {
        Self { y: self.y + by, ..self }
    }

    /// Its circle, and the same line on another one: on the way between two screens the land has a form of its own.
    pub fn bow(&self) -> Bow {
        Bow { r: self.r, x: self.x, y: self.y }
    }

    pub fn on(self, bow: Bow) -> Self {
        Self { r: bow.r, x: bow.x, y: bow.y, ..self }
    }

    /// The place in the window, so high over the line.
    pub fn at(&self, s: f32, high: f32) -> (f32, f32) {
        let (away, k) = (SIDE + s - self.x, 1. + high / self.r);
        (self.x + away * k, self.y - (self.r * self.r - away * away).max(0.).sqrt() * k)
    }

    /// The line from one edge of the window to the other.
    pub fn line(&self) -> String {
        let ((x0, y0), (x1, y1)) = (self.at(-SIDE - 4., 0.), self.at(self.w + SIDE + 4., 0.));
        format!("M{x0} {y0}A{r} {r} 0 0 1 {x1} {y1}", r = self.r)
    }

    /// The ground under it.
    pub fn ground(&self, foot: f32) -> String {
        format!("{}V{foot}H{}Z", self.line(), -4.)
    }
}

/// From 0 to 1 between two values, softly.
pub fn soft(value: f32, from: f32, to: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// How much a chapter of this width is a step: 1 for the usual ones, 0 for one so wide that it would be a wall.
pub fn slim(width: f32) -> f32 {
    1. - soft(width, 80., BROAD + 60.)
}

/// Width that a number takes, with a little air.
pub fn room_for(number: u32, size: f32) -> f32 {
    number.to_string().len() as f32 * size * 0.41 + 3.5
}

/// The mouse over the chapters: its place, the middle of the glass, and how strong both are, 0 to 1.
#[derive(Clone, Copy, Default)]
pub struct Over {
    pub mouse: f32,
    pub glass: f32,
    pub power: f32,
}

/// The chapters as they stand on the line in one frame.
pub struct Book {
    pub rows: Rc<[Row]>,
    /// Left edges, and the end.
    pub edges: Vec<f32>,
    pub highs: Vec<f32>,
    pub gap: f32,
    /// Where the lamp stands and stays, wherever the mouse goes.
    pub pin: f32,
}

impl Book {
    /// `pin` is the part of the book that keeps its place under the mouse, `read` tells how much a chapter is the one that is being
    /// read, 0 to 1.
    pub fn new(rows: Rc<[Row]>, w: f32, over: Over, pin: f32, read: impl Fn(usize) -> f32) -> Self {
        // A chapter without a number has nothing to show: it stands up only a little.
        let whole: Vec<bool> = rows.iter().map(|row| row.heading.number.is_some()).collect();
        let stands = |chapter: usize| read(chapter) * if whole[chapter] { 1. } else { 0.4 };
        let words: Vec<usize> = rows.iter().map(|row| row.words).collect();
        let edges = lens::edges(&words, w, |chapter| OPEN * stands(chapter));
        let mut book = Self { gap: lens::gap(rows.len()), highs: Vec::new(), rows, edges, pin: 0. };
        book.pin = book.s(pin);
        book.edges = lens::magnified(&book.edges, over.glass, book.pin, over.power, &read);
        book.highs = (0..book.rows.len()).map(|chapter| book.height(chapter, over, stands(chapter))).collect();
        book
    }

    pub fn end(&self) -> f32 {
        self.edges.last().copied().unwrap_or(0.)
    }

    /// Where a chapter begins and ends, without the gap behind it.
    pub fn piece(&self, chapter: usize) -> (f32, f32) {
        let (from, to) = (self.edges[chapter], self.edges[chapter + 1]);
        (from, (to - self.gap).max(from + 0.6))
    }

    pub fn is_broad(&self, chapter: usize) -> bool {
        self.edges[chapter + 1] - self.edges[chapter] > BROAD
    }

    /// The one under the mouse is up, those beside it come along the nearer they are; the one that is read stands anyway.
    fn height(&self, chapter: usize, over: Over, stands: f32) -> f32 {
        let (from, to) = self.piece(chapter);
        let near = (1. - (from - over.mouse).max(over.mouse - to).max(0.) / WAVE).max(0.);
        let slim = slim(to - from);
        let rises = (RISES - LIES) * over.power * near * near * (3. - 2. * near) * slim;
        LIES + rises.max((STANDS - LIES) * stands * 0.16.mix(1., slim))
    }

    /// A part of the book as a chapter and a part of it.
    pub fn spot(&self, share: f32) -> (usize, f32) {
        let chapter = self.rows.partition_point(|row| row.share <= share).saturating_sub(1);
        let (from, to) = (self.rows[chapter].share, self.rows.get(chapter + 1).map_or(1., |row| row.share));
        (chapter, if to > from { ((share - from) / (to - from)).clamp(0., 1.) } else { 0. })
    }

    /// The way back from there.
    pub fn share(&self, chapter: usize, within: f32) -> f32 {
        let (from, to) = (self.rows[chapter].share, self.rows.get(chapter + 1).map_or(1., |row| row.share));
        from.mix(to, within)
    }

    /// Where a part of the book is seen.
    pub fn s(&self, share: f32) -> f32 {
        let (chapter, within) = self.spot(share);
        let (from, to) = self.piece(chapter);
        from.mix(to, within)
    }

    /// How high something stands there that rolls up to a higher chapter and down from it, without a step. `roll` is how far before it
    /// that begins: `ROLL` for the lamp.
    pub fn high_at(&self, s: f32, roll: f32) -> f32 {
        let from = self.edges.partition_point(|&edge| edge < s - roll).saturating_sub(1);
        let near = (from..self.rows.len()).take_while(|&chapter| self.edges[chapter] <= s + roll);
        let high = |chapter: usize| {
            let (from, to) = (self.edges[chapter], self.edges[chapter + 1]);
            let away = (from - s).max(s - to).max(0.);
            self.highs[chapter].mix(LIES, soft(away, 0., roll))
        };
        near.map(high).fold(LIES, f32::max)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    /// Chapters of different lengths.
    pub fn rows(count: usize) -> Rc<[Row]> {
        let words: Vec<usize> = (0..count).map(|n| 900 + n * 37 % 400).collect();
        let all: usize = words.iter().sum();
        let mut before = 0;
        let row = |(n, &words): (usize, &usize)| {
            let share = before as f32 / all as f32;
            before += words;
            let heading = Heading { number: Some(n as u32 + 1), ..Default::default() };
            Row { place: (n, 0).into(), heading, words, minutes: 4, page: n * 9 + 1, share, ..Row::default() }
        };
        words.iter().enumerate().map(row).collect()
    }

    /// A book of so many chapters with one that is read, and the mouse over a place.
    fn read(count: usize, chapter: usize, mouse: Option<f32>) -> Book {
        let over = mouse.map(|mouse| Over { mouse, glass: mouse, power: 1. }).unwrap_or_default();
        let (rows, read) = (rows(count), |n| if n == chapter { 1. } else { 0. });
        let pin = rows[chapter].share + 0.0005;
        Book::new(rows, 1120., over, pin, read)
    }

    #[test]
    fn the_book_lies_under_the_text() {
        let line = Horizon::new(Room { w: 1440., h: 900. });
        let near = |(x, y): (f32, f32), (u, v): (f32, f32)| (x - u).abs() < 0.1 && (y - v).abs() < 0.1;
        assert!(near(line.at(0., 0.), (160., 794.)) && near(line.at(1120., 0.), (1280., 794.)) && near(line.at(560., 0.), (720., 764.)));
        // Higher places lie further out, as on a globe.
        let (x, y) = line.at(1120., 30.);
        assert!(x > 1282. && x < 1284. && (y - 764.2).abs() < 0.2, "{x} {y}");
        assert!(line.line().starts_with("M-") && line.ground(904.).ends_with('Z'));
    }

    #[test]
    fn the_one_that_is_read_stands_with_room_for_its_number() {
        for (count, chapter) in [(34, 11), (97, 40), (257, 164), (257, 0), (257, 256), (1500, 700)] {
            let book = read(count, chapter, None);
            let (from, to) = book.piece(chapter);
            assert!((book.end() - 1120.).abs() < 0.01 && book.highs[chapter] == STANDS, "{count}");
            assert!(room_for(chapter as u32 + 1, 20.) <= to - from, "{count}: {}", to - from);
            assert!(book.highs.iter().filter(|&&high| high > LIES).count() == 1);
        }
        // One chapter is no wall.
        let one = read(1, 0, None);
        assert!(one.is_broad(0) && one.highs[0] < 14.);
    }

    #[test]
    fn chapters_rise_under_the_mouse_and_open_among_hundreds() {
        for count in [34, 257] {
            let book = read(count, 3, Some(700.));
            let under = lens::chapter_at(&book.edges, 700.);
            assert!((book.highs[under] - RISES).abs() < 0.01 && book.highs[under + 1] > 18. && book.highs[under + 9] < 10.);
            let shown = (0..count).filter(|&n| {
                let (from, to) = book.piece(n);
                book.highs[n] > 18. && room_for(n as u32 + 1, 14.) <= to - from
            });
            assert!((3..9).contains(&shown.count()), "{count}");
        }
        // Also near the ends, where the glass has less room to take.
        let book = read(260, 90, Some(990.));
        let under = lens::chapter_at(&book.edges, 990.);
        for n in under - 2..=under + 1 {
            let (from, to) = book.piece(n);
            assert!(room_for(n as u32 + 1, 13.) <= to - from, "{n}: {}", to - from);
        }
    }

    #[test]
    fn a_part_of_the_book_has_one_place() {
        for (count, mouse) in [(34, None), (257, None), (257, Some(420.)), (1, None)] {
            let book = read(count, 0, mouse);
            let mut before = -1.;
            for n in 0..=500 {
                let share = n as f32 / 500.;
                let s = book.s(share);
                assert!(s >= before && s <= 1120., "{count}: {share}");
                before = s;
                let (chapter, within) = book.spot(share);
                assert!((book.share(chapter, within) - share).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn the_lamp_rolls_without_a_step() {
        for (count, chapter) in [(34, 11), (257, 164)] {
            let book = read(count, chapter, Some(400.));
            let high: Vec<f32> = (0..=4480).map(|n| book.high_at(n as f32 / 4., ROLL)).collect();
            let step = high.windows(2).map(|pair| (pair[0] - pair[1]).abs()).fold(0., f32::max);
            assert!(step < 1.3, "{count}: {step}");
            assert_eq!(book.high_at(book.edges[chapter] + 1., ROLL), STANDS);
        }
    }

    #[test]
    fn the_mouse_does_not_move_the_lamp() {
        for (count, chapter) in [(34, 11), (257, 164), (257, 2)] {
            let share = rows(count)[chapter].share + 0.0005;
            let rest = read(count, chapter, None).s(share);
            for mouse in 0..=112 {
                let s = read(count, chapter, Some(mouse as f32 * 10.)).s(share);
                assert!((s - rest).abs() < 0.02, "{count}, the mouse at {}: {s} and not {rest}", mouse * 10);
            }
        }
    }
}
