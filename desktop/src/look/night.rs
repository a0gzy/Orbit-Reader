//! The colours of the window: a night that takes its light from the open book, or always the same one from the theme; by day the same on
//! paper. `palette` makes a room of one hue; here it becomes a sky with a horizon. Everything is one value that moves as a whole: sky,
//! ground, lamp and words go over to the next book, to another light and from night to day in the same movement.
//!
//! ```ignore
//! let mut light = lamp(book);              // `Ease<Night>`, at rest
//! light.to(night(other));                  // another book: one movement of `TURN`
//! step(window, &mut [&mut light]);         // once per frame
//! let c = light.at;                        // Copy; `&c` goes wherever `&Night` or `&Colours` is asked for
//! ```
use super::{
    down,
    eye::opposite,
    palette::{self, Colours, colours},
};
use crate::{
    prefs::{Day, Theme},
    ui::{Drawing, Ease, Mix, arc, circle, curve, day, pt, px},
};
use gpui::{Div, Hsla, ParentElement as _, Styled as _, black, div, white};
use std::{ops::Deref, rc::Rc, time::Duration};

/// Another book becomes the light: covers, lamp, title and colours take this time together.
pub const TURN: Duration = Duration::from_millis(620);

/// How things move that have a weight: at once when they are asked, and they come to rest slowly.
pub fn weighty(t: f32) -> f32 {
    curve::out(t.powf(1.3))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Night {
    /// What `palette` makes of the cover, by roles: `text`, `quiet`, `title`, `soft`, `lamp`, `rim`, ...
    own: Colours,
    /// The sky at the upper edge of the window, and where it meets the horizon.
    pub sky: [Hsla; 2],
    /// The light in the air around the lamp, where it is strongest.
    pub glow: Hsla,
    /// The disc behind the cover, its upper and its lower edge: the moon of this night.
    pub moon: [Hsla; 2],
    /// The ground, right under the horizon and at the foot of the window.
    pub land: [Hsla; 2],
    /// Circles, the horizon, ticks: thin lines that nobody has to read. Take it with an opacity.
    pub line: Hsla,
    /// 0 at night, 1 by day.
    pub day: f32,
}

impl Deref for Night {
    type Target = Colours;

    fn deref(&self) -> &Colours {
        &self.own
    }
}

/// How far two colours are from going over into each other directly: 0 for near hues, 1 for those that would be grey half-way.
fn strange(from: Hsla, to: Hsla) -> f32 {
    ((opposite(from, to) - 0.12) / 0.4).clamp(0., 1.)
}

/// The share of the way for colours that are strangers: each keeps its own half, and they change places in the middle.
fn halves(share: f32, strange: f32) -> f32 {
    share.mix(curve::both(((share - 0.44) / 0.16).clamp(0., 1.)), strange)
}

/// From one light to another one. Two lights are not two paints: gold and blue mixed are mud, and a hand can hold a book half-way for as
/// long as it likes. So the one goes down into what is behind it (`via`), and out of that the other one comes up. `deep`: how far down,
/// when their hues are opposite; near ones go over directly.
fn passes(from: Hsla, to: Hsla, via: Hsla, deep: f32, share: f32) -> Hsla {
    if share <= 0. || share >= 1. || from == to {
        return from.mix(to, share);
    }
    let strange = strange(from, to);
    let down = curve::both((1. - (share - 0.52).abs() / 0.48).clamp(0., 1.));
    from.mix(to, halves(share, strange)).mix(via, deep * strange * down)
}

/// Between night and day, or a dark and a light page, the ground passes through the grey of its words. They wait for the middle of the way and go over in a moment:
/// light ones as long as it is dark, ink as soon as it is light.
fn dawn(ground: Colours, a: &Colours, b: &Colours, share: f32) -> Colours {
    let words = a.mix(*b, ((share - 0.43) / 0.14).clamp(0., 1.));
    let Colours { text, quiet, title, soft, lamp, ink, rim, name, name2, act, open, print, hush, .. } = words;
    Colours { text, quiet, title, soft, lamp, ink, rim, name, name2, act, open, print, hush, ..ground }
}

impl Night {
    /// Only the large disc is silver. Small satellites carry icons and need their original contrast.
    pub fn disc(&self, out: &mut Drawing, x: f32, y: f32, r: f32) {
        let top = self.moon[0].mix(white(), self.lunar);
        let bottom = self.moon[1].mix(white().mix(self.rim, 0.39), self.lunar);
        out.fill(&circle(x, y, r), down(top, bottom));
        if self.lunar > 0. {
            for (dx, dy, size) in [
                (-0.63, -0.32, 0.15),
                (-0.46, -0.57, 0.065),
                (-0.76, 0.09, 0.05),
                (0.61, 0.39, 0.12),
                (0.72, 0.17, 0.055),
                (0.39, 0.68, 0.045),
            ] {
                let at = (x + dx * r, y + dy * r);
                out.dot((at.0, at.1 + size * r * 0.12), size * r, white().opacity(0.48 * self.lunar));
                out.dot(at, size * r, self.rim.opacity(0.18 * self.lunar));
            }
            out.line(&circle(x, y, r), 1.5, self.rim.opacity(0.65 * self.lunar));
        }
    }

    /// What stands out most among things of its kind: at night the lightest one, on paper the colour of the lamp.
    pub fn peak(&self) -> Hsla {
        self.title.mix(self.lamp, self.day)
    }

    /// The place of something that is not there: a day that comes, an empty hour. One step from the room to what can be seen.
    pub fn empty(&self) -> Hsla {
        self.shelf.mix(self.floor.mix(self.well, 0.3), self.day)
    }

    /// Words on a colour of a chart: light ones at night, and by day too as soon as the ink would not stand out.
    pub fn over(&self, ground: Hsla) -> Hsla {
        if self.day > 0.5 && palette::contrast(self.text, ground) < 5. { self.ink } else { self.text }
    }
}

impl Mix for Night {
    fn mix(self, to: Self, share: f32) -> Self {
        if share <= 0. {
            return self;
        } else if share >= 1. {
            return to;
        }
        // The night keeps its hue as long as its lamp; from night to day it goes over evenly.
        let whole = if self.day == to.day { halves(share, strange(self.act, to.act)) } else { share };
        let both = |a: [Hsla; 2], b: [Hsla; 2]| [a[0].mix(b[0], whole), a[1].mix(b[1], whole)];
        let (sky, text) = (both(self.sky, to.sky), self.text.mix(to.text, whole));
        // What shines sinks into the sky; what is written or pressed must be read all the way, so it goes through the colour of words.
        let shines = |a: Hsla, b: Hsla| passes(a, b, sky[1], 0.72, share);
        let says = |a: Hsla, b: Hsla| passes(a, b, text, 0.85, share);
        let (a, b) = (&self.own, &to.own);
        let own = Colours {
            beam: shines(a.beam, b.beam),
            core: shines(a.core, b.core),
            title: says(a.title, b.title),
            soft: says(a.soft, b.soft),
            lamp: says(a.lamp, b.lamp),
            rim: says(a.rim, b.rim),
            open: says(a.open, b.open),
            ..self.own.mix(to.own, whole)
        };
        Self {
            own: if self.day == to.day { own } else { dawn(own, a, b, share) },
            sky,
            glow: shines(self.glow, to.glow),
            moon: [shines(self.moon[0], to.moon[0]), shines(self.moon[1], to.moon[1])],
            land: both(self.land, to.land),
            line: self.line.mix(to.line, whole),
            day: self.day.mix(to.day, share),
        }
    }
}

impl From<Colours> for Night {
    fn from(own: Colours) -> Self {
        let c = &own;
        if c.room.l > 0.6 {
            return Self {
                // The morning: the air is light, over the horizon a breath of the lamp, and the disc is a pale sun.
                sky: [c.room, c.room.mix(c.beam, 0.45)],
                glow: c.shelf.mix(white(), 0.6),
                moon: [c.beam.mix(c.core, 0.6), c.beam.mix(c.room, 0.25)],
                land: [c.floor.mix(c.well, 0.2), c.floor.mix(c.well, 0.5)],
                line: c.quiet,
                day: 1.,
                own,
            };
        }
        // On a black ground only the light itself is seen of the sky.
        let is_black = c.room.l <= 0.;
        Self {
            sky: if is_black { [black(), black().mix(c.beam, 0.2)] } else { [c.floor.mix(c.room, 0.5), c.shelf.mix(c.beam, 0.4)] },
            glow: c.core,
            moon: [c.core.mix(c.rim, 0.22), c.beam.mix(c.room, 0.2)],
            land: if is_black { [black(); 2] } else { [c.floor.mix(black(), 0.25), c.shelf.mix(c.room, 0.35)] },
            line: c.quiet,
            day: 0.,
            own,
        }
    }
}

/// The night while this book is its light, or its day: the theme decides.
pub fn night(book: usize) -> Night {
    colours(book).into()
}

/// The living picture of a theme for the settings: the sky of the library in small, with the orbit, its lamp and the horizon, in the
/// colours that the window would have.
pub fn swatch(theme: Theme, size: f32) -> Div {
    swatch_at(theme, size, 130.)
}

/// The same with the lamp at another place of the orbit, in degrees from the top: it can go round while the mouse is on it.
pub fn swatch_at(theme: Theme, size: f32, lamp: f32) -> Div {
    let mut c = Night::from(palette::of(theme));
    // While the window goes over from night to day its pictures go with it.
    let share = day();
    if share > 0. && share < 1. && c.day == f32::from(palette::is_light()) {
        let other = |day: Day| Night::from(palette::of(Theme { day, ..theme }));
        c = other(Day::Dark).mix(other(Day::Light), share);
    }
    // On a square of 100.
    let u = size / 100.;
    let (all, x, y, r) = (50. * u, 50. * u, 44. * u, 27. * u);
    let mut sky = Drawing::new();
    sky.fill(&circle(all, all, all), down(c.sky[0], c.sky[1]));
    // The ground: what a line cuts from the lower end of the round picture.
    let (low, half) = (78. * u, (all * all - (78. * u - all).powi(2)).sqrt());
    let (left, right) = (all - half, all + half);
    let ground = format!("M{left} {low}Q{all} {} {right} {low}A{all} {all} 0 0 1 {left} {low}Z", low - 7. * u);
    sky.fill(&ground, down(c.land[0], c.land[1]));
    // Some books on it, in the hue of the night.
    for (n, (high, colour)) in [(9., c.act), (11., c.bar[2]), (8., c.bar[1]), (10., c.act), (12., c.bar[2])].into_iter().enumerate() {
        let left = (35.5 + 6. * n as f32) * u;
        sky.fill(&format!("M{left} {}H{}V{}H{left}Z", (92. - high) * u, left + 5. * u, 92. * u), colour);
    }
    c.disc(&mut sky, x, y, r);
    sky.line(&circle(x, y, r), 1.2 * u, c.line.opacity(0.5));
    let at = pt(x, y, r, lamp);
    sky.round(&arc(x, y, r, 0., lamp.clamp(1., 359.)), 4.5 * u, c.lamp);
    sky.dot(at, 9.5 * u, c.lamp.opacity(0.25)).dot(at, 5.5 * u, c.lamp);
    // The open book in the middle.
    let (w, h) = (17. * u, 25. * u);
    sky.fill(&format!("M{} {}H{}V{}H{}Z", x - w / 2., y - h / 2., x + w / 2., y + h / 2., x - w / 2.), c.title);
    // Without an edge a night would vanish in a night.
    sky.line(&circle(all, all, all - 0.5), 1., c.line.opacity(0.3));
    div().relative().flex_none().size(px(size)).child(Rc::new(sky).show())
}

/// The same as a value that can go over to another one.
pub fn lamp(book: usize) -> Ease<Night> {
    Ease::new(night(book)).time(TURN).curve(weighty)
}

#[cfg(test)]
mod tests {
    use super::{super::palette::contrast, *};
    use crate::prefs::Light;
    // gpui has a macro of the same name.
    use std::prelude::v1::test;

    fn of(light: Light, day: Day) -> Night {
        palette::of(Theme { light, day, black: false }).into()
    }

    #[test]
    fn silver_disc_only_appears_at_night() {
        for light in [Light::Moon, Light::Pearl] {
            let (night, day) = (of(light, Day::Dark), of(light, Day::Light));
            assert_eq!(night.lunar, 1.);
            assert_eq!(day.lunar, 0.);
            assert_eq!(night.mix(day, 0.5).lunar, 0.5);
            assert!(contrast(day.moon[0], day.room) > 1.3);
        }
    }

    /// Gold and blue: the one lamp goes down before the other one comes up, and the words on the button are read all the way.
    #[test]
    fn two_lights_are_not_mixed_like_paint() {
        // Without a shelf a book has the palette of its number: teal with a golden lamp, brick with a blue one.
        let (gold, blue) = (night(6), night(1));
        let half = gold.mix(blue, 0.5);
        for (a, b, c) in [(gold.moon[0], blue.moon[0], half.moon[0]), (gold.glow, blue.glow, half.glow)] {
            assert!(c.l < 0.75 * a.l.min(b.l), "{a:?} {c:?} {b:?}");
        }
        for i in 0..=40 {
            let c = gold.mix(blue, i as f32 / 40.);
            assert!(contrast(c.ink, c.lamp) >= 4.5 && contrast(c.lamp, c.room) >= 4.5 && contrast(c.text, c.room) >= 7., "{i}: {c:?}");
        }
        // Near lights go over directly.
        let (gold, amber) = (night(6), night(11));
        let half = gold.mix(amber, 0.5);
        assert!(half.moon[0].l > 0.85 * gold.moon[0].l.min(amber.moon[0].l), "{:?}", half.moon[0]);
        assert!(gold.mix(blue, 0.) == gold && gold.mix(blue, 1.) == blue);
    }

    #[test]
    fn words_pass_the_dawn_in_a_moment() {
        for light in [Light::Sea, Light::Forest, Light::Dusk, Light::Lilac, Light::Ember, Light::Moon, Light::Pearl] {
            let (night, day) = (of(light, Day::Dark), of(light, Day::Light));
            for i in (0..=40).filter(|i| !(17..=23).contains(i)) {
                let c = night.mix(day, i as f32 / 40.);
                assert!(contrast(c.text, c.room) >= 3., "{light:?} at {i}: {:.2}", contrast(c.text, c.room));
            }
        }
    }
}
