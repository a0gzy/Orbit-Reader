//! A picture laid into another one at any place and size, both finer than a pixel. Every point is weighed out of its neighbours
//! (Catmull and Rom; over a wider area when the picture gets smaller), first along the rows, then along the columns.
use super::Picture;
use std::arch::x86_64::*;

/// Where the corner of a picture comes to lie in the film, and how many pixels of the film one of its own takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Everywhere there, with round corners of this radius in the film.
    Round(f32),
    /// As its alpha says; the colours are multiplied by it.
    Own,
}

/// Bits of the weights, and of what is kept finer than a level between the two passes.
const BITS: i32 = 14;
const FINE: i32 = 5;

fn kernel(x: f32) -> f32 {
    let x = x.abs();
    if x < 1. {
        1. + x * x * (1.5 * x - 2.5)
    } else if x < 2. {
        2. + x * (-4. + x * (2.5 - 0.5 * x))
    } else {
        0.
    }
}

/// For every pixel of the film in a range: the first neighbour and the weights of an even number of them.
struct Weights {
    taps: usize,
    first: Vec<i32>,
    all: Vec<i16>,
}

fn weights(range: &std::ops::Range<usize>, corner: f32, scale: f32) -> Weights {
    let narrow = scale.min(1.);
    let reach = 2. / narrow;
    let taps = ((reach * 2.).ceil() as usize + 1).next_multiple_of(2);
    let (mut first, mut all) = (Vec::with_capacity(range.len()), Vec::with_capacity(range.len() * taps));
    let mut one = vec![0_f32; taps];
    for n in range.clone() {
        let centre = (n as f32 + 0.5 - corner) / scale - 0.5;
        let start = (centre - reach).ceil();
        one.iter_mut().enumerate().for_each(|(k, w)| *w = kernel((start + k as f32 - centre) * narrow));
        let sum: f32 = one.iter().sum();
        let whole = (1 << BITS) as f32;
        let from = all.len();
        all.extend(one.iter().map(|w| (w / sum * whole).round() as i16));
        // The rounded ones must give exactly one together, or flat colours change from place to place.
        let missing = (1 << BITS) - all[from..].iter().map(|w| i32::from(*w)).sum::<i32>();
        let middle = from + ((centre - start).round() as usize).min(taps - 1);
        all[middle] += missing as i16;
        first.push(start as i32);
    }
    Weights { taps, first, all }
}

/// One row of the picture in the width that it has in the film: four numbers a pixel.
fn along(row: &[u8], w: i32, weights: &Weights, out: &mut [i16]) {
    let taps = weights.taps;
    debug_assert!(row.len() == w as usize * 4 && out.len() == weights.first.len() * 4 && weights.all.len() == weights.first.len() * taps);
    let load = |x: i32| -> i32 {
        let at = x.clamp(0, w - 1) as usize * 4;
        i32::from_le_bytes([row[at], row[at + 1], row[at + 2], row[at + 3]])
    };
    // SAFETY: SSE2 belongs to every x86-64. The loads of whole registers stay inside of the row: that is asked before.
    unsafe {
        let zero = _mm_setzero_si128();
        let half = _mm_set1_epi32(1 << (BITS - FINE - 1));
        for ((first, own), out) in weights.first.iter().zip(weights.all.chunks_exact(taps)).zip(out.as_chunks_mut::<4>().0.iter_mut()) {
            let mut sum = half;
            let inside = *first >= 0 && first + taps as i32 <= w;
            for (k, pair) in own.as_chunks::<2>().0.iter().enumerate() {
                let x = first + 2 * k as i32;
                let two = if inside {
                    _mm_loadl_epi64(row.as_ptr().add(x as usize * 4).cast())
                } else {
                    _mm_set_epi32(0, 0, load(x + 1), load(x))
                };
                // b0 b1 g0 g1 r0 r1 a0 a1, as numbers of 16 bits.
                let mixed = _mm_unpacklo_epi8(two, _mm_srli_si128(two, 4));
                let wide = _mm_unpacklo_epi8(mixed, zero);
                let weight = _mm_set1_epi32(i32::from(pair[0]) & 0xffff | i32::from(pair[1]) << 16);
                sum = _mm_add_epi32(sum, _mm_madd_epi16(wide, weight));
            }
            let sum = _mm_srai_epi32(sum, BITS - FINE);
            _mm_storel_epi64(out.as_mut_ptr().cast(), _mm_packs_epi32(sum, sum));
        }
    }
}

