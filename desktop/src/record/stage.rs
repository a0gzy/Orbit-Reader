//! What is seen in a film at a moment: where the camera stands, where the window lies in the picture, words, the rings of the mouse.
//! Seconds of the film go in, places in its pixels come out; nothing here draws.
use orbit_film::{Box4, Picture, Place};
use std::sync::Arc;

/// From 0 to 1 as a hand goes: it starts and ends without a jerk.
pub fn soft(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * t * (t * (6. * t - 15.) + 10.)
}

fn mix(a: f32, b: f32, share: f32) -> f32 {
    a + (b - a) * share
}

/// The camera looks at a point of the window, in design units, and stands so near: 1 shows the whole window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl View {
    /// On the way to another view. The size goes evenly for the eye, and one point of the window stays where it is all the way.
    fn toward(self, to: Self, share: f32) -> Self {
        let zoom = self.zoom * (to.zoom / self.zoom).powf(share);
        let whole = 1. / self.zoom - 1. / to.zoom;
        // Without a change of the size it is a plain way; in between, a little of both.
        let turned = (whole.abs() * 8.).min(1.);
        let fixed = if whole.abs() > 1e-4 { (1. / self.zoom - 1. / zoom) / whole } else { share };
        let part = mix(share, fixed, turned);
        Self { x: mix(self.x, to.x, part), y: mix(self.y, to.y, part), zoom }
    }
}

/// Something that goes from one value to another within some seconds.
#[derive(Clone, Copy, Debug)]
struct Way<T> {
    from: T,
    to: T,
    begun: f64,
    lasts: f64,
}

impl<T: Copy> Way<T> {
    fn rests(at: T) -> Self {
        Self { from: at, to: at, begun: 0., lasts: 0. }
    }

    fn share(&self, t: f64) -> f32 {
        if self.lasts <= 0. { 1. } else { soft(((t - self.begun) / self.lasts) as f32) }
    }
}

/// Words that are drawn already, and when they are seen.
#[derive(Clone)]
pub struct Words {
    pub picture: Arc<Picture>,
    /// Middle of the words, in the film.
    pub at: (f32, f32),
    pub begun: f64,
    pub lasts: f64,
    /// Seconds in which they come and go; 0 for those that are there from the beginning or stay to the end.
    pub comes: f64,
    pub goes: f64,
    /// Darkens the picture behind them: the height where that begins and where it is darkest.
    pub shade: Option<(f32, f32)>,
    /// The window makes room for them: 1 upwards, -1 downwards.
    pub room: f32,
}

impl Words {
    /// How much they are seen, and how much of the way up they have still to go.
    fn seen(&self, t: f64) -> f32 {
        let t = t - self.begun;
        let end = |passed: f64, time: f64| if time <= 0. { 1. } else { soft((passed / time) as f32) };
        if t < 0. || t > self.lasts { 0. } else { end(t, self.comes).min(end(self.lasts - t, self.goes)) }
    }
}

/// Everything that a picture of the film needs besides the window itself, ready to be drawn on another thread.
#[derive(Clone, Default)]
pub struct Shot {
    /// Where the corner of the window lies, and its place without the parts outside; `seen` from 0 to 1.
    pub place: Option<(Place, Box4, f32)>,
    pub corner: f32,
    pub shadow: (f32, f32, f32),
    /// Height where the shade begins and is darkest, how dark.
    pub shades: Vec<(f32, f32, f32)>,
    /// Middle, radius, width, how much it is seen.
    pub rings: Vec<((f32, f32), f32, f32, f32)>,
    /// Picture, its corner in the film, its size, how much it is seen.
    pub sprites: Vec<(Arc<Picture>, Place, f32)>,
}

pub struct Stage {
    /// The film, and the content of the window, in pixels; pixels of the window for one design unit.
    film: (f32, f32),
    window: (f32, f32),
    unit: f32,
    camera: Way<View>,
    fade: Way<f32>,
    arrow: Way<f32>,
    /// The mouse goes down, and up again.
    held: Way<f32>,
    presses: Vec<f64>,
    words: Vec<Words>,
}

/// Part of the film that the window fills when all of it is seen.
const FILLS: f32 = 0.86;
/// Height of the picture of the arrow in the whole view, for a film 1080 high; the arrow itself takes half of it.
const ARROW: f32 = 78.;
/// So far the whole window makes room for a line of words, in such a film.
const LIFT: f32 = 46.;
const RING: f64 = 0.55;

impl Stage {
    pub fn new(film: (f32, f32), window: (f32, f32), unit: f32) -> Self {
        let mut stage = Self {
            film,
            window,
            unit,
            camera: Way::rests(View { x: 0., y: 0., zoom: 1. }),
            fade: Way::rests(1.),
            arrow: Way::rests(1.),
            held: Way::rests(0.),
            presses: Vec::new(),
            words: Vec::new(),
        };
        stage.camera = Way::rests(stage.whole());
        stage
    }

