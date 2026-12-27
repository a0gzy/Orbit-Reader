//! The orbit of the open book: what has been read is a lit arc, the chapters are ticks around it, and the dot can be taken
//! along to any of them. Shares are parts of the book, 0 to 1; one turn of the circle is the whole book.
use super::*;
use crate::book::{Chapter, Measure, Place};
use std::f32::consts::TAU;

/// Where the sky of the library stands: the orbit of the book, the outer one of its neighbours, the horizon under both.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sky {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub outer: f32,
    /// Cover in the middle.
    pub cover: (f32, f32),
}

impl Sky {
    pub fn of(room: Room) -> Self {
        // In a high window the orbit grows as far as the words on both sides leave room.
        let k = 1. + (room.high() * 0.0011).min(0.18 + room.wide() * 0.001);
        let x = room.middle(774.);
        // With three neighbours one of them stands at the far right of its orbit: the words beside it need their room too.
        let outer = if slots(room) > 2 { (376. * k).min(room.right(1146.) - x) } else { 376. * k };
        // Leave room above the lamp for the search field and below it for the horizon.
        Self { x, y: 272. + room.high() * 0.3, r: 207. * k, outer, cover: (212. * k, 318. * k) }
    }

    /// The outside of the ring in units of the sketch: here the ticks stand.
    pub fn way(&self) -> f32 {
        TAU * self.r
    }

    pub fn on_ring(&self, share: f32, out: f32) -> (f32, f32) {
        pt(self.x, self.y, self.r + out, share * 360.)
    }
}

/// The dot at another place than the reader is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Away {
    pub share: f32,
    /// It fell into the notch at the beginning of a chapter, which is here.
    begins: Option<Place>,
}

impl Away {
    /// Where the hand put it. Near the beginning of a chapter the dot falls into it.
    pub fn near(chapters: &[Chapter], share: f32, way: f32) -> Self {
        const NOTCH: f32 = 5.;
        let next = chapters.partition_point(|chapter| chapter.at <= share);
        let nearest = [next.checked_sub(1), Some(next)].into_iter().flatten().filter(|&i| i < chapters.len()).min_by(|&a, &b| {
            let far = |i: usize| (chapters[i].at - share).abs();
            far(a).total_cmp(&far(b))
        });
        match nearest.filter(|&i| (chapters[i].at - share).abs() * way < NOTCH) {
            Some(i) => Self::at(chapters, i),
            None => Self { share, begins: None },
        }
    }

    pub fn at(chapters: &[Chapter], chapter: usize) -> Self {
        let chapter = chapters.get(chapter);
        Self { share: chapter.map_or(0., |chapter| chapter.at), begins: chapter.map(|chapter| chapter.place) }
    }

    /// The share alone is not exact to the letter: a notch is the beginning of its own chapter, not the end of the one before.
    pub fn place(&self, measure: &Measure) -> Place {
        self.begins.unwrap_or_else(|| measure.place(self.share))
    }
}

/// The chapter to go to from a place, by one notch of the wheel. Back leads to the beginning of the same chapter first.
pub fn walked(from: Place, chapters: &[Chapter], forward: bool) -> usize {
    let next = chapters.partition_point(|chapter| chapter.place <= from);
    match forward {
        true => next.min(chapters.len().saturating_sub(1)),
        false if next > 0 && chapters[next - 1].place < from => next - 1,
        false => next.saturating_sub(2),
    }
}

/// Every so many chapters get a tick, a longer and a long one, as on a ruler: the smallest step that leaves room between two.
fn steps(chapters: usize, way: f32) -> [usize; 3] {
    const LEAST: f32 = 12.;
    const RULERS: [[usize; 3]; 5] = [[1, 5, 10], [5, 10, 50], [10, 50, 100], [50, 100, 500], [100, 500, 1000]];
    RULERS.into_iter().find(|ruler| way * ruler[0] as f32 / chapters.max(1) as f32 >= LEAST).unwrap_or([500, 1000, 5000])
}

/// The number under which a reader knows a chapter: in a series they often go on from volume to volume.
fn number(chapters: &[Chapter], i: usize) -> usize {
    chapters[i].heading.number.map_or(i + 1, |n| n as usize)
}

/// Between the orbit and its ticks.
const APART: f32 = 7.;

