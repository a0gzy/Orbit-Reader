//! The wheel turns pages: one notch, one page. A touchpad sends hundreds of small steps and rolls on when the fingers are gone;
//! of such a stroke only the beginning counts.
use std::time::{Duration, Instant};

/// Lines of a stroke on a touchpad that turn a page.
const STROKE: f32 = 2.2;
/// A stroke has ended when nothing came for so long.
const PAUSE: Duration = Duration::from_millis(140);

#[derive(Debug, Default)]
pub struct Wheel {
    sum: f32,
    last: Option<Instant>,
    /// This stroke has turned its page.
    done: bool,
}

impl Wheel {
    /// `lines`: above 0 when the text should go down, as the system gives it. `precise`: from a touchpad. Returns -1 for the
    /// page before, 1 for the next one.
    pub fn step(&mut self, lines: f32, precise: bool, now: Instant) -> i32 {
        let paused = self.last.is_none_or(|last| now.saturating_duration_since(last) > PAUSE);
        self.last = Some(now);
        if paused || lines * self.sum < 0. {
            self.sum = 0.;
            self.done = false;
        }
        if !precise {
            return if lines > 0. { -1 } else { (lines < 0.) as i32 };
        }
        self.sum += lines;
        if self.done || self.sum.abs() < STROKE {
            return 0;
        }
        self.done = true;
        if self.sum > 0. { -1 } else { 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notch_is_a_page_and_so_is_a_stroke() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut wheel = Wheel::default();
        assert_eq!([wheel.step(-3., false, at(0)), wheel.step(-3., false, at(30)), wheel.step(3., false, at(60))], [1, 1, -1]);
        // A stroke that rolls on for half a second.
        let pages: i32 = (0..60).map(|n| wheel.step(-0.5, true, at(1000 + n * 8))).sum();
        assert_eq!(pages, 1);
        // The next one, and one in the other direction without a pause.
        let pages: i32 = (0..60).map(|n| wheel.step(-0.5, true, at(2000 + n * 8))).sum();
        assert_eq!(pages, 1);
        let pages: i32 = (0..20).map(|n| wheel.step(0.5, true, at(2490 + n * 8))).sum();
        assert_eq!(pages, -1);
        // A touch by accident does nothing.
        assert_eq!(wheel.step(0.4, true, at(5000)) + wheel.step(0., false, at(6000)), 0);
    }
}
