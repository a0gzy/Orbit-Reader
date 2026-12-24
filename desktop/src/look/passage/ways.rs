//! The times of the ways: when the old screen goes, when a book flies, when it opens, when the land sinks and the new screen comes. Only
//! arithmetic; everything runs from 0 to 1.
//!
//! The order is the same everywhere: in the first third the old screen goes, then for a moment there is only the sky with what is on its
//! way, then the new screen comes. `t` is a share of the whole way, `open` how far a book is open: both can turn round anywhere.
use super::Seat;
use crate::{look::weighty, ui::Mix};

/// What kind of way it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// A book comes near and opens.
    Opens,
    /// It closes and goes.
    Closes,
    /// A closed one goes from place to place.
    Flies,
    /// No book at all.
    Goes,
}

/// The part of a movement that lies between two shares of it, 0 to 1.
pub fn part(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0., 1.)
}

/// Whether the lamp hangs in the lower half of the ring, 1, or in the upper one, 0. Its way leads around the cover that comes near: from below
/// it falls first and then goes to its side, from the top it goes to its side first.
pub fn hangs(share: f32) -> f32 {
    soft(part((1. - (share * std::f32::consts::TAU).cos()) / 2., 0.3, 0.6))
}

/// Leaves and arrives softly, without hurrying in between.
pub fn soft(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Way {
    /// From one seat to another; None where a screen shows no book.
    pub fn of(from: Option<&Seat>, to: Option<&Seat>) -> Self {
        match from.zip(to).map(|(from, to)| to.open - from.open) {
            None => Self::Goes,
            Some(more) if more > 0. => Self::Opens,
            Some(less) if less < 0. => Self::Closes,
            Some(_) => Self::Flies,
        }
    }

    /// The whole of it, but for a book that opens: that takes its own time.
    pub fn seconds(self) -> f32 {
        match self {
            Self::Opens => 0.6,
            Self::Closes => 0.56,
            Self::Flies => 0.46,
            Self::Goes => 0.42,
        }
    }

    /// Seconds in which a closed book opens, or an open one closes.
    pub fn turns(self) -> f32 {
        if self == Self::Closes { 0.3 } else { 0.4 }
    }

    /// A book is near enough to be opened when it has this part of its size there.
    pub const NEAR: f32 = 0.9;

    /// Where on its way a book begins that is only so far open: one that somebody sends back before it was open needs no time to close.
    pub fn begins(self, open: f32) -> f32 {
        if self == Self::Closes { Self::CLOSED * (1. - part(open, 0.4, 1.)) } else { 0. }
    }

    /// So long an open book closes before it leaves.
    const CLOSED: f32 = 0.32;

    /// The cover on its way from seat to seat. It is near before it opens, and closed before it leaves.
    pub fn flight(self, t: f32) -> f32 {
        let t = match self {
            Self::Opens => part(t, 0., 0.62),
            Self::Closes => part(t, Self::CLOSED, 1.),
            _ => t,
        };
        weighty(t)
    }

    /// The land goes up or down, with everything that lies on it.
    pub fn ground(self, t: f32) -> f32 {
        match self {
            Self::Opens => weighty(part(t, 0., 0.5)),
            Self::Closes => soft(part(t, 0.22, 0.92)),
            _ => weighty(part(t, 0., 0.86)),
        }
    }

    /// The ring of the open book on its way to be a strip, or back: how far it is pulled to both sides, and how far it has come down.
    /// `hangs`: where the lamp hangs on it.
    pub fn bends(self, t: f32, hangs: f32) -> (f32, f32) {
        let (first, then) = match self {
            Self::Closes => (soft(part(t, 0.02, 0.76)), soft(part(t, 0.4, 1.))),
            _ => (weighty(part(t, 0., 0.43)), soft(part(t, 0.08, 0.76))),
        };
        // It comes down before it opens and closes before it goes up, when the lamp is at the foot; the other way round at the top.
        let hangs = if self == Self::Closes { 1. - hangs } else { hangs };
        (first.mix(then, hangs), then.mix(first, hangs))
    }

    /// The lamp between two places that have nothing in common.
    pub fn lamp(self, t: f32) -> f32 {
        soft(part(t, 0., 0.86))
    }

    /// What belongs to the new screen alone.
    pub fn comes(self, t: f32) -> f32 {
        let (from, to) = match self {
            Self::Opens => (0.55, 1.),
            Self::Closes => (0.44, 0.94),
            _ => (0.36, 0.9),
        };
        soft(part(t, from, to))
    }
}

/// What a book that opens shows, each from 0 to 1 while `open` goes from 0 to 1: a closed book that lies there, and a page that is the whole
/// window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Opened {
    /// How far the cover is turned: half-way it stands on its edge, then its inside falls to the left.
    pub turned: f32,
    /// The paper grows from the size of the cover to that of a page, and then to that of the window.
    pub page: f32,
    pub window: f32,
    /// How much is seen of the text on the left page: only when the inside of the cover lies there.
    pub left: f32,
}