/// Length and light of the tick of a chapter; 0 for one that stands between two ticks.
fn length(steps: [usize; 3], i: usize, n: usize) -> (f32, f32) {
    match steps {
        [_, _, long] if i == 0 || n.is_multiple_of(long) => (9., 0.9),
        [_, middle, _] if n.is_multiple_of(middle) => (6., 0.7),
        [step, ..] if n.is_multiple_of(step) => (4., 0.55),
        _ => (0., 0.),
    }
}

/// The chapters with long ticks: where they are, their numbers.
pub fn round_chapters(chapters: &[Chapter], sky: &Sky) -> Vec<(f32, usize)> {
    let long = steps(chapters.len(), sky.way())[2];
    let all = chapters.iter().enumerate().map(|(i, chapter)| (chapter.at, number(chapters, i)));
    all.filter(|(_, n)| n.is_multiple_of(long)).collect()
}

fn tick(sky: &Sky, share: f32, length: f32) -> String {
    let ((x, y), (u, v)) = (sky.on_ring(share, APART), sky.on_ring(share, APART + length));
    format!("M{x} {y}L{u} {v}")
}

/// So near to the dot no tick has room.
const TOUCH: f32 = 14.;

/// From one place of the orbit to another the short way round, also over the top; negative against the clock.
pub fn apart(from: f32, to: f32) -> f32 {
    let way = to - from;
    way - way.round()
}

/// The chapters whose ticks would touch the dot: two pieces of the list, as the dot may stand at the top.
pub type Hidden = [(usize, usize); 2];

pub fn hidden(chapters: &[Chapter], sky: &Sky, dot: f32) -> Hidden {
    let (at, touch) = (|share: f32| chapters.partition_point(|chapter| chapter.at < share), TOUCH / sky.way());
    // The other side of the top is one turn away.
    let over = if dot < 0.5 { dot + 1. } else { dot - 1. };
    [dot, over].map(|dot| (at(dot - touch), at(dot + touch)))
}

/// The chapters whose ticks would lie under the percent.
pub fn covered(chapters: &[Chapter], sky: &Sky, label: &Label) -> Vec<usize> {
    let steps = steps(chapters.len(), sky.way());
    let lies = |(i, chapter): (usize, &Chapter)| {
        let half = length(steps, i, number(chapters, i)).0 / 2.;
        (half > 0. && label.is_near(sky.on_ring(chapter.at, APART + half), 7. + half)).then_some(i)
    };
    chapters.iter().enumerate().filter_map(lies).collect()
}

/// Ticks around the whole orbit, without those under the dot and under the percent beside it.
pub fn ticks(chapters: &[Chapter], sky: &Sky, hidden: Hidden, covered: &[usize], c: &Night) -> Drawing {
    let steps = steps(chapters.len(), sky.way());
    // Ticks of the same light are one path.
    let mut lines: Vec<(f32, String)> = Vec::new();
    for (i, chapter) in chapters.iter().enumerate() {
        let (length, light) = length(steps, i, number(chapters, i));
        if length == 0. || covered.contains(&i) || hidden.iter().any(|(from, to)| (*from..*to).contains(&i)) {
            continue;
        }
        let line = tick(sky, chapter.at, length);
        match lines.iter_mut().find(|(other, _)| *other == light) {
            Some((_, lines)) => *lines += &line,
            None => lines.push((light, line)),
        }
    }
    let mut out = Drawing::new();
    lines.iter().for_each(|(light, line)| _ = out.line(line, 1., c.quiet.opacity(*light)));
    out
}

