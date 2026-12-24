//! Values that move to a new place instead of jumping there, independent of the number of frames.
//!
//! Everything that moves is asked once per frame, in `render`, before it is used:
//! `ui::step(window, &mut [&mut self.scroll, &mut self.percent]);` moves it on and asks for another frame only while
//! something is still on its way. When animations are switched off in Windows, everything arrives at once.
use super::now;
use gpui::{Hsla, Rgba, Window};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};

thread_local! {
    static STILL: Cell<bool> = const { Cell::new(false) };
}

/// Whether Windows is set to show no animations.
pub fn still() -> bool {
    STILL.get()
}

pub(crate) fn set_still(still: bool) {
    STILL.set(still);
}

/// A longer pause between two frames counts as this much: a movement waits for a slow frame instead of skipping.
const LONGEST: f32 = 0.05;
const USUAL: f32 = 1. / 60.;

/// Seconds since the last frame of a movement.
fn tick(last: &mut Option<Instant>) -> f32 {
    let now = now();
    last.replace(now).map_or(USUAL, |last| (now - last).as_secs_f32().min(LONGEST))
}

/// Something on its way to a new value.
pub trait Moves {
    /// One frame further. True while another frame is needed.
    fn step(&mut self) -> bool;
}

/// Moves everything on by one frame and asks for the next one while something is on its way.
pub fn step(window: &Window, moving: &mut [&mut dyn Moves]) -> bool {
    let more = moving.iter_mut().fold(false, |more, value| value.step() | more);
    if more {
        window.request_animation_frame();
    }
    more
}

/// Follows a target that may change at any moment (wheel, percent, a dragged thing): fast at first, then slower.
#[derive(Clone, Debug)]
pub struct Glide {
    pub at: f32,
    pub target: f32,
    /// Share of the way left after one second is e^-speed.
    speed: f32,
    /// A distance that nobody sees; there the movement ends.
    grain: f32,
    last: Option<Instant>,
}

impl Glide {
    /// For places in design units; 12 is quick, 6 is calm.
    pub fn new(at: f32, speed: f32) -> Self {
        Self { at, target: at, speed, grain: 0.2, last: None }
    }

    /// For other values: the smallest difference that is seen, 0.002 for shares from 0 to 1.
    pub fn grain(mut self, grain: f32) -> Self {
        self.grain = grain;
        self
    }

    pub fn to(&mut self, target: f32) {
        self.target = target;
    }

    /// At once.
    pub fn set(&mut self, at: f32) {
        (self.at, self.target, self.last) = (at, at, None);
    }

    pub fn moving(&self) -> bool {
        self.at != self.target
    }

    /// For a number that runs along: its goal as soon as less than one is missing, or the last one would come late.
    pub fn number(&self) -> f32 {
        if (self.target - self.at).abs() < 1. { self.target } else { self.at }
    }

    fn pass(&mut self, seconds: f32) {
        self.at += (self.target - self.at) * (1. - (-self.speed * seconds).exp());
        if still() || (self.target - self.at).abs() < self.grain {
            self.at = self.target;
        }
    }
}

impl Moves for Glide {
    fn step(&mut self) -> bool {
        if !self.moving() {
            self.last = None;
            return false;
        }
        let seconds = tick(&mut self.last);
        self.pass(seconds);
        // Also after the last step: somebody has to draw the place where it ended.
        true
    }
}

/// What can be half-way between two values.
pub trait Mix: Copy + PartialEq {
    fn mix(self, to: Self, share: f32) -> Self;
}

impl Mix for f32 {
    fn mix(self, to: Self, share: f32) -> Self {
        self + (to - self) * share
    }
}

impl Mix for (f32, f32) {
    fn mix(self, to: Self, share: f32) -> Self {
        (self.0.mix(to.0, share), self.1.mix(to.1, share))
    }
}

/// Four numbers are a rectangle: left, top, width, height.
impl<const N: usize> Mix for [f32; N] {
    fn mix(self, to: Self, share: f32) -> Self {
        std::array::from_fn(|i| self[i].mix(to[i], share))
    }
}

/// Between the channels, not around the circle of hues: red to green must not pass through yellow and blue.
impl Mix for Hsla {
    fn mix(self, to: Self, share: f32) -> Self {
        if share <= 0. || self == to {
            return self;
        } else if share >= 1. {
            return to;
        }
        let (a, b) = (Rgba::from(self), Rgba::from(to));
        Rgba { r: a.r.mix(b.r, share), g: a.g.mix(b.g, share), b: a.b.mix(b.b, share), a: a.a.mix(b.a, share) }.into()
    }
}

