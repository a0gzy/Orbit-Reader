//! The app icon, drawn here at any size: an open book inside an orbit with a
//! small golden moon on the brand green, the same picture as the Android
//! launcher icon. Used for the window and, through build.rs, for the .exe.
//! Plain std only, so build.rs can include this file as it is.

/// Shapes in the 108-unit space of the Android icon; the desktop icon shows
/// the part from 14 to 94 so the picture fills the tile.
const FROM: f32 = 14.0;
const SPAN: f32 = 80.0;

const GREEN: [f32; 3] = [47.0, 102.0, 82.0];
const PAPER: [f32; 3] = [248.0, 247.0, 242.0];
const GOLD: [f32; 3] = [232.0, 196.0, 106.0];

fn cubic(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), out: &mut Vec<(f32, f32)>) {
    for i in 1..=16 {
        let t = i as f32 / 16.0;
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        out.push((
            a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
            a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
        ));
    }
}

/// One page of the open book; `side` is -1 for the left page, 1 for the right.
fn page(side: f32) -> Vec<(f32, f32)> {
    let x = |dx: f32| 54.0 + side * dx;
    let mut points = vec![(x(1.0), 46.5)];
    cubic((x(1.0), 46.5), (x(5.0), 43.9), (x(9.6), 43.1), (x(14.0), 43.9), &mut points);
    points.push((x(14.0), 62.5));
    cubic((x(14.0), 62.5), (x(9.6), 61.7), (x(5.0), 62.5), (x(1.0), 65.1), &mut points);
    points
}

fn inside(polygon: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut hit = false;
    let mut j = polygon.len() - 1;
    for i in 0..polygon.len() {
        let (xi, yi) = polygon[i];
        let (xj, yj) = polygon[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            hit = !hit;
        }
        j = i;
    }
    hit
}

/// RGBA pixels of the icon, `size` by `size`, smoothed by 4x4 samples per pixel.
pub fn render(size: u32) -> Vec<u8> {
    let left = page(-1.0);
    let right = page(1.0);
    let unit = SPAN / size as f32;
    // Thin lines would vanish in small icons: at least about one pixel.
    let ring = (2.5f32).max(1.1 * unit) / 2.0;
    let corner = 17.0;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    const SAMPLES: u32 = 4;
    for py in 0..size {
        for px in 0..size {
            let mut sum = [0.0f32; 3];
            let mut cover = 0.0f32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = FROM + (px as f32 + (sx as f32 + 0.5) / SAMPLES as f32) * unit;
                    let y = FROM + (py as f32 + (sy as f32 + 0.5) / SAMPLES as f32) * unit;
                    // Rounded square tile.
                    let dx = ((x - 54.0).abs() - (SPAN / 2.0 - corner)).max(0.0);
                    let dy = ((y - 54.0).abs() - (SPAN / 2.0 - corner)).max(0.0);
                    if dx * dx + dy * dy > corner * corner {
                        continue;
                    }
                    let mut color = GREEN;
                    let mut over = |top: [f32; 3], alpha: f32| {
                        for k in 0..3 {
                            color[k] = color[k] * (1.0 - alpha) + top[k] * alpha;
                        }
                    };
                    let radius = ((x - 54.0).powi(2) + (y - 54.0).powi(2)).sqrt();
                    if (radius - 25.0).abs() <= ring {
                        over(PAPER, 0.55);
                    }
                    if inside(&left, x, y) {
                        over(PAPER, 1.0);
                    }
                    if inside(&right, x, y) {
                        over(PAPER, 0.82);
                    }
                    if ((x - 71.7).powi(2) + (y - 36.3).powi(2)).sqrt() <= 3.6f32.max(0.9 * unit) {
                        over(GOLD, 1.0);
                    }
                    for k in 0..3 {
                        sum[k] += color[k];
                    }
                    cover += 1.0;
                }
            }
            let at = ((py * size + px) * 4) as usize;
            if cover > 0.0 {
                for k in 0..3 {
                    rgba[at + k] = (sum[k] / cover).round() as u8;
                }
                rgba[at + 3] = (cover / (SAMPLES * SAMPLES) as f32 * 255.0).round() as u8;
            }
        }
    }
    rgba
}

/// A Windows .ico with the icon at the sizes Explorer, the taskbar and
/// shortcuts ask for (32-bit bitmaps with alpha).
#[allow(dead_code)]
pub fn ico() -> Vec<u8> {
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| bitmap(s, &render(s))).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (size, image) in sizes.iter().zip(&images) {
        let side = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(image.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += image.len() as u32;
    }
    for image in images {
        out.extend_from_slice(&image);
    }
    out
}

/// One icon image: a bitmap header, BGRA rows from the bottom up and an
/// empty AND mask (the alpha channel already says what is transparent).
fn bitmap(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mask_row = size.div_ceil(32) * 4;
    let mut out = Vec::new();
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    for y in (0..size).rev() {
        for x in 0..size {
            let at = ((y * size + x) * 4) as usize;
            out.extend_from_slice(&[rgba[at + 2], rgba[at + 1], rgba[at], rgba[at + 3]]);
        }
    }
    out.extend(std::iter::repeat_n(0u8, (mask_row * size) as usize));
    out
}
