//! One picture of a film out of the picture of a window: ground, shadow, the window in its place, sprites, a ring.
//! Pure arithmetic on bytes, quick enough for a few milliseconds a picture; it knows nothing of the program.
mod scale;

pub use scale::{Place, Shape, lay};

/// Blue, green, red, alpha: four bytes a pixel, rows from the top. Colours of sprites are multiplied by their alpha.
#[derive(Clone, Default)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub bytes: Vec<u8>,
}

impl Picture {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, bytes: vec![0; w * h * 4] }
    }

    pub fn row(&self, y: usize) -> &[u8] {
        &self.bytes[y * self.w * 4..][..self.w * 4]
    }

    fn row_mut(&mut self, y: usize) -> &mut [u8] {
        &mut self.bytes[y * self.w * 4..][..self.w * 4]
    }

    /// Red, green, blue and a plain alpha, as files have them.
    pub fn from_rgba(w: usize, h: usize, rgba: &[u8]) -> Self {
        let mut bytes = Vec::with_capacity(w * h * 4);
        for p in rgba.as_chunks::<4>().0.iter() {
            let part = |c: u8| ((u32::from(c) * u32::from(p[3]) + 127) / 255) as u8;
            bytes.extend([part(p[2]), part(p[1]), part(p[0]), p[3]]);
        }
        Self { w, h, bytes }
    }
}

/// A rectangle of the film, in its pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box4 {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

/// What lies behind the window: a colour that gets lighter towards one point. Kept finer than eight bits, or the dark would have
/// stripes.
pub struct Ground {
    w: usize,
    h: usize,
    /// Blue, green, red, nothing; 256 parts of a level.
    fine: Vec<u16>,
    /// The same parts, up or down.
    grain: Vec<i16>,
}

/// The shadow of the window: how far it reaches, how much it goes down, how dark it is.
#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    pub soft: f32,
    pub down: f32,
    pub dark: f32,
}

impl Ground {
    /// `edge` and `light` as 0xRRGGBB; the light stands at a place of the picture (parts of its size) and reaches `far` heights.
    pub fn new(w: usize, h: usize, edge: u32, light: u32, at: (f32, f32), far: f32) -> Self {
        let channel = |colour: u32, n: usize| (colour >> (8 * n) & 0xff) as f32;
        let mut fine = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = (x as f32 - at.0 * w as f32, y as f32 - at.1 * h as f32);
                let way = ((dx * dx * 0.6 + dy * dy).sqrt() / (far * h as f32)).min(1.);
                // Falls like light: no edge where it begins and none where it ends.
                let share = (1. - way * way).powi(2);
                for n in 0..4 {
                    let level = if n == 3 { 255. } else { channel(edge, n) + (channel(light, n) - channel(edge, n)) * share };
                    fine.push((level * 256.) as u16);
                }
            }
        }
        // It hides the steps between two levels. A film smooths a finer one away; as it is the same in every picture it costs little.
        let mut seed = 0x2545_f491_u32;
        let mut one = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed >> 24) as i16
        };
        // Two dice give a bell instead of a flat noise: a level and a half to both sides, and half a one to round.
        let grain = (0..w * h).map(|_| (one() + one() - 255) * 3 / 2 + 128).collect();
        Self { w, h, fine, grain }
    }

    /// Fills the picture, but for the inside of the window.
    pub fn paint(&self, film: &mut Picture, window: Option<(Box4, f32)>, shadow: Shadow) {
        assert!((film.w, film.h) == (self.w, self.h));
        let (window, seen) = window.map_or((None, 0.), |(place, seen)| (Some(place), seen));
        let darkness = |from: f32, to: f32, n: usize| -> f32 {
            let at = |edge: f32| (((n as f32 + 0.5 - edge) / shadow.soft).clamp(-3., 3.) * 1.2).tanh();
            (at(from) - at(to)) / 2.
        };
        let place = window.unwrap_or(Box4 { left: 0., top: 0., right: 0., bottom: 0. });
        let across: Vec<f32> = (0..self.w).map(|x| darkness(place.left, place.right, x) * shadow.dark * seen).collect();
        // Rows and columns that the window covers wholly, also at its round corners.
        let whole =
            window.filter(|_| seen >= 1.).map(|w| (w.left.ceil() + 1., w.right.floor() - 1., w.top.ceil() + 40., w.bottom.floor() - 40.));
        for y in 0..self.h {
            let down = darkness(place.top + shadow.down, place.bottom + shadow.down, y);
            let free = match whole {
                Some((left, right, top, bottom)) if (top..bottom).contains(&(y as f32)) => {
                    let (left, right) = (left.clamp(0., self.w as f32) as usize, right.clamp(0., self.w as f32) as usize);
                    [0..left, right.max(left)..self.w]
                }
                _ => [0..self.w, 0..0],
            };
            let start = y * self.w;
            let row = film.row_mut(y);
            for range in free {
                let fine = &self.fine[(start + range.start) * 4..(start + range.end) * 4];
                let grain = &self.grain[start + range.start..start + range.end];
                let pixels = row[range.start * 4..range.end * 4].as_chunks_mut::<4>().0.iter_mut();
                for (((pixel, fine), grain), across) in pixels.zip(fine.as_chunks::<4>().0.iter()).zip(grain).zip(&across[range.clone()]) {
                    let left = ((1. - across * down) * 256.) as u32;
                    for (out, level) in pixel.iter_mut().zip(fine) {
                        *out = (((u32::from(*level) * left / 256) as i32 + i32::from(*grain)) >> 8).clamp(0, 255) as u8;
                    }
                }
            }
        }
    }
}

