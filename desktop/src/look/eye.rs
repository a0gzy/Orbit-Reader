//! Colours as the eye tells them apart: OKLab, where the same step is the same difference, and its way of saying a colour by lightness,
//! strength and hue. And the contrast of words to what is behind them.
use gpui::{Hsla, Rgba};

fn linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn curved(c: f32) -> f32 {
    if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1. / 2.4) - 0.055 }
}

pub fn channels(colour: Hsla) -> [f32; 3] {
    let colour = Rgba::from(colour);
    [colour.r, colour.g, colour.b]
}

/// As six digits have it.
pub fn hex(colour: Hsla) -> u32 {
    u32::from(Rgba::from(colour)) >> 8
}

/// Lightness and the two axes of colour.
pub fn oklab(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(linear);
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_994 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// The channels of a colour of OKLab before they are curved; below 0 or over 1 when no screen can show it.
fn back([l, a, b]: [f32; 3]) -> [f32; 3] {
    let long = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let middle = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let short = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * long - 3.307_711_6 * middle + 0.230_969_94 * short,
        -1.268_438 * long + 2.609_757_4 * middle - 0.341_319_4 * short,
        -0.004_196_086 * long - 0.703_418_6 * middle + 1.707_614_7 * short,
    ]
}

/// A colour by its lightness (0 to 1), its strength (0 is grey, 0.15 a strong one) and its hue in degrees. One that no screen can show
/// gets weaker until it exists: lightness and hue are what they shall be.
pub fn oklch(lightness: f32, strength: f32, hue: f32) -> Hsla {
    let (sin, cos) = hue.to_radians().sin_cos();
    let of = |strength: f32| back([lightness, strength * cos, strength * sin]);
    let exists = |strength: f32| of(strength).iter().all(|c| (-1e-4..=1.0001).contains(c));
    let (mut low, mut high) = (0., strength);
    if exists(strength) {
        low = strength;
    } else {
        for _ in 0..16 {
            let middle = (low + high) / 2.;
            if exists(middle) { low = middle } else { high = middle }
        }
    }
    let [r, g, b] = of(low).map(|c| curved(c.clamp(0., 1.)));
    Rgba { r, g, b, a: 1. }.into()
}

/// Contrast of two colours as WCAG counts it: words need 4.5, large ones 3.
pub fn contrast(a: Hsla, b: Hsla) -> f32 {
    let light = |colour| {
        let [r, g, b] = channels(colour).map(linear);
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// How far two colours are from each other for the eye.
pub fn apart(a: Hsla, b: Hsla) -> f32 {
    let (a, b) = (oklab(channels(a)), oklab(channels(b)));
    a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt()
}

/// How opposite the hues of two colours are: 0 for the same one or when one of them is grey, 1 on the other side of the circle.
pub fn opposite(a: Hsla, b: Hsla) -> f32 {
    let ([_, ax, ay], [_, bx, by]) = (oklab(channels(a)), oklab(channels(b)));
    let (strong, weak) = (ax.hypot(ay).max(bx.hypot(by)), ax.hypot(ay).min(bx.hypot(by)));
    if strong < 1e-4 {
        return 0.;
    }
    let turned = (1. - (ax * bx + ay * by) / (ax.hypot(ay) * bx.hypot(by)).max(1e-9)) / 2.;
    turned.clamp(0., 1.) * (weak / strong * 2.).min(1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::rgb;
    use std::prelude::v1::test;

    #[test]
    fn a_colour_comes_back_from_its_lightness_strength_and_hue() {
        for hex in [0xB45600_u32, 0x10393F, 0xF5B63B, 0x7A2B3A] {
            let colour = Hsla::from(rgb(hex));
            let [l, a, b] = oklab(channels(colour));
            let again = oklch(l, a.hypot(b), b.atan2(a).to_degrees());
            assert!(apart(colour, again) < 0.004, "{hex:06x}: {colour:?} {again:?}");
        }
        // Too strong for a screen: the same hue and lightness, only weaker.
        let [l, a, b] = oklab(channels(oklch(0.56, 0.4, 57.)));
        assert!((l - 0.56).abs() < 0.01 && (b.atan2(a).to_degrees() - 57.).abs() < 2., "{l} {a} {b}");
    }

    #[test]
    fn opposite_hues_are_told_apart_from_near_ones() {
        let (gold, blue, orange, grey) = (rgb(0xF5B63B).into(), rgb(0x85CDE5).into(), rgb(0xFAAA51).into(), rgb(0x888888).into());
        assert!(opposite(gold, blue) > 0.6 && opposite(gold, orange) < 0.05 && opposite(gold, grey) < 0.05);
        assert!(contrast(rgb(0).into(), rgb(0xffffff).into()) > 20.9);
    }
}