/// Rows weighed into one, back to bytes.
fn down(rows: &[&[i16]], weights: &[i16], out: &mut [u8]) {
    let length = out.len();
    assert!(rows.iter().all(|row| row.len() == length) && rows.len() == weights.len() && length.is_multiple_of(4));
    const SHIFT: i32 = BITS + FINE;
    let whole = length / 8 * 8;
    // SAFETY: SSE2 belongs to every x86-64; every load and store covers eight numbers below `whole`.
    unsafe {
        let half = _mm_set1_epi32(1 << (SHIFT - 1));
        for at in (0..whole).step_by(8) {
            let (mut low, mut high) = (half, half);
            for (pair, weight) in rows.as_chunks::<2>().0.iter().zip(weights.as_chunks::<2>().0.iter()) {
                let weight = _mm_set1_epi32(i32::from(weight[0]) & 0xffff | i32::from(weight[1]) << 16);
                let a = _mm_loadu_si128(pair[0].as_ptr().add(at).cast());
                let b = _mm_loadu_si128(pair[1].as_ptr().add(at).cast());
                low = _mm_add_epi32(low, _mm_madd_epi16(_mm_unpacklo_epi16(a, b), weight));
                high = _mm_add_epi32(high, _mm_madd_epi16(_mm_unpackhi_epi16(a, b), weight));
            }
            let both = _mm_packs_epi32(_mm_srai_epi32::<SHIFT>(low), _mm_srai_epi32::<SHIFT>(high));
            _mm_storel_epi64(out.as_mut_ptr().add(at).cast(), _mm_packus_epi16(both, both));
        }
    }
    for at in whole..length {
        let sum: i32 = rows.iter().zip(weights).map(|(row, w)| i32::from(row[at]) * i32::from(*w)).sum();
        out[at] = ((sum + (1 << (SHIFT - 1))) >> SHIFT).clamp(0, 255) as u8;
    }
}

/// How much of a pixel lies inside of a rectangle with round corners.
fn inside(x: f32, y: f32, (left, top, right, bottom): (f32, f32, f32, f32), radius: f32) -> f32 {
    let (half_w, half_h) = ((right - left) / 2., (bottom - top) / 2.);
    let radius = radius.min(half_w).min(half_h).max(0.);
    let dx = (x - (left + right) / 2.).abs() - half_w + radius;
    let dy = (y - (top + bottom) / 2.).abs() - half_h + radius;
    let away = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius;
    (0.5 - away).clamp(0., 1.)
}

