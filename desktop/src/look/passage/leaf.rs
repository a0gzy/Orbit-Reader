//! The cover of a book that opens. It turns around its fold like a real one: seen from before the fold its free edge comes nearer and is
//! higher, the light runs over it, and when it has stood on its edge its inside falls to the left, in the colour of the paper.
//!
//! gpui turns no picture. So the cover is painted in upright strips, a few pixels wide and each as high as it is seen there.
use super::{
    super::{black, shade, white},
    Seat,
    ways::Opened,
};
use crate::ui::{Mix, design, prelude::*, scale};
use std::{f32::consts::PI, sync::Arc};

/// So much higher than the fold is the free edge when the cover stands upright.
const NEARER: f32 = 0.075;
/// Strips are at least so many pixels of the screen wide, and there are not more of them than this.
const STRIP: f32 = 2.;
const STRIPS: f32 = 150.;

/// A layer of the cover, painted from the corner of the window.
type Paint = Box<dyn FnOnce(Point<Pixels>, &mut Window)>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Leaf {
    /// The fold, and the middle of the height.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// 0 it lies on the right, a half it stands on its edge, 1 it lies on the left.
    pub turned: f32,
}

/// What is seen of it.
#[derive(Clone)]
pub struct Look {
    pub picture: Option<Arc<RenderImage>>,
    /// How much of the picture is seen, and what is under it.
    pub light: f32,
    pub ground: Hsla,
    /// The thin line around a cover.
    pub line: Hsla,
    /// The paper at the upper edge of the window and at its foot.
    pub paper: [Hsla; 2],
}

impl Leaf {
    /// The cover of an open book, as far as it is turned.
    pub fn of(seat: &Seat, opened: &Opened) -> Option<Self> {
        let lying = seat.lying?;
        let [x, y, w, h] = seat.place;
        let front = Self { x, y: y + h / 2., w, h, turned: opened.turned };
        if front.is_front() {
            return Some(front);
        }
        // Its inside is the left page, and has the size of one.
        let [_, y, w, h] = seat.place.mix(lying.page, opened.page);
        Some(Self { y: y + h / 2., w, h, ..front })
    }

    fn turn(&self) -> (f32, f32) {
        (self.turned * PI).sin_cos()
    }

    pub fn is_front(&self) -> bool {
        self.turned < 0.5
    }

    /// Where a part of its width is seen, counted from the fold, and how high it is there.
    pub fn at(&self, share: f32) -> (f32, f32) {
        let (sin, cos) = self.turn();
        let near = 1. / (1. - NEARER * share * sin);
        (self.x + share * self.w * cos * near, self.h * near)
    }

    /// The other way round: which part of its width is seen at a place.
    pub fn share(&self, x: f32) -> f32 {
        let ((sin, cos), way) = (self.turn(), x - self.x);
        way / (self.w * cos + way * NEARER * sin)
    }

    /// The outline of a piece of it.
    fn piece(&self, from: f32, to: f32) -> [(f32, f32); 4] {
        let ((a, high), (b, higher)) = (self.at(from), self.at(to));
        [(a, self.y - high / 2.), (b, self.y - higher / 2.), (b, self.y + higher / 2.), (a, self.y + high / 2.)]
    }

    /// The shadow beside the free edge, on what lies under it.
    fn beside(&self) -> [(f32, f32); 4] {
        let ((x, high), (sin, _)) = (self.at(1.), self.turn());
        let far = x + 90. * sin * if self.is_front() { 1. } else { -1. };
        [(x, self.y - high / 2.), (far, self.y - self.h / 2.), (far, self.y + self.h / 2.), (x, self.y + high / 2.)]
    }

    /// Paints it over the whole parent, which begins at the corner of the window.
    pub fn show(self, look: Look) -> Div {
        let over = |paint: Paint| {
            canvas(|_, _, _| (), move |bounds, _, window, _| paint(bounds.origin, window)).absolute().top_0().left_0().size_full()
        };
        let ((sin, cos), whole) = (self.turn(), div().absolute().top_0().left_0().size_full());
        // From its free edge the light goes to the fold.
        let sideways = move |fold: Hsla, edge: Hsla| {
            let (left, right) = if self.is_front() { (fold, edge) } else { (edge, fold) };
            linear_gradient(90., linear_color_stop(left, 0.), linear_color_stop(right, 1.))
        };
        let falls = move |origin, window: &mut Window| {
            let dark = shade(0.42 * sin);
            let (from, to) = if self.is_front() { (dark, dark.opacity(0.)) } else { (dark.opacity(0.), dark) };
            fill(&self.beside(), linear_gradient(90., linear_color_stop(from, 0.), linear_color_stop(to, 1.)), origin, window);
        };
        if !self.is_front() {
            let inside = move |origin, window: &mut Window| {
                falls(origin, window);
                let piece = self.piece(0., 1.);
                let paper = |y: f32| look.paper[0].mix(look.paper[1], (y / room().h).clamp(0., 1.));
                let (top, foot) = (piece[1].1.min(piece[0].1), piece[2].1.max(piece[3].1));
                let ground = linear_gradient(180., linear_color_stop(paper(top), 0.), linear_color_stop(paper(foot), 1.));
                fill(&piece, ground, origin, window);
                // It lies in the shadow as long as it is steep, longest beside the fold.
                fill(&piece, sideways(black().opacity(0.34 * sin), black().opacity(0.12 * sin)), origin, window);
                line(&piece, look.line.opacity(look.line.a * sin), origin, window);
            };
            return whole.child(over(Box::new(inside)));
        }
        let (ground, edge, light) = (look.ground, look.line, look.light);
        let under = move |origin, window: &mut Window| {
            falls(origin, window);
            fill(&self.piece(0., 1.), ground.into(), origin, window);
        };
        let strips = move |origin, window: &mut Window| look.picture.into_iter().for_each(|picture| self.strips(picture, origin, window));
        let above = move |origin, window: &mut Window| {
            // The farther it turns away, the darker it gets.
            fill(&self.piece(0., 1.), sideways(black().opacity(0.3 * sin), black().opacity(0.5 * (1. - cos))), origin, window);
            // A gleam runs over it from the free edge to the fold.
            let (middle, gleam) = (1.15 - 2.3 * self.turned, white().opacity(0.2 * sin));
            for (from, to, near, far) in
                [(middle - 0.3, middle, gleam.opacity(0.), gleam), (middle, middle + 0.14, gleam, gleam.opacity(0.))]
            {
                let (a, b) = (from.clamp(0., 1.), to.clamp(0., 1.));
                if b - a > 0.004 {
                    let at = |share: f32| near.mix(far, (share - from) / (to - from));
                    let light = linear_gradient(90., linear_color_stop(at(a), 0.), linear_color_stop(at(b), 1.));
                    fill(&self.piece(a, b), light, origin, window);
                }
            }
            line(&self.piece(0., 1.), edge, origin, window);
        };
        // Only a box can be pale, a canvas knows nothing of it.
        let strips = div().absolute().top_0().left_0().size_full().opacity(light).child(over(Box::new(strips)));
        whole.child(over(Box::new(under))).child(strips).child(over(Box::new(above)))
    }

