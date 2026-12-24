//! The day. The hue is that of the night, but the window is very light paper and the words are ink. No lamp outshines paper, so by day it
//! is a strong dark colour that carries light letters; nothing glows, and what hangs or flies has a soft shadow (`ui::shade`).
//!
//! Every palette of the file has its day by the same rule: lightness and strength of a role are the same for all, only the hues differ.
use super::{
    eye::{contrast, oklch},
    palette::Colours,
};
use crate::ui::Mix as _;
use gpui::{Hsla, black};

/// The hues of a palette in degrees: its cloth and its night, its lamp, the light that falls from the lamp.
#[derive(Clone, Copy, Debug)]
pub struct Hues {
    pub night: f32,
    pub lamp: f32,
    pub dusk: f32,
    /// How much colour its paper has: a grey cover makes grey paper.
    pub strength: f32,
}

/// Where the strong colours of the day lie between the light and the lamp. A yellow that gets dark becomes mud; on the way to its light
/// it becomes the orange of a ripe fruit, and that is where the yellow ones end.
const RIPE: f32 = 0.42;
const ORANGE: f32 = 53.;
/// Hues that would still be yellow there.
const YELLOW: std::ops::Range<f32> = ORANGE..110.;

impl Hues {
    fn between(self, share: f32) -> f32 {
        let turn = (self.lamp - self.dusk + 540.).rem_euclid(360.) - 180.;
        (self.dusk + turn * share).rem_euclid(360.)
    }
}

/// A colour of this strength and hue, as light as it may be for words on this ground.
fn inked(ground: Hsla, (mut lightness, strength, hue): (f32, f32, f32), least: f32) -> Hsla {
    loop {
        let ink = oklch(lightness, strength, hue);
        if lightness < 0.2 || contrast(ink, ground) >= least {
            return ink;
        }
        lightness -= 0.01;
    }
}

/// The window by day, from the colours of its night.
pub fn window(night: &Colours, hues: Hues) -> Colours {
    let paper = |lightness: f32, strength: f32| oklch(lightness, strength * hues.strength, hues.night);
    let (ripe, lamp) = (hues.between(RIPE), hues.between(0.8));
    let ripe = if YELLOW.contains(&ripe) { ORANGE } else { ripe };
    let warm = |lightness: f32, strength: f32| oklch(lightness, strength, ripe);
    // Large fields of light stay calm; a pale blue looks stronger than a pale orange.
    let cold = 1. - 0.4 * (1. - (lamp - 225.).abs() / 60.).clamp(0., 1.);
    let light = |lightness: f32, strength: f32| oklch(lightness, strength * cold, lamp);
    let room = paper(0.962, 0.014);
    Colours {
        room,
        floor: paper(0.925, 0.018),
        shelf: paper(0.988, 0.006),
        well: paper(0.865, 0.032),
        text: paper(0.27, 0.04),
        quiet: paper(0.45, 0.04),
        beam: light(0.94, 0.042),
        core: light(0.878, 0.08),
        title: warm(0.37, 0.1),
        soft: warm(0.45, 0.09),
        // Blue is darker than orange of the same lightness for the eye, not for the rule.
        lamp: inked(room, (0.56, 0.16, ripe), 4.6),
        ink: light(0.99, 0.01),
        rim: warm(0.63, 0.13),
        name: paper(0.4, 0.07),
        name2: warm(0.5, 0.13),
        act: paper(0.53, 0.105),
        open: oklch(0.67, 0.155, hues.between(0.6)),
        // The rest belongs to books, and to the page that is read: that keeps the paper somebody chose for it.
        ..*night
    }
}

/// A book by day: its cloth lies in the light, with the letters that it has there.
pub fn book(night: &Colours, window: &Colours) -> Colours {
    let foot = |colour: Hsla| colour.mix(black(), 0.14);
    Colours { dim: night.lit.map(|cloth| [cloth, foot(cloth)]), name: night.text, open: window.open, ..*night }
}