impl Opened {
    pub fn at(open: f32) -> Self {
        Self {
            turned: soft(part(open, 0., 0.84)),
            page: soft(part(open, 0.26, 0.7)),
            window: soft(part(open, 0.6, 0.94)),
            left: soft(part(open, 0.64, 0.88)),
        }
    }
}

/// The place of a cover that has made this part of its way.
pub fn between(from: &Seat, to: &Seat, flies: f32, open: f32) -> Seat {
    let lying = to.lying.or(from.lying);
    Seat { place: from.place.mix(to.place, flies), open, light: from.light.mix(to.light, flies), lying, ..*to }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::prelude::v1::test;

    const SKY: Seat = Seat { book: 0, place: [668., 113., 212., 318.], open: 0., light: 1., lying: None };
    const PAGE: Seat = Seat { book: 0, place: [720., 80., 436., 654.], open: 1., light: 1., lying: None };
    const ALL: [Way; 4] = [Way::Opens, Way::Closes, Way::Flies, Way::Goes];

    #[test]
    fn every_part_begins_and_ends_with_the_way() {
        for way in ALL {
            let wide = [|way: Way, t: f32| way.bends(t, 0.).0, |way: Way, t: f32| way.bends(t, 0.8).0];
            let low = [|way: Way, t: f32| way.bends(t, 0.).1, |way: Way, t: f32| way.bends(t, 0.8).1];
            let others: [fn(Way, f32) -> f32; 4] = [Way::flight, Way::ground, Way::lamp, Way::comes];
            for part in others.into_iter().chain(wide).chain(low) {
                assert_eq!((part(way, 0.), part(way, 1.)), (0., 1.), "{way:?}");
                let all: Vec<f32> = (0..=200).map(|i| part(way, i as f32 / 200.)).collect();
                // Never back, and no jump: not more than a tenth of the way in a hundredth of the time.
                assert!(all.windows(2).all(|pair| (-1e-6..0.05).contains(&(pair[1] - pair[0]))), "{way:?}");
            }
        }
        assert_eq!((Opened::at(0.).turned, Opened::at(0.).page, Opened::at(0.).window, Opened::at(0.).left), (0., 0., 0., 0.));
        assert_eq!((Opened::at(1.).turned, Opened::at(1.).page, Opened::at(1.).window, Opened::at(1.).left), (1., 1., 1., 1.));
    }

    /// The old screen is gone before anything of the new one is seen.
    #[test]
    fn two_screens_are_never_seen_at_once() {
        for way in ALL {
            let gone = super::super::VEIL / way.seconds();
            assert!(gone < 0.37 && way.comes(gone) == 0., "{way:?}: {gone}");
        }
        // The text under a cover that opens: that begins when the old screen is gone, from the sky, from a spine, from the statistics.
        for high in [318., 240., 306.] {
            let near = (0..=100).map(|i| i as f32 / 100.).find(|&t| high.mix(654., Way::Opens.flight(t)) >= Way::NEAR * 654.).unwrap();
            assert!((0.98 * super::super::VEIL..0.24).contains(&(near * Way::Opens.seconds())), "{high}: {near}");
        }
    }

    #[test]
    fn a_book_is_near_before_it_opens_and_closed_before_it_leaves() {
        assert_eq!((Way::of(Some(&SKY), Some(&PAGE)), Way::of(Some(&PAGE), Some(&SKY))), (Way::Opens, Way::Closes));
        assert_eq!((Way::of(Some(&SKY), Some(&SKY)), Way::of(None, Some(&SKY))), (Way::Flies, Way::Goes));
        assert_eq!((between(&SKY, &PAGE, 0., 0.), between(&SKY, &PAGE, 1., 1.), between(&PAGE, &SKY, 1., 0.)), (SKY, PAGE, SKY));
        // It stands on its edge only over the page where it is read.
        let near = |t: f32| Way::Opens.flight(t);
        let begins = (0..=100).map(|i| i as f32 / 100.).find(|&t| SKY.place[3].mix(PAGE.place[3], near(t)) >= Way::NEAR * PAGE.place[3]);
        assert!(near(begins.unwrap() + 0.42 * Way::Opens.turns() / Way::Opens.seconds()) > 0.98);
        assert!(Way::Closes.flight(0.58 * Way::Closes.turns() / Way::Closes.seconds()) < 0.02);
    }

    #[test]
    fn a_way_can_be_turned_round_anywhere() {
        for flies in [0.1, 0.35, 0.6, 0.9] {
            let half = between(&SKY, &PAGE, flies, 0.4);
            let back = between(&half, &SKY, 0., half.open);
            assert_eq!((back.place, back.open), (half.place, half.open));
        }
        // An open book closes first; one that is hardly open leaves at once.
        assert_eq!((Way::Closes.begins(1.), Way::Closes.begins(0.4), Way::Closes.begins(0.1)), (0., 0.32, 0.32));
        assert!(Way::Closes.flight(Way::Closes.begins(0.2) + 0.05) > 0. && Way::Opens.begins(0.5) == 0.);
    }
}