    fn strips(&self, picture: Arc<RenderImage>, origin: Point<Pixels>, window: &mut Window) {
        // In pixels of the screen, so that no strip shares one with its neighbour.
        let device = window.scale_factor();
        let (left, top) = (f32::from(origin.x) * device, f32::from(origin.y) * device);
        let dots = scale() * device;
        let (from, to) = ((left + self.x * dots).round(), (left + self.at(1.).0 * dots).floor());
        let step = ((to - from) / STRIPS).ceil().max(STRIP);
        let there = |v: f32| gpui::px(v / device);
        let mut x = from;
        while x < to {
            let end = (x + step).min(to);
            let [a, b] = [x, end].map(|x| self.share(design(gpui::px((x - left) / device))));
            let (wide, high) = ((end - x) / (b - a).max(1e-6), self.at((a + b) / 2.).1 * dots);
            let middle = top + self.y * dots;
            // Inside of its outline: the edge itself is smooth there.
            let (upper, lower) = ((middle - high / 2.).ceil(), (middle + high / 2.).floor());
            let strip = Bounds::from_corners(point(there(x), there(upper)), point(there(end), there(lower)));
            let whole = Bounds::new(point(there(x - a * wide), there(upper)), size(there(wide), there(lower - upper)));
            let picture = picture.clone();
            window.with_content_mask(Some(ContentMask { bounds: strip }), |window| {
                let _ = window.paint_image(whole, whole, Corners::default(), picture, 0, false);
            });
            x = end;
        }
    }
}

fn outline(corners: &[(f32, f32); 4], mut path: PathBuilder, origin: Point<Pixels>) -> Option<gpui::Path> {
    let at = |(x, y): (f32, f32)| origin + point(px(x), px(y));
    path.move_to(at(corners[0]));
    corners[1..].iter().for_each(|corner| path.line_to(at(*corner)));
    path.close();
    path.build().ok()
}

fn fill(corners: &[(f32, f32); 4], ground: Background, origin: Point<Pixels>, window: &mut Window) {
    if let Some(path) = outline(corners, PathBuilder::fill(), origin) {
        window.paint_path(path, ground);
    }
}

fn line(corners: &[(f32, f32); 4], colour: Hsla, origin: Point<Pixels>, window: &mut Window) {
    if let Some(path) = outline(corners, PathBuilder::stroke(px(1.)), origin) {
        window.paint_path(path, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    fn leaf(turned: f32) -> Leaf {
        Leaf { x: 720., y: 407., w: 436., h: 654., turned }
    }

    #[test]
    fn closed_and_open_it_is_a_rectangle() {
        let near =
            |a: [(f32, f32); 4], b: [(f32, f32); 4]| a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01);
        assert!(near(leaf(0.).piece(0., 1.), [(720., 80.), (1156., 80.), (1156., 734.), (720., 734.)]));
        assert!(near(leaf(1.).piece(0., 1.), [(720., 80.), (284., 80.), (284., 734.), (720., 734.)]));
    }

    #[test]
    fn the_free_edge_is_a_little_higher_than_the_fold() {
        let higher = |turned: f32| leaf(turned).at(1.).1 / leaf(turned).at(0.).1 - 1.;
        assert!((0.06..0.09).contains(&higher(0.5)) && higher(0.25) > 0.05 && higher(0.) < 1e-6);
        assert!((leaf(0.5).at(1.).0 - 720.).abs() < 0.01);
        // It goes on in one direction; only where it begins to come nearer nobody sees that it goes out by a pixel.
        let edges: Vec<f32> = (0..=100).map(|i| leaf(i as f32 / 100.).at(1.).0).collect();
        assert!(edges.windows(2).all(|pair| pair[1] < pair[0] + 1.), "{edges:?}");
    }

    #[test]
    fn every_place_belongs_to_one_part_of_the_picture() {
        for turned in [0., 0.1, 0.3, 0.45, 0.6, 0.9, 1.] {
            let leaf = leaf(turned);
            for i in 0..=20 {
                let share = i as f32 / 20.;
                assert!((leaf.share(leaf.at(share).0) - share).abs() < 1e-3, "{turned}: {share}");
            }
        }
    }
}
