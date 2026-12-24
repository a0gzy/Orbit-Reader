//! Where everything stands in a window of any size: beside a month the ring is small, for a year it is the heart of the page, and all time
//! belongs to the pile of all books. On the way from one to the other every part goes from its place to its place.
use super::{chart, side};
use crate::{
    look::MARGIN,
    ui::{Mix, Room},
};

macro_rules! places {
    ($($(#[$about:meta])* $place:ident)+) => {
        #[derive(Clone, Copy, PartialEq, Debug)]
        pub struct Places {
            $($(#[$about])* pub $place: f32,)+
        }

        impl Mix for Places {
            fn mix(self, to: Self, share: f32) -> Self {
                Self { $($place: self.$place.mix(to.$place, share),)+ }
            }
        }
    };
}

places! {
    /// Width of the left field; left edge and width of what stands beside it.
    side
    left
    wide
    /// Width of the chart; left edge and width of the right column.
    chart
    right
    narrow
    /// Upper edge and height of the columns.
    chart_at
    high
    /// The middle of the ring, and how far from it everything of the ring is.
    ring_x
    ring_y
    reach
    /// What stands between a small ring and the pile: when one reads.
    beside_x
    beside_y
    beside_wide
    beside_high
    /// The heading of the pile and what lies under it: left edge, width, upper edge, and height of the pile.
    pile_x
    pile_wide
    pile_at
    pile
    /// Upper edges of the devices and of the days in a row.
    devices_at
    week_at
    /// How far the ring has grown, and how far the pile has, 0 to 1.
    grown
    piled
}

/// The page begins here, and so much stays free at the foot of the window.
pub const TOP: f32 = 64.;
const FOOT: f32 = 20.;
/// Heights of the devices with their heading, and of the days in a row.
const DEVICES: f32 = 112.;
pub const WEEK: f32 = 132.;
/// From so much more height than in the sketch on a window is a tall one; then the hours of reading are so high.
const TALL: f32 = 200.;
const HABITS: f32 = 310.;
/// Between two blocks of the right column.
const AIR: f32 = 24.;
/// Between the chart and the right column.
const BETWEEN: f32 = 30.;
/// Height of the columns of all time.
const TIMELINE: f32 = 100.;
/// From the heading of the pile to its first book.
pub const HEAD: f32 = 36.;
/// Room for the heading and for the names around the columns of the months.
pub const MONTHS: f32 = 36.;
const NAMES: f32 = 28.;

/// What only stands beside a small ring goes in the first part of the way, what belongs to a large one comes in the last part.
pub fn early(grown: f32) -> f32 {
    (1. - grown / 0.35).clamp(0., 1.)
}

pub fn late(grown: f32) -> f32 {
    ((grown - 0.65) / 0.35).clamp(0., 1.)
}

impl Places {
    /// `bare`: all time is only some weeks long, or has no days at all, and the pile lies there alone.
    pub fn now(room: Room, grown: f32, piled: f32, bare: bool) -> Self {
        let between = |a: Self, b: fn(Room) -> Self, share: f32| match share {
            0. => a,
            1. => b(room),
            _ => a.mix(b(room), share),
        };
        between(between(Self::small(room), Self::large, grown), if bare { Self::alone } else { Self::whole }, piled)
    }

    /// Beside a day, a week or a month.
    fn small(room: Room) -> Self {
        let (wide, high) = (room.wide(), room.high());
        let side = side::WIDE + (wide * 0.18).min(56.);
        let left = side + 24.;
        let all = room.w - left - MARGIN;
        let narrow = 300. + ((all - 928.) * 0.25).clamp(0., 90.);
        let chart = all - narrow - BETWEEN;
        let foot = room.h - FOOT;
        let chart_at = 200.;
        // A tall window has the whole width for its ring; the hours of reading go under the pile then.
        let tall = high >= TALL;
        let reach = if tall { (177. + high * 0.38).min(chart / 2.) } else { (177. + high * 0.2).min(chart * 0.31) };
        let below = foot - 2. * reach;
        let right = left + all - narrow;
        let week_at = foot - WEEK;
        let devices_at = week_at - AIR - DEVICES;
        let beside_x = if tall { right } else { left + 2. * reach + 30. };
        let beside_high = if tall { HABITS } else { 2. * reach - 14. };
        let beside_y = if tall { devices_at - AIR - HABITS } else { below + 10. };
        let pile_foot = if tall { beside_y } else { devices_at };
        Self {
            side,
            left,
            wide: all,
            chart,
            right,
            narrow,
            chart_at,
            high: below - 14. - chart::RIBBON - chart::RIBBON_HIGH - chart_at,
            ring_x: left + if tall { chart / 2. } else { reach },
            ring_y: foot - reach,
            reach,
            beside_x,
            beside_y,
            beside_wide: if tall { narrow } else { left + chart - beside_x },
            beside_high,
            pile_x: right,
            pile_wide: narrow,
            pile_at: chart_at,
            pile: pile_foot - AIR - chart_at - HEAD,
            devices_at,
            week_at,
            grown: 0.,
            piled: 0.,
        }
    }

    /// The pile of all time: it lies in the middle, over the months in which it grew.
    fn whole(room: Room) -> Self {
        let small = Self::small(room);
        let foot = room.h - FOOT;
        let high = TIMELINE + room.high() * 0.12;
        let chart_at = foot - chart::RIBBON - chart::RIBBON_HIGH - high;
        Self {
            chart_at,
            high,
            pile_x: small.left,
            pile_wide: small.chart,
            pile: chart_at - MONTHS - AIR - small.pile_at - HEAD,
            devices_at: foot - DEVICES,
            week_at: room.h + 40.,
            piled: 1.,
            ..small
        }
    }

    /// The same without the months: the pile stands at the foot of the window, and the chart lies below it.
    fn alone(room: Room) -> Self {
        let whole = Self::whole(room);
        let foot = room.h - FOOT - 14.;
        Self { chart_at: room.h + 80., pile: foot - whole.pile_at - HEAD, ..whole }
    }

    /// The heart of a year or of all time.
    fn large(room: Room) -> Self {
        let small = Self::small(room);
        let foot = room.h - FOOT;
        // The columns keep at least this height; what the ring cannot use is theirs.
        let least = 124.;
        let top = TOP - 6.;
        let reach = ((foot - top - NAMES - least - MONTHS - 8.) / 2.).min(small.chart / 2.);
        let free = foot - top - 2. * reach - NAMES - MONTHS - 8.;
        let high = free.min(least + 0.75 * (free - least));
        let devices_at = foot - DEVICES;
        Self {
            chart_at: foot - NAMES - high,
            high,
            ring_x: small.left + small.chart / 2.,
            ring_y: top + reach + (free - high) / 2.,
            reach,
            pile_at: TOP,
            pile: devices_at - AIR - TOP - HEAD,
            devices_at,
            week_at: room.h + 40.,
            grown: 1.,
            ..small
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_its_place_in_every_window() {
        for (w, h) in [(1440., 900.), (1674., 900.), (1600., 900.), (1440., 1200.), (1440., 1032.), (2133., 900.)] {
            let room = Room { w, h };
            for places in [Places::now(room, 0., 0., false), Places::now(room, 1., 0., false)] {
                // The ring lies in the middle column and in the window.
                assert!(places.ring_x - places.reach >= places.left - 0.01, "{w} x {h}: {places:?}");
                assert!(places.ring_x + places.reach <= places.left + places.chart + 0.01, "{w} x {h}: {places:?}");
                assert!(places.ring_y - places.reach >= 48. && places.ring_y + places.reach <= h, "{w} x {h}: {places:?}");
                assert!(places.high >= 120. && places.chart_at + places.high <= h, "{w} x {h}: {places:?}");
                // The right column: the pile, the devices, and beside a month the days in a row.
                assert!(places.pile >= 300. && places.pile_at + HEAD + places.pile <= places.devices_at, "{w} x {h}: {places:?}");
                assert!((places.right + places.narrow - (w - MARGIN)).abs() < 0.01);
            }
            let small = Places::now(room, 0., 0., false);
            // Columns, their ribbon, then the ring; beside it the hours have room.
            let ribbon = small.chart_at + small.high + chart::RIBBON + chart::RIBBON_HIGH;
            assert!(ribbon < small.ring_y - small.reach && small.beside_wide >= 190., "{w} x {h}: {small:?}");
            assert!(small.beside_y + small.beside_high <= h && small.beside_high >= 300., "{w} x {h}: {small:?}");
            let large = Places::now(room, 1., 0., false);
            assert!(large.reach > small.reach && large.chart_at - MONTHS >= large.ring_y + large.reach, "{w} x {h}: {large:?}");
            // The pile of all time is higher and wider than it is thick, and the months lie under it.
            let whole = Places::now(room, 0., 1., false);
            assert!(whole.pile >= 380. && whole.pile_wide > 1.9 * small.pile_wide - 10., "{w} x {h}: {whole:?}");
            assert!(whole.pile_at + HEAD + whole.pile + MONTHS < whole.chart_at, "{w} x {h}: {whole:?}");
            assert!(whole.chart_at + whole.high + chart::RIBBON + chart::RIBBON_HIGH <= h - FOOT + 0.01, "{w} x {h}: {whole:?}");
            // Without the months it has their room.
            let alone = Places::now(room, 0., 1., true);
            assert!(alone.pile > whole.pile + 150. && alone.pile_at + HEAD + alone.pile < h && alone.chart_at > h, "{w} x {h}: {alone:?}");
        }
    }

    #[test]
    fn half_way_is_between_both_places() {
        let room = Room { w: 1440., h: 900. };
        let [small, half, large] = [0., 0.5, 1.].map(|grown| Places::now(room, grown, 0., false));
        assert!(small.reach < half.reach && half.reach < large.reach && half.side == small.side);
        assert_eq!((small.grown, half.grown, large.grown), (0., 0.5, 1.));
        assert_eq!([0., 0.5, 1.].map(|grown| (early(grown), late(grown))), [(1., 0.), (0., 0.), (0., 1.)]);
    }
}