/// Around the mouse every chapter shows, also those between the ticks, and they rise like a wave: so one of 257 can be hit.
/// The chapter itself is lit along the orbit.
/// `dot`: around it there are none.
pub fn wave(chapters: &[Chapter], sky: &Sky, at: f32, rise: f32, dot: f32, c: &Night) -> Drawing {
    const REACH: f32 = 62.;
    let mut out = Drawing::new();
    if rise <= 0. || chapters.is_empty() {
        return out;
    }
    let steps = steps(chapters.len(), sky.way());
    let here = chapter_at(chapters, at);
    for (i, chapter) in chapters.iter().enumerate() {
        let far = apart(chapter.at, at).abs() * sky.way() / REACH;
        if far >= 1. || apart(chapter.at, dot).abs() * sky.way() < TOUCH {
            continue;
        }
        let bell = (1. - far * far).powi(2) * rise;
        let base = length(steps, i, number(chapters, i)).0.max(4.);
        let light = if i == here { 1. } else { 0.2 + 0.6 * bell };
        let colour = if i == here { c.title } else { c.quiet };
        out.line(&tick(sky, chapter.at, base + 7. * bell), 1. + 0.5 * bell, colour.opacity(light * bell.sqrt()));
    }
    let end = chapters.get(here + 1).map_or(1., |next| next.at);
    out.line(&arc(sky.x, sky.y, sky.r, chapters[here].at * 360., (end * 360.).min(359.9)), 2.5, c.title.opacity(0.8 * rise));
    out
}

pub fn chapter_at(chapters: &[Chapter], share: f32) -> usize {
    chapters.partition_point(|chapter| chapter.at <= share).saturating_sub(1)
}

/// What has been read, and the dot. When it is taken away, the way between it and the reader stays seen, half as bright, with a
/// small ring at the place of the reader. `grip` is 1 under the mouse. `lamp`: the dot is drawn too; on its way from another screen it lies
/// over both of them.
pub fn trail(sky: &Sky, home: f32, dot: f32, grip: f32, lamp: bool, c: &Night) -> Drawing {
    let light = c.lamp;
    let mut out = Drawing::new();
    let away = (home - dot).abs() > 0.0005;
    let (from, to) = if home < dot { (home, dot) } else { (dot, home) };
    let piece = |a: f32, b: f32| arc(sky.x, sky.y, sky.r, a * 360., (b * 360.).min(359.9));
    if away {
        out.line(&piece(from, to), 4., light.opacity(0.4));
    }
    if from > 0.0015 {
        // The light of the line on the air beside it, with ends as round as its own.
        for (wide, seen) in [(16., 0.07), (9., 0.1), (4., 1.)] {
            out.round(&piece(0., from), wide, light.opacity(seen));
        }
    }
    if away {
        let ring = sky.on_ring(home, 0.);
        out.dot(ring, 6., c.moon[1]).line(&circle(ring.0, ring.1, 5.), 2., light);
    }
    if lamp {
        let (at, (r, air)) = (sky.on_ring(dot, 0.), lamp_of(grip));
        air.iter().rev().for_each(|&(r, strong)| _ = out.dot(at, r, light.opacity(strong)));
        out.dot(at, r, light);
    }
    out
}

/// The size of the lamp, and the light on the air around it.
pub fn lamp_of(grip: f32) -> (f32, [(f32, f32); 2]) {
    (7.5 + 0.8 * grip, [(16. + 4. * grip, 0.2 + 0.08 * grip), (26. + 4. * grip, 0.07)])
}

/// The whole orbit in the light of the lamp: a book has come here.
pub fn whole(sky: &Sky, light: f32, c: &Night) -> Drawing {
    let (ring, mut out) = (circle(sky.x, sky.y, sky.r), Drawing::new());
    out.line(&ring, 16., c.lamp.opacity(0.1 * light)).line(&ring, 4., c.lamp.opacity(light));
    out
}

/// Disc and orbit, and a piece of the outer orbit that fades towards the bar. The orbit of a book that is not here is dashed. `ring`: the orbit
/// is drawn too; it may be on its way to another screen.
pub fn disc(sky: &Sky, here: bool, ring: bool, c: &Night) -> Drawing {
    let mut out = Drawing::new();
    // It begins behind the bar, wherever the sky hangs.
    let from = ((sky.y - 44.) / sky.outer).clamp(-1., 1.).acos().to_degrees();
    let (top, bottom) = (pt(sky.x, sky.y, sky.outer, from).1, sky.y + sky.outer * 0.866);
    let share = |y: f32| ((y - top) / (bottom - top)).clamp(0., 1.);
    let fade =
        linear_gradient(180., linear_color_stop(c.line.opacity(0.), share(50.)), linear_color_stop(c.line.opacity(0.4), share(110.)));
    out.line(&arc(sky.x, sky.y, sky.outer, from, 150.), 1., fade);
    out.fill(&circle(sky.x, sky.y, sky.r), down(c.moon[0], c.moon[1]));
    let line = circle(sky.x, sky.y, sky.r);
    match (ring, here) {
        (false, _) => {}
        (_, true) => _ = out.line(&line, 1., c.line.opacity(0.4)),
        _ => _ = out.dashed(&line, 1., 5., c.line.opacity(0.6)),
    }
    out
}

