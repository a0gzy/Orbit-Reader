//! The chapters on the horizon as arithmetic: how wide every chapter is, and how a magnifying glass opens the narrow ones.
//!
//! The glass is a glass and not a new order of things: what lies under its middle stays where it is, and so does everything far from
//! it. The room for the wide chapters is taken from those around them. So the chapter somebody aims at is the one that opens. The place
//! where the reader is does not move either, wherever the glass goes.

/// A book with fewer chapters than this gets a visible gap between them, as in the sketch.
const ROOMY: usize = 60;
/// Narrower than this no chapter is drawn when there is room.
const LEAST: f32 = 4.;
/// Width to which the glass opens a chapter: a number of three digits has room.
const OPEN: f32 = 36.;
/// So many chapters on each side of the middle are wide open, and after so many nothing is left of the glass. Chapters count and not their
/// widths: the one that is being read is as wide as eight others in a long book, and those beside it shall open too.
const FLAT: f32 = 1.6;
const REACH: f32 = 7.5;
/// With less room than this to one end of the ribbon the glass reaches less far there: rather a few chapters wide open than many a little.
const FREE: f32 = 300.;
/// How far the squeezed part goes, and how much of its width may be taken at most.
const RIM: f32 = 560.;
const SQUEEZE: f32 = 0.65;

/// Between two chapters.
pub fn gap(chapters: usize) -> f32 {
    if chapters <= ROOMY { 2. } else { 1. }
}

/// Left edges of the chapters on a ribbon of this width, and its end: each is as wide as it is long, gap included, and at least as wide
/// as `opened` says.
pub fn edges(words: &[usize], width: f32, opened: impl Fn(usize) -> f32) -> Vec<f32> {
    let count = words.len().max(1) as f32;
    let common = (LEAST + gap(words.len())).min(width / count * 0.7);
    let least = |i: usize| common.max(opened(i));
    let mut widths = vec![0.; words.len()];
    // Those that would be too narrow get the least width, the others share what is left. Doing so may make others too narrow.
    let (mut free, mut sum) = (width, words.iter().map(|&w| w.max(1) as f32).sum::<f32>());
    loop {
        let narrow: Vec<usize> = (0..words.len()).filter(|&i| widths[i] == 0. && words[i].max(1) as f32 / sum * free < least(i)).collect();
        if narrow.is_empty() {
            break;
        }
        for i in narrow {
            widths[i] = least(i);
            free -= widths[i];
            sum -= words[i].max(1) as f32;
        }
    }
    for (width, &words) in widths.iter_mut().zip(words) {
        if *width == 0. {
            *width = words.max(1) as f32 / sum * free;
        }
    }
    summed(widths.into_iter(), width)
}

/// Running sums; the last one is exactly the end.
fn summed(widths: impl Iterator<Item = f32>, end: f32) -> Vec<f32> {
    let mut x = 0.;
    let mut out = vec![0.];
    out.extend(widths.map(|width| {
        x += width;
        x
    }));
    if let Some(last) = out.last_mut().filter(|last| **last > 0.) {
        *last = end;
    }
    out
}

/// The chapter at a place.
pub fn chapter_at(edges: &[f32], x: f32) -> usize {
    edges.partition_point(|&edge| edge <= x).saturating_sub(1).min(edges.len().saturating_sub(2))
}

/// How far a place lies in its chapter, 0 to 1.
pub fn within(edges: &[f32], x: f32) -> f32 {
    let i = chapter_at(edges, x);
    match (edges.get(i), edges.get(i + 1)) {
        (Some(from), Some(to)) if to > from => ((x - from) / (to - from)).clamp(0., 1.),
        _ => 0.,
    }
}

/// How much of the glass a chapter gets that is so many chapters away from its middle, with so much room on its side.
fn profile(away: f32, side: f32) -> f32 {
    let reach = (REACH - FLAT) * (side / FREE).clamp(0.1, 1.);
    let t = ((away - FLAT) / reach).clamp(0., 1.);
    0.5 + 0.5 * (t * std::f32::consts::PI).cos()
}

/// What happens to a piece of the ribbon: its width, how much the glass would like to add, how much could be taken.
#[derive(Clone, Copy, Default)]
struct Piece {
    own: f32,
    wish: f32,
    spare: f32,
}

/// Pieces of the chapters between two places that do not move.
struct Region {
    /// The chapter of the first piece.
    first: usize,
    pieces: Vec<Piece>,
}