    /// The view of the whole window.
    pub fn whole(&self) -> View {
        View { x: self.window.0 / self.unit / 2., y: self.window.1 / self.unit / 2., zoom: 1. }
    }

    /// Pixels of the film for one of the window in the whole view.
    fn base(&self) -> f32 {
        (self.film.0 / self.window.0).min(self.film.1 / self.window.1) * FILLS
    }

    /// The zoom at which a pixel of the window is one of the film: closer it is no longer quite sharp.
    pub fn sharp(&self) -> f32 {
        1. / self.base()
    }

    pub fn view(&self, t: f64) -> View {
        self.camera.from.toward(self.camera.to, self.camera.share(t))
    }

    pub fn look(&mut self, to: View, lasts: f64, t: f64) {
        self.camera = Way { from: self.view(t), to, begun: t, lasts };
    }

    /// Seconds until the camera stands still.
    pub fn looks_for(&self, t: f64) -> f64 {
        (self.camera.begun + self.camera.lasts - t).max(0.)
    }

    fn value(way: &Way<f32>, t: f64) -> f32 {
        mix(way.from, way.to, way.share(t))
    }

    /// The window comes out of the ground or goes into it.
    pub fn fade(&mut self, seen: bool, lasts: f64, t: f64) {
        self.fade = Way { from: Self::value(&self.fade, t), to: f32::from(seen), begun: t, lasts };
    }

    /// The arrow of the mouse: the program hides it too, while somebody only reads.
    pub fn arrow(&mut self, seen: bool, t: f64) {
        if self.arrow.to != f32::from(seen) {
            self.arrow = Way { from: Self::value(&self.arrow, t), to: f32::from(seen), begun: t, lasts: if seen { 0.12 } else { 0.35 } };
        }
    }

    pub fn press(&mut self, t: f64) {
        self.presses.retain(|begun| t - begun < RING);
        self.presses.push(t);
        self.held = Way { from: Self::value(&self.held, t), to: 1., begun: t, lasts: 0.09 };
    }

    pub fn release(&mut self, t: f64) {
        self.held = Way { from: Self::value(&self.held, t), to: 0., begun: t, lasts: 0.2 };
    }

    pub fn say(&mut self, words: Words, t: f64) {
        self.words.retain(|old| t < old.begun + old.lasts);
        // One line at a time: what is still there makes room.
        for old in &mut self.words {
            old.goes = old.goes.clamp(0.05, 0.25);
            old.lasts = old.lasts.min(t - old.begun + old.goes);
        }
        self.words.push(words);
    }

    /// The words that are there go now.
    pub fn hush(&mut self, t: f64) {
        for old in &mut self.words {
            old.goes = old.goes.max(0.3);
            old.lasts = old.lasts.min(t - old.begun + old.goes);
        }
    }

    /// Where the window lies at a moment. It never leaves more free room at a side than in the whole view.
    fn place(&self, t: f64, seen: f32) -> (Place, Box4) {
        let view = self.view(t);
        // It comes a little from the depth.
        let scale = self.base() * view.zoom * mix(0.965, 1., seen);
        let (w, h) = (self.window.0 * scale, self.window.1 * scale);
        let axis = |film: f32, size: f32, at: f32| {
            let free = (film * (1. - FILLS) / 2.).min(((film - self.base() * size / scale) / 2.).max(0.));
            let corner = film / 2. - at * self.unit * scale;
            // Whatever is smaller than the film stands in its middle.
            if size + 2. * free <= film + 0.5 { (film - size) / 2. } else { corner.clamp(film - free - size, free) }
        };
        // Only where all of it is seen; from near the words stand on the window.
        let near = ((view.zoom - 1.) / 0.3).clamp(0., 1.);
        let words: f32 = self.words.iter().map(|words| words.room * words.seen(t)).sum();
        let lift = words.clamp(-1., 1.) * (1. - near) * LIFT * self.film.1 / 1080.;
        let (x, y) = (axis(self.film.0, w, view.x), axis(self.film.1, h, view.y) - lift);
        (Place { x, y, scale }, Box4 { left: x, top: y, right: x + w, bottom: y + h })
    }