/// Curves from 0 to 1.
pub mod curve {
    /// Starts at full speed and comes to rest: the answer to a click.
    pub fn out(t: f32) -> f32 {
        1. - (1. - t).powi(3)
    }

    /// Leaves softly and arrives softly: things that travel, pages that turn.
    pub fn both(t: f32) -> f32 {
        if t < 0.5 { 4. * t * t * t } else { 1. - (2. - 2. * t).powi(3) / 2. }
    }

    pub fn even(t: f32) -> f32 {
        t
    }
}

/// A movement with a fixed time, for numbers, places, rectangles and colours.
#[derive(Clone, Debug)]
pub struct Ease<T = f32> {
    pub at: T,
    from: T,
    to: T,
    /// Seconds.
    spent: f32,
    time: f32,
    curve: fn(f32) -> f32,
    last: Option<Instant>,
}

impl<T: Mix> Ease<T> {
    /// Rests at a value; takes 220 ms to another one.
    pub fn new(at: T) -> Self {
        Self { at, from: at, to: at, spent: 0., time: 0.22, curve: curve::out, last: None }
    }

    pub fn time(mut self, time: Duration) -> Self {
        self.time = time.as_secs_f32().max(0.001);
        self
    }

    pub fn curve(mut self, curve: fn(f32) -> f32) -> Self {
        self.curve = curve;
        self
    }

    /// Starts from where it is at this moment. The same target again changes nothing.
    pub fn to(&mut self, to: T) {
        if to != self.to {
            (self.from, self.to, self.spent, self.last) = (self.at, to, 0., None);
        }
    }

    /// At once.
    pub fn set(&mut self, at: T) {
        (self.at, self.from, self.to, self.last) = (at, at, at, None);
    }

    pub fn target(&self) -> T {
        self.to
    }

    pub fn moving(&self) -> bool {
        self.at != self.to
    }

    fn pass(&mut self, seconds: f32) {
        self.spent += seconds;
        let share = self.spent / self.time;
        self.at = if share >= 1. || still() { self.to } else { self.from.mix(self.to, (self.curve)(share)) };
    }
}

impl<T: Mix> Moves for Ease<T> {
    fn step(&mut self) -> bool {
        if !self.moving() {
            self.last = None;
            return false;
        }
        let seconds = tick(&mut self.last);
        self.pass(seconds);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::rgb;

    #[test]
    fn a_glide_does_not_depend_on_the_frames() {
        let run = |frames: usize| {
            let mut glide = Glide::new(0., 9.);
            glide.to(100.);
            (0..frames).for_each(|_| glide.pass(0.2 / frames as f32));
            glide.at
        };
        assert!((run(3) - run(24)).abs() < 0.01);
        let mut glide = Glide::new(0., 9.);
        glide.to(1.);
        (0..100).for_each(|_| glide.pass(0.016));
        assert!(!glide.moving() && glide.at == 1.);
        // The number of it is there before the last hundredth.
        glide.to(3.);
        let first = glide.number();
        (0..10).for_each(|_| glide.pass(0.016));
        assert!(first == 1. && glide.moving() && glide.number() == 3.);
    }

    #[test]
    fn an_ease_ends_on_time_and_turns_round_where_it_is() {
        let mut ease = Ease::new(0.).time(Duration::from_millis(200));
        ease.to(10.);
        ease.pass(0.1);
        let half = ease.at;
        assert!(half > 5. && half < 10.);
        ease.to(0.);
        assert_eq!(ease.at, half);
        ease.pass(0.199);
        assert!(ease.moving());
        ease.pass(0.01);
        assert!(!ease.moving() && ease.at == 0.);
    }

    #[test]
    fn without_animations_everything_arrives_at_once() {
        set_still(true);
        let (mut glide, mut ease) = (Glide::new(0., 9.), Ease::new([0.; 4]));
        glide.to(100.);
        ease.to([1., 2., 3., 4.]);
        assert!(glide.step() && ease.step());
        assert!(glide.at == 100. && ease.at == [1., 2., 3., 4.]);
        assert!(!glide.step() && !ease.step());
        set_still(false);
    }

    #[test]
    fn colours_mix_by_their_light() {
        let grey = Hsla::from(rgb(0x000000)).mix(rgb(0xffffff).into(), 0.5);
        assert!((grey.l - 0.5).abs() < 0.01 && grey.a == 1.);
        assert_eq!(Hsla::from(rgb(0xff0000)).mix(rgb(0x00ff00).into(), 1.), Hsla::from(rgb(0x00ff00)));
    }

    #[test]
    fn curves_begin_and_end_in_place() {
        for curve in [curve::out, curve::both, curve::even] {
            assert!(curve(0.).abs() < 1e-6 && (curve(1.) - 1.).abs() < 1e-6);
        }
    }
}