/// Darkens the picture from one height down (or up) to another, softly: words stand on it.
pub fn shade(film: &mut Picture, from: f32, to: f32, dark: f32) {
    let (low, high) = (from.min(to).max(0.) as usize, (from.max(to).ceil() as usize).min(film.h));
    for y in 0..film.h {
        let beyond = if to > from { y >= high } else { y < low };
        if !beyond && !(low..high).contains(&y) {
            continue;
        }
        let share = ((y as f32 + 0.5 - from) / (to - from)).clamp(0., 1.);
        let left = 256 - (dark * share * share * (3. - 2. * share) * 256.) as u32;
        // A row in two halves of a level, or the soft end would have stripes.
        for (n, out) in film.row_mut(y).iter_mut().enumerate() {
            *out = ((u32::from(*out) * left + 64 + 128 * ((n / 4 + y) as u32 & 1)) >> 8) as u8;
        }
    }
}

/// Another picture of the same size gives way to this one: `share` 0 is still all of it.
pub fn melt(film: &mut [u8], before: &[u8], share: f32) {
    let share = (share.clamp(0., 1.) * 256.) as i32;
    for (out, before) in film.iter_mut().zip(before) {
        let (new, old) = (i32::from(*out), i32::from(*before));
        *out = (old + (((new - old) * share + 128) >> 8)) as u8;
    }
}

/// A ring around a point, `colour` as 0xRRGGBB.
pub fn ring(film: &mut Picture, (x, y): (f32, f32), radius: f32, wide: f32, colour: u32, seen: f32) {
    if seen <= 0. || radius <= 0. {
        return;
    }
    let reach = radius + wide / 2. + 1.;
    let range = |at: f32, most: usize| (at - reach).max(0.) as usize..((at + reach).max(0.) as usize + 1).min(most);
    let (rows, columns) = (range(y, film.h), range(x, film.w));
    for row in rows {
        let line = film.row_mut(row);
        for column in columns.clone() {
            let away = (column as f32 + 0.5 - x).hypot(row as f32 + 0.5 - y);
            let share = (wide / 2. + 0.5 - (away - radius).abs()).clamp(0., 1.) * seen;
            if share > 0. {
                for (n, out) in line[column * 4..][..3].iter_mut().enumerate() {
                    let level = (colour >> (8 * n) & 0xff) as f32;
                    *out = (f32::from(*out) + (level - f32::from(*out)) * share + 0.5) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_is_there_and_the_shadow_lies_around_the_window() {
        let ground = Ground::new(320, 180, 0x101010, 0x303030, (0.5, 0.4), 1.);
        let mut film = Picture::new(320, 180);
        let shadow = Shadow { soft: 20., down: 6., dark: 0.8 };
        ground.paint(&mut film, None, shadow);
        let level = |film: &Picture, x: usize, y: usize| film.row(y)[x * 4];
        assert!(level(&film, 160, 72) > level(&film, 2, 176) + 10);
        let before = level(&film, 160, 150);
        ground.paint(&mut film, Some((Box4 { left: 60., top: 40., right: 260., bottom: 140. }, 1.)), shadow);
        assert!(level(&film, 160, 150) < before && level(&film, 2, 2) < 0x20);
    }

    #[test]
    fn one_picture_melts_into_another() {
        let melted = |share: f32| {
            let mut film = [200, 0, 255, 10];
            melt(&mut film, &[100, 255, 255, 0], share);
            film
        };
        assert_eq!((melted(0.), melted(1.), melted(0.5)), ([100, 255, 255, 0], [200, 0, 255, 10], [150, 128, 255, 5]));
    }

    #[test]
    fn a_ring_is_round() {
        let mut film = Picture::new(100, 100);
        ring(&mut film, (50., 50.), 30., 4., 0xff8040, 1.);
        assert_eq!(film.row(50)[80 * 4..][..3], [0x40, 0x80, 0xff]);
        assert_eq!(film.row(50)[50 * 4..][..3], [0, 0, 0]);
        assert!(film.row(20)[50 * 4 + 2] > 200);
        // Half outside of the picture.
        ring(&mut film, (0., 99.), 30., 4., 0xffffff, 0.5);
    }
}
