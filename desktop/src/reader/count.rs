//! What counts as reading: the time a page was really looked at, and its words when the reader goes on past them.
use std::time::{Duration, Instant};

/// Nobody looks longer at one screen without a pause.
const LONGEST: f64 = 300.;
/// Seconds that a word can take when the light of the automatic reading goes over it, at its slowest and with its pauses. A computer that
/// slept with the light on has read no longer than that.
const LIT: f64 = 1.2;
/// Words a second: beyond that pages are leafed through, not read.
const FASTEST: f64 = 25.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Read {
    pub seconds: f64,
    pub words: usize,
}

/// The clock of one reader.
#[derive(Debug, Default)]
pub struct Counter {
    /// Runs since then; `None` while the book is not looked at.
    since: Option<Instant>,
    /// Seconds of this screen: all of them, and those told already.
    looked: f64,
    told: f64,
}

impl Counter {
    fn stop(&mut self, now: Instant) {
        if let Some(since) = self.since.take() {
            self.looked += now.saturating_duration_since(since).as_secs_f64();
        }
    }

    /// The book comes on the screen of an active window, or leaves it.
    pub fn look(&mut self, here: bool, now: Instant) {
        self.stop(now);
        if here {
            self.since = Some(now);
        }
    }

    pub fn looking(&self) -> bool {
        self.since.is_some()
    }

    /// Seconds not told yet, while the same screen is read on.
    pub fn seconds(&mut self, now: Instant) -> f64 {
        self.up_to(LONGEST, now)
    }

    fn up_to(&mut self, most: f64, now: Instant) -> f64 {
        let running = self.since.is_some();
        self.stop(now);
        self.since = running.then_some(now);
        let new = (self.looked.min(most) - self.told).max(0.);
        self.told += new;
        new
    }

    /// Another screen: `words` are those that were read if the reader went on, 0 if he went back or jumped. `awake`: the light went over
    /// them, so the reader has not gone away, however long the page was.
    pub fn turned(&mut self, words: usize, awake: bool, now: Instant) -> Read {
        let seconds = self.up_to(if awake { LONGEST.max(words as f64 * LIT) } else { LONGEST }, now);
        let read = Read { seconds, words: words.min((self.looked * FASTEST) as usize) };
        (self.looked, self.told) = (0., 0.);
        read
    }

    /// How long until the seconds should be told again, while a page is read.
    pub const TELL: Duration = Duration::from_secs(15);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, seconds: f64) -> Instant {
        start + Duration::from_secs_f64(seconds)
    }

    #[test]
    fn a_page_counts_when_it_was_looked_at() {
        let start = Instant::now();
        let mut counter = Counter::default();
        counter.look(true, start);
        assert_eq!(counter.turned(250, false, at(start, 60.)), Read { seconds: 60., words: 250 });
        // Leafed through: the time counts, the words do not.
        assert_eq!(counter.turned(250, false, at(start, 60.4)).words, 10);
        // The window was left for an hour; the page is read on afterwards.
        counter.look(false, at(start, 80.4));
        counter.look(true, at(start, 3680.4));
        let read = counter.turned(250, false, at(start, 3700.4));
        assert!((read.seconds - 40.).abs() < 0.001 && read.words == 250);
    }

    #[test]
    fn a_pause_in_front_of_the_page_is_no_reading() {
        let start = Instant::now();
        let mut counter = Counter::default();
        counter.look(true, start);
        assert!((counter.seconds(at(start, 15.)) - 15.).abs() < 0.001);
        assert!((counter.seconds(at(start, 30.)) - 15.).abs() < 0.001);
        assert!((counter.seconds(at(start, 4000.)) - 270.).abs() < 0.001);
        assert_eq!(counter.seconds(at(start, 4015.)), 0.);
        let read = counter.turned(200, false, at(start, 4020.));
        assert_eq!(read, Read { seconds: 0., words: 200 });
        // With the light running over the lines it is reading.
        assert!((counter.turned(2000, true, at(start, 4620.)).seconds - 600.).abs() < 0.001);
    }

    #[test]
    fn nothing_counts_while_the_book_is_not_there() {
        let start = Instant::now();
        let mut counter = Counter::default();
        assert_eq!(counter.turned(200, false, at(start, 60.)), Read::default());
        counter.look(true, at(start, 60.));
        counter.look(false, at(start, 61.));
        assert!(!counter.looking());
        assert!((counter.seconds(at(start, 100.)) - 1.).abs() < 0.001);
    }

    /// The light runs over the lines, and the computer goes to sleep for the night.
    #[test]
    fn a_night_with_the_light_on() {
        let start = Instant::now();
        let mut counter = Counter::default();
        counter.look(true, start);
        let read = counter.turned(250, true, start + Duration::from_secs(8 * 3600));
        assert!(read.seconds <= LONGEST, "one page took {} hours of reading", read.seconds / 3600.);
        // Told quarter by quarter, it is no more.
        let told: f64 = (1..=2000).map(|n| counter.seconds(at(start, 8. * 3600. + f64::from(n) * 15.))).sum();
        assert!((told - LONGEST).abs() < 0.001, "{told}");
        // A long page in the slowest light is read as long as that takes.
        let mut counter = Counter::default();
        counter.look(true, start);
        assert!((counter.seconds(at(start, 500.)) - LONGEST).abs() < 0.001);
        assert!((counter.turned(600, true, at(start, 600.)).seconds - 300.).abs() < 0.001);
    }
}