/// Lays a picture into the film, `seen` from 0 to 1. `room` is lent for the work and may be used again.
pub fn lay(film: &mut Picture, picture: &Picture, place: Place, seen: f32, shape: Shape, room: &mut Vec<i16>) {
    let Place { x, y, scale } = place;
    let (right, bottom) = (x + picture.w as f32 * scale, y + picture.h as f32 * scale);
    let range = |from: f32, to: f32, most: usize| from.floor().clamp(0., most as f32) as usize..to.ceil().clamp(0., most as f32) as usize;
    let (columns, rows) = (range(x, right, film.w), range(y, bottom, film.h));
    if seen <= 0. || columns.is_empty() || rows.is_empty() || picture.w == 0 || picture.h == 0 {
        return;
    }
    let (over, under) = (weights(&columns, x, scale), weights(&rows, y, scale));
    let (wide, taps, most) = (columns.len() * 4, under.taps, film.w as f32);
    // The last rows that were made narrow, each in the place that its number gives.
    room.resize(wide * taps, 0);
    let mut there = vec![i32::MIN; taps];
    let mut line = vec![0_u8; wide];
    for (n, row) in rows.clone().enumerate() {
        let first = under.first[n];
        for k in first..first + taps as i32 {
            let slot = k.rem_euclid(taps as i32) as usize;
            if there[slot] != k {
                let from = picture.row(k.clamp(0, picture.h as i32 - 1) as usize);
                along(from, picture.w as i32, &over, &mut room[slot * wide..][..wide]);
                there[slot] = k;
            }
        }
        let kept: Vec<&[i16]> = (first..first + taps as i32).map(|k| &room[k.rem_euclid(taps as i32) as usize * wide..][..wide]).collect();
        let own = &under.all[n * taps..][..taps];
        let to = &mut film.row_mut(row)[columns.start * 4..columns.end * 4];
        match shape {
            Shape::Round(radius) => {
                let edge = radius.max(1.) + 1.;
                let corners = (row as f32) < y + edge || row as f32 + 1. > bottom - edge;
                let share = |column: usize| inside(column as f32 + 0.5, row as f32 + 0.5, (x, y, right, bottom), radius) * seen;
                if seen >= 1. {
                    // Only the ends of the row are more than a copy.
                    let ends = if corners { edge.ceil() as usize + 1 } else { 2 };
                    let begins = ((x.max(0.) - columns.start as f32).max(0.) as usize + ends).min(columns.len());
                    let begins = if x < -edge { 0 } else { begins };
                    let stops = if right > most + edge { columns.len() } else { columns.len().saturating_sub(ends).max(begins) };
                    let mut kept_ends = Vec::with_capacity((begins + columns.len() - stops) * 4);
                    kept_ends.extend_from_slice(&to[..begins * 4]);
                    kept_ends.extend_from_slice(&to[stops * 4..]);
                    down(&kept, own, to);
                    let ends = (0..begins).chain(stops..columns.len());
                    for (column, before) in ends.zip(kept_ends.as_chunks::<4>().0.iter()) {
                        let share = share(columns.start + column);
                        for (out, before) in to[column * 4..][..4].iter_mut().zip(before) {
                            *out = (f32::from(*before) + (f32::from(*out) - f32::from(*before)) * share + 0.5) as u8;
                        }
                    }
                } else {
                    down(&kept, own, &mut line);
                    for (column, (out, new)) in
                        columns.clone().zip(to.as_chunks_mut::<4>().0.iter_mut().zip(line.as_chunks::<4>().0.iter()))
                    {
                        let near = corners || (column as f32) < x + 2. || column as f32 > right - 3.;
                        let share = if near { share(column) } else { seen };
                        for (out, new) in out.iter_mut().zip(new) {
                            *out = (f32::from(*out) + (f32::from(*new) - f32::from(*out)) * share + 0.5) as u8;
                        }
                    }
                }
            }
            Shape::Own => {
                down(&kept, own, &mut line);
                let seen = (seen.min(1.) * 256.) as u32;
                for (out, new) in to.as_chunks_mut::<4>().0.iter_mut().zip(line.as_chunks::<4>().0.iter()) {
                    let alpha = u32::from(new[3]) * seen;
                    if alpha > 0 {
                        for (out, new) in out.iter_mut().zip(new) {
                            let sum = u32::from(*out) * (255 * 256 - alpha) + u32::from(*new) * seen * 255;
                            *out = ((sum + 255 * 128) / (255 * 256)).min(255) as u8;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(w: usize, h: usize, colour: [u8; 4]) -> Picture {
        Picture { w, h, bytes: colour.repeat(w * h) }
    }

    #[test]
    fn a_flat_colour_stays_flat_at_every_size() {
        let picture = flat(300, 200, [200, 100, 7, 255]);
        for scale in [0.31, 0.5, 0.627, 1., 1.7] {
            let mut film = Picture::new(256, 144);
            lay(&mut film, &picture, Place { x: -20.3, y: -11.7, scale }, 1., Shape::Round(0.), &mut Vec::new());
            let right = ((300. * scale - 20.3) as usize).min(256) - 2;
            let bottom = ((200. * scale - 11.7) as usize).min(144) - 2;
            for y in 0..bottom {
                assert!(film.row(y)[..right * 4].chunks(4).all(|p| p == [200, 100, 7, 255]), "scale {scale}, row {y}");
            }
        }
    }

    #[test]
    fn at_its_own_size_it_is_a_copy() {
        let picture = Picture { w: 64, h: 40, bytes: (0..64 * 40 * 4).map(|n| (n * 7919 % 251) as u8).collect() };
        let mut film = Picture::new(64, 40);
        lay(&mut film, &picture, Place { x: 0., y: 0., scale: 1. }, 1., Shape::Round(0.), &mut Vec::new());
        assert!(film.bytes == picture.bytes);
    }

    #[test]
    fn a_way_smaller_than_a_pixel_is_seen() {
        // A white line two pixels wide: its weight moves over with the place.
        let mut picture = flat(40, 8, [0, 0, 0, 255]);
        (0..8).for_each(|y| picture.row_mut(y)[20 * 4..22 * 4].fill(255));
        let level = |x: f32| {
            let mut film = Picture::new(40, 8);
            lay(&mut film, &picture, Place { x, y: 0., scale: 1. }, 1., Shape::Round(0.), &mut Vec::new());
            film.row(4)[22 * 4]
        };
        let levels = [0., 0.25, 0.5, 0.75, 1.].map(level);
        assert!(levels.windows(2).all(|pair| pair[0] < pair[1]), "{levels:?}");
        assert_eq!((levels[0], levels[4]), (0, 255));
    }

    #[test]
    fn corners_are_round_and_soft_and_the_rest_is_covered() {
        for seen in [1., 0.999] {
            let mut film = flat(100, 60, [0, 0, 0, 255]);
            lay(&mut film, &flat(80, 40, [250; 4]), Place { x: 10., y: 10., scale: 1. }, seen, Shape::Round(12.), &mut Vec::new());
            let level = |x: usize, y: usize| film.row(y)[x * 4];
            assert!(level(10, 10) == 0 && level(89, 49) == 0 && level(9, 30) == 0 && level(90, 30) == 0);
            assert!(level(10, 30) > 245 && level(89, 30) > 245 && level(50, 10) > 245 && level(50, 49) > 245);
            assert!((40..220).contains(&level(13, 13)), "{}", level(13, 13));
        }
    }

    #[test]
    fn a_sprite_lets_the_ground_through() {
        let mut film = flat(20, 20, [100, 100, 100, 255]);
        lay(&mut film, &flat(10, 10, [50, 50, 50, 128]), Place { x: 5., y: 5., scale: 1. }, 1., Shape::Own, &mut Vec::new());
        assert!(film.row(10)[10 * 4].abs_diff(100) <= 1);
        lay(&mut film, &flat(10, 10, [0, 0, 0, 255]), Place { x: 5., y: 5., scale: 1. }, 0.5, Shape::Own, &mut Vec::new());
        assert!(film.row(10)[10 * 4].abs_diff(50) <= 1);
        // Beside the film.
        lay(&mut film, &flat(10, 10, [9; 4]), Place { x: 50., y: -50., scale: 1. }, 1., Shape::Own, &mut Vec::new());
    }
}