/// The percent beside the dot: the letters themselves, without the air of their line. It always stands outside of the orbit, at the side
/// where the orbit falls away; over the dot there is the bar of the window, under it the horizon.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Label {
    /// Left of the orbit.
    pub left: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Between the dot and its percent, and between that and the orbit, the bar, the horizon.
const BESIDE: f32 = 22.;
const AIR: f32 = 6.;
const UNDER_BAR: f32 = BAR + AIR + 5.;

impl Label {
    /// Beside a dot, for words of this size. `horizon`: how high the ground lies there.
    pub fn of(sky: &Sky, dot: f32, (w, h): (f32, f32), horizon: impl Fn(f32) -> f32) -> Self {
        let (dx, dy) = sky.on_ring(dot, 0.);
        // A finished book tells it on the right side, as one that has just begun.
        let left = dot > 0.5 && dot < 0.995;
        let side = if left { -1. } else { 1. };
        let (above, r) = (dy < sky.y, sky.r + AIR);
        let mut found = Self { left, x: 0., y: 0., w, h };
        // Near the top and near the bottom it goes on along the orbit until there is room for it.
        for step in 0..160 {
            let near = dx + side * (BESIDE + step as f32);
            let beside = (near - sky.x) * side;
            // How far the orbit reaches at the nearer end of the words.
            let bow = if beside >= r { 0. } else { (r * r - beside.max(0.).powi(2)).sqrt() };
            let far = near + side * w;
            let ground = [near, far].map(&horizon).into_iter().fold(f32::MAX, f32::min) - AIR - h;
            let (low, high) = match above {
                true => (UNDER_BAR, if bow > 0. { sky.y - bow - h } else { ground }),
                false => (if bow > 0. { sky.y + bow } else { UNDER_BAR }, ground),
            };
            let middle = dy - h / 2. + (dy - sky.y) / sky.r * 8.;
            (found.x, found.y) = (if left { near - w } else { near }, middle.max(low).min(high));
            if low <= high {
                break;
            }
        }
        found
    }

