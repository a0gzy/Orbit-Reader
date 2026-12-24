//! A period of the statistics and the way through periods: earlier, later, into a bar and out again.
use crate::ui::{
    numbers::{full_day, hours, month_title, range, shift, weekday, when},
    sentence, t,
};
use gpui::SharedString;
use orbit_core::history::Span;

/// The day, week, month or year around a date, or all time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Period {
    pub span: Span,
    /// Any day in it.
    pub date: u32,
}

impl Period {
    pub const SPANS: [Span; 5] = [Span::Day, Span::Week, Span::Month, Span::Year, Span::All];

    pub fn new(span: Span, date: u32) -> Self {
        Self { span, date }
    }

    /// So many periods later, or earlier below 0. Whether there is reading says `Report::has_earlier` and `has_later`.
    pub fn moved(self, by: i32) -> Self {
        let date = match self.span {
            Span::Day => shift(self.date, by),
            Span::Week => shift(self.date, by * 7),
            Span::Month => {
                let months = (self.date / 10_000 * 12 + self.date / 100 % 100 - 1).saturating_add_signed(by);
                months / 12 * 10_000 + (months % 12 + 1) * 100 + 1
            }
            Span::Year => (self.date / 10_000).saturating_add_signed(by) * 10_000 + 101,
            Span::All => self.date,
        };
        Self { date, ..self }
    }

    /// What lies inside of a bar (`Bar::key`): a month in a year, a day in a month. An hour has nothing inside.
    pub fn inside(self, key: u32) -> Option<Self> {
        match self.span {
            Span::Day => None,
            Span::Week | Span::Month => Some(Self::new(Span::Day, key)),
            Span::Year | Span::All => Some(Self::new(Span::Month, key * 100 + 1)),
        }
    }

    /// "Today", "15-21 December", "December 2026", "2026".
    pub fn title(self, today: u32) -> SharedString {
        match self.span {
            Span::Day => sentence(&when(self.date, today)),
            Span::Week => {
                let monday = shift(self.date, -(weekday(self.date) as i32));
                range(monday, shift(monday, 6), today)
            }
            Span::Month => month_title(self.date),
            Span::Year => (self.date / 10_000).to_string().into(),
            Span::All => t("ui.span.all"),
        }
    }

    /// What a bar stands for: "20-21 h", "Tuesday, 22 December", "December 2026".
    pub fn bar(self, key: u32) -> SharedString {
        match self.span {
            Span::Day => hours(key, key + 1),
            Span::Week | Span::Month => sentence(&full_day(key)),
            Span::Year | Span::All => month_title(key * 100 + 1),
        }
    }
}

/// The name of a kind of period, for the tabs: "Today", "Week"...
pub fn span_name(span: Span) -> SharedString {
    t(match span {
        Span::Day => "ui.span.day",
        Span::Week => "ui.span.week",
        Span::Month => "ui.span.month",
        Span::Year => "ui.span.year",
        Span::All => "ui.span.all",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_follow_each_other() {
        let step = |span, date, by| Period::new(span, date).moved(by).date;
        assert_eq!((step(Span::Day, 20270101, -1), step(Span::Week, 20261222, 1)), (20261231, 20261229));
        assert_eq!(
            (step(Span::Month, 20261231, -1), step(Span::Month, 20261222, 1), step(Span::Month, 20270115, -13)),
            (20261101, 20270101, 20251201)
        );
        assert_eq!((step(Span::Year, 20261222, -1), step(Span::All, 20261222, 5)), (20250101, 20261222));
    }

    #[test]
    fn a_bar_leads_inside() {
        let inside = |span, key| Period::new(span, 20261222).inside(key).map(|period| (period.span, period.date));
        assert_eq!(inside(Span::Year, 202603), Some((Span::Month, 20260301)));
        assert_eq!(inside(Span::Month, 20261205), Some((Span::Day, 20261205)));
        assert_eq!(inside(Span::Day, 21), None);
    }

    #[test]
    fn every_period_has_a_name() {
        for span in Period::SPANS {
            let period = Period::new(span, 20261222);
            assert!(!period.title(20261222).is_empty() && !span_name(span).starts_with("ui."));
        }
        // A week that ends in the next year.
        assert!(Period::new(Span::Week, 20270102).title(20270102).contains("2026"));
        assert!(Period::new(Span::Month, 20261222).bar(20261222).contains("22"));
        assert!(Period::new(Span::Day, 20261222).bar(20).contains("21"));
    }
}
