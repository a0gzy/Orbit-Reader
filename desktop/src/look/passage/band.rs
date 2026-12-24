//! The open book as one band of chapters. In the library it is the ring around the cover, in the reader it lies on the horizon; between them
//! the ring comes down with the land, opens at the top and is pulled straight to both sides, with the lamp in its place all the way.
use super::super::reader::{
    horizon::{Book, Horizon, ROLL, slim},
    paper::Paper,
};
use crate::ui::{Mix, prelude::*, pt};
use std::rc::Rc;

/// How thick the ring is where the book is read; the rest of it is a thin line.
const READ: f32 = 2.;
const REST: f32 = 0.5;
/// The light on the air beside the ring: half its width and how strong it is, twice.
const AIR: [(f32, f32); 2] = [(8., 0.07), (4.5, 0.1)];
/// The middle of the lamp over the chapter that it stands on.
pub const OVER: f32 = 5.5;

/// How far the ring has become a strip.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bend {
    /// Middle and radius of the ring.
    pub ring: (f32, f32, f32),
    /// Pulled to both sides, and come down: both 0 for the ring, 1 for the strip.
    pub wide: f32,
    pub low: f32,
    /// How far the strip is under its place in the reader, with the land it lies on.
    pub sunk: f32,
}

impl Bend {
    pub fn is_strip(&self) -> bool {
        self.wide >= 1. && self.low >= 1.
    }

    /// How much it looks like a strip.
    pub fn far(&self) -> f32 {
        (self.wide + self.low) / 2.
    }

    /// What stands on the chapters is seen when they lie there.
    pub fn details(&self) -> f32 {
        super::part(self.wide.min(self.low), 0.86, 1.)
    }

    /// The place in the window of a place on the strip: `s` along it, so high; it belongs to this part of the book, and on the ring it is so
    /// far outside.
    pub fn at(&self, line: &Horizon, (s, high): (f32, f32), (share, out): (f32, f32)) -> (f32, f32) {
        let (x, y) = line.at(s, high);
        if self.is_strip() {
            return (x, y + self.sunk);
        }
        let (u, v) = pt(self.ring.0, self.ring.1, self.ring.2 + out, share * 360.);
        (u.mix(x, self.wide), v.mix(y, self.low) + self.sunk * self.low)
    }
}

/// The chapters as the reader shows them, with everything their picture needs.
#[derive(Clone)]
pub struct Band {
    /// The horizon of the reader at rest.
    pub line: Horizon,
    pub book: Rc<Book>,
    /// The parts of a book take turns with two colours: which one each chapter has.
    pub tones: Rc<[usize]>,
    /// Where the lamp stands.
    pub share: f32,
    pub paper: Paper,
}

/// Outlines that have one colour, or one light that goes through all of them.
type Pieces = (Vec<Vec<(f32, f32)>>, Background);

impl Band {
    /// The middle of the lamp.
    pub fn lamp(&self, bend: &Bend) -> (f32, f32) {
        let s = self.book.s(self.share);
        bend.at(&self.line, (s, self.book.high_at(s, ROLL) + OVER), (self.share, 0.))
    }

    /// A piece of the band, from one place along it to another, both in the same chapter.
    fn piece(&self, bend: &Bend, chapter: usize, (from, to): (f32, f32), high: f32, thick: f32) -> Vec<(f32, f32)> {
        let (book, rows) = (&self.book, &self.book.rows);
        let (left, right) = (book.edges[chapter], book.edges[chapter + 1]);
        let (first, last) = (rows[chapter].share, rows.get(chapter + 1).map_or(1., |next| next.share));
        let share = |s: f32| first.mix(last, ((s - left) / (right - left).max(1e-4)).clamp(0., 1.));
        // On the ring every two degrees a corner: more round it cannot be seen. The strip is nearly straight.
        let turn = if bend.is_strip() { 0. } else { (share(to) - share(from)) * 180. };
        let steps = ((to - from) / 60.).max(turn).ceil().max(1.) as usize;
        let at = |n: usize, high: f32, out: f32| {
            let s = from.mix(to, n as f32 / steps as f32);
            bend.at(&self.line, (s, high), (share(s), out))
        };
        (0..=steps).map(|n| at(n, high, thick)).chain((0..=steps).rev().map(|n| at(n, 0., -thick))).collect()
    }

