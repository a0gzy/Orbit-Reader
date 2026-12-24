//! The clock on the wall: days and hours of reading are those the reader saw, not UTC.
use crate::ui::{clock::late, win32::ahead_of_utc};
use orbit_core::history::{self, Hour};
use std::{
    sync::atomic::{AtomicI64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

/// A moment of a day: the date as 20261222 and the seconds since midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    pub date: u32,
    pub seconds: u32,
}

impl Moment {
    /// From seconds since 1970 as the clock on the wall counts them.
    pub fn at(local: i64) -> Self {
        Self { date: history::hour_at(local) / 100, seconds: local.rem_euclid(86_400) as u32 }
    }

    /// The hour as the history of reading keeps it, 2026122220.
    pub fn hour(self) -> Hour {
        self.date * 100 + self.seconds / 3600
    }

    /// Hours since midnight, 20.25 for a quarter past eight in the evening.
    pub fn hours(self) -> f32 {
        self.seconds as f32 / 3600.
    }

    /// "20:14"
    pub fn time(self) -> String {
        format!("{}:{:02}", self.seconds / 3600, self.seconds % 3600 / 60)
    }

    /// The last second of the hour before.
    pub fn hour_before(self) -> Self {
        Self::at(self.local() - i64::from(self.seconds % 3600) - 1)
    }

    fn local(self) -> i64 {
        i64::from(history::day_number(self.date).unwrap_or(0)) * 86_400 + i64::from(self.seconds)
    }
}

/// How far a pretended clock runs from the real one, in seconds.
static SHIFT: AtomicI64 = AtomicI64::new(0);

/// Lets the program live at another time, from now on: pictures and checks need a known evening. The clock runs on.
pub fn pretend(moment: Moment) {
    SHIFT.store(moment.local() - unix() as i64 - ahead_of_utc(), Ordering::Relaxed);
}

/// Seconds since 1970 in UTC, as positions and files note them. While a film is recorded, a minute of it is a minute here.
pub fn unix() -> u64 {
    (SystemTime::now() - late()).duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

pub fn now() -> Moment {
    Moment::at(unix() as i64 + ahead_of_utc() + SHIFT.load(Ordering::Relaxed))
}

/// The local day and time of a moment noted in UTC, by the time zone of today. What was noted just now is now, also for a pretended clock.
pub fn local(unix: u64) -> Moment {
    Moment::at(unix as i64 + ahead_of_utc() + SHIFT.load(Ordering::Relaxed))
}

/// The end of an hour of the history, as positions note time; not later than now.
pub fn end_of(hour: Hour) -> u64 {
    let local = i64::from(history::day_number(hour / 100).unwrap_or(0)) * 86_400 + i64::from(hour % 100) * 3600 + 3599;
    ((local - ahead_of_utc() - SHIFT.load(Ordering::Relaxed)).max(0) as u64).min(unix())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_knows_its_day_and_hour() {
        // 25 November 2026, 12:34:56
        let moment = Moment::at(1_795_610_096);
        assert_eq!((moment.date, moment.hour(), moment.time()), (20261125, 2026112512, "12:34".into()));
        assert_eq!(moment.local(), 1_795_610_096);
        let last = Moment::at(1_795_610_096 - 12 * 3600 - 34 * 60 - 57);
        assert_eq!((last.date, last.seconds, last.time()), (20261124, 86_399, "23:59".into()));
        assert_eq!(Moment { date: 20270101, seconds: 90 }.hour_before(), Moment { date: 20261231, seconds: 86_399 });
        assert_eq!(moment.hour_before(), Moment { date: 20261125, seconds: 12 * 3600 - 1 });
        assert_eq!(Moment { date: 20261222, seconds: 72_900 }.hours(), 20.25);
        assert_eq!(Moment { date: 20261222, seconds: 300 }.time(), "0:05");
    }
}
