//! How dark a shadow is. At night a thing that hangs before the others needs a deep one, or nobody sees it; on paper by day the same shadow
//! would be a stain. Whoever draws a frame says once how much day it has, and every shadow of it follows.
use super::motion::Mix as _;
use gpui::{Hsla, hsla};
use std::cell::Cell;

thread_local! {
    static DAY: Cell<f32> = const { Cell::new(0.) };
}

/// How much of a shadow is left on paper.
const SOFT: f32 = 0.36;

/// How much day it is in the frame that is drawn: 0 at night, 1 by day, between them while one goes over to the other.
pub fn day() -> f32 {
    DAY.get()
}

pub fn set_day(share: f32) {
    DAY.set(share.clamp(0., 1.));
}

/// The colour of a shadow that is `alpha` deep at night.
pub fn shade(alpha: f32) -> Hsla {
    let night = hsla(0., 0., 0., alpha);
    if day() <= 0. {
        return night;
    }
    // Paper lies in warm light: its shadow is a dark ink, not soot.
    night.mix(hsla(0.62, 0.3, 0.12, alpha * SOFT), day())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shadow_by_day_is_soft() {
        assert_eq!(shade(0.6), hsla(0., 0., 0., 0.6));
        set_day(1.);
        assert!((shade(0.6).a - 0.6 * SOFT).abs() < 1e-4 && shade(0.).a == 0.);
        set_day(0.);
    }
}