impl Region {
    /// Widths of the pieces: as long as before all together, but what is near the glass has grown at the cost of the rest.
    fn opened(&self) -> Vec<f32> {
        let sum = |what: fn(&Piece) -> f32| self.pieces.iter().map(what).sum::<f32>();
        let (wish, spare) = (sum(|p| p.wish), sum(|p| p.spare));
        if wish <= 0. || spare <= 0. {
            return self.pieces.iter().map(|p| p.own).collect();
        }
        // Close to the ends of the ribbon there is less to take, so there the glass opens less.
        let granted = (spare * SQUEEZE / wish).min(1.);
        let taken = wish * granted / spare;
        self.pieces.iter().map(|p| p.own + p.wish * granted - p.spare * taken).collect()
    }
}

/// The same ribbon under a glass whose middle is at `glass`; `power` goes from 0, no glass, to 1. The other place that stays where it is
/// is `pin`: the lamp stands there and says "here am I", so the chapters open only at the cost of those on their own side of it. `firm`
/// tells how much a chapter keeps its width, 0 to 1, whatever happens around it.
pub fn magnified(edges: &[f32], glass: f32, pin: f32, power: f32, firm: impl Fn(usize) -> f32) -> Vec<f32> {
    let count = edges.len().saturating_sub(1);
    let end = edges.last().copied().unwrap_or(0.);
    if count == 0 || power <= 0. || end <= 0. {
        return edges.to_vec();
    }
    let (glass, pin) = (glass.clamp(0., end), pin.clamp(0., end));
    let middle = chapter_at(edges, glass) as f32 + within(edges, glass);
    let region = |from: f32, to: f32| {
        let (first, last) = (chapter_at(edges, from), chapter_at(edges, to));
        let piece = |i: usize| {
            let (left, right) = (edges[i].max(from), edges[i + 1].min(to));
            let (own, whole) = ((right - left).max(0.), edges[i + 1] - edges[i]);
            let (at, away) = ((left + right) / 2., ((left + right) / 2. - glass).abs());
            let (share, before) = if whole > 0. { (own / whole, (at - edges[i]) / whole) } else { (0., 0.) };
            let (near, soft) = (profile((i as f32 + before - middle).abs(), to - from), 1. - firm(i));
            let spare = own * (1. - near) * (1. - away / RIM).max(0.) * soft;
            Piece { own, wish: (OPEN - whole).max(0.) * near * power * share * soft, spare }
        };
        Region { first, pieces: (first..=last).map(piece).collect() }
    };
    // Close to the lamp the glass opens only away from it: between them there is hardly any room.
    let regions = [region(0., glass.min(pin)), region(glass.min(pin), glass.max(pin)), region(glass.max(pin), end)];
    let mut widths = vec![0.; count];
    for region in &regions {
        for (n, width) in region.opened().into_iter().enumerate() {
            widths[region.first + n] += width;
        }
    }
    summed(widths.into_iter(), end)
}

