//! Automatic reading: a light that goes from word to word at a speed in words a minute, stops for a moment at the end of a
//! page and for longer at the end of a chapter. Only arithmetic: the reader asks where the light is at a moment.
use std::time::{Duration, Instant};

pub const SLOWEST: u32 = 60;
pub const FASTEST: u32 = 900;

/// After the last line of the left page the eyes go up to the right one.
const BESIDE: f32 = 0.35;
/// After the last line that is seen, before the page turns.
const TURN: f32 = 0.9;
/// At the end of a chapter.
const CHAPTER: f32 = 3.;
/// A picture is looked at; a title that the screen draws is read.
const PICTURE: f32 = 4.;

/// A timed stop on a line: a word or an illustration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Page of the spread, 0 or 1, and line of that page.
    pub page: usize,
    pub line: usize,
    /// Character offsets in the chapter, end exclusive.
    pub start: usize,
    pub end: usize,
    /// A word crossing a page boundary splits its time between pages.
    pub words: f32,
    pub picture: bool,
}

/// What is shown of the light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Auto {
    /// Words a minute.
    pub speed: u32,
    /// Page of the spread, 0 or 1, and line of that page.
    pub page: usize,
    pub line: usize,
    pub start: usize,
    pub end: usize,
    /// How far the current word is read, 0 to 1.
    pub share: f32,
    /// Waits at the end of a page or of a chapter: how much of the pause is over.
    pub pause: Option<f32>,
    pub chapter_ends: bool,
    /// Stopped by hand, or because something lies over the page.
    pub held: bool,
}

/// What the reader has to do now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Look again after this time: the light goes to another line then.
    Wait(Duration),
    Turn,
}

/// The light over one spread.
#[derive(Clone, Debug)]
pub struct Walk {
    speed: u32,
    lines: Vec<Line>,
    /// The spread is the last one of its chapter.
    ends: bool,
    /// Seconds that were read before `since`, at this speed.
    before: f32,
    /// Running since then; `None` while it is held.
    since: Option<Instant>,
}

impl Walk {
    pub fn new(speed: u32, lines: Vec<Line>, ends: bool) -> Self {
        Self { speed: speed.clamp(SLOWEST, FASTEST), lines, ends, before: 0., since: None }
    }

    /// A click in a word starts with that word. White space belongs to the next one.
    pub fn from(mut self, offset: usize) -> Self {
        let count = self.lines.partition_point(|l| l.end <= offset).min(self.lines.len().saturating_sub(1));
        // A hair more, or the rounding of the sums puts the light on the end of the line before.
        self.before = self.until(count) + 0.002;
        self
    }

    pub fn speed(&self) -> u32 {
        self.speed
    }

    fn seconds(&self, line: &Line) -> f32 {
        if line.picture { PICTURE } else { line.words * 60. / self.speed as f32 }
    }

    /// The pause after a line.
    fn pause(&self, n: usize) -> f32 {
        match self.lines.get(n + 1) {
            Some(next) if next.page != self.lines[n].page => BESIDE,
            Some(_) => 0.,
            None if self.ends => CHAPTER,
            None => TURN,
        }
    }

    /// Seconds before a line, pauses too.
    fn until(&self, line: usize) -> f32 {
        (0..line).map(|n| self.seconds(&self.lines[n]) + self.pause(n)).sum()
    }

    /// Everything.
    #[cfg(test)]
    pub fn whole(&self) -> f32 {
        self.until(self.lines.len())
    }

    fn passed(&self, now: Instant) -> f32 {
        self.before + self.since.map_or(0., |since| now.saturating_duration_since(since).as_secs_f32())
    }