    /// Whether a point lies on it or this near to it.
    pub fn is_near(&self, (x, y): (f32, f32), far: f32) -> bool {
        (self.x - far..self.x + self.w + far).contains(&x) && (self.y - far..self.y + self.h + far).contains(&y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::book::Heading;

    fn chapters(count: usize, first: u32) -> std::rc::Rc<[Chapter]> {
        Chapter::list((0..count).map(|i| (Heading { number: Some(first + i as u32), ..Heading::default() }, 6000 + i % 7 * 900, 1000)))
    }

    #[test]
    fn many_chapters_get_few_ticks() {
        let way = TAU * 214.;
        assert_eq!([1, 35, 97, 0].map(|n| steps(n, way)[0]), [1; 4]);
        assert_eq!((steps(257, way), steps(1200, way), steps(9999, way)[0]), ([5, 10, 50], [50, 100, 500], 100));
        // Chapters keep their numbers from volume to volume: the round ones among them are marked.
        let sky = Sky::of(Room { w: 1440., h: 900. });
        let round = round_chapters(&chapters(257, 230), &sky);
        assert_eq!(round.iter().map(|mark| mark.1).collect::<Vec<_>>(), [250, 300, 350, 400, 450]);
        assert_eq!((length([5, 10, 50], 0, 231).0, length([5, 10, 50], 3, 231).0), (9., 0.));
    }

    #[test]
    fn the_top_is_no_border_for_the_short_way() {
        assert!((apart(0.98, 0.01) - 0.03).abs() < 1e-5 && (apart(0.01, 0.98) + 0.03).abs() < 1e-5);
        assert_eq!((apart(0., 1.), apart(0.25, 0.5)), (0., 0.25));
        let (list, sky) = (chapters(257, 1), Sky::of(Room { w: 1440., h: 900. }));
        // A dot at the top hides ticks on both sides of it, the same for a book that is not begun and a finished one.
        let gone = |dot| hidden(&list, &sky, dot).iter().map(|(from, to)| to - from).sum::<usize>();
        assert_eq!((gone(0.), gone(1.)), (6, 6));
        assert!((5..=6).contains(&gone(0.4)));
    }

    #[test]
    fn a_dot_falls_into_the_notch_of_its_chapter() {
        let list = chapters(257, 230);
        let measure = Measure::new(&list);
        let way = TAU * 214.;
        // So many chapters leave no room between two notches: every place is the beginning of a chapter, of the nearest one.
        for (i, chapter) in list.iter().enumerate() {
            let away = Away::near(&list, chapter.at + 1. / way, way);
            assert_eq!(away.place(&measure), Place { chapter: i, offset: 0 });
        }
        let few = chapters(8, 1);
        let free = Away::near(&few, few[3].at + 0.05, way);
        assert!(free.begins.is_none() && free.place(&Measure::new(&few)).chapter == 3 && free.share == few[3].at + 0.05);
        assert_eq!(Away::near(&few, few[3].at - 4. / way, way).begins, Some((3, 0).into()));
        assert_eq!(Away::near(&[], 0.3, way), Away { share: 0.3, begins: None });
    }

    #[test]
    fn the_wheel_walks_by_chapters() {
        let at = |chapter, offset| Place { chapter, offset };
        let nine = chapters(9, 1);
        let walked = |from, forward| walked(from, &nine, forward);
        assert_eq!((walked(at(3, 50), true), walked(at(3, 50), false), walked(at(3, 0), false)), (4, 3, 2));
        assert_eq!((walked(at(8, 0), true), walked(at(0, 0), false), super::walked(at(0, 0), &[], true)), (8, 0, 0));
        // Several chapters in one file.
        let one = [0, 400, 900].map(|offset| Chapter { place: at(0, offset), ..Chapter::default() });
        let walked = |from, forward| super::walked(from, &one, forward);
        assert_eq!([walked(at(0, 0), true), walked(at(0, 500), true), walked(at(0, 950), true)], [1, 2, 2]);
        assert_eq!([walked(at(0, 500), false), walked(at(0, 400), false), walked(at(0, 0), false)], [1, 0, 0]);
    }

    /// Outside of the orbit, under the bar, over the horizon, beside the words of the book, and never far from its dot.
    #[test]
    fn the_percent_always_has_its_own_place() {
        for room in [Room { w: 1440., h: 900. }, Room { w: 1674., h: 900. }, Room { w: 1440., h: 1200. }] {
            let (sky, horizon) = (Sky::of(room), Horizon::of(room, 0.));
            let mut last: Option<Label> = None;
            for step in 5..=1000 {
                let dot = step as f32 / 1000.;
                let label = Label::of(&sky, dot, (if step == 1000 { 88. } else { 68. }, 28.), |x| horizon.y(x));
                let Label { left, x, y, w, h } = label;
                let inside = (sky.x.clamp(x, x + w), sky.y.clamp(y, y + h));
                let near = polar(sky.x, sky.y, inside.0, inside.1).0;
                assert!(near >= sky.r + AIR - 0.6, "{room:?} {step}: {near} at the orbit {label:?}");
                let ground = horizon.y(x).min(horizon.y(x + w));
                assert!(y >= UNDER_BAR - 0.1 && y + h <= ground - AIR + 0.6, "{room:?} {step}: {label:?}, the ground at {ground}");
                assert!(x >= MARGIN + Library::width_of_words(room), "{room:?} {step}: {label:?} on the words");
                let (dx, dy) = sky.on_ring(dot, 0.);
                let way = (dx - dx.clamp(x, x + w)).hypot(dy - dy.clamp(y, y + h));
                // A finished book tells it on the other side of the top.
                let most = if step < 995 { 104. } else { 118. };
                assert!((14. ..most).contains(&way), "{room:?} {step}: {way} from its dot, {label:?}");
                // It goes with the dot and does not jump, but from side to side.
                if let Some(last) = last.filter(|last| last.left == left && last.w == w) {
                    assert!((last.x - x).hypot(last.y - y) < 9., "{room:?} {step}: from {last:?} to {label:?}");
                }
                last = Some(label);
            }
        }
    }
}
