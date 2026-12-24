//! Reading statistics (speed, time left) computed so the numbers match Moon+ Reader.

#[derive(Debug, PartialEq)]
pub enum SpeedSource {
    Book,
    Global,
    Default,
}

pub struct ReadingSpeed {
    pub words_per_minute: i32,
    pub source: SpeedSource,
}

pub fn reading_speed(
    book_seconds: f64,
    book_words: usize,
    global_seconds: f64,
    global_words: usize,
    asia_language: bool,
) -> ReadingSpeed {
    // Original long milliseconds -> float, /60, /1000, then float -> int.
    let measured = |seconds: f64, words: usize| {
        let milliseconds = (seconds * 1000.) as i64;
        (milliseconds > 600_000)
            .then(|| (words as f32 / (milliseconds as f32 / 60. / 1000.)) as i32)
    };
    let (words_per_minute, source) = if let Some(speed) = measured(book_seconds, book_words) {
        (speed, SpeedSource::Book)
    } else if let Some(speed) = measured(global_seconds, global_words) {
        (speed, SpeedSource::Global)
    } else {
        (if asia_language { 400 } else { 220 }, SpeedSource::Default)
    };
    ReadingSpeed {
        words_per_minute,
        source,
    }
}

pub fn remaining_minutes(words: usize, speed: i32) -> Option<usize> {
    // Original divides integers. Avoid reproducing its caught division-by-zero
    // exception: the desktop shows unavailable instead of crashing/stale text.
    (speed > 0).then(|| words / speed as usize)
}

/// 1500 words a minute: beyond that pages are leafed through, not read.
const MOST_WORDS_A_SECOND: f64 = 25.;

/// How many of the words of a page count as read when it was open for so long.
pub fn words_read(words: usize, seconds: f64) -> usize {
    // A negative time or none at all gives 0.
    words.min((seconds * MOST_WORDS_A_SECOND) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leafed_pages_are_not_read() {
        assert_eq!(words_read(250, 60.), 250);
        assert_eq!(words_read(250, 2.), 50);
        assert_eq!((words_read(250, 0.), words_read(250, -1.), words_read(250, f64::NAN)), (0, 0, 0));
    }

    #[test]
    fn threshold_is_strict_and_defaults_are_verified_constants() {
        let speed = reading_speed(600., 10_000, 600., 10_000, false);
        assert_eq!(speed.source, SpeedSource::Default);
        assert_eq!(speed.words_per_minute, 220);
        assert_eq!(reading_speed(0., 0, 0., 0, true).words_per_minute, 400);
        assert_eq!(
            reading_speed(600.001, 2201, 600.001, 9999, false).source,
            SpeedSource::Book
        );
    }

    #[test]
    fn measured_speed_uses_book_before_global_and_truncates() {
        let global = reading_speed(100., 0, 660., 2429, false);
        assert_eq!(global.source, SpeedSource::Global);
        assert_eq!(global.words_per_minute, 220);
        let book = reading_speed(660., 1109, 660., 2429, false);
        assert_eq!(book.source, SpeedSource::Book);
        assert_eq!(book.words_per_minute, 100);
        // Zero words do not bypass an eligible book in the original.
        assert_eq!(
            reading_speed(660., 0, 660., 2429, false).words_per_minute,
            0
        );
    }

    #[test]
    fn eta_is_integer_division_and_zero_speed_is_unavailable() {
        assert_eq!(remaining_minutes(219, 220), Some(0));
        assert_eq!(remaining_minutes(220, 220), Some(1));
        assert_eq!(remaining_minutes(439, 220), Some(1));
        assert_eq!(remaining_minutes(0, 220), Some(0));
        assert_eq!(remaining_minutes(220, 0), None);
        assert_eq!(remaining_minutes(220, -1), None);
    }
    #[test]
    fn words_after_a_position_are_counted_by_characters() {
        let text = "Раз два \u{fffc} три";
        assert_eq!((words(text), words_after(text, 0)), (3, 3));
        assert_eq!((words_after(text, 4), words_after(text, 5)), (2, 2));
        assert_eq!((words_after(text, 8), words_after(text, 13), words_after(text, 99)), (1, 0, 0));
    }

    #[test]
    fn repeated_device_reports_do_not_duplicate_book_statistics() {
        let phone = Counters {
            seconds: 240.,
            words: 850,
        };
        let mut saved = Counters::default();
        saved.merge(phone);
        saved.merge(phone);
        saved.merge(Counters {
            seconds: 230.,
            words: 820,
        });
        assert_eq!(saved, phone);
        saved.add(Counters {
            seconds: 120.,
            words: 400,
        });
        assert_eq!(
            saved,
            Counters {
                seconds: 360.,
                words: 1250
            }
        );
    }
}
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Counters {
    pub seconds: f64,
    pub words: usize,
}

impl Counters {
    pub fn merge(&mut self, other: Self) {
        self.seconds = self.seconds.max(other.seconds);
        self.words = self.words.max(other.words);
    }

    pub fn add(&mut self, other: Self) {
        self.seconds += other.seconds;
        self.words = self.words.saturating_add(other.words);
    }
}

pub type ByBook = BTreeMap<String, BTreeMap<String, Counters>>;

/// Words of a text as reading statistics count them: runs of non-space
/// characters, without the placeholders of illustrations.
pub fn words(text: &str) -> usize {
    text.split_whitespace().filter(|s| *s != "\u{fffc}").count()
}

/// Words of a text from a character offset to its end.
pub fn words_after(text: &str, offset: usize) -> usize {
    text.char_indices().nth(offset).map_or(0, |(byte, _)| words(&text[byte..]))
}