    pub fn run(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    pub fn hold(&mut self, now: Instant) {
        self.before = self.passed(now);
        self.since = None;
    }

    pub fn held(&self) -> bool {
        self.since.is_none()
    }

    /// Another speed: the light stays where it is.
    pub fn set_speed(&mut self, speed: u32, now: Instant) {
        let Some((n, share, pause)) = self.find(now) else {
            self.speed = speed.clamp(SLOWEST, FASTEST);
            return;
        };
        self.speed = speed.clamp(SLOWEST, FASTEST);
        self.before = self.until(n) + self.seconds(&self.lines[n]) * share + self.pause(n) * pause.unwrap_or(0.);
        if self.since.is_some() {
            self.since = Some(now);
        }
    }

    /// Line, share of it, share of the pause after it.
    fn find(&self, now: Instant) -> Option<(usize, f32, Option<f32>)> {
        let mut left = self.passed(now);
        for (n, line) in self.lines.iter().enumerate() {
            let (own, pause) = (self.seconds(line), self.pause(n));
            if left < own {
                return Some((n, left / own, None));
            }
            left -= own;
            if left < pause {
                return Some((n, 1., Some(left / pause)));
            }
            left -= pause;
        }
        self.lines.len().checked_sub(1).map(|n| (n, 1., Some(1.)))
    }

    pub fn light(&self, now: Instant) -> Auto {
        let (n, share, pause) = self.find(now).unwrap_or((0, 0., None));
        let line = self.lines.get(n);
        Auto {
            speed: self.speed,
            page: line.map_or(0, |l| l.page),
            line: line.map_or(0, |l| l.line),
            start: line.map_or(0, |l| l.start),
            end: line.map_or(0, |l| l.end),
            share,
            pause,
            chapter_ends: self.ends && n + 1 == self.lines.len(),
            held: self.held(),
        }
    }

    /// When the light changes the next time.
    pub fn step(&self, now: Instant) -> Step {
        let mut left = self.passed(now);
        for (n, line) in self.lines.iter().enumerate() {
            for part in [self.seconds(line), self.pause(n)] {
                if left < part {
                    return Step::Wait(Duration::from_secs_f32((part - left).max(0.001)));
                }
                left -= part;
            }
        }
        Step::Turn
    }
}

/// The next round ten words a minute up or down.
pub fn stepped(speed: u32, up: bool) -> u32 {
    let next = if up { (speed / 10 + 1) * 10 } else { speed.div_ceil(10) * 10 - 10 };
    next.clamp(SLOWEST, FASTEST)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(page: usize, words: &[f32]) -> Vec<Line> {
        words
            .iter()
            .enumerate()
            .map(|(line, &words)| {
                let start = page * 100 + line;
                Line { page, line, start, end: start + 1, words, picture: false }
            })
            .collect()
    }

    fn spread(ends: bool) -> Walk {
        Walk::new(240, [lines(0, &[8.; 18]), lines(1, &[8.; 18])].concat(), ends)
    }

    #[test]
    fn a_word_keeps_its_time_when_paused_and_resumed_at_another_speed() {
        let start = Instant::now();
        let stops = [(0, 3), (4, 12), (13, 17)].map(|(start, end)| Line { page: 0, line: 0, start, end, words: 1., picture: false });
        let mut walk = Walk::new(120, stops.to_vec(), false).from(7);
        walk.run(start);
        let middle = start + Duration::from_millis(248);
        walk.hold(middle);
        let later = start + Duration::from_secs(8);
        walk.set_speed(240, later);
        let light = walk.light(later);
        assert_eq!((light.start, light.end), (4, 12));
        walk.run(later);
        assert_eq!(walk.light(later + Duration::from_millis(115)).start, 4);
        assert_eq!(walk.light(later + Duration::from_millis(135)).start, 13);
    }

    #[test]
    fn it_takes_as_long_as_the_speed_says() {
        // 288 words at 240 words a minute: 72 seconds, and the pauses.
        assert!((spread(false).whole() - 72. - BESIDE - TURN).abs() < 0.01);
        assert!((spread(true).whole() - 72. - BESIDE - CHAPTER).abs() < 0.01);
        let mut fast = spread(false);
        fast.set_speed(480, Instant::now());
        assert!((fast.whole() - 36. - BESIDE - TURN).abs() < 0.01);
    }

    #[test]
    fn the_light_goes_through_all_lines_and_turns_once() {
        let start = Instant::now();
        let mut walk = spread(true);
        walk.run(start);
        let (mut now, mut seen, mut turned) = (start, vec![], false);
        for _ in 0..200 {
            let light = walk.light(now);
            if light.pause.is_none() {
                seen.push((light.page, light.line));
            }
            match walk.step(now) {
                Step::Wait(time) => now += time,
                Step::Turn => {
                    turned = true;
                    break;
                }
            }
        }
        seen.dedup();
        assert!(turned);
        assert_eq!(seen.len(), 36);
        assert!(seen.is_sorted());
        assert!(((now - start).as_secs_f32() - walk.whole()).abs() < 0.2);
    }

    #[test]
    fn holding_and_another_speed_keep_the_place() {
        let start = Instant::now();
        let mut walk = spread(false);
        assert!(walk.light(start).held);
        walk.run(start);
        let later = start + Duration::from_secs(21);
        let light = walk.light(later);
        assert_eq!((light.page, light.line, light.held), (0, 10, false));
        walk.hold(later);
        let much_later = later + Duration::from_secs(500);
        assert_eq!(walk.light(much_later).line, 10);
        walk.set_speed(120, much_later);
        let slow = walk.light(much_later);
        assert_eq!((slow.line, slow.speed), (10, 120));
        assert!((slow.share - light.share).abs() < 0.01);
        walk.run(much_later);
        assert_eq!(walk.light(much_later + Duration::from_secs(4)).line, 11);
        // From a line in the middle.
        let walk = spread(false).from(103);
        assert_eq!((walk.light(start).page, walk.light(start).line), (1, 3));
    }

    #[test]
    fn a_spread_without_lines_turns_at_once() {
        let mut walk = Walk::new(200, vec![], true);
        walk.run(Instant::now());
        assert_eq!(walk.step(Instant::now()), Step::Turn);
    }

    #[test]
    fn buttons_go_in_round_steps() {
        assert_eq!([stepped(231, true), stepped(231, false), stepped(240, true), stepped(240, false)], [240, 230, 250, 230]);
        assert_eq!([stepped(FASTEST, true), stepped(SLOWEST, false)], [FASTEST, SLOWEST]);
    }
}