    /// Everything for the picture at this moment. `mouse`: its place in pixels of the window, none when it is not there.
    pub fn shot(&self, t: f64, mouse: Option<(f32, f32)>, arrow: &Arc<Picture>) -> Shot {
        let seen = Self::value(&self.fade, t);
        let (place, edges) = self.place(t, seen);
        let (zoom, unit) = (self.view(t).zoom, self.film.1 / 1080.);
        let mut shot = Shot {
            place: (seen > 0.).then_some((place, edges, seen)),
            corner: 17. * unit * zoom.powf(0.8),
            shadow: (54. * unit * zoom.sqrt(), 22. * unit * zoom.sqrt(), 0.62),
            ..Default::default()
        };
        for words in &self.words {
            let (w, h) = (words.picture.w as f32, words.picture.h as f32);
            // A title stands on the bare ground: it goes before the window comes, and comes when that has gone.
            let free = if words.room == 0. { soft(1. - seen * 1.8) } else { 1. };
            let seen = words.seen(t) * free;
            if seen > 0. {
                if let Some((from, to)) = words.shade {
                    // Only as far as the words lie on the window: the ground is quiet enough.
                    let reach = h * 0.3;
                    let over = if to > from { edges.bottom - (words.at.1 - reach) } else { words.at.1 + reach - edges.top };
                    shot.shades.push((from, to, 0.8 * seen * Self::value(&self.fade, t) * (over / (reach * 2.)).clamp(0., 1.)));
                }
                let y = words.at.1 - h / 2. + (1. - seen) * 12. * unit;
                shot.sprites.push((words.picture.clone(), Place { x: words.at.0 - w / 2., y, scale: 1. }, seen));
            }
        }
        if let Some((x, y)) = mouse.filter(|_| seen > 0.) {
            let tip = (place.x + x * place.scale, place.y + y * place.scale);
            let large = zoom.powf(0.55) * unit;
            for begun in &self.presses {
                let part = ((t - begun) / RING) as f32;
                if (0. ..1.).contains(&part) {
                    let out = 1. - (1. - part).powi(3);
                    shot.rings.push((tip, mix(10., 52., out) * large, mix(6., 2., out) * large, (1. - part).powf(1.4) * 0.95));
                }
            }
            let held = Self::value(&self.held, t);
            if held > 0. && self.held.to > 0. && self.presses.last().is_none_or(|begun| t - begun > 0.25) {
                let come = self.presses.last().map_or(1., |begun| soft(((t - begun - 0.25) / 0.2) as f32));
                shot.rings.push((tip, 17. * large, 3. * large, 0.7 * held * come));
            }
            let scale = ARROW / arrow.h as f32 * large * mix(1., 0.86, held);
            // The tip of the arrow does not lie in the corner of its picture: there is room for the shadow.
            let inset = super::words::TIP * arrow.h as f32 * scale;
            shot.sprites.push((arrow.clone(), Place { x: tip.0 - inset, y: tip.1 - inset, scale }, Self::value(&self.arrow, t) * seen));
        }
        shot
    }
}

/// A way of the hand through some places. Between two it is a little bent, as an arm turns; through more it is a smooth line.
#[derive(Debug)]
pub struct Path(Vec<(f32, f32)>);

/// Points on the line between two places.
const PIECES: usize = 24;

