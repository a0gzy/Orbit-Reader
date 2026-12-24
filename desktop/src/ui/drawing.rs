//! Vector pictures: SVG path strings turned into paths of gpui, arcs, icons. All numbers are design units.
use super::{px, scale};
use gpui::*;
use std::{cell::RefCell, rc::Rc};

/// Point on a circle; 0 degrees is up, clockwise.
pub fn pt(cx: f32, cy: f32, r: f32, deg: f32) -> (f32, f32) {
    let a = deg.to_radians();
    (cx + r * a.sin(), cy - r * a.cos())
}

/// The other way round: distance from the middle and the angle of a point, 0 up, clockwise, below 360.
pub fn polar(cx: f32, cy: f32, x: f32, y: f32) -> (f32, f32) {
    let (dx, dy) = (x - cx, y - cy);
    ((dx * dx + dy * dy).sqrt(), dx.atan2(-dy).to_degrees().rem_euclid(360.))
}

pub fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> String {
    let ((x, y), (u, v)) = (pt(cx, cy, r, from), pt(cx, cy, r, to));
    format!("M{x} {y}A{r} {r} 0 {} 1 {u} {v}", (to - from > 180.) as u8)
}

pub fn circle(cx: f32, cy: f32, r: f32) -> String {
    format!("M{} {cy}A{r} {r} 0 1 1 {} {cy}A{r} {r} 0 1 1 {} {cy}Z", cx - r, cx + r, cx - r)
}

/// A piece of a circle as curves with one point beside them, each as the point and the end. With pieces of 45 degrees, as everybody makes
/// them, a circle stands out by a third of a percent between their ends: a ring over half of the window is an octagon then. These are so short
/// that nothing of it is wrong by more than a hundredth of a pixel; `r` and the ends are pixels of the window.
fn bows((x0, y0): (f32, f32), (x1, y1): (f32, f32), r: f32, large: bool, clockwise: bool) -> Vec<[(f32, f32); 2]> {
    let [x0, y0, x1, y1, r] = [x0, y0, x1, y1, r].map(f64::from);
    let (dx, dy) = (x1 - x0, y1 - y0);
    let far = dx.hypot(dy);
    if far <= 0. || r <= 0. {
        return Vec::new();
    }
    // A circle that is too small for its ends grows until it reaches both.
    let r = r.max(far / 2.);
    let (high, side) = ((r * r - far * far / 4.).max(0.).sqrt() / far, if large == clockwise { -1. } else { 1. });
    let (x, y) = ((x0 + x1) / 2. - side * dy * high, (y0 + y1) / 2. + side * dx * high);
    let (from, to) = ((y0 - y).atan2(x0 - x), (y1 - y).atan2(x1 - x));
    let whole = std::f64::consts::TAU;
    let turn = if clockwise { (to - from).rem_euclid(whole) } else { -(from - to).rem_euclid(whole) };
    // Half a piece of the angle a is wrong by r * a^4 / 8 in its middle.
    let half = (0.08 / r).powf(0.25).min(std::f64::consts::FRAC_PI_8);
    let count = (turn.abs() / (2. * half)).ceil().max(1.) as usize;
    let half = turn / count as f64 / 2.;
    let at = |r: f64, a: f64| ((x + r * a.cos()) as f32, (y + r * a.sin()) as f32);
    let piece = |i: usize| {
        let a = from + turn * i as f64 / count as f64;
        [at(r / half.cos(), a + half), if i + 1 == count { (x1 as f32, y1 as f32) } else { at(r, a + 2. * half) }]
    };
    (0..count).map(piece).collect()
}

fn numbers(text: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if c == ' ' || c == ',' || (c == '-' && i > start && !text[..i].ends_with('e')) {
            if i > start {
                out.push(text[start..i].parse().unwrap_or(0.));
            }
            start = if c == '-' { i } else { i + 1 };
        }
    }
    out
}