    /// The chapters. `ring`: the lamp and the thin line of the library, which the band looks like as long as it is a ring. `lit`: one chapter
    /// with a colour of its own. `seen`: how much of the strip is seen.
    pub fn show(&self, bend: Bend, ring: (Hsla, Hsla), lit: Option<(usize, Hsla)>, seen: f32) -> impl IntoElement + use<> {
        let (paper, book, far) = (&self.paper, &self.book, bend.far());
        let (chapter, _) = book.spot(self.share);
        let stands = book.s(self.share);
        let colour = |strip: Hsla, ring: Hsla| ring.mix(strip.opacity(seen), far);
        let (mut read, mut rest) = (Vec::new(), [Vec::new(), Vec::new()]);
        let (mut left, mut pointed) = (None, None);
        for (n, &high) in book.highs.iter().enumerate() {
            let (from, to) = book.piece(n);
            // On the ring there is no room between two chapters.
            let to = book.edges[n + 1].mix(to, if bend.is_strip() { 1. } else { bend.low });
            let tone = self.tones.get(n).copied().unwrap_or(0);
            if n == chapter {
                let cut = stands.clamp(from, to);
                read.extend((cut > from).then(|| self.piece(&bend, n, (from, cut), high, READ)));
                let light = paper.rest[tone].mix(paper.left, slim(to - from));
                left = (cut < to).then(|| (self.piece(&bend, n, (cut, to), high, REST), colour(light, ring.1)));
            } else if let Some((_, light)) = lit.filter(|(lit, _)| *lit == n) {
                pointed = Some((self.piece(&bend, n, (from, to), high, if n < chapter { READ } else { REST }), light.opacity(seen)));
            } else if n < chapter {
                read.push(self.piece(&bend, n, (from, to), high, READ));
            } else {
                rest[tone].push(self.piece(&bend, n, (from, to), high, REST));
            }
        }
        let mut all: Vec<Pieces> = Vec::new();
        if far < 1. {
            // The light of the lit arc on the air around it goes out while the ring opens.
            let ends = |thick: f32| (0..=chapter).map(move |n| (n, if n == chapter { stands } else { book.edges[n + 1] }, thick));
            for (thick, light) in AIR {
                let pieces = ends(thick).filter(|(n, to, _)| *to > book.edges[*n]);
                let pieces = pieces.map(|(n, to, thick)| self.piece(&bend, n, (book.edges[n], to), book.highs[n], thick)).collect();
                all.push((pieces, ring.0.opacity(light * (1. - far).powi(2)).into()));
            }
        }
        all.extend(rest.into_iter().zip(paper.rest).map(|(pieces, strip)| (pieces, colour(strip, ring.1).into())));
        // One light over all that is read: the nearer to the lamp the stronger.
        let stop = |strip: Hsla, at: f32| linear_color_stop(colour(strip, ring.0), at);
        all.push((read, linear_gradient(90., stop(paper.read[0], 0.), stop(paper.read[1], 1.))));
        all.extend([left, pointed].into_iter().flatten().map(|(piece, colour)| (vec![piece], colour.into())));
        paint(all)
    }
}

/// Paints them as they are: there are hundreds, and as words of a `Drawing` they would be written and read again with every frame.
fn paint(all: Vec<Pieces>) -> impl IntoElement {
    let paint = move |bounds: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
        for (pieces, colour) in all.into_iter().filter(|(pieces, _)| !pieces.is_empty()) {
            let mut path = PathBuilder::fill();
            for piece in pieces {
                let mut corners = piece.into_iter().map(|(x, y)| bounds.origin + point(px(x), px(y)));
                corners.next().into_iter().for_each(|corner| path.move_to(corner));
                corners.for_each(|corner| path.line_to(corner));
                path.close();
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, colour);
            }
        }
    };
    canvas(|_, _, _| (), paint).absolute().top_0().left_0().size_full()
}