impl Path {
    pub fn new(places: &[(f32, f32)], bent: bool) -> Self {
        let mut line = Vec::new();
        match places {
            [from, to] => {
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let way = dx.hypot(dy);
                let bend = if bent { (way * 0.07).min(34.) } else { 0. };
                // The bow goes up, for a way straight up or down to the right.
                let side = if dx.abs() * 3. < dy.abs() { (1., 0.) } else { (-dy / way.max(1.) * dx.signum(), -dx.abs() / way.max(1.)) };
                line.extend((0..=PIECES).map(|n| {
                    let share = n as f32 / PIECES as f32;
                    let out = 4. * share * (1. - share) * bend;
                    (from.0 + dx * share + side.0 * out, from.1 + dy * share + side.1 * out)
                }));
            }
            places => {
                let at = |n: isize| places[n.clamp(0, places.len() as isize - 1) as usize];
                for n in 0..places.len().saturating_sub(1) as isize {
                    let (a, b, c, d) = (at(n - 1), at(n), at(n + 1), at(n + 2));
                    line.extend((0..PIECES).map(|k| {
                        let t = k as f32 / PIECES as f32;
                        let one = |a: f32, b: f32, c: f32, d: f32| {
                            b + 0.5 * t * (c - a + t * (2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a)))
                        };
                        (one(a.0, b.0, c.0, d.0), one(a.1, b.1, c.1, d.1))
                    }));
                }
                line.extend(places.last());
            }
        }
        Self(line)
    }

    /// A part of a circle: middle, radius, two angles in degrees, 0 at the top and going with the clock.
    pub fn circle((x, y): (f32, f32), radius: f32, from: f32, to: f32) -> Self {
        let count = ((to - from).abs() / 3.).ceil().max(2.) as usize;
        let place = |n: usize| {
            let (sin, cos) = mix(from, to, n as f32 / count as f32).to_radians().sin_cos();
            (x + radius * sin, y - radius * cos)
        };
        Self((0..=count).map(place).collect())
    }

    /// The place after this part of the whole length.
    pub fn at(&self, share: f32) -> (f32, f32) {
        let long = |pair: &[(f32, f32)]| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1);
        let mut left = self.0.windows(2).map(long).sum::<f32>() * share.clamp(0., 1.);
        for pair in self.0.windows(2) {
            let length = long(pair);
            if left <= length && length > 0. {
                let part = left / length;
                return (mix(pair[0].0, pair[1].0, part), mix(pair[0].1, pair[1].1, part));
            }
            left -= length;
        }
        self.0.last().copied().unwrap_or_default()
    }

    pub fn end(&self) -> (f32, f32) {
        self.0.last().copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage() -> Stage {
        Stage::new((1920., 1080.), (2560., 1440.), 1.6)
    }

    #[test]
    fn the_whole_window_stands_in_the_middle() {
        let stage = stage();
        let (place, edges) = stage.place(0., 1.);
        assert!((place.scale - 0.645).abs() < 1e-3, "{place:?}");
        assert!((edges.left - (1920. - edges.right)).abs() < 0.01 && (edges.top - (1080. - edges.bottom)).abs() < 0.01, "{edges:?}");
        assert!((stage.sharp() - 1.55).abs() < 0.01);
    }

    #[test]
    fn the_camera_comes_near_without_a_jerk_and_never_shows_only_ground() {
        let mut stage = stage();
        let corner = View { x: 1600., y: 900., zoom: 2. };
        stage.look(corner, 1., 5.);
        assert_eq!(stage.looks_for(5.25), 0.75);
        let mut last = stage.place(5., 1.).0;
        let mut steps = Vec::new();
        for n in 1..=60 {
            let (place, edges) = stage.place(5. + n as f64 / 60., 1.);
            assert!(edges.right >= 1920. * 0.93 - 0.1 && edges.bottom >= 1080. * 0.93 - 0.1, "{edges:?}");
            steps.push((place.x - last.x).hypot(place.y - last.y));
            last = place;
        }
        assert!(steps.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 6.), "{steps:?}");
        assert_eq!(stage.view(6.), corner);
        // To another place at the same size: a plain way.
        stage.look(View { x: 0., y: 900., zoom: 2. }, 2., 6.);
        assert!((stage.view(7.).x - 800.).abs() < 0.5 && stage.view(7.).zoom == 2.);
    }

    #[test]
    fn a_hand_goes_in_a_bow_and_arrives() {
        let path = Path::new(&[(100., 500.), (700., 300.)], true);
        assert_eq!((path.at(0.), path.at(1.), path.end()), ((100., 500.), (700., 300.), (700., 300.)));
        let (x, y) = path.at(0.5);
        let straight = 500. - (x - 100.) / 3.;
        assert!(straight - y > 15. && straight - y < 40., "{x},{y}");
        let straight = Path::new(&[(100., 500.), (700., 300.)], false).at(0.5);
        assert!((straight.0 - 400.).abs() < 0.1 && (straight.1 - 400.).abs() < 0.1);
        // Through three places, at even speed.
        let path = Path::new(&[(0., 0.), (100., 0.), (100., 100.)], true);
        let steps: Vec<f32> =
            (0..20).map(|n| (path.at(n as f32 / 20.), path.at((n + 1) as f32 / 20.))).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).collect();
        assert!(steps.iter().all(|step| (step - steps[0]).abs() < 1.5), "{steps:?}");
        let quarter = Path::circle((100., 100.), 50., 0., 90.);
        assert!((quarter.at(0.).1 - 50.).abs() < 0.01 && (quarter.end().0 - 150.).abs() < 0.01);
    }

    #[test]
    fn words_come_stay_and_make_room_for_others() {
        let mut stage = stage();
        let words = |begun: f64| Words {
            picture: Arc::new(Picture::new(10, 10)),
            at: (960., 980.),
            begun,
            lasts: 2.,
            comes: 0.3,
            goes: 0.3,
            shade: None,
            room: 0.,
        };
        stage.say(words(1.), 1.);
        let seen = |stage: &Stage, t: f64| stage.words.iter().map(|words| words.seen(t)).collect::<Vec<_>>();
        assert_eq!((seen(&stage, 1.)[0], seen(&stage, 2.)[0], seen(&stage, 3.1)[0]), (0., 1., 0.));
        stage.say(words(2.), 2.);
        let both = seen(&stage, 2.3);
        assert!(both[0] == 0. && both[1] == 1., "{both:?}");
    }
}