/// How far the mouse may go from the middle of the glass before it takes the glass along: inside of that nothing moves under
/// it, and every chapter can be hit at its large size. Towards the ends of the ribbon and towards the lamp the glass comes closer.
pub fn follow(glass: f32, mouse: f32, pin: f32, end: f32) -> f32 {
    const FREE: f32 = OPEN * 1.6;
    let (from, to) = if mouse < pin { (0., pin) } else { (pin, end) };
    let (left, right) = (FREE.min((mouse - from) * 0.5).max(0.), FREE.min((to - mouse) * 0.5).max(0.));
    glass.clamp(mouse - right, mouse + left)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: usize) -> f32 {
        0.
    }

    fn long() -> Vec<usize> {
        (0..257).map(|i| if i == 0 { 1 } else { 780 + (i * 7919) % 640 }).collect()
    }

    #[test]
    fn a_ribbon_fills_its_width() {
        for (words, width) in [(long(), 1440.), (vec![3900, 4700, 1, 5100], 1440.), (vec![5], 900.), (vec![700; 1500], 1440.)] {
            let edges = edges(&words, width, none);
            assert_eq!(edges.len(), words.len() + 1);
            assert!((edges[words.len()] - width).abs() < 0.01 && edges.windows(2).all(|e| e[1] > e[0]), "{width}");
        }
        assert_eq!(edges(&[], 1440., none), [0.]);
        // A cover without words can still be hit.
        let short = edges(&long(), 1440., none);
        assert!(short[1] >= 3.9 && short[2] - short[1] >= 3.9);
    }

    #[test]
    fn one_chapter_may_be_opened_at_the_cost_of_all_others() {
        let edges = edges(&long(), 1120., |i| if i == 40 { 36. } else { 0. });
        assert!((edges[41] - edges[40] - 36.).abs() < 0.01 && (edges[257] - 1120.).abs() < 0.01);
        assert!(edges.windows(2).all(|e| e[1] - e[0] > 2.9));
    }

    #[test]
    fn what_is_under_the_glass_stays_there_and_opens() {
        let plain = edges(&long(), 1440., none);
        for x in [300., 555.5, 1100.] {
            // The lamp far away from it.
            let seen = magnified(&plain, x, 0., 1., none);
            assert_eq!(seen.len(), plain.len());
            assert!((seen[257] - 1440.).abs() < 0.01 && seen.windows(2).all(|e| e[1] - e[0] > 0.9), "{x}");
            let chapter = chapter_at(&plain, x);
            assert_eq!(chapter_at(&seen, x), chapter, "{x}");
            for near in chapter - 1..=chapter + 1 {
                // Three digits have room in it.
                assert!(seen[near + 1] - seen[near] > 31., "{x}: {}", seen[near + 1] - seen[near]);
            }
            // Far away nothing has moved.
            let far = chapter_at(&plain, (x + 720.) % 1440.);
            assert!((seen[far] - plain[far]).abs() < 0.5, "{x}: {} {}", seen[far], plain[far]);
        }
    }

    #[test]
    fn a_firm_chapter_keeps_its_width() {
        let plain = edges(&long(), 1120., |i| if i == 40 { 36. } else { 0. });
        let seen = magnified(&plain, 420., 0., 1., |i| if i == 40 { 1. } else { 0. });
        assert!((seen[41] - seen[40] - 36.).abs() < 0.01 && (seen[257] - 1120.).abs() < 0.01);
        assert!(seen[120] - seen[41] < plain[120] - plain[41] || seen[30] < plain[30]);
    }

    #[test]
    fn the_lamp_stands_still_wherever_the_glass_is() {
        let read = |i: usize| if i == 120 { 1. } else { 0. };
        let plain = edges(&long(), 1120., |i| OPEN * read(i));
        // A quarter of the chapter that is being read lies before the lamp.
        let lamp = plain[120] + 9.;
        for step in 0..=1120 {
            let seen = magnified(&plain, step as f32, lamp, 1., read);
            assert!((seen[120] - plain[120]).abs() < 0.01 && (seen[121] - plain[121]).abs() < 0.01, "{step}: {} {}", seen[120], plain[120]);
            assert!((seen[257] - 1120.).abs() < 0.01 && seen.windows(2).all(|e| e[1] - e[0] > 0.9), "{step}");
        }
        // Beside it the chapters open away from the lamp, on both sides.
        for (glass, open) in [(plain[121] + 2., 122), (plain[120] - 2., 118), (lamp, 121), (lamp, 119)] {
            let seen = magnified(&plain, glass, lamp, 1., read);
            assert!(seen[open + 1] - seen[open] > 30., "{glass}: {}", seen[open + 1] - seen[open]);
            assert_eq!(chapter_at(&seen, glass), chapter_at(&plain, glass));
        }
    }

    #[test]
    fn the_glass_moves_without_jumps() {
        let read = |i: usize| if i == 90 { 1. } else { 0. };
        let plain = edges(&long(), 1440., |i| OPEN * read(i));
        let lamp = plain[90] + 20.;
        for pin in [0., lamp] {
            let mut before = magnified(&plain, 0., pin, 1., read);
            for step in 1..=2880 {
                let now = magnified(&plain, step as f32 / 2., pin, 1., read);
                let most = now.iter().zip(&before).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
                assert!(most < 9., "{pin}, {step}: {most}");
                before = now;
            }
        }
        // Nor does anything jump when the lamp goes by.
        let mut before = magnified(&plain, 700., 0., 1., none);
        for step in 1..=2880 {
            let now = magnified(&plain, 700., step as f32 / 2., 1., none);
            let most = now.iter().zip(&before).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
            assert!(most < 9., "{step}: {most}");
            before = now;
        }
    }

    #[test]
    fn wide_chapters_need_no_glass() {
        let plain = edges(&[4000; 30], 1440., none);
        assert_eq!(magnified(&plain, 700., 300., 1., none), plain);
        assert_eq!(magnified(&[0.], 5., 0., 1., none), [0.]);
    }

    #[test]
    fn the_mouse_takes_the_glass_along_and_reaches_the_ends() {
        assert_eq!(follow(700., 730., 0., 1440.), 700.);
        assert!(follow(700., 900., 0., 1440.) > 800.);
        assert_eq!(follow(700., 0., 0., 1440.), 0.);
        assert_eq!(follow(700., 1440., 0., 1440.), 1440.);
        // To the lamp and over it: from there on the chapters beside it lie open and stand still.
        assert_eq!((follow(700., 500., 500., 1440.), follow(500., 540., 500., 1440.)), (500., 500.));
        assert!(follow(700., 520., 500., 1440.) <= 530. && follow(300., 480., 500., 1440.) >= 470.);
        assert_eq!((chapter_at(&[0., 10., 20.], 99.), chapter_at(&[0.], 5.), within(&[0., 10., 20.], 15.)), (1, 0, 0.5));
    }
}