#[cfg(test)]
mod tests {
    use super::super::super::{library, reader::horizon::tests::rows};
    use super::*;
    use crate::ui::{Room, polar};
    use std::prelude::v1::test;

    fn band(room: Room, share: f32) -> Band {
        let (line, rows) = (Horizon::new(room), rows(34));
        let chapter = rows.partition_point(|row| row.share <= share) - 1;
        let book = Rc::new(Book::new(rows, line.w, Default::default(), share, |n| if n == chapter { 1. } else { 0. }));
        Band { line, tones: vec![0; 34].into(), book, share, paper: crate::prefs::Paper::Night.paper(0) }
    }

    const ROOMS: [Room; 3] = [Room { w: 1440., h: 900. }, Room { w: 1674., h: 900. }, Room { w: 1440., h: 1200. }];

    /// The lamp begins exactly on the ring of the library, at its part of the book, and ends where the reader draws it.
    #[test]
    fn the_lamp_goes_from_its_place_to_its_place() {
        for room in ROOMS {
            let ring = library::ring(room);
            for share in [0., 0.02, 0.34, 0.5, 0.7, 0.98, 1.] {
                let band = band(room, share);
                let bend = |wide: f32, low: f32| Bend { ring, wide, low, sunk: 0. };
                let (x, y) = band.lamp(&bend(0., 0.));
                let (r, angle) = polar(ring.0, ring.1, x, y);
                let beside = (angle / 360. - share).abs();
                assert!((r - ring.2).abs() < 0.01 && beside.min(1. - beside) < 1e-3, "{room:?} {share}: {r} {angle}");
                let s = band.book.s(share);
                assert_eq!(band.lamp(&bend(1., 1.)), band.line.at(s, band.book.high_at(s, ROLL) + OVER));
                // In between it never leaves the window, nor falls through the land.
                for i in 0..=20 {
                    let t = i as f32 / 20.;
                    let (x, y) = band.lamp(&bend(t * t, t));
                    let land = library::ground(room).mix(band.line.bow(), t).at(x);
                    assert!(x > 60. && x < room.w - 60. && y > 40. && y < land, "{room:?} {share} at {t}: {x} {y}, the land at {land}");
                }
            }
        }
    }

    /// As a ring it is as thick as the arc of the library, and closed; as a strip it lies as the reader draws it.
    #[test]
    fn the_band_is_the_ring_and_the_strip() {
        let (room, ring) = (ROOMS[0], library::ring(ROOMS[0]));
        let band = band(room, 0.34);
        let bend = Bend { ring, wide: 0., low: 0., sunk: 0. };
        for n in 0..34 {
            let edges = (band.book.edges[n], band.book.edges[n + 1]);
            let piece = band.piece(&bend, n, edges, 9., READ);
            assert!(piece.iter().all(|&(x, y)| ((polar(ring.0, ring.1, x, y).0 - ring.2).abs() - READ).abs() < 0.01));
            let strip = Bend { wide: 1., low: 1., ..bend };
            // A chapter is a corner at each end of both edges; a long one follows the bow.
            let corners = [(edges.0, 9.), (edges.1, 9.), (edges.1, 0.), (edges.0, 0.)].map(|(s, high)| band.line.at(s, high));
            assert_eq!(band.piece(&strip, n, edges, 9., READ), corners);
        }
        // The first chapter begins where the last one ends: at the top.
        let (first, last) = (band.piece(&bend, 0, (0., 1.), 9., READ)[0], band.piece(&bend, 33, (1100., band.book.end()), 9., READ));
        let end = last[last.len() / 2 - 1];
        assert!((first.0 - end.0).hypot(first.1 - end.1) < 0.5, "{first:?} {end:?}");
    }
}