/// Understands the absolute commands M L H V Q C A Z. `crisp`: every point goes to the middle of a pixel of the screen
/// (so many of them make one of ours), so that thin straight lines are one row of pixels and not two pale ones.
fn trace(path: &mut PathBuilder, d: &str, origin: Point<Pixels>, scale: f32, crisp: Option<f32>) {
    let at = |x: f32, y: f32| {
        let at = origin + point(gpui::px(x * scale), gpui::px(y * scale));
        crisp.map_or(at, |device| at.map(|v| gpui::px(((f32::from(v) * device).floor() + 0.5) / device)))
    };
    let (mut x, mut y) = (0., 0.);
    let mut rest = d;
    while let Some(command) = rest.chars().next() {
        rest = &rest[1..];
        let end = rest.find(|c: char| c.is_ascii_alphabetic() && c != 'e').unwrap_or(rest.len());
        let n = numbers(&rest[..end]);
        rest = &rest[end..];
        match command {
            'M' | 'L' => {
                for (i, p) in n.as_chunks::<2>().0.iter().enumerate() {
                    (x, y) = (p[0], p[1]);
                    if command == 'M' && i == 0 { path.move_to(at(x, y)) } else { path.line_to(at(x, y)) }
                }
            }
            'H' | 'V' => {
                for &v in &n {
                    if command == 'H' {
                        x = v
                    } else {
                        y = v
                    }
                    path.line_to(at(x, y));
                }
            }
            'Q' => {
                for p in n.as_chunks::<4>().0.iter() {
                    (x, y) = (p[2], p[3]);
                    path.curve_to(at(x, y), at(p[0], p[1]));
                }
            }
            'C' => {
                for p in n.as_chunks::<6>().0.iter() {
                    (x, y) = (p[4], p[5]);
                    path.cubic_bezier_to(at(x, y), at(p[0], p[1]), at(p[2], p[3]));
                }
            }
            'A' => {
                for p in n.as_chunks::<7>().0.iter() {
                    debug_assert!(p[0] == p[1], "only circles, no ellipses: {d}");
                    let from = at(x, y);
                    (x, y) = (p[5], p[6]);
                    let pair = |at: Point<Pixels>| (f32::from(at.x), f32::from(at.y));
                    for [beside, end] in bows(pair(from), pair(at(x, y)), p[0] * scale, p[3] != 0., p[4] != 0.) {
                        let point = |(x, y): (f32, f32)| point(gpui::px(x), gpui::px(y));
                        path.curve_to(point(end), point(beside));
                    }
                }
            }
            'Z' => path.close(),
            _ => debug_assert!(false, "path command {command}"),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Pen {
    Fill,
    Line(f32),
    Dashed(f32, f32),
    /// A line with round ends.
    Round(f32),
}

impl Pen {
    fn builder(self, scale: f32) -> PathBuilder {
        let line = |width: f32| PathBuilder::stroke(gpui::px(width * scale));
        match self {
            Pen::Fill => PathBuilder::fill(),
            Pen::Line(width) => line(width),
            Pen::Dashed(width, dash) => line(width).dash_array(&[gpui::px(dash * scale), gpui::px(dash * scale)]),
            Pen::Round(width) => line(width).with_style(PathStyle::Stroke(StrokeOptions {
                line_width: width * scale,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            })),
        }
    }
}

type Built = (Point<Pixels>, f32, Vec<(Path, Background)>);

/// Paths with their paint, described once in design units. The paths of gpui are made when it is painted first and
/// again only when its place or the size of the window changed, so a drawing may be kept as long as its content holds.
#[derive(Default)]
pub struct Drawing {
    at: (f32, f32),
    parts: Vec<(Pen, String, Background)>,
    built: RefCell<Option<Built>>,
}

impl Drawing {
    pub fn new() -> Self {
        Self::default()
    }

    /// Its own coordinates start at this point of the element it is shown in.
    pub fn at(x: f32, y: f32) -> Self {
        Self { at: (x, y), ..Self::default() }
    }

    fn add(&mut self, pen: Pen, d: &str, paint: impl Into<Background>) -> &mut Self {
        if !d.is_empty() {
            self.parts.push((pen, d.to_owned(), paint.into()));
            self.built.take();
        }
        self
    }

    /// A gradient spans the bounds of its own path, not the window.
    pub fn fill(&mut self, d: &str, paint: impl Into<Background>) -> &mut Self {
        self.add(Pen::Fill, d, paint)
    }

    pub fn line(&mut self, d: &str, width: f32, paint: impl Into<Background>) -> &mut Self {
        self.add(Pen::Line(width), d, paint)
    }

    pub fn dashed(&mut self, d: &str, width: f32, dash: f32, paint: impl Into<Background>) -> &mut Self {
        self.add(Pen::Dashed(width, dash), d, paint)
    }

    /// A line with round ends.
    pub fn round(&mut self, d: &str, width: f32, paint: impl Into<Background>) -> &mut Self {
        self.add(Pen::Round(width), d, paint)
    }

    pub fn dot(&mut self, (x, y): (f32, f32), r: f32, paint: impl Into<Background>) -> &mut Self {
        self.add(Pen::Fill, &circle(x, y, r), paint)
    }

    /// Paints it, its corner at a point of the window. For a canvas of your own; otherwise `show`.
    pub fn paint(&self, origin: Point<Pixels>, window: &mut Window) {
        let mut built = self.built.borrow_mut();
        if built.as_ref().is_none_or(|b| b.0 != origin || b.1 != scale()) {
            let start = origin + point(px(self.at.0), px(self.at.1));
            let make = |(pen, d, paint): &(Pen, String, Background)| {
                let mut path = pen.builder(scale());
                trace(&mut path, d, start, scale(), None);
                path.build().ok().map(|path| (path, *paint))
            };
            *built = Some((origin, scale(), self.parts.iter().filter_map(make).collect()));
        }
        for (path, paint) in built.iter().flat_map(|b| &b.2) {
            window.paint_path(path.clone(), *paint);
        }
    }

    /// The drawing as an element over the whole parent; it takes no mouse events.
    pub fn show(self: &Rc<Self>) -> impl IntoElement + use<> {
        let this = self.clone();
        canvas(|_, _, _| (), move |bounds, _, window, _| this.paint(bounds.origin, window)).absolute().top_0().left_0().size_full()
    }
}

/// A line icon drawn on a square grid of this size; `solid` also fills it.
pub fn icon_on(grid: f32, d: &'static str, size: f32, pen: f32, color: impl Into<Hsla>, solid: bool) -> impl IntoElement {
    glyph(grid, d, size, pen, Some(color.into()), solid)
}

/// A line icon in the colour of the words around it, so it follows the `hover` of its button.
pub fn sign(d: &'static str, size: f32, pen: f32) -> impl IntoElement {
    glyph(20., d, size, pen, None, false)
}

pub fn sign_on(grid: f32, d: &'static str, size: f32, pen: f32) -> impl IntoElement {
    glyph(grid, d, size, pen, None, false)
}

/// The signs of the window: straight lines, one pixel of the screen wide.
pub(super) fn thin_sign(d: &'static str, size: f32) -> impl IntoElement {
    Glyph { crisp: true, ..glyph(20., d, size, 1., None, false) }
}

fn glyph(grid: f32, d: &'static str, size: f32, pen: f32, color: Option<Hsla>, solid: bool) -> Glyph {
    Glyph { grid, d, size, pen, color, solid, crisp: false }
}

/// An element of its own because of the colour: only while elements are laid out does gpui know that of the words around
/// (with the `hover` of a button), also inside of a layer; when such a one is painted, it has forgotten.
struct Glyph {
    grid: f32,
    d: &'static str,
    size: f32,
    pen: f32,
    color: Option<Hsla>,
    solid: bool,
    crisp: bool,
}

impl Element for Glyph {
    type RequestLayoutState = Hsla;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Hsla) {
        let side = px(self.size).into();
        let style = Style { size: size(side, side), flex_shrink: 0., ..Default::default() };
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        (window.request_layout(style, [], cx), color)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Hsla,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        color: &mut Hsla,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        let unit = self.size / self.grid * scale();
        let device = window.scale_factor();
        // As many whole pixels as the scale of the screen asks for.
        let pen = if self.crisp { Pen::Line((scale() * device).round().max(1.) / device / unit) } else { Pen::Round(self.pen) };
        for pen in [self.solid.then_some(Pen::Fill), Some(pen)].into_iter().flatten() {
            let mut path = pen.builder(unit);
            trace(&mut path, self.d, bounds.origin, unit, self.crisp.then_some(device));
            if let Ok(path) = path.build() {
                window.paint_path(path, *color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    #[test]
    fn numbers_of_a_path() {
        assert_eq!(numbers("10 -2.5,3-4"), [10., -2.5, 3., -4.]);
        assert_eq!(numbers("1e-6 2"), [1e-6, 2.]);
        assert!(numbers("").is_empty());
    }

    #[test]
    fn there_and_back_on_a_circle() {
        for deg in [0., 33., 90., 179., 270., 359.] {
            let (x, y) = pt(760., 282., 214., deg);
            let (r, back) = polar(760., 282., x, y);
            assert!((r - 214.).abs() < 0.01 && (back - deg).abs() < 0.01, "{deg}: {back}");
        }
    }

    /// The ring of the library at 1920, the orbit of the settings, the horizon, a dot: every point of them lies on its circle.
    #[test]
    fn circles_are_round_at_every_size() {
        for (r, from, to) in [(330., 0., 122.), (330., 0., 359.9), (1300., 20., 160.), (9000., -6., 6.), (7., 0., 180.), (2., 10., 200.)] {
            let (x, y) = (774., 272.);
            let (start, end) = (pt(x, y, r, from), pt(x, y, r, to));
            for clockwise in [true, false] {
                let (start, end) = if clockwise { (start, end) } else { (end, start) };
                let pieces = bows(start, end, r, to - from > 180., clockwise);
                assert_eq!(pieces.last().unwrap()[1], end);
                let (mut last, mut length) = (start, 0.);
                for [beside, next] in pieces {
                    for i in 0..=16 {
                        let t = i as f32 / 16.;
                        let along = |a: f32, b: f32, c: f32| (1. - t) * (1. - t) * a + 2. * t * (1. - t) * b + t * t * c;
                        let (u, v) = (along(last.0, beside.0, next.0), along(last.1, beside.1, next.1));
                        assert!((polar(x, y, u, v).0 - r).abs() < 0.02, "{r} from {from} to {to}: {}", polar(x, y, u, v).0);
                    }
                    length += (next.0 - last.0).hypot(next.1 - last.1);
                    last = next;
                }
                let whole = r * (to - from).to_radians();
                assert!((length / whole - 1.).abs() < 0.04, "{r}: {length} is not {whole}");
            }
        }
        // Two points and nothing between them, and a circle that has to grow to reach both.
        assert!(bows((3., 3.), (3., 3.), 5., false, true).is_empty());
        assert!(bows((0., 0.), (10., 0.), 1., false, true).iter().all(|piece| piece[1].1 < 0.01));
    }

    #[test]
    fn a_long_arc_takes_the_long_way() {
        assert!(arc(0., 0., 1., 0., 200.).contains("0 1 1") && arc(0., 0., 1., 0., 20.).contains("0 0 1"));
    }
}
