//! How long our own part of a frame takes: from the first `render` to the end of painting of the last element. While that goes on the
//! window has the right of way: whoever works in the background with the same things lets it pass, see `let_pass`.
use super::win32;
use gpui::*;
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        LazyLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

/// Until when the frame that is made now has the right of way, in microseconds; 0 between two frames.
struct Right(AtomicU64);

static RIGHT: Right = Right(AtomicU64::new(0));
static ZERO: LazyLock<Instant> = LazyLock::new(Instant::now);
/// A frame that comes to no end holds nobody longer than this.
const LONGEST: Duration = Duration::from_millis(40);

fn micros(time: Duration) -> u64 {
    time.as_micros() as u64
}

impl Right {
    fn until(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }

    fn passes(&self, on: bool) {
        self.0.store(if on { micros(ZERO.elapsed() + LONGEST) } else { 0 }, Ordering::Relaxed);
    }

    fn let_pass(&self) {
        while micros(ZERO.elapsed()) < self.until() {
            std::thread::sleep(Duration::from_micros(200));
        }
    }

    fn give_way<T>(&self, waits: impl FnOnce() -> T) -> T {
        let before = self.0.swap(0, Ordering::Relaxed);
        let done = waits();
        self.passes(before != 0);
        done
    }
}

/// For work in the background that shapes letters, before each piece of it: the letters of the program have one lock, and a frame needs it
/// some hundred times. Waits until the frame that is made now is done.
pub fn let_pass() {
    RIGHT.let_pass();
}

/// The window itself waits for such work, in the middle of a frame.
pub fn give_way<T>(waits: impl FnOnce() -> T) -> T {
    RIGHT.give_way(waits)
}

/// Something in a frame took longer than this: worth to look at.
pub const BUDGET: f32 = 4.;

struct Run {
    begun: Option<Instant>,
    /// While measuring: length of our work, and when each frame was ready.
    work: Vec<f32>,
    shown: Vec<Instant>,
    on: bool,
    cpu: f32,
    frames: u64,
}

/// One for the window; a cheap handle.
#[derive(Clone)]
pub struct Meter(Rc<RefCell<Run>>);

impl Default for Meter {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(Run { begun: None, work: Vec::new(), shown: Vec::new(), on: false, cpu: 0., frames: 0 })))
    }
}

fn spread(name: &str, mut values: Vec<f32>) -> String {
    if values.is_empty() {
        return format!("  {name}: no frames");
    }
    values.sort_by(f32::total_cmp);
    let at = |share: f32| values[((values.len() - 1) as f32 * share) as usize];
    let over = values.iter().filter(|&&v| v > BUDGET).count();
    format!("  {name}: median {:.2}, p95 {:.2}, p99 {:.2}, max {:.2} ms, {over} over {BUDGET} ms", at(0.5), at(0.95), at(0.99), at(1.))
}

impl Meter {
    /// First thing in the root of the window.
    pub fn begin(&self) {
        self.0.borrow_mut().begun = Some(Instant::now());
        RIGHT.passes(true);
    }

    /// Last child of the root.
    pub fn end(&self) -> impl IntoElement + use<> {
        let this = self.clone();
        // After the layers, which are painted when all else is done.
        deferred(canvas(|_, _, _| (), move |_, _, _, _| this.finish()).absolute().size_0()).with_priority(usize::MAX)
    }

    fn finish(&self) {
        RIGHT.passes(false);
        let mut run = self.0.borrow_mut();
        run.frames += 1;
        let took = run.begun.take().map(|begun| begun.elapsed().as_secs_f32() * 1000.);
        if run.on {
            run.work.extend(took);
            run.shown.push(Instant::now());
        }
    }

    /// Frames drawn since the start.
    pub fn frames(&self) -> u64 {
        self.0.borrow().frames
    }

    pub fn start(&self) {
        let mut run = self.0.borrow_mut();
        (run.on, run.cpu) = (true, win32::process_times().1);
        run.work.clear();
        run.shown.clear();
    }

    /// Ends measuring; the times in words, for the log.
    pub fn stop(&self) -> String {
        let mut run = self.0.borrow_mut();
        run.on = false;
        let (work, shown) = (std::mem::take(&mut run.work), std::mem::take(&mut run.shown));
        let cpu = win32::process_times().1 - run.cpu;
        let count = shown.len();
        // Which ones were slow: the first frame of a movement has other reasons than one in its middle.
        let slow = work.iter().enumerate().filter(|(_, work)| **work > BUDGET).map(|(n, work)| format!(" {}: {work:.1}", n + 1));
        let slow = slow.take(12).collect::<String>();
        let slow = if slow.is_empty() { slow } else { format!("\n  over {BUDGET} ms:{slow}") };
        let gaps = shown.windows(2).map(|pair| (pair[1] - pair[0]).as_secs_f32() * 1000.).filter(|&gap| gap < 100.).collect();
        format!(
            "{count} frames\n{}{slow}\n{}\n  processor time of the process per frame: {:.2} ms",
            spread("build, layout, paint", work),
            spread("from frame to frame", gaps),
            cpu / count.max(1) as f32
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    #[test]
    fn a_frame_has_the_right_of_way() {
        // One of its own: other tests have windows, too.
        let right = Right(AtomicU64::new(0));
        right.passes(true);
        // The window waits itself: then the work goes on.
        assert!(right.until() > 0 && right.give_way(|| right.until()) == 0 && right.until() > 0);
        // A frame that never ends does not hold it for ever.
        let end = right.until();
        right.let_pass();
        assert!(micros(ZERO.elapsed()) >= end);
        right.passes(false);
        assert_eq!(right.until(), 0);
        right.let_pass();
    }
}
